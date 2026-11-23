import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import vm from "node:vm";

import {
  audioFilter,
  calculateCompositionDurationUs,
  calculateFrameRange,
  createClipDisabledPredicate,
  createTrackMutePredicate,
  cropAudioTrackToRange,
  isQuizFrameVisuallyBlank,
  isSupportedCompositionSchemaVersion,
  parseArgs,
  parseAudioAnalysis,
  parseQuizFrameSignalStats,
  parseStreamFrameRate,
  renderOutputDimensions,
  resolveQuizVisualProbeFrames,
  resolveTextAudioAnchorTimeUs,
  validateVideoTrackOverlaps,
  validateCompositionReadiness,
  validateCompositionExportReadiness,
  validateCompositionRenderCompatibility,
  collectReferencedAssets,
} from "./studio-composition-render.mjs";
import {
  buildStudioRenderAddress,
  appendH264Chunk,
  createStateSignal,
  hasAnnexBStartCode,
  isBaselineH264Codec,
  rendererManifest,
  rendererTargetIsDedicated,
  validateRendererReceipt,
} from "./studio-composition-render-browser.mjs";
import { isOffscreenRendererTargetAddress } from "./canvas-desktop-browser.mjs";
import {
  validateRenderSourceDimensions,
  validateRenderedDimensions,
} from "./render-dimensions.mjs";

test("Pixi runner keeps source duration optional for legacy previews", () => {
  const baseArgs = [
    "--manifest", "manifest.json", "--raw", "raw.h264", "--output", "out.mp4",
    "--report", "report.json", "--run-id", "12345678-1234-1234-1234-123456789abc",
  ];
  const legacyPreview = parseArgs([
    ...baseArgs,
    "--preview-start-us", "0",
    "--preview-end-us", "1000000",
    "--preview-frame-times-us", "[]",
  ]);
  assert.equal(legacyPreview.previewSourceDurationUs, null);

  const previewWithSourceDuration = parseArgs([
    ...baseArgs,
    "--preview-start-us", "0",
    "--preview-end-us", "1000000",
    "--preview-frame-times-us", "[]",
    "--preview-source-duration-us", "5000000",
  ]);
  assert.equal(previewWithSourceDuration.previewSourceDurationUs, 5_000_000);
  assert.throws(
    () => parseArgs([...baseArgs, "--preview-source-duration-us", "5000000"]),
    /uniquement avec un preview/u,
  );
});

test("the render runner accepts the current composition schema", () => {
  assert.equal(isSupportedCompositionSchemaVersion(4), true);
  assert.equal(isSupportedCompositionSchemaVersion(3), true);
  assert.equal(isSupportedCompositionSchemaVersion(2), true);
  assert.equal(isSupportedCompositionSchemaVersion(1), true);
  assert.equal(isSupportedCompositionSchemaVersion(5), true);
  assert.equal(isSupportedCompositionSchemaVersion(6), true);
  assert.equal(isSupportedCompositionSchemaVersion(7), true);
  assert.equal(isSupportedCompositionSchemaVersion(8), true);
  assert.equal(isSupportedCompositionSchemaVersion(9), true);
  assert.equal(isSupportedCompositionSchemaVersion(10), true);
  assert.equal(isSupportedCompositionSchemaVersion(11), true);
  assert.equal(isSupportedCompositionSchemaVersion(12), true);
  assert.equal(isSupportedCompositionSchemaVersion(13), true);
});

test("Quiz cache validation samples visible clips and rejects nearly-black frames", () => {
  const probes = resolveQuizVisualProbeFrames({
    tracks: [
      { track_id: "hidden-track", visible: false },
      { track_id: "visible-track", visible: true },
    ],
    quiz_clips: [
      { clip_id: "hidden-quiz", track_id: "hidden-track", start_us: 0, duration_us: 9_000_000 },
      { clip_id: "visible-quiz", track_id: "visible-track", start_us: 1_000_000, duration_us: 9_000_000 },
      { clip_id: "outside-range", track_id: "visible-track", start_us: 20_000_000, duration_us: 9_000_000 },
    ],
  }, { startUs: 0, endUs: 10_000_000, frameCount: 600 }, 60, 1);
  assert.deepEqual(probes, [{ clipId: "visible-quiz", timeUs: 5_500_000, frameIndex: 330 }]);

  const stats = parseQuizFrameSignalStats([
    "[Parsed_metadata_2 @ 00000256c136db40] frame:0 pts:270 pts_time:4.5",
    "[Parsed_metadata_2 @ 00000256c136db40] lavfi.signalstats.YAVG=16.000",
    "[Parsed_metadata_2 @ 00000256c136db40] lavfi.signalstats.YMAX=16",
    "[Parsed_metadata_2 @ 00000256c136db40] frame:1 pts:271 pts_time:4.516667",
    "[Parsed_metadata_2 @ 00000256c136db40] lavfi.signalstats.YAVG=38.022",
    "[Parsed_metadata_2 @ 00000256c136db40] lavfi.signalstats.YMAX=233",
  ].join("\n"));
  assert.deepEqual(stats, [{ yAvg: 16, yMax: 16 }, { yAvg: 38.022, yMax: 233 }]);
  assert.equal(isQuizFrameVisuallyBlank(stats[0]), true);
  assert.equal(isQuizFrameVisuallyBlank(stats[1]), false);
  assert.equal(isQuizFrameVisuallyBlank({ yAvg: 28, yMax: 31 }), true, "the dark fallback canvas is rejected too");
});

test("Pixi renderer compatibility accepts supported motion while Studio export stays fail-closed", () => {
  assert.doesNotThrow(() => validateCompositionRenderCompatibility({
    schema_version: 7,
    sequences: [],
  }));
  assert.doesNotThrow(() => validateCompositionRenderCompatibility({
    schema_version: 8,
    render_engine: "pixi_webcodecs",
    text_audio: { motion_elements: [] },
  }));
  assert.throws(() => validateCompositionRenderCompatibility({
    schema_version: 8,
    render_engine: "hyperframes",
  }), /n’est pas raccordé à PixiJS/u);
  const accent = {
    element_id: "accent-1",
    anchor: { kind: "time", start_us: 0, end_us: 1_000_000 },
    style: { kind: "accent", shape: "line", color_hex: "#ffffff", thickness_px: 2, length_percent: 20 },
    keys: [],
  };
  const motionComposition = {
    schema_version: 8,
    render_engine: "pixi_webcodecs",
    text_audio: { motion_elements: [accent] },
  };
  // This checks only JS renderer compatibility and budget validation. It does
  // not prove the native Studio export path, which stays blocked until a full
  // Pixi/WebGL 2/WebCodecs visual render has been captured and verified.
  assert.doesNotThrow(() => validateCompositionRenderCompatibility(motionComposition));
  assert.doesNotThrow(() => validateCompositionReadiness(motionComposition, { preview: true }));
  assert.throws(() => validateCompositionReadiness(motionComposition), /validation visuelle de bout en bout du parcours PixiJS\/WebGL 2\/WebCodecs/u);
  assert.throws(() => validateCompositionExportReadiness(motionComposition), /validation visuelle de bout en bout du parcours PixiJS\/WebGL 2\/WebCodecs/u);
  assert.throws(() => validateCompositionRenderCompatibility({
    schema_version: 8,
    render_engine: "pixi_webcodecs",
    text_audio: { motion_elements: Array.from({ length: 257 }, (_, index) => ({ ...accent, element_id: "accent-" + index })) },
  }), /256 éléments/u);
  assert.throws(() => validateCompositionRenderCompatibility({
    schema_version: 8,
    render_engine: "pixi_webcodecs",
    text_audio: { motion_elements: [{ ...accent, style: { kind: "checklist", items: Array(25).fill({ text: "ligne" }) } }] },
  }), /24 lignes/u);
  assert.doesNotThrow(() => validateCompositionReadiness(motionComposition, { motionCache: true }));
  assert.doesNotThrow(() => validateCompositionReadiness({
    schema_version: 11,
    render_engine: "pixi_webcodecs",
    width: 1080,
    height: 1920,
    quiz_clips: [{}],
  }, { motionCache: true }));
  assert.throws(() => validateCompositionReadiness({
    schema_version: 11,
    render_engine: "pixi_webcodecs",
    quiz_clips: [],
  }, { motionCache: true }), /exige un élément motion design ou un clip Quiz/u);
  assert.throws(() => validateCompositionRenderCompatibility({
    schema_version: 14,
    render_engine: "pixi_webcodecs",
  }), /version de composition/u);
});

test("motion-only compositions derive their duration from each supported anchor", () => {
  const base = {
    schema_version: 11,
    video_clips: [{ clip_id: "clip-1", start_us: 2_000_000, duration_us: 3_000_000 }],
    text_audio: {
      passages: [{ passage_id: "passage-1", start_us: 0, end_us: 8_000_000, tokens: [{ token_id: "token-1", start_us: 0, end_us: 9_000_000 }] }],
      motion_elements: [
        { anchor: { kind: "clip", clip_id: "clip-1", offset_us: 1_000_000 } },
        { anchor: { kind: "passage", passage_id: "passage-1", offset_us: 2_000_000 } },
        { anchor: { kind: "token", token_id: "token-1", offset_us: 3_000_000 } },
        { anchor: { kind: "time", end_us: 12_000_000, offset_us: 4_000_000 } },
      ],
    },
  };
  assert.equal(calculateCompositionDurationUs(base), 16_000_000);
  assert.equal(calculateCompositionDurationUs({
    schema_version: 11,
    text_audio: { motion_elements: [{ anchor: { kind: "time", end_us: 12_000_000 } }] },
  }), 12_000_000);
});

test("composition duration includes validated image-sequencer containers", () => {
  assert.equal(calculateCompositionDurationUs({
    image_sequencers: [
      { start_us: 500_000, duration_us: 2_000_000 },
      { start_us: 4_000_000, duration_us: 3_000_000 },
    ],
  }), 7_000_000);
  assert.equal(calculateCompositionDurationUs({
    imageSequencers: [{ startUs: 250_000, durationUs: 1_250_000 }],
  }), 1_500_000);
  assert.equal(calculateCompositionDurationUs({
    imageSequencers: [],
    image_sequencers: [{ start_us: 400_000, duration_us: 600_000 }],
  }), 1_000_000);
  assert.throws(() => calculateCompositionDurationUs({
    imageSequencers: [{ startUs: 0, durationUs: 1_000_000 }],
    image_sequencers: [{ start_us: 0, duration_us: 2_000_000 }],
  }), /listes de séquenceurs.*ambiguës/u);
  assert.throws(() => calculateCompositionDurationUs({ image_sequencers: null }), /liste des séquenceurs.*invalide/u);
  assert.throws(() => calculateCompositionDurationUs({
    image_sequencers: [{ start_us: 0, duration_us: 0 }],
  }), /plage temporelle.*séquenceur/u);
});

test("the Pixi motion node ceiling counts all three base display objects and audio anchors", () => {
  const context = {};
  const motionSource = readFileSync(new URL("../native/track-content-desktop/src/editing_studio/creative-motion-renderer.js", import.meta.url), "utf8");
  vm.runInNewContext(motionSource, context);
  const checklist = {
    style: { kind: "checklist", items: Array.from({ length: 24 }, () => ({ text: "Étape" })) },
  };
  const badge = { style: { kind: "badge" } };
  const atBoundary = [
    ...Array.from({ length: 13 }, () => checklist),
    ...Array.from({ length: 12 }, () => badge),
  ];
  assert.equal(context.StudioCreativeMotion.activeMotionRenderNodes(atBoundary), 1023);
  assert.throws(() => context.StudioCreativeMotion.activeMotionRenderNodes([
    ...Array.from({ length: 13 }, () => checklist),
    ...Array.from({ length: 20 }, () => badge),
  ]), /budget de 1024 objets PixiJS/u);

  const interval = context.StudioCreativeMotion.intervalFor({
    anchor: { kind: "clip", clip_id: "audio-clip", offset_us: 0 },
  }, {
    videoClips: [], imageClips: [], textClips: [],
    audioClips: [{ id: "audio-clip", startUs: 2_000_000, durationUs: 1_000_000 }],
    textAudio: { passages: [] },
  });
  assert.equal(interval.targetKind, "audio");
  assert.equal(interval.startUs, 2_000_000);
  assert.equal(interval.endUs, 3_000_000);
});

test("creative cost profiles enforce active motion and depth limits", () => {
  const context = {};
  const motionSource = readFileSync(new URL("../native/track-content-desktop/src/editing_studio/creative-motion-renderer.js", import.meta.url), "utf8");
  vm.runInNewContext(motionSource, context);
  const motion = context.StudioCreativeMotion;
  assert.deepEqual({ ...motion.limitsForProfile("light") }, {
    profile: "light", maxActiveElements: 24, maxRenderNodes: 192, maxDepthTextLayers: 2,
  });
  assert.deepEqual({ ...motion.limitsForProfile("balanced") }, {
    profile: "balanced", maxActiveElements: 64, maxRenderNodes: 512, maxDepthTextLayers: 4,
  });
  assert.equal(motion.activeMotionRenderNodes(Array.from({ length: 64 }, () => ({ style: { kind: "accent" } })), motion.limitsForProfile("balanced")), 192);
  assert.throws(() => motion.activeMotionRenderNodes(
    Array.from({ length: 65 }, () => ({ style: { kind: "accent" } })),
    motion.limitsForProfile("balanced"),
  ), /64 éléments visibles/u);
  assert.throws(() => motion.renderNodesForElement(
    { style: { kind: "depth_text", depth_px: 3 } },
    motion.limitsForProfile("light"),
  ), /limite la profondeur typographique à 2 couches/u);
  assert.throws(() => motion.limitsForProfile("unknown"), /profil de coût.*inconnu/u);
});

test("the local Pixi composition renderer draws an active motion accent", () => {
  const context = {};
  const motionSource = readFileSync(new URL("../native/track-content-desktop/src/editing_studio/creative-motion-renderer.js", import.meta.url), "utf8");
  vm.runInNewContext(motionSource, context);
  class Container {
    constructor() {
      this.children = [];
      this.position = { set(x, y) { this.x = x; this.y = y; } };
      this.scale = { set(x, y) { this.x = x; this.y = y; } };
    }
    addChild(...children) { this.children.push(...children); }
    removeChild(child) { this.children = this.children.filter((item) => item !== child); }
    sortChildren() {}
  }
  class Graphics {
    constructor() { this.strokes = []; }
    clear() { return this; }
    moveTo() { return this; }
    lineTo() { return this; }
    stroke(style) { this.strokes.push(style); return this; }
  }
  const composition = {
    width: 1080,
    height: 1920,
    fpsNum: 30,
    fpsDen: 1,
    videoClips: [],
    imageClips: [],
    textClips: [],
    audioClips: [],
    textAudio: {
      passages: [],
      motionElements: [{
        elementId: "active-accent",
        anchor: { kind: "time", startUs: 0, endUs: 1_000_000 },
        style: { kind: "accent", shape: "line", colorHex: "#FFD93D", thicknessPx: 4, lengthPercent: 30 },
        xPercent: 50,
        yPercent: 50,
        keys: [],
      }],
    },
  };
  const stage = new Container();
  const renderer = context.StudioCreativeMotion.create(
    { Container, Graphics },
    stage,
    () => composition,
    () => [],
    new Map(),
    new Map(),
  );
  renderer.update(500_000);
  assert.equal(stage.children.length, 1);
  assert.equal(stage.children[0].children[0].strokes.length, 1);
});

test("Pixi preview composes frames, badges, checklists, accents and depth text", () => {
  const context = {};
  const motionSource = readFileSync(new URL("../native/track-content-desktop/src/editing_studio/creative-motion-renderer.js", import.meta.url), "utf8");
  vm.runInNewContext(motionSource, context);
  class Container {
    constructor() {
      this.children = [];
      this.position = { set(x, y) { this.x = x; this.y = y; } };
      this.scale = { set(x, y) { this.x = x; this.y = y; } };
      this.skew = { set(x, y) { this.x = x; this.y = y; } };
    }
    addChild(...children) { this.children.push(...children); }
    removeChild(child) { this.children = this.children.filter((item) => item !== child); }
    sortChildren() {}
  }
  class Graphics {
    constructor() { this.operations = []; }
    clear() { this.operations.push("clear"); return this; }
    roundRect() { this.operations.push("roundRect"); return this; }
    circle() { this.operations.push("circle"); return this; }
    moveTo() { return this; }
    lineTo() { return this; }
    fill() { this.operations.push("fill"); return this; }
    stroke() { this.operations.push("stroke"); return this; }
  }
  class TextStyle { constructor(options) { Object.assign(this, options); } }
  class Text {
    constructor({ text, style }) {
      this.text = text;
      this.style = style;
      this.width = String(text).length * Number(style.fontSize) * 0.55;
      this.height = Number(style.fontSize);
      this.anchor = { set(x, y) { this.x = x; this.y = y; } };
      this.position = { set(x, y) { this.x = x; this.y = y; } };
    }
  }
  const elements = [
    { elementId: "frame", anchor: { kind: "time", startUs: 0, endUs: 1_000_000 }, style: { kind: "frame", colorHex: "#FFFFFF", widthPx: 3, paddingPx: 12, radiusPx: 8 } },
    { elementId: "badge", anchor: { kind: "time", startUs: 0, endUs: 1_000_000 }, style: { kind: "badge", text: "01", colorHex: "#FFD93D", textColorHex: "#101014", fontSizePx: 24, paddingPx: 8, radiusPx: 6, corner: "top_left" } },
    { elementId: "checklist", anchor: { kind: "time", startUs: 0, endUs: 1_000_000 }, style: { kind: "checklist", items: [{ text: "Préparer" }, { text: "Filmer" }], marker: "number", textColorHex: "#FFFFFF", fontSizePx: 20, rowGapPx: 4 } },
    { elementId: "accent", anchor: { kind: "time", startUs: 0, endUs: 1_000_000 }, style: { kind: "accent", shape: "bracket", colorHex: "#FF6B6B", thicknessPx: 3, lengthPercent: 25 } },
    { elementId: "depth", anchor: { kind: "time", startUs: 0, endUs: 1_000_000 }, style: { kind: "depth_text", text: "Résultat", colorHex: "#FFFFFF", extrusionColorHex: "#3D8BFD", fontSizePx: 44, depthPx: 3, rotationXDeg: 5, rotationYDeg: 8 } },
  ];
  const composition = {
    width: 1080, height: 1920, fpsNum: 30, fpsDen: 1,
    videoClips: [], imageClips: [], textClips: [], audioClips: [],
    textAudio: { passages: [], motionElements: elements },
  };
  const stage = new Container();
  const renderer = context.StudioCreativeMotion.create(
    { Container, Graphics, Text, TextStyle },
    stage,
    () => composition,
    () => [],
    new Map(),
    new Map(),
  );
  renderer.update(500_000);
  assert.equal(stage.children.length, elements.length);
  const graphics = stage.children.map((root) => root.children[0]);
  assert.ok(graphics[0].operations.includes("stroke"));
  assert.ok(graphics[1].operations.includes("fill"));
  assert.ok(graphics[3].operations.includes("stroke"));
  assert.equal(stage.children[2].children[1].children.length, 2);
  assert.equal(stage.children[4].children[1].children.length, 4);
});

test("export audio filtering follows track mute state and clip overrides", () => {
  const isMuted = createTrackMutePredicate({
    source_audio_muted_clip_ids: ["video-ab"],
    disabled_clip_ids: ["video-off"],
    tracks: [
      { track_id: "music", muted: true },
      { trackId: "voice", muted: false },
    ],
  });
  assert.equal(isMuted({ track_id: "music" }), true);
  assert.equal(isMuted({ trackId: "voice" }), false);
  assert.equal(isMuted({ track_id: "voice", muted: true }), true);
  assert.equal(isMuted({ clip_id: "video-ab", track_id: "footage" }), true);
  assert.equal(isMuted({ clip_id: "ordinary-video", track_id: "footage" }), false);
  assert.equal(isMuted({ clip_id: "voice-1", track_id: "voice" }), false);
  assert.equal(isMuted({ clip_id: "video-off", track_id: "footage" }), true);
});

test("the disabled-clip predicate reads both field spellings and never mutates the composition", () => {
  const isDisabled = createClipDisabledPredicate({ disabled_clip_ids: ["a", "b"] });
  assert.equal(isDisabled({ clip_id: "a" }), true);
  assert.equal(isDisabled({ clipId: "b" }), true);
  assert.equal(isDisabled({ clip_id: "c" }), false);
  assert.equal(isDisabled({}), false);
  assert.equal(createClipDisabledPredicate({ disabledClipIds: ["a"] })({ clip_id: "a" }), true);
  assert.equal(createClipDisabledPredicate(undefined)({ clip_id: "a" }), false);
});

test("frame-rate verification falls back to the MP4 nominal cadence when average cadence is absent", () => {
  assert.equal(parseStreamFrameRate({ avg_frame_rate: "0/0", r_frame_rate: "30/1" }), 30);
  assert.ok(Math.abs(parseStreamFrameRate({ avg_frame_rate: "30000/1001", r_frame_rate: "30/1" }) - 29.97002997) < 0.000001);
});

test("preview ranges align to composition frames and keep targeted times in the requested interval", () => {
  const range = calculateFrameRange(5_000_000, 24, 1, {
    startUs: 1_260_000,
    endUs: 2_251_000,
    frameTimesUs: [1_400_000, 2_200_000],
  });
  assert.deepEqual(range, {
    requestedStartUs: 1_260_000,
    requestedEndUs: 2_251_000,
    startUs: 1_250_000,
    endUs: 2_291_667,
    frameStart: 30,
    frameEnd: 55,
    frameCount: 25,
    frameTimesUs: [1_400_000, 2_200_000],
  });
  assert.throws(() => calculateFrameRange(5_000_000, 24, 1, {
    startUs: 1_000_000, endUs: 2_000_000, frameTimesUs: [2_000_000],
  }), /plage du preview/u);
});

test("Pixi preview ranges allow 180 seconds and reject longer ranges", () => {
  const range = calculateFrameRange(240_000_000, 30, 1, {
    startUs: 0,
    endUs: 180_000_000,
    frameTimesUs: [],
  });
  assert.equal(range.frameCount, 5_400);
  assert.throws(() => calculateFrameRange(240_000_000, 30, 1, {
    startUs: 0,
    endUs: 180_000_001,
    frameTimesUs: [],
  }), /durée maximale/u);
});

test("scoped Pixi previews accept In/Out through the source duration after scoped clips end", () => {
  const range = calculateFrameRange(2_000_000, 30, 1, {
    startUs: 3_000_000,
    endUs: 5_000_000,
    sourceDurationUs: 5_000_000,
    frameTimesUs: [],
  });
  assert.equal(range.requestedEndUs, 5_000_000);
  assert.equal(range.frameStart, 90);
  assert.equal(range.frameEnd, 150);
  assert.equal(range.frameCount, 60);
  assert.throws(() => calculateFrameRange(2_000_000, 30, 1, {
    startUs: 3_000_000,
    endUs: 5_000_000,
    sourceDurationUs: 4_999_999,
    frameTimesUs: [],
  }), /plage du preview/u);
});

test("motion cache ranges render only the useful timeline interval", () => {
  const range = calculateFrameRange(942_970_000, 30, 1, {
    startUs: 400_000_000,
    endUs: 440_000_000,
    frameTimesUs: [],
    maxRangeUs: 942_970_000,
  });
  assert.equal(range.requestedStartUs, 400_000_000);
  assert.equal(range.requestedEndUs, 440_000_000);
  assert.equal(range.frameCount, 1_200);
  assert.deepEqual(range.frameTimesUs, []);
});

test("previews preserve aspect ratio within even dimensions and cap their short side at 360 px", () => {
  assert.deepEqual(renderOutputDimensions(1080, 1920, true), {
    width: 360,
    height: 640,
    scale: 1 / 3,
  });
  assert.deepEqual(renderOutputDimensions(1920, 1080, true), {
    width: 640,
    height: 360,
    scale: 1 / 3,
  });
  const nearPortrait = renderOutputDimensions(1000, 700, true);
  assert.deepEqual({ width: nearPortrait.width, height: nearPortrait.height }, { width: 514, height: 360 });
  assert.ok(nearPortrait.scale <= 1);
  assert.deepEqual(renderOutputDimensions(1000, 700, false), {
    width: 1000,
    height: 700,
    scale: 1,
  });
});

test("small even preview sources stay native-sized and encoded dimensions are verified", () => {
  for (const dimensions of [{ width: 240, height: 426 }, { width: 256, height: 144 }]) {
    assert.deepEqual(renderOutputDimensions(dimensions.width, dimensions.height, true), {
      ...dimensions,
      scale: 1,
    });
    assert.deepEqual(validateRenderSourceDimensions(dimensions.width, dimensions.height), dimensions);
    assert.equal(validateRenderedDimensions(
      dimensions.width, dimensions.height, dimensions.width, dimensions.height, true,
    ), true);
  }

  assert.deepEqual(validateRenderSourceDimensions(241, 426), { width: 241, height: 426 });
  assert.deepEqual(renderOutputDimensions(1081, 1921, true), {
    width: 360,
    height: 640,
    scale: 360 / 1081,
  });
  assert.throws(() => validateRenderSourceDimensions(0, 426), /entiers/u);
  assert.throws(() => validateRenderSourceDimensions(8194, 2160), /entiers/u);
  assert.throws(() => renderOutputDimensions(1081, 1921, false), /paires/u);
  assert.throws(() => validateRenderedDimensions(361, 640, 360, 640, true), /paires/u);
  assert.throws(() => validateRenderedDimensions(360, 640, 640, 360, true), /ne correspond pas/u);
  assert.throws(() => validateRenderedDimensions(640, 640, 640, 640, true), /petit côté/u);
});

test("extreme portrait previews fail when uniform scaling would put one side below 2 px", () => {
  assert.throws(
    () => renderOutputDimensions(2, 8192, true),
    /ratio source tout en gardant au moins 2 px par côté/u,
  );
});

test("extreme landscape previews fail when uniform scaling would put one side below 2 px", () => {
  assert.throws(
    () => renderOutputDimensions(8192, 2, true),
    /ratio source tout en gardant au moins 2 px par côté/u,
  );
});

test("the renderer receipt is bound to one verified CEF mode and composition revision", () => {
  const prepared = {
    composition: { project_id: "project-1", composition_id: "composition-1", revision: 8 },
    frameCount: 12,
    width: 576,
    height: 1024,
    fpsNum: 24,
    fpsDen: 1,
    range: { startUs: 500_000, endUs: 1_000_000 },
  };
  const receipt = {
    surface: "canvas_renderer_cef",
    backend: "webgl2",
    visibilityState: "visible",
    projectId: "project-1",
    compositionId: "composition-1",
    compositionRevision: 8,
    runId: "run-1",
    pixiVersion: "8.19.0",
    frameCount: 12,
    width: 576,
    height: 1024,
    fpsNum: 24,
    fpsDen: 1,
    startUs: 500_000,
    endUs: 1_000_000,
    codec: "h264",
    bitstreamFormat: "annexb",
    encoder: { codec: "avc1.42001E", avc: { format: "annexb" } },
  };
  assert.equal(validateRendererReceipt({ ...receipt, renderMode: "cef_osr" }, prepared, "run-1").renderMode, "cef_osr");
  assert.throws(() => validateRendererReceipt({ ...receipt, renderMode: "tools_iframe" }, prepared, "run-1"), /CEF\/WebGL 2\/WebCodecs/u);
  assert.throws(() => validateRendererReceipt({ ...receipt, projectId: "project-2", renderMode: "cef_osr" }, prepared, "run-1"), /CEF\/WebGL 2\/WebCodecs/u);
  assert.throws(() => validateRendererReceipt({ ...receipt, runId: "run-2", renderMode: "cef_osr" }, prepared, "run-1"), /CEF\/WebGL 2\/WebCodecs/u);
  assert.throws(() => validateRendererReceipt({ ...receipt, surface: "studio_webview2", renderMode: "cef_osr" }, prepared, "run-1"), /CEF\/WebGL 2\/WebCodecs/u);
  assert.throws(() => validateRendererReceipt({ ...receipt, endUs: 1_000_001, renderMode: "cef_osr" }, prepared, "run-1"), /CEF\/WebGL 2\/WebCodecs/u);
  assert.throws(() => validateRendererReceipt({ ...receipt, renderMode: "unexpected" }, prepared, "run-1"), /CEF\/WebGL 2\/WebCodecs/u);
  assert.equal(rendererTargetIsDedicated("renderer-target", "host-target"), true);
  assert.equal(rendererTargetIsDedicated("host-target", "host-target"), false);
  assert.equal(rendererTargetIsDedicated("renderer-target", null), false);
});

test("motion-cache pages use the authenticated CanvasRender route accepted by Desktop", () => {
  const common = {
    token: "a".repeat(48),
    projectId: "project-1",
    compositionId: "composition-1",
    revision: 7,
    runId: "motion-cache-1",
  };
  const studioUrl = buildStudioRenderAddress("http://127.0.0.1:17384/", common);
  assert.equal(isOffscreenRendererTargetAddress(studioUrl, common.runId), true);
  const cacheUrl = buildStudioRenderAddress("http://127.0.0.1:17384/", { ...common, motionCache: true });
  const claims = new URL(cacheUrl).searchParams;
  assert.equal(claims.get("renderer"), "canvas-webcodecs");
  assert.equal(claims.get("action"), "render");
  assert.equal(claims.has("compositionId"), false);
  assert.equal(claims.has("revision"), false);
  assert.equal(isOffscreenRendererTargetAddress(cacheUrl, common.runId), true);
});

test("renderer manifests preserve text clip track order for overlay rendering", () => {
  const motionAccent = {
    element_id: "motion-accent",
    anchor: { kind: "time", start_us: 1_000_000, end_us: 2_000_000, offset_us: 0 },
    style: { kind: "accent", shape: "line", color_hex: "#FFD93D", thickness_px: 4, length_percent: 30 },
    x_percent: 50,
    y_percent: 50,
    keys: [{ property: "reveal_progress", frame: 0, value: 0, interpolation: "linear" }],
  };
  const manifest = rendererManifest({
    tracks: [{ track_id: "video" }, { track_id: "titles" }],
    video_clips: [{ clip_id: "video-clip", asset_id: "video-asset", track_id: "video" }],
    text_audio: { motion_elements: [motionAccent] },
    text_clips: [{
      clip_id: "title", track_id: "titles", text: "Écoutez…",
      start_us: 1_800_000, duration_us: 3_000_000,
    }],
    image_clips: [],
    audio_clips: [],
  }, new Map([["video-asset", {}]]), "http://127.0.0.1:4567", "a".repeat(48));

  assert.equal(manifest.video_clips[0].track_index, 0);
  assert.equal(manifest.text_clips[0].track_index, 1);
  assert.equal(manifest.duration_us, 4_800_000);
  assert.deepEqual(manifest.text_audio.motion_elements, [motionAccent]);

  const context = { window: {} };
  const rendererSource = readFileSync(new URL("../native/track-content-desktop/src/editing_studio/composition-renderer.js", import.meta.url), "utf8");
  vm.runInNewContext(rendererSource, context);
  const normalized = context.window.TCCompositionRenderer.normalizeComposition(manifest);
  assert.equal(normalized.durationUs, 4_800_000);
  assert.equal(normalized.textAudio.motionElements[0].elementId, "motion-accent");
  assert.equal(normalized.textAudio.motionElements[0].keys[0].property, "reveal_progress");

  const anchoredAudioDuration = rendererManifest({
    tracks: [], video_clips: [], text_clips: [], image_clips: [], audio_clips: [],
  }, new Map(), "http://127.0.0.1:4567", "a".repeat(48), 6_000_000);
  assert.equal(anchoredAudioDuration.duration_us, 6_000_000);
});

test("renderer normalization applies visibility and mute state from each track", () => {
  const context = { window: {} };
  const rendererSource = readFileSync(new URL("../native/track-content-desktop/src/editing_studio/composition-renderer.js", import.meta.url), "utf8");
  vm.runInNewContext(rendererSource, context);
  const normalized = context.window.TCCompositionRenderer.normalizeComposition({
    width: 1280,
    height: 720,
    duration_us: 3_000_000,
    tracks: [
      { locked: false, visible: true, muted: false },
      { locked: true, visible: false, muted: true },
    ],
    clip_visual_variations: {
      video: {
        flip_horizontal: true,
        reframe_crop: true,
        slow_zoom: true,
        subtle_look: true,
      },
    },
    video_clips: [{ clip_id: "video", track_index: 1, start_us: 0, duration_us: 1_000_000 }],
    image_clips: [{ clip_id: "image", track_index: 1, start_us: 0, duration_us: 1_000_000 }],
    text_clips: [{ clip_id: "text", track_index: 1, start_us: 0, duration_us: 1_000_000 }],
    audio_clips: [{ clip_id: "audio", track_index: 1, start_us: 0, duration_us: 1_000_000 }],
  });

  for (const clips of [normalized.videoClips, normalized.imageClips, normalized.textClips, normalized.audioClips]) {
    assert.equal(clips[0].visible, false);
    assert.equal(clips[0].muted, true);
  }
  assert.equal(normalized.tracks[1].locked, true);
  assert.deepEqual(
    { ...normalized.videoClips[0].visualVariations },
    { flip_horizontal: true, reframe_crop: true, slow_zoom: true, subtle_look: true },
  );
});

test("renderer manifest maps QuizClip track visibility and clue assets", () => {
  const context = { window: {} };
  const rendererSource = readFileSync(new URL("../native/track-content-desktop/src/editing_studio/composition-renderer.js", import.meta.url), "utf8");
  vm.runInNewContext(rendererSource, context);
  const manifest = rendererManifest({
    width: 1920,
    height: 1080,
    duration_us: 0,
    tracks: [
      { track_id: "hidden-audio", locked: false, visible: false, muted: true },
      { track_id: "quiz-visible", locked: false, visible: true, muted: false },
    ],
    video_clips: [],
    image_clips: [],
    text_clips: [],
    quiz_clips: [{
      clip_id: "quiz",
      track_id: "quiz-visible",
      start_us: 2_000_000,
      duration_us: 9_000_000,
      clue_asset_id: "clue-asset",
      draft: { templateId: "quiz-scanner-dynamic" },
    }],
    audio_clips: [],
  }, new Map([["clue-asset", {}]]), "http://127.0.0.1:4567", "a".repeat(48));

  assert.equal(manifest.quiz_clips[0].track_index, 1);
  assert.equal(manifest.quiz_clips[0].clue_url, `http://127.0.0.1:4567/asset/clue-asset?token=${"a".repeat(48)}`);
  assert.equal(manifest.duration_us, 11_000_000);

  const normalized = context.window.TCCompositionRenderer.normalizeComposition(manifest);
  assert.equal(normalized.quizClips[0].trackIndex, 1);
  assert.equal(normalized.quizClips[0].visible, true);
  assert.equal(normalized.quizClips[0].muted, false);
  assert.equal(normalized.quizClips[0].clueUrl, manifest.quiz_clips[0].clue_url);
});

test("renderer manifest maps QuizClip track visibility and clue assets", () => {
  const context = { window: {} };
  const rendererSource = readFileSync(new URL("../native/track-content-desktop/src/editing_studio/composition-renderer.js", import.meta.url), "utf8");
  vm.runInNewContext(rendererSource, context);
  const manifest = rendererManifest({
    width: 1920,
    height: 1080,
    duration_us: 0,
    tracks: [
      { track_id: "hidden-audio", locked: false, visible: false, muted: true },
      { track_id: "quiz-visible", locked: false, visible: true, muted: false },
    ],
    video_clips: [],
    image_clips: [],
    text_clips: [],
    quiz_clips: [{
      clip_id: "quiz",
      track_id: "quiz-visible",
      start_us: 2_000_000,
      duration_us: 9_000_000,
      clue_asset_id: "clue-asset",
      draft: { templateId: "quiz-scanner-dynamic" },
    }],
    audio_clips: [],
  }, new Map([["clue-asset", {}]]), "http://127.0.0.1:4567", "a".repeat(48));

  assert.equal(manifest.quiz_clips[0].track_index, 1);
  assert.equal(manifest.quiz_clips[0].clue_url, `http://127.0.0.1:4567/asset/clue-asset?token=${"a".repeat(48)}`);
  assert.equal(manifest.duration_us, 11_000_000);

  const normalized = context.window.TCCompositionRenderer.normalizeComposition(manifest);
  assert.equal(normalized.quizClips[0].trackIndex, 1);
  assert.equal(normalized.quizClips[0].visible, true);
  assert.equal(normalized.quizClips[0].muted, false);
  assert.equal(normalized.quizClips[0].clueUrl, manifest.quiz_clips[0].clue_url);
});

test("renderer keeps A/B source-audio mute separate from independent track audio", () => {
  const context = { window: {} };
  const rendererSource = readFileSync(new URL("../native/track-content-desktop/src/editing_studio/composition-renderer.js", import.meta.url), "utf8");
  vm.runInNewContext(rendererSource, context);
  const normalized = context.window.TCCompositionRenderer.normalizeComposition({
    width: 1280,
    height: 720,
    duration_us: 3_000_000,
    source_audio_muted_clip_ids: ["video-ab"],
    tracks: [{ locked: false, visible: true, muted: false }],
    video_clips: [{ clip_id: "video-ab", track_index: 0, start_us: 0, duration_us: 3_000_000 }],
    audio_clips: [{ clip_id: "voice", track_index: 0, start_us: 0, duration_us: 3_000_000 }],
  });

  assert.equal(normalized.videoClips[0].sourceAudioMuted, true);
  assert.equal(normalized.videoClips[0].muted, false);
  assert.equal(normalized.audioClips[0].muted, false);
  assert.equal(
    context.window.TCCompositionRenderer.videoSourceAudioMuted(normalized.videoClips[0]),
    true,
  );
  assert.equal(
    context.window.TCCompositionRenderer.videoSourceAudioMuted({ muted: true, sourceAudioMuted: false }),
    true,
  );
  assert.equal(
    context.window.TCCompositionRenderer.videoSourceAudioMuted({ muted: false, sourceAudioMuted: false }),
    false,
  );
});

test("a disabled clip loses its picture and its sound in the shared renderer", () => {
  const context = { window: {} };
  const rendererSource = readFileSync(new URL("../native/track-content-desktop/src/editing_studio/composition-renderer.js", import.meta.url), "utf8");
  vm.runInNewContext(rendererSource, context);
  const normalized = context.window.TCCompositionRenderer.normalizeComposition({
    width: 1280,
    height: 720,
    duration_us: 3_000_000,
    disabled_clip_ids: ["video-off", "image-off", "text-off", "quiz-off", "audio-off"],
    tracks: [{ locked: false, visible: true, muted: false }],
    video_clips: [
      { clip_id: "video-off", track_index: 0, start_us: 0, duration_us: 3_000_000 },
      { clip_id: "video-on", track_index: 0, start_us: 0, duration_us: 3_000_000 },
    ],
    image_clips: [{ clip_id: "image-off", track_index: 0, start_us: 0, duration_us: 3_000_000 }],
    text_clips: [{ clip_id: "text-off", track_index: 0, start_us: 0, duration_us: 3_000_000, text: "Titre" }],
    quiz_clips: [{ clip_id: "quiz-off", track_index: 0, start_us: 0, duration_us: 3_000_000 }],
    audio_clips: [
      { clip_id: "audio-off", track_index: 0, start_us: 0, duration_us: 3_000_000 },
      { clip_id: "music-on", track_index: 0, start_us: 0, duration_us: 3_000_000 },
    ],
  });

  assert.equal(normalized.videoClips[0].visible, false);
  assert.equal(normalized.videoClips[0].muted, true);
  assert.equal(normalized.videoClips[1].visible, true);
  assert.equal(normalized.videoClips[1].muted, false);
  assert.equal(normalized.imageClips[0].visible, false);
  assert.equal(normalized.textClips[0].visible, false);
  assert.equal(normalized.quizClips[0].visible, false);
  assert.equal(normalized.audioClips[0].muted, true);
  assert.equal(normalized.audioClips[0].visible, false);
  assert.equal(normalized.audioClips[1].muted, false);
  assert.equal(normalized.audioClips[1].visible, true);
});

test("the CEF H.264 upload accepts Annex B start codes and rejects length-prefixed data", () => {
  assert.equal(hasAnnexBStartCode(Buffer.from([0, 0, 0, 1, 0x67])), true);
  assert.equal(hasAnnexBStartCode(Buffer.from([0, 0, 1, 0x67])), true);
  assert.equal(hasAnnexBStartCode(Buffer.from([0, 0, 0, 5, 0x67])), false);
  assert.equal(hasAnnexBStartCode(Buffer.from([0, 0, 1])), false);
  assert.equal(isBaselineH264Codec("avc1.42001E"), true);
  assert.equal(isBaselineH264Codec("avc1.420034"), true);
  assert.equal(isBaselineH264Codec("avc1.640034"), false);
  assert.equal(isBaselineH264Codec("avc1.4200FF"), false);
});

test("the CEF renderer probes only the declared H.264 Baseline Annex B configuration", async () => {
  const context = {
    window: {},
    VideoEncoder: { isConfigSupported: async (config) => ({ supported: true, config }) },
  };
  const rendererSource = readFileSync(new URL("../native/track-content-desktop/src/editing_studio/composition-renderer.js", import.meta.url), "utf8");
  vm.runInNewContext(rendererSource, context);
  const config = await context.window.TCCompositionRenderer.probeH264Encoder(640, 360, 30);
  assert.equal(config.codec, "avc1.42001e");
  assert.equal(config.avc.format, "annexb");
  assert.equal(config.width, 640);
  assert.equal(config.height, 360);
  assert.equal(context.window.TCCompositionRenderer.baselineH264Codec(1920, 1080, 30), "avc1.420028");
  assert.equal(context.window.TCCompositionRenderer.baselineH264Codec(3840, 2160, 60), "avc1.420034");
  assert.throws(
    () => context.window.TCCompositionRenderer.baselineH264Codec(641, 360, 30),
    /dimensions ou la cadence/u,
  );
  context.VideoEncoder.isConfigSupported = async (candidate) => ({ supported: false, config: candidate });
  await assert.rejects(
    context.window.TCCompositionRenderer.probeH264Encoder(640, 360, 30),
    /ne peut pas encoder .* en H\.264 Baseline Annex B/u,
  );
});

test("the first uploaded H.264 chunk appends to an empty Annex B stream", async () => {
  const directory = mkdtempSync(path.join(tmpdir(), "studio-h264-upload-"));
  const rawPath = path.join(directory, "render.h264");
  const firstChunk = Buffer.from([0, 0, 0, 1, 0x67, 0x64, 0, 0, 0, 1, 0x65]);
  const nextChunk = Buffer.from([0, 0, 0, 1, 0x41]);
  try {
    writeFileSync(rawPath, Buffer.alloc(0), { flag: "wx" });
    await appendH264Chunk(rawPath, firstChunk);
    await appendH264Chunk(rawPath, nextChunk);
    assert.deepEqual(readFileSync(rawPath), Buffer.concat([firstChunk, nextChunk]));
  } finally {
    const tempRoot = `${path.resolve(tmpdir())}${path.sep}`;
    const resolvedDirectory = path.resolve(directory);
    assert.ok(resolvedDirectory.startsWith(tempRoot), "temporary H.264 fixture stays under os.tmpdir()");
    rmSync(resolvedDirectory, { recursive: true, force: true });
  }
});

test("render state notifications can be re-armed after the H.264 upload completes", async () => {
  let state = createStateSignal();
  const uploadSignal = state;
  uploadSignal.resolve();
  await uploadSignal.promise;

  state = createStateSignal();
  let rendererReceiptArrived = false;
  state.promise.then(() => { rendererReceiptArrived = true; });
  await Promise.resolve();
  assert.equal(rendererReceiptArrived, false);

  state.resolve();
  await state.promise;
  assert.equal(rendererReceiptArrived, true);
  assert.notEqual(uploadSignal.promise, state.promise);
});

test("the packaged FFmpeg can probe and fully decode an Annex B H.264 stream", {
  skip: !existsSync(new URL("../native/track-content-desktop/runtime/ffmpeg.exe", import.meta.url)),
}, () => {
  const ffmpeg = fileURLToPath(new URL("../native/track-content-desktop/runtime/ffmpeg.exe", import.meta.url));
  const ffprobe = fileURLToPath(new URL("../native/track-content-desktop/runtime/ffprobe.exe", import.meta.url));
  const temp = mkdtempSync(path.join(tmpdir(), "tc-text-audio-codec-"));
  const h264 = path.join(temp, "sample.h264");
  try {
    const encoded = spawnSync(ffmpeg, [
      "-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "color=c=0x0f4a42:s=360x360:r=12:d=1",
      "-frames:v", "12", "-c:v", "libopenh264", "-b:v", "1000000", "-pix_fmt", "yuv420p", "-an", "-f", "h264", h264,
    ], { encoding: "utf8", timeout: 30_000 });
    assert.equal(encoded.status, 0, encoded.stderr || encoded.error?.message || "H.264 fixture generation failed");
    const probe = spawnSync(ffprobe, [
      "-v", "error", "-f", "h264", "-framerate", "12", "-count_frames",
      "-show_entries", "stream=codec_name,width,height,nb_read_frames", "-of", "json", h264,
    ], { encoding: "utf8", timeout: 30_000 });
    assert.equal(probe.status, 0, probe.stderr || probe.error?.message || "Converted H.264 could not be probed");
    const stream = JSON.parse(probe.stdout).streams?.[0];
    assert.equal(stream?.codec_name, "h264");
    assert.equal(Number(stream?.width), 360);
    assert.equal(Number(stream?.height), 360);
    assert.equal(Number(stream?.nb_read_frames), 12);
    const decoded = spawnSync(ffmpeg, ["-hide_banner", "-loglevel", "error", "-xerror", "-i", h264, "-f", "null", "-"], {
      encoding: "utf8", timeout: 30_000,
    });
    assert.equal(decoded.status, 0, decoded.stderr || decoded.error?.message || "Converted H.264 failed to decode fully");
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
});

test("the packaged FFmpeg stream-copies Annex B H.264 with explicit 30 fps timestamps into MP4", {
  skip: !existsSync(new URL("../native/track-content-desktop/runtime/ffmpeg.exe", import.meta.url)),
}, () => {
  const ffmpeg = fileURLToPath(new URL("../native/track-content-desktop/runtime/ffmpeg.exe", import.meta.url));
  const ffprobe = fileURLToPath(new URL("../native/track-content-desktop/runtime/ffprobe.exe", import.meta.url));
  const temp = mkdtempSync(path.join(tmpdir(), "tc-text-audio-mux-"));
  const h264 = path.join(temp, "sample.h264");
  const mp4 = path.join(temp, "sample.mp4");
  try {
    const encoded = spawnSync(ffmpeg, [
      "-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "color=c=0x0f4a42:s=360x360:r=30:d=6",
      "-frames:v", "180", "-c:v", "libopenh264", "-b:v", "4000000", "-pix_fmt", "yuv420p", "-an", "-f", "h264", h264,
    ], { encoding: "utf8", timeout: 30_000 });
    assert.equal(encoded.status, 0, encoded.stderr || encoded.error?.message || "30 fps H.264 fixture generation failed");
    const muxed = spawnSync(ffmpeg, [
      "-hide_banner", "-loglevel", "error", "-nostdin", "-y", "-f", "h264", "-framerate", "30/1", "-i", h264,
      "-map", "0:v:0", "-an", "-c:v", "copy", "-bsf:v", "setts=pts=N/(30*TB):dts=N/(30*TB):duration=1/(30*TB)",
      "-video_track_timescale", "30", "-r", "30/1", "-fps_mode", "cfr", "-t", "6", mp4,
    ], { encoding: "utf8", timeout: 30_000 });
    assert.equal(muxed.status, 0, muxed.stderr || muxed.error?.message || "30 fps MP4 mux failed");
    const probe = spawnSync(ffprobe, [
      "-v", "error", "-count_frames", "-show_streams", "-show_format", "-of", "json", mp4,
    ], { encoding: "utf8", timeout: 30_000 });
    assert.equal(probe.status, 0, probe.stderr || probe.error?.message || "30 fps MP4 could not be probed");
    const result = JSON.parse(probe.stdout);
    const video = result.streams?.find((stream) => stream.codec_type === "video");
    assert.equal(video?.codec_name, "h264");
    assert.equal(Number(video?.nb_read_frames), 180);
    assert.ok(Math.abs(parseStreamFrameRate(video) - 30) < 0.0001, `${video?.avg_frame_rate} / ${video?.r_frame_rate}`);
    assert.ok(Math.abs(Number(video?.duration || result.format?.duration) - 6) < 0.05);
    const decoded = spawnSync(ffmpeg, ["-hide_banner", "-loglevel", "error", "-nostdin", "-xerror", "-i", mp4, "-f", "null", "-"], {
      encoding: "utf8", timeout: 30_000,
    });
    assert.equal(decoded.status, 0, decoded.stderr || decoded.error?.message || "30 fps MP4 failed full decoding");
  } finally {
    const tempRoot = `${path.resolve(tmpdir())}${path.sep}`;
    const resolvedTemp = path.resolve(temp);
    assert.ok(resolvedTemp.startsWith(tempRoot), "temporary MP4 fixture stays under os.tmpdir()");
    rmSync(resolvedTemp, { recursive: true, force: true });
  }
});

test("audio range cropping preserves source offsets, fades and passage or word anchors", () => {
  const composition = { text_audio: { passages: [{ passage_id: "p", start_us: 2_000_000, tokens: [
    { token_id: "word", start_us: 4_000_000 },
  ] }], audio: [] } };
  const treatment = { clip_id: "sfx", anchor: {
    kind: "token", passage_id: "p", token_id: "word", offset_us: 0,
  }, envelope: [{ time_us: 4_000_000, gain: 0.4 }], ducking: null };
  composition.text_audio.audio.push(treatment);
  const source = {
    path: "effect.wav", startUs: 2_000_000, sourceInUs: 500_000, durationUs: 4_000_000,
    gain: 1, fadeInUs: 700_000, fadeOutUs: 500_000,
  };
  const cropped = cropAudioTrackToRange(source, composition, null, { startUs: 2_500_000, endUs: 5_500_000 }, "ambient");
  assert.deepEqual({
    startUs: cropped.startUs, globalStartUs: cropped.globalStartUs, sourceInUs: cropped.sourceInUs,
    durationUs: cropped.durationUs, fadeInUs: cropped.fadeInUs, fadeOutUs: cropped.fadeOutUs,
  }, {
    startUs: 0, globalStartUs: 2_500_000, sourceInUs: 1_000_000,
    durationUs: 3_000_000, fadeInUs: 200_000, fadeOutUs: 0,
  });
  const first = cropAudioTrackToRange(source, composition, treatment, { startUs: 3_500_000, endUs: 5_500_000 }, "sfx");
  assert.equal(first.globalStartUs, 4_000_000);
  assert.equal(first.startUs, 500_000);
  assert.equal(first.sourceInUs, 500_000);
  assert.equal(first.durationUs, 1_500_000);
  assert.equal(first.fadeInUs, 700_000);
  assert.equal(first.fadeOutUs, 0);
  assert.deepEqual(first.envelope, [{ timeUs: 4_000_000, gain: 0.4 }]);
  composition.text_audio.passages[0].tokens[0].start_us = 5_000_000;
  const moved = cropAudioTrackToRange(source, composition, treatment, { startUs: 3_500_000, endUs: 6_500_000 }, "sfx");
  assert.equal(moved.globalStartUs, 5_000_000);
  assert.equal(moved.startUs, 1_500_000);
  assert.equal(moved.sourceInUs, 500_000);
  const endedAtClipBoundary = cropAudioTrackToRange(source, composition, null, { startUs: 5_500_000, endUs: 6_500_000 }, "ambient");
  assert.equal(endedAtClipBoundary.fadeOutUs, 500_000);
});

test("audio mix includes timeline gain envelopes and smoothed voice ducking", () => {
  const graph = audioFilter([
    {
      clipId: "music", path: "music.wav", startUs: 0, sourceInUs: 0, durationUs: 8_000_000,
      gain: 0.8, fadeInUs: 0, fadeOutUs: 0, envelope: [
        { timeUs: 0, gain: 1 },
        { timeUs: 2_000_000, gain: 0.5 },
        { timeUs: 7_000_000, gain: 0.8 },
      ],
      ducking: { voiceClipIds: ["voice"], targetGain: 0.25, attackUs: 400_000, releaseUs: 600_000 },
    },
    {
      clipId: "voice", path: "voice.wav", startUs: 2_000_000, sourceInUs: 0, durationUs: 3_000_000,
      gain: 1, fadeInUs: 0, fadeOutUs: 0, envelope: [], ducking: null,
    },
  ], "8");

  assert.match(graph, /volume='0\.800000\*\(/u);
  assert.match(graph, /0\.250000/u);
  assert.match(graph, /2\s*\)/u); // The voice start is represented as an absolute timeline boundary.
  assert.match(graph, /:eval=frame/u);
  assert.match(graph, /amix=inputs=2/u);
});

test("audio effects follow passage and word timing edits through stable anchors", () => {
  const composition = {
    text_audio: {
      passages: [{ passage_id: "passage", start_us: 2_000_000, tokens: [
        { token_id: "token", start_us: 2_450_000 },
      ] }],
      audio: [{ clip_id: "effect", anchor: {
        kind: "token", passage_id: "passage", token_id: "token", offset_us: 80_000,
      } }],
    },
  };
  assert.equal(resolveTextAudioAnchorTimeUs(composition, "effect", 0), 2_530_000);
  composition.text_audio.passages[0].tokens[0].start_us = 3_100_000;
  assert.equal(resolveTextAudioAnchorTimeUs(composition, "effect", 0), 3_180_000);
  composition.text_audio.passages[0].tokens = [];
  assert.equal(resolveTextAudioAnchorTimeUs(composition, "effect", 900_000), 900_000);
});

test("FFmpeg accepts the evaluated envelope and voice ducking graph", {
  skip: spawnSync("ffmpeg", ["-version"], { encoding: "utf8", timeout: 5_000 }).status !== 0,
}, () => {
  const graph = audioFilter([
    {
      clipId: "music", startUs: 0, sourceInUs: 0, durationUs: 1_000_000, gain: 0.8,
      fadeInUs: 0, fadeOutUs: 0,
      envelope: [{ timeUs: 0, gain: 1 }, { timeUs: 1_000_000, gain: 0.6 }],
      ducking: { voiceClipIds: ["voice"], targetGain: 0.25, attackUs: 100_000, releaseUs: 150_000 },
    },
    {
      clipId: "voice", startUs: 250_000, sourceInUs: 0, durationUs: 300_000, gain: 1,
      fadeInUs: 0, fadeOutUs: 0, envelope: [], ducking: null,
    },
  ], "1");
  const result = spawnSync("ffmpeg", [
    "-hide_banner", "-loglevel", "error",
    "-f", "lavfi", "-i", "color=s=16x16:d=1:r=30",
    "-f", "lavfi", "-i", "sine=frequency=440:duration=1",
    "-f", "lavfi", "-i", "sine=frequency=220:duration=1",
    "-filter_complex", graph, "-map", "[mix]", "-t", "1", "-f", "null", "-",
  ], { encoding: "utf8", timeout: 10_000 });
  assert.equal(result.status, 0, result.stderr || result.error?.message || "FFmpeg filter graph failed");
});

test("post-encode audio measurements read EBU R128 values from the calculated mix", () => {
  assert.deepEqual(parseAudioAnalysis(`Summary:\n  I:         -16.2 LUFS\n  LRA:         4.8 LU\n  True peak:   -1.1 dBFS\n`), {
    integratedLoudnessLufs: -16.2,
    loudnessRangeLu: 4.8,
    truePeakDbfs: -1.1,
    source: "ebur128_post_encode_mix",
  });
});

test("the Pixi manifest normalizes saved typography and audio treatment field names", () => {
  const context = { window: {} };
  const rendererSource = readFileSync(new URL("../native/track-content-desktop/src/editing_studio/composition-renderer.js", import.meta.url), "utf8");
  vm.runInNewContext(rendererSource, context);
  const composition = context.window.TCCompositionRenderer.normalizeComposition({
    width: 640,
    height: 360,
    text_audio: {
      treatments: [{
        clip_id: "title",
        font_family: "Aptos",
        font_weight: 500,
        background: { color_hex: "#101719CC", padding_x_px: 12, padding_y_px: 8, radius_px: 5 },
        frame: { color_hex: "#FFFFFF", width_px: 2, padding_px: 14, radius_px: 6 },
      }],
      audio: [{
        clip_id: "music",
        envelope: [{ time_us: 1_000_000, gain: 0.7 }],
        ducking: { voice_clip_ids: ["voice"], target_gain: 0.25, attack_us: 100_000, release_us: 300_000 },
      }],
    },
    text_clips: [{ clip_id: "title", text: "Écoutez…\nle détail." }],
    audio_clips: [{ clip_id: "music", kind: "music" }, { clip_id: "voice", kind: "voiceover" }],
  });

  assert.equal(composition.textAudio.treatments[0].fontFamily, "Aptos");
  assert.equal(composition.textAudio.treatments[0].background.paddingXPx, 12);
  assert.equal(composition.textAudio.treatments[0].frame.radiusPx, 6);
  assert.equal(composition.textAudio.audio[0].envelope[0].timeUs, 1_000_000);
  assert.deepEqual(Array.from(composition.textAudio.audio[0].ducking.voiceClipIds), ["voice"]);
  assert.equal(composition.audioClips[0].kind, "music");
  assert.equal(composition.textClips[0].text, "Écoutez…\nle détail.");
});

test("the Studio playback surface is native and no longer packages a WebView2 controller", () => {
  const playerHtml = new URL("../native/track-content-desktop/src/editing_studio/player.html", import.meta.url);
  const mediaServer = new URL("../native/track-content-desktop/src/editing_studio/media_server.rs", import.meta.url);
  const playerSource = readFileSync(new URL("../native/track-content-desktop/src/editing_studio/player.rs", import.meta.url), "utf8");
  assert.equal(existsSync(playerHtml), false);
  assert.equal(existsSync(mediaServer), false);
  assert.match(playerSource, /NativePlaybackEngine/u);
  assert.doesNotMatch(playerSource, /WebView2|MediaServer|http:\/\//u);
});

test("overlapping videos on different tracks remain valid", () => {
  assert.doesNotThrow(() => validateVideoTrackOverlaps({
    video_clips: [
      { track_id: "track-1", start_us: 0, duration_us: 5_000_000 },
      { track_id: "track-2", start_us: 1_000_000, duration_us: 5_000_000 },
    ],
  }));
});

test("the preview keeps every active video and orders layers from lower to upper tracks", () => {
  const context = { window: {} };
  const rendererSource = readFileSync(new URL("../native/track-content-desktop/src/editing_studio/composition-renderer.js", import.meta.url), "utf8");
  vm.runInNewContext(rendererSource, context);
  const active = context.window.TCCompositionRenderer.activeVideoClipsAt([
    { id: "top", startUs: 1_000_000, durationUs: 4_000_000, trackIndex: 3 },
    { id: "inactive", startUs: 6_000_000, durationUs: 2_000_000, trackIndex: 2 },
    { id: "base", startUs: 0, durationUs: 5_000_000, trackIndex: 0 },
  ], 2_000_000);

  assert.deepEqual(Array.from(active, (clip) => clip.id), ["base", "top"]);
});

test("a seek renders simultaneous videos as separate layers", async () => {
  const videos = [];
  const sprites = [];
  const unloadedAssets = [];
  const imageLoadRequests = [];
  const errors = [];
  let imageLoadCount = 0;
  let failNextImageLoad = false;
  let unloadGate = null;
  let renderCalls = 0;

  class Container {
    constructor() {
      this.children = [];
      this.scale = { x: 1, y: 1, set(x, y = x) { this.x = x; this.y = y; } };
      this.position = { x: 0, y: 0, set(x, y) { this.x = x; this.y = y; } };
    }
    addChild(child) { this.children.push(child); return child; }
    addChildAt(child, index) { this.children.splice(index, 0, child); return child; }
    removeChild(child) { this.children = this.children.filter((item) => item !== child); }
    sortChildren() { this.children.sort((left, right) => (left.zIndex || 0) - (right.zIndex || 0)); }
  }

  class FakeVideo {
    constructor() {
      this.style = {};
      this.listeners = new Map();
      this.readyState = 2;
      this.videoWidth = 640;
      this.videoHeight = 360;
      this.paused = true;
      this.seeking = false;
      this.removed = false;
      this._currentTime = 0;
      videos.push(this);
    }
    addEventListener(name, callback) {
      const listeners = this.listeners.get(name) || new Set();
      listeners.add(callback);
      this.listeners.set(name, listeners);
    }
    removeEventListener(name, callback) { this.listeners.get(name)?.delete(callback); }
    emit(name) { for (const callback of this.listeners.get(name) || []) callback(); }
    set currentTime(value) { this._currentTime = value; queueMicrotask(() => this.emit("seeked")); }
    get currentTime() { return this._currentTime; }
    set src(value) { this._src = value; }
    get src() { return this._src || ""; }
    load() {}
    pause() { this.paused = true; }
    async play() { this.paused = false; }
    removeAttribute(name) { if (name === "src") this._src = ""; }
    remove() { this.removed = true; }
  }

  class Sprite {
    constructor(texture) {
      this.texture = texture;
      this.anchor = { set() {} };
      this.position = { set() {} };
      this.scale = { x: 1, y: 1, set(x, y) { this.x = x; this.y = y; } };
      this.visible = true;
      this.zIndex = 0;
      this.alpha = 1;
      this.rotation = 0;
      sprites.push(this);
    }
    set width(value) { this._width = value; this.scale.x = value / this.texture.width; }
    get width() { return this._width; }
    set height(value) { this._height = value; this.scale.y = value / this.texture.height; }
    get height() { return this._height; }
    destroy() {}
  }

  class ColorMatrixFilter {
    constructor() { this.matrix = Array(20).fill(0); }
    grayscale() {}
    sepia() {}
    brightness() {}
    saturate() {}
    contrast() {}
    destroy() {}
  }

  class BlurFilter {
    constructor() {}
    destroy() {}
  }

  class Graphics {
    constructor() {
      this.visible = true;
      this.zIndex = 0;
      this.color = null;
    }
    clear() { return this; }
    rect() { return this; }
    fill(color) { this.color = color; return this; }
    destroy() {}
  }

  class Application {
    constructor() {
      this.canvas = { style: {}, setAttribute() {}, getContext() { return {}; } };
      this.stage = new Container();
      this.ticker = { stop() {} };
      this.renderer = { resize() {}, render() { renderCalls += 1; } };
    }
    async init() {}
    destroy() {}
  }

  const container = { replaceChildren() {} };
  const context = {
    window: {
      PIXIStudio: {
        Application,
        Container,
        Sprite,
        BlurFilter,
        ColorMatrixFilter,
        Graphics,
        Texture: {
          from({ resource }) {
            return {
              width: resource.videoWidth,
              height: resource.videoHeight,
              source: { update() {}, autoGenerateMipmaps: true },
              destroy() {},
            };
          },
        },
        Assets: {
          load: async (asset) => {
            imageLoadRequests.push(asset);
            if (typeof asset !== "string" || !/\.(?:jpe?g|png|webp)$/i.test(asset)) return null;
            if (failNextImageLoad) {
              failNextImageLoad = false;
              return null;
            }
            imageLoadCount += 1;
            return { width: 640, height: 360, source: {}, destroyed: false };
          },
          unload: async (url) => {
            unloadedAssets.push(url);
            const gate = unloadGate;
            if (gate) {
              unloadGate = null;
              gate.markStarted();
              await gate.wait;
            }
          },
        },
      },
    },
    document: {
      body: { appendChild() {} },
      createElement(tag) { return tag === "video" ? new FakeVideo() : {}; },
    },
    HTMLMediaElement: { HAVE_METADATA: 1, HAVE_CURRENT_DATA: 2 },
    setTimeout,
    clearTimeout,
  };
  const rendererSource = readFileSync(new URL("../native/track-content-desktop/src/editing_studio/composition-renderer.js", import.meta.url), "utf8");
  vm.runInNewContext(rendererSource, context);
  const renderer = await context.window.TCCompositionRenderer.createCompositionRenderer(container, {
    onError: (error) => errors.push(String(error?.message || error)),
  });
  renderer.setComposition({
    width: 640,
    height: 360,
    durationUs: 6_000_000,
    fpsNum: 30,
    fpsDen: 1,
    videoClips: [
      { id: "base", url: "http://fixture/base.mp4", startUs: 0, sourceInUs: 0, durationUs: 6_000_000, trackIndex: 0 },
      { id: "overlay", url: "http://fixture/overlay.mp4", startUs: 1_000_000, sourceInUs: 0, durationUs: 4_000_000, trackIndex: 3 },
    ],
    canvasBackgroundModes: { overlay: "blur", photo: "solid_color" },
    canvasBackgroundColors: { photo: "#123456" },
    clipEffects: {
      base: [{ id: "grayscale", kind: "grayscale", intensity: 1, enabled: true }],
    },
    clipVisualVariations: {
      base: {
        flip_horizontal: true,
        reframe_crop: true,
        slow_zoom: true,
        subtle_look: true,
      },
    },
    imageClips: [
      { id: "photo", url: "http://fixture/media/photo-token.jpeg", startUs: 1_000_000, durationUs: 3_000_000, trackIndex: 1 },
    ],
    textClips: [],
    audioClips: [],
    keyframes: [],
  }, 0, { width: 320, height: 180, scale: 0.5 });

  const result = await renderer.seekAndRender(2_000_000);

  assert.equal(result.width, 320);
  assert.equal(result.height, 180);
  assert.equal(renderer.app.stage.children[0].scale.x, 0.5);
  assert.equal(videos.length, 2);
  assert.equal(sprites.length, 4);
  assert.deepEqual(sprites.map((sprite) => sprite.visible), [true, true, true, true]);
  assert.ok(sprites[0].scale.x < -1.05 && sprites[0].scale.x > -1.06);
  assert.equal(sprites[0].filters.length, 2);
  assert.deepEqual(sprites.map((sprite) => sprite.zIndex).sort((left, right) => left - right), [1, 5, 12, 13]);
  const colorBackground = renderer.app.stage.children[0].children.find((item) => item instanceof Graphics);
  assert.ok(colorBackground);
  assert.equal(colorBackground.color, "#123456");
  assert.equal(colorBackground.zIndex, 4);
  const videoBackground = sprites.find((sprite) => sprite.zIndex === 12);
  const videoForeground = sprites.find((sprite) => sprite.zIndex === 13);
  assert.ok(videoBackground);
  assert.ok(videoForeground);
  assert.equal(renderer.video, videos[1]);
  assert.equal(renderer.activeVideoId, "overlay");
  assert.equal(result.mediaTimeSeconds, 1);
  const laterSeek = await renderer.seekAndRender(4_000_000);
  const earlierSeek = await renderer.seekAndRender(1_500_000);
  assert.equal(laterSeek.mediaTimeSeconds, 3);
  assert.equal(earlierSeek.mediaTimeSeconds, 0.5);
  const rendersAfterSeek = renderCalls;
  await renderer.preview(2_000_000, true);
  assert.equal(errors.length, 0);
  assert.equal(renderCalls, rendersAfterSeek + 1);
  assert.deepEqual(videos.map((video) => video.paused), [false, false]);
  await renderer.preview(6_000_000, false);
  assert.deepEqual(videos.map((video) => video.removed), [true, true]);
  assert.equal(renderer.video, null);
  await new Promise(setImmediate);
  assert.deepEqual(unloadedAssets, ["http://fixture/media/photo-token.jpeg", "http://fixture/media/photo-token.jpeg"]);

  const photoComposition = (id) => ({
    width: 640,
    height: 360,
    durationUs: 6_000_000,
    fpsNum: 30,
    fpsDen: 1,
    videoClips: [],
    imageClips: [
      { id, url: "http://fixture/media/photo-token.jpeg", startUs: 0, durationUs: 6_000_000, trackIndex: 1 },
    ],
    clipEffects: {
      [id]: [{ id: "grayscale", kind: "grayscale", intensity: 1, enabled: true }],
    },
    textClips: [],
    audioClips: [],
    keyframes: [],
  });
  renderer.setComposition(photoComposition("photo-before-unload"));
  await renderer.preview(2_000_000, true);
  const loadsBeforeUnload = imageLoadCount;
  let markUnloadStarted;
  let releaseUnload;
  const unloadStarted = new Promise((resolve) => { markUnloadStarted = resolve; });
  const unloadWait = new Promise((resolve) => { releaseUnload = resolve; });
  unloadGate = { markStarted: markUnloadStarted, wait: unloadWait };
  renderer.setComposition({
    width: 640,
    height: 360,
    durationUs: 6_000_000,
    fpsNum: 30,
    fpsDen: 1,
    videoClips: [],
    imageClips: [],
    textClips: [],
    audioClips: [],
    keyframes: [],
  });
  await unloadStarted;
  renderer.setComposition(photoComposition("photo-after-unload"));
  const previewAfterUnload = renderer.preview(2_000_000, true);
  await Promise.resolve();
  assert.equal(imageLoadCount, loadsBeforeUnload);
  releaseUnload();
  await previewAfterUnload;
  assert.equal(imageLoadCount, loadsBeforeUnload + 1);
  assert.equal(errors.length, 0);

  const loadsBeforeOverlappingClears = imageLoadCount;
  const unloadedBeforeOverlappingClears = unloadedAssets.length;
  renderer.setComposition({
    ...photoComposition("photo-shared-a"),
    imageClips: [
      { id: "photo-shared-a", url: "http://fixture/media/photo-token.jpeg", startUs: 0, durationUs: 6_000_000, trackIndex: 1 },
      { id: "photo-shared-b", url: "http://fixture/media/photo-token.jpeg", startUs: 0, durationUs: 6_000_000, trackIndex: 2 },
    ],
    clipEffects: {},
  });
  const overlappingPreview = renderer.preview(2_000_000, true);
  renderer.setComposition(photoComposition("photo-shared-b"));
  renderer.setComposition({
    width: 640,
    height: 360,
    durationUs: 6_000_000,
    fpsNum: 30,
    fpsDen: 1,
    videoClips: [],
    imageClips: [],
    textClips: [],
    audioClips: [],
    keyframes: [],
  });
  await overlappingPreview;
  await new Promise(setImmediate);
  assert.equal(imageLoadCount, loadsBeforeOverlappingClears + 2);
  assert.equal(unloadedAssets.length, unloadedBeforeOverlappingClears + 1);
  assert.ok(imageLoadRequests.every((asset) =>
    typeof asset === "string" && /\.(?:jpe?g|png|webp)$/i.test(asset),
  ));
  assert.equal(errors.length, 0);

  renderer.setComposition(photoComposition("photo-retry"));
  const loadsBeforeRetry = imageLoadCount;
  failNextImageLoad = true;
  await renderer.preview(2_000_000, true);
  assert.equal(errors.length, 1);
  await new Promise(setImmediate);
  await renderer.preview(2_000_000, true);
  assert.equal(imageLoadCount, loadsBeforeRetry + 1);
  assert.equal(errors.length, 1);

  const supportedImageUrls = ["jpg", "jpeg", "png", "webp"].map((extension) =>
    `http://fixture/media/${extension}-photo.${extension}`,
  );
  renderer.setComposition({
    ...photoComposition("supported-image-formats"),
    clipEffects: {},
    imageClips: supportedImageUrls.map((url, index) => ({
      id: `supported-image-${index}`,
      url,
      startUs: 0,
      durationUs: 6_000_000,
      trackIndex: index,
    })),
  });
  await renderer.preview(2_000_000, true);
  assert.deepEqual(imageLoadRequests.slice(-4).sort(), [...supportedImageUrls].sort());
  assert.equal(errors.length, 1);
  renderer.destroy();
});

test("tokenized text keeps punctuation and starts word animation at imported token time", async () => {
  const textNodes = [];

  class Container {
    constructor() {
      this.children = [];
      this.position = { x: 0, y: 0, set(x, y) { this.x = x; this.y = y; } };
      this.scale = { x: 1, y: 1, set(x, y) { this.x = x; this.y = y; } };
      this.alpha = 1;
    }
    addChild(...children) {
      for (const child of children) {
        child.parent = this;
        this.children.push(child);
      }
      return children.at(-1);
    }
    addChildAt(child, index) { child.parent = this; this.children.splice(index, 0, child); return child; }
    removeChild(child) { this.children = this.children.filter((item) => item !== child); }
    sortChildren() {}
    getLocalBounds() {
      const visible = this.children.filter((child) => child.renderable !== false);
      if (!visible.length) return { x: 0, y: 0, left: 0, top: 0, right: 0, bottom: 0, width: 0, height: 0 };
      const left = Math.min(...visible.map((child) => child.position?.x || 0));
      const top = Math.min(...visible.map((child) => child.position?.y || 0));
      const right = Math.max(...visible.map((child) => (child.position?.x || 0) + (child.width || child.getLocalBounds?.().width || 0)));
      const bottom = Math.max(...visible.map((child) => (child.position?.y || 0) + (child.height || child.getLocalBounds?.().height || 0)));
      return { x: left, y: top, left, top, right, bottom, width: right - left, height: bottom - top, centerX: (left + right) / 2 };
    }
    destroy() {}
  }

  class TextStyle { constructor(values) { Object.assign(this, values); } }
  class Text extends Container {
    constructor({ text, style }) {
      super();
      this.text = text;
      this.style = style;
      const lines = String(text).split(/\r\n|\r|\n/u);
      this.width = Math.max(0, ...lines.map((line) => [...line].length * 10));
      this.height = lines.length * Number(style.lineHeight || style.fontSize || 24);
      this.anchor = { set() {} };
      textNodes.push(this);
    }
    getLocalBounds() {
      return { x: 0, y: 0, left: 0, top: 0, right: this.width, bottom: this.height, width: this.width, height: this.height, centerX: this.width / 2 };
    }
  }
  class Graphics extends Container {
    clear() { return this; }
    rect() { return this; }
    fill() { return this; }
    roundRect() { return this; }
    stroke() { return this; }
    moveTo() { return this; }
    lineTo() { return this; }
  }
  class Application {
    constructor() {
      this.canvas = { style: {}, setAttribute() {}, getContext() { return {}; } };
      this.stage = new Container();
      this.ticker = { stop() {} };
      this.renderer = { resize() {}, render() {} };
    }
    async init() {}
    destroy() {}
  }

  const context = {
    window: { PIXIStudio: { VERSION: "8.19.0", Application, Container, Text, TextStyle, Graphics } },
    document: { body: { appendChild() {} }, createElement() { return {}; } },
    HTMLMediaElement: { HAVE_METADATA: 1, HAVE_CURRENT_DATA: 2 },
    setTimeout,
    clearTimeout,
  };
  const rendererSource = readFileSync(new URL("../native/track-content-desktop/src/editing_studio/composition-renderer.js", import.meta.url), "utf8");
  vm.runInNewContext(rendererSource, context);
  const renderer = await context.window.TCCompositionRenderer.createCompositionRenderer({ replaceChildren() {} }, {});
  renderer.setComposition({
    width: 640,
    height: 360,
    duration_us: 2_000_000,
    fps_num: 30,
    fps_den: 1,
    video_clips: [],
    image_clips: [],
    audio_clips: [],
    text_clips: [{
      clip_id: "title",
      text: "« Bonjour !\nÀ bientôt.",
      start_us: 0,
      duration_us: 2_000_000,
      font_size_px: 24,
      x_percent: 50,
      y_percent: 50,
      alignment: "center",
    }],
    text_audio: {
      passages: [{
        passage_id: "p",
        start_us: 500_000,
        end_us: 1_500_000,
        linked_clip_ids: ["title"],
        tokens: [
          { token_id: "word", text: "Bonjour", start_us: 900_000, end_us: 1_100_000 },
          { token_id: "next", text: "À", start_us: 1_200_000, end_us: 1_300_000 },
        ],
      }],
      animations: [{
        animation_id: "word-in",
        clip_id: "title",
        target: "token",
        target_id: "word",
        keys: [
          { property: "opacity", frame: 0, value: 0 },
          { property: "opacity", frame: 6, value: 1 },
        ],
      }],
    },
  });

  await renderer.seekAndRender(950_000);

  const renderedText = [];
  const collectText = (node) => {
    if (node instanceof Text) {
      renderedText.push(node.text);
      return;
    }
    for (const child of node.children || []) collectText(child);
  };
  collectText(renderer.app.stage);
  assert.deepEqual(renderedText, ["« ", "Bonjour", " !", "À", " bientôt."]);
  const word = textNodes.find((node) => node.text === "Bonjour");
  assert.ok(word.parent.parent.alpha > 0.2 && word.parent.parent.alpha < 0.3);
  renderer.destroy();
});

test("overlapping videos on one track are rejected, but touching clips are allowed", () => {
  assert.throws(() => validateVideoTrackOverlaps({
    video_clips: [
      { track_id: "track-1", start_us: 4_000_000, duration_us: 3_000_000 },
      { track_id: "track-1", start_us: 0, duration_us: 5_000_000 },
    ],
  }), /se chevauchent sur une même piste/u);

  assert.doesNotThrow(() => validateVideoTrackOverlaps({
    video_clips: [
      { track_id: "track-1", start_us: 0, duration_us: 5_000_000 },
      { track_id: "track-1", start_us: 5_000_000, duration_us: 2_000_000 },
    ],
  }));
});

test("Pixi admits validated static image sequencers and rejects incomplete layouts or styling", () => {
  const base = {
    schema_version: 13,
    render_engine: "pixi_webcodecs",
    tracks: [{ track_id: "track-1", visible: true, muted: false }],
    assets: [{ asset_id: "image-1", kind: "image", duration_us: 1_000_000 }],
    video_clips: [], image_clips: [], text_clips: [], quiz_clips: [], audio_clips: [],
  };
  const sequence = {
    instance_id: "seq-1", track_id: "track-1", start_us: 0, duration_us: 1_000_000,
    layout: "full_bleed", pacing_mode: "fixed_cadence", cadence_us: 500_000,
    motion_style: "none", transition_style: "none", effect_style: "none", accent_color: "#EF476F",
    slots: [{ slot_id: "slot-1", index: 0, asset_id: "image-1", duration_us: 1_000_000, crop_mode: "cover" }],
  };
  const sequenceComposition = { ...base, image_sequencers: [sequence] };
  assert.doesNotThrow(() => validateCompositionRenderCompatibility({ ...base, image_sequencers: [] }));
  assert.doesNotThrow(() => validateCompositionRenderCompatibility(sequenceComposition));
  assert.doesNotThrow(() => validateCompositionReadiness(sequenceComposition, { preview: true }));
  assert.doesNotThrow(() => validateCompositionExportReadiness(sequenceComposition));
  assert.throws(() => validateCompositionRenderCompatibility({
    ...sequenceComposition,
    image_sequencers: [{ ...sequence, layout: "proof_stats" }],
  }), /proof_stats exige des valeurs statistiques explicites/u);
  assert.throws(() => validateCompositionRenderCompatibility({
    ...sequenceComposition,
    image_sequencers: [{ ...sequence, motion_style: "cinematic_push" }],
  }), /mouvement du séquenceur.*pas encore/u);
  assert.throws(() => validateCompositionRenderCompatibility({
    ...base,
    imageSequencers: [{ instanceId: "seq-1" }],
    image_sequencers: [{ instance_id: "seq-2" }],
  }), /listes de séquenceurs.*ambiguës/u);
  assert.throws(() => validateCompositionRenderCompatibility({ ...base, image_sequencers: null }), /liste des séquenceurs.*invalide/u);
});

test("render preparation collects sequencer image assets and resolves slot URLs", () => {
  const composition = {
    tracks: [{ track_id: "visual", visible: true, muted: false }],
    assets: [{ asset_id: "image-seq", kind: "image", duration_us: 1_000_000 }],
    image_sequencers: [{
      instance_id: "sequence-a", track_id: "visual", start_us: 500_000, duration_us: 1_000_000,
      slots: [{ slot_id: "slot-a", asset_id: "image-seq", duration_us: 1_000_000 }],
    }],
    video_clips: [], image_clips: [], text_clips: [], quiz_clips: [], audio_clips: [],
  };
  const assets = collectReferencedAssets(composition);
  assert.equal(assets.get("image-seq"), composition.assets[0]);
  const manifest = rendererManifest(composition, assets, "http://127.0.0.1:4567", "a".repeat(48));
  assert.equal(manifest.image_sequencers[0].track_index, 0);
  assert.equal(manifest.image_sequencers[0].slots[0].url,
    `http://127.0.0.1:4567/asset/image-seq?token=${"a".repeat(48)}`);
});

test("Pixi projects active sequencer slots, crop, visibility and the seven static layouts", async () => {
  class Container {
    constructor() {
      this.children = [];
      this.scale = { x: 1, y: 1, set(x, y = x) { this.x = x; this.y = y; } };
      this.position = { x: 0, y: 0, set(x, y) { this.x = x; this.y = y; } };
      this.pivot = { set() {} };
      this.zIndex = 0;
      this.visible = true;
    }
    addChild(...children) { this.children.push(...children); return children.at(-1); }
    addChildAt(child, index) { this.children.splice(index, 0, child); return child; }
    removeChild(child) { this.children = this.children.filter((item) => item !== child); }
    sortChildren() { this.children.sort((left, right) => (left.zIndex || 0) - (right.zIndex || 0)); }
    destroy() { this.destroyed = true; this.children = []; }
  }
  class Graphics {
    rect() { return this; }
    roundRect() { return this; }
    fill() { return this; }
    stroke() { return this; }
    clear() { return this; }
    destroy() {}
  }
  class Sprite {
    constructor(texture) {
      this.texture = texture;
      this.anchor = { set() {} };
      this.position = { set(x, y) { this.x = x; this.y = y; } };
      this.scale = { x: 1, y: 1, set(x, y = x) { this.x = x; this.y = y; } };
      this.visible = false;
    }
    set width(value) { this._width = value; this.scale.x = value / this.texture.width; }
    set height(value) { this._height = value; this.scale.y = value / this.texture.height; }
    destroy() { this.destroyed = true; }
  }
  class TextStyle { constructor(options) { Object.assign(this, options); } }
  class Text {
    constructor(options) {
      this.text = options.text;
      this.style = options.style;
      this.anchor = { set() {} };
      this.position = { set(x, y) { this.x = x; this.y = y; } };
    }
    destroy() {}
  }
  class Application {
    constructor() {
      this.canvas = { style: {}, setAttribute() {}, getContext() { return {}; } };
      this.stage = new Container();
      this.ticker = { stop() {} };
      this.renderer = { resize() {}, render() {} };
    }
    async init() {}
    destroy() {}
  }
  const loadedUrls = [];
  const context = {
    window: {
      PIXIStudio: {
        Application, Container, Sprite, Graphics, Text, TextStyle,
        BlurFilter: class {}, ColorMatrixFilter: class {},
        Assets: {
          async load(url) {
            loadedUrls.push(url);
            return { width: 400, height: 300, source: {}, destroyed: false };
          },
          async unload() {},
        },
      },
    },
    document: { body: { appendChild() {} }, createElement() { return {}; } },
    HTMLMediaElement: { HAVE_METADATA: 1, HAVE_CURRENT_DATA: 2 },
    URL,
    setTimeout,
    clearTimeout,
  };
  const rendererSource = readFileSync(new URL("../native/track-content-desktop/src/editing_studio/composition-renderer.js", import.meta.url), "utf8");
  vm.runInNewContext(rendererSource, context);
  const layouts = ["full_bleed", "detail_pair", "collage_three", "split_compare", "filmstrip", "annotated_card", "timeline_axis"];
  const slots = [
    { slot_id: "slot-a", index: 0, asset_id: "image-a", duration_us: 500_000, crop_mode: "cover" },
    { slot_id: "slot-b", index: 1, asset_id: "image-b", duration_us: 500_000, crop_mode: "contain" },
    { slot_id: "slot-c", index: 2, asset_id: "image-c", custom_label: "Détail", duration_us: 500_000, crop_mode: "cover" },
  ];
  const composition = {
    width: 640, height: 360, duration_us: 1_750_000, fps_num: 30, fps_den: 1,
    tracks: [{ track_id: "visual", visible: true, muted: false }],
    assets: ["a", "b", "c"].map((id) => ({ asset_id: `image-${id}`, kind: "image", url: `https://fixture/${id}.jpg` })),
    image_sequencers: layouts.map((layout) => ({
      instance_id: `seq-${layout}`, track_id: "visual", start_us: 250_000, duration_us: 1_500_000,
      layout, pacing_mode: "fixed_cadence", cadence_us: 500_000, accent_color: "#EF476F",
      motion_style: "none", transition_style: "none", effect_style: "none", slots,
    })),
    video_clips: [], image_clips: [], text_clips: [], quiz_clips: [], audio_clips: [],
  };
  const normalized = context.window.TCCompositionRenderer.normalizeComposition(composition);
  assert.equal(normalized.imageSequencers.length, layouts.length);
  assert.deepEqual([...normalized.imageSequencers.map(({ visible }) => visible)], layouts.map(() => true));
  assert.equal(normalized.imageSequencers[0].slots[0].cropMode, "cover");
  assert.equal(normalized.imageSequencers[0].slots[1].cropMode, "contain");
  assert.equal(context.window.TCCompositionRenderer.normalizeComposition({
    ...composition,
    disabled_clip_ids: ["seq-full_bleed"],
  }).imageSequencers[0].visible, false);
  assert.equal(context.window.TCCompositionRenderer.normalizeComposition({
    ...composition,
    solo_track_id: "other-track",
  }).imageSequencers[0].visible, false);
  assert.equal(context.window.TCCompositionRenderer.normalizeComposition({
    ...composition,
    tracks: [{ track_id: "visual", visible: false, muted: false }],
  }).imageSequencers[0].visible, false);

  const renderer = await context.window.TCCompositionRenderer.createCompositionRenderer({ replaceChildren() {} }, {});
  renderer.setComposition(composition, 249_999);
  await renderer.seekAndRender(249_999);
  const stage = renderer.app.stage.children[0];
  const roots = () => stage.children.filter((child) => child.zIndex === 1.5);
  assert.equal(roots().length, 0);

  renderer.setComposition(composition, 250_000, { soloTrackId: "other-track" });
  await renderer.seekAndRender(250_000);
  assert.equal(roots().length, 0);

  renderer.setComposition({
    ...composition,
    imageSequencers: [],
    image_sequencers: composition.image_sequencers,
  }, 250_000);
  await renderer.seekAndRender(250_000);
  assert.equal(roots().length, layouts.length);
  assert.throws(() => renderer.setComposition({
    ...composition,
    imageSequencers: composition.image_sequencers,
    image_sequencers: composition.image_sequencers.map((sequencer) => ({ ...sequencer, instance_id: `${sequencer.instance_id}-other` })),
  }, 250_000), /listes de séquenceurs.*ambiguës/u);

  assert.throws(() => renderer.setComposition({
    ...composition,
    image_sequencers: [{ ...composition.image_sequencers[0], layout: "proof_stats" }],
  }, 250_000), /valeurs statistiques explicites/u);
  assert.throws(() => renderer.setComposition({
    ...composition,
    assets: composition.assets.map(({ asset_id, kind }) => ({ asset_id, kind, url: "" })),
  }, 250_000), /URL d’image résolue/u);
  await renderer.seekAndRender(250_000);
  assert.equal(roots().length, layouts.length);

  renderer.setComposition(composition, 250_000);
  await renderer.seekAndRender(250_000);
  assert.equal(roots().length, layouts.length);
  const cellsPerLayout = roots().map((root) => root.children.filter((child) => child instanceof Container).length);
  assert.deepEqual(cellsPerLayout, [1, 3, 3, 2, 4, 1, 1]);
  const nestedSprites = (node) => [
    ...(node instanceof Sprite ? [node] : []),
    ...(node.children || []).flatMap(nestedSprites),
  ];
  const firstFrameSprites = nestedSprites(roots()[0]);
  assert.equal(firstFrameSprites.length, 1);
  assert.equal(firstFrameSprites[0].scale.x, 1.6);
  assert.ok(loadedUrls.includes("https://fixture/a.jpg"));

  renderer.setComposition({ ...composition, disabled_clip_ids: ["seq-full_bleed"] }, 250_000);
  await renderer.seekAndRender(250_000);
  assert.equal(roots().length, layouts.length - 1);

  renderer.setComposition({
    ...composition,
    tracks: [{ track_id: "visual", visible: false, muted: false }],
  }, 250_000);
  await renderer.seekAndRender(250_000);
  assert.equal(roots().length, 0);

  renderer.setComposition({
    ...composition,
    tracks: [{ track_id: "visual", visible: true, muted: true }],
  }, 250_000);
  await renderer.seekAndRender(250_000);
  assert.equal(roots().length, layouts.length);

  await renderer.seekAndRender(750_000);
  assert.equal(roots().length, layouts.length);
  const secondFrameSprites = nestedSprites(roots()[0]);
  assert.equal(secondFrameSprites.length, 1);
  assert.equal(secondFrameSprites[0].scale.x, 1.2);
  assert.ok(loadedUrls.includes("https://fixture/b.jpg"));
  renderer.setComposition({
    ...composition,
    image_sequencers: [],
  }, 750_000);
  assert.equal(roots().length, 0);
  await renderer.seekAndRender(750_000);
  assert.equal(roots().length, 0);
  await renderer.seekAndRender(1_750_000);
  assert.equal(roots().length, 0);
  renderer.destroy();
});
