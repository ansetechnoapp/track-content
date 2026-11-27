import assert from "node:assert/strict";
import test from "node:test";
import vm from "node:vm";
import { buildAudioMixPlan } from "./studio-hyperframes-audio.mjs";
import {
  MOTION_PATTERNS,
  makeSceneHtml,
  motionAnimatedText,
  motionPrimitiveMarkup,
  vectorRigMarkup,
} from "./studio-hyperframes-scene.mjs";
import { RENDERED_IMAGE_SEQUENCER_LAYOUTS, projectImageSequencers } from "./studio-hyperframes-image-sequencer.mjs";
import {
  calcFrameRange,
  parseArgs,
  runtimeEnvironment,
  trackVisibility,
  validateClipVisualVariations,
  validateVideoFitModes,
  validateUnsupportedFeatures,
} from "./studio-hyperframes-composition-render.mjs";
import {
  buildCodeMotionSandboxHtml,
  codeMotionRuntimeSource,
  normalizeCodeMotionSpec,
} from "./studio-code-motion.mjs";

const urlFor = (assetId) => "http://127.0.0.1:45231/asset/" + encodeURIComponent(assetId) + "?token=local-test";

test("HyperFrames runner keeps source duration optional for legacy previews", () => {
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

test("scoped HyperFrames previews accept In/Out through the source duration after scoped clips end", () => {
  const range = calcFrameRange(2_000_000, 30, 1, {
    startUs: 3_000_000,
    endUs: 5_000_000,
    sourceDurationUs: 5_000_000,
    frameTimesUs: [],
  });
  assert.equal(range.requestedEndUs, 5_000_000);
  assert.equal(range.frameStart, 90);
  assert.equal(range.frameEnd, 150);
  assert.equal(range.frameCount, 60);
  assert.throws(() => calcFrameRange(2_000_000, 30, 1, {
    startUs: 3_000_000,
    endUs: 5_000_000,
    sourceDurationUs: 4_999_999,
    frameTimesUs: [],
  }), /plage de preview/u);
});

test("HyperFrames fit-mode maps reject null, unknown, and orphan clip entries", () => {
  assert.deepEqual(validateVideoFitModes(undefined, [{ clip_id: "video-1" }]), {});
  assert.deepEqual(
    validateVideoFitModes({ "video-1": "cover" }, [{ clip_id: "video-1" }]),
    { "video-1": "cover" },
  );
  assert.throws(() => validateVideoFitModes(null, [{ clip_id: "video-1" }]), /invalides/u);
  assert.throws(
    () => validateVideoFitModes({ "video-1": "stretch" }, [{ clip_id: "video-1" }]),
    /option inconnue/u,
  );
  assert.throws(
    () => validateVideoFitModes({ "deleted-video": "cover" }, [{ clip_id: "video-1" }]),
    /clip vidéo absent/u,
  );
});

test("HyperFrames preview frame ranges allow 180 seconds and reject longer ranges", () => {
  const range = calcFrameRange(240_000_000, 30, 1, {
    startUs: 0,
    endUs: 180_000_000,
    frameTimesUs: [],
  });
  assert.equal(range.frameCount, 5_400);
  assert.throws(() => calcFrameRange(240_000_000, 30, 1, {
    startUs: 0,
    endUs: 180_000_001,
    frameTimesUs: [],
  }), /durée maximale/u);
});

test("HyperFrames runner extends the internal encode timeout and enables chunked encoding", () => {
  const env = runtimeEnvironment({
    browser: "browser.exe",
    ffmpeg: "ffmpeg.exe",
    ffprobe: "ffprobe.exe",
    root: "runtime",
  }, {});
  assert.equal(env.FFMPEG_ENCODE_TIMEOUT_MS, String(30 * 60 * 1000));
  assert.equal(env.PRODUCER_ENABLE_CHUNKED_ENCODE, "true");
});

test("HyperFrames variation maps accept saved video options and reject invalid or orphan entries", () => {
  const videos = [{ clip_id: "video-1" }];
  const variations = {
    "video-1": {
      flip_horizontal: true,
      reframe_crop: true,
      slow_zoom: false,
      subtle_look: true,
    },
  };
  assert.deepEqual(validateClipVisualVariations(undefined, videos), {});
  assert.deepEqual(validateClipVisualVariations(variations, videos), variations);
  assert.throws(() => validateClipVisualVariations(null, videos), /invalides/u);
  assert.throws(
    () => validateClipVisualVariations({ "video-1": { slow_zoom: "yes" } }, videos),
    /invalide/u,
  );
  assert.throws(
    () => validateClipVisualVariations({ "deleted-video": { reframe_crop: true } }, videos),
    /absent/u,
  );
});

test("HyperFrames HTML follows the clip timing contract and keeps timed visibility engine-owned", () => {
  const prepared = {
    compositionId: "creative-scene",
    width: 540,
    height: 960,
    fps: 30,
    durationSeconds: 2,
    costProfile: "cinematic",
    range: { startUs: 500_000, endUs: 2_500_000 },
    assets: new Map([
      ["poster", { path: "poster.png" }],
      ["video", { path: "shot.mp4" }],
    ]),
    layers: [
      { kind: "image", clipId: "image-1", assetId: "poster", startUs: 0, endUs: 3_000_000, trackIndex: 0, visible: true, order: 0 },
      {
        kind: "video", clipId: "video-1", assetId: "video", startUs: 0, endUs: 3_000_000,
        sourceInUs: 1_000_000, trackIndex: 0, visible: true, order: 1, keyframes: [],
        visualVariations: {
          flip_horizontal: true, reframe_crop: true, slow_zoom: true, subtle_look: true,
        },
      },
      {
        kind: "text", clipId: "title-1", text: "A <script> sûre", startUs: 1_000_000, endUs: 2_500_000,
        trackIndex: 1, visible: true, order: 0, fontSize: 54, xPercent: 50, yPercent: 35,
        color: "#FFFFFF", alignment: "center", bold: true, treatment: { frame: { color_hex: "#FFFFFF", width_px: 2, padding_px: 8, radius_px: 6 } },
        decorations: [{ kind: "underline", token_ids: ["word-1"], color_hex: "#55D6A1", thickness_px: 3, offset_px: 4 }],
        animations: [], keyframes: [{ property: "position_y", frame: 0, value: 18, interpolation: { kind: "linear" } }],
        tokens: [{ token_id: "word-1", start_us: 1_200_000, end_us: 1_400_000 }],
      },
      {
        kind: "motion", clipId: "motion-depth", startUs: 1_000_000, endUs: 2_000_000, trackIndex: 2, visible: true, order: 0,
        xPercent: 72, yPercent: 60, keyframes: [], animations: [], decorations: [],
        style: { kind: "depth_text", text: "PROFONDEUR", color_hex: "#FFFFFF", extrusion_color_hex: "#FF5C35", font_size_px: 34, depth_px: 4, rotation_x_deg: 8, rotation_y_deg: -12, perspective_px: 800 },
      },
    ],
  };

  const html = makeSceneHtml(prepared, urlFor);
  assert.match(html, /data-composition-id="creative-scene"/u);
  assert.match(html, /<img[^>]+class="clip"[^>]+data-start="0"[^>]+data-duration="2"[^>]+data-track-index="1"/u);
  assert.match(html, /<video[^>]+data-start="0"[^>]+data-duration="2"[^>]+data-media-start="1\.5"[^>]+data-volume="0"/u);
  assert.match(html, /<div[^>]+class="clip"[^>]+data-start="0\.5"[^>]+data-duration="1\.5"/u);
  assert.match(html, /window\.__timelines\[c\.compositionId\]=tl/u);
  assert.match(html, /seek:function\(v\)/u);
  assert.match(html, /translate\('\+px\+'px,'\+py\+'px\)/u);
  assert.match(html, /&lt;script&gt;/u);
  assert.doesNotMatch(html, /visibility\s*:\s*hidden|style\.visibility|https:\/\/cdn\./iu);
  assert.match(html, /img-src 'self' data: http:\/\/127\.0\.0\.1:45231/u);
  assert.match(html, /media-src 'self' http:\/\/127\.0\.0\.1:45231/u);
  assert.match(html, /object-fit:contain/u);
  assert.match(html, /filter:saturate\(1\.02\) contrast\(1\.04\)/u);
  assert.match(html, /"clipDurationSeconds":3,"clipProgressStart":0\.5/u);
  assert.match(html, /v\.flip_horizontal\?-1:1/u);
  assert.match(html, /v\.reframe_crop\?1\.04:1/u);
  assert.match(html, /v\.slow_zoom\?1\+\.05\*progress:1/u);
  assert.match(html, /background:#080d0f/u);
});

test("HyperFrames text anchors follow their left, center, or right alignment", () => {
  const prepared = {
    compositionId: "text-anchor-scene",
    width: 1080,
    height: 1920,
    sourceWidth: 1080,
    sourceHeight: 1920,
    renderScale: 1,
    fps: 30,
    durationSeconds: 1,
    costProfile: "balanced",
    range: { startUs: 0, endUs: 1_000_000 },
    layers: [
      { kind: "text", clipId: "text-left", text: "Gauche", startUs: 0, endUs: 1_000_000, trackIndex: 0, visible: true, order: 0, fontSize: 32, xPercent: 7, yPercent: 13, color: "#FFFFFF", alignment: "left", animations: [], decorations: [], tokens: [], keyframes: [] },
      { kind: "text", clipId: "text-center", text: "Centre", startUs: 0, endUs: 1_000_000, trackIndex: 0, visible: true, order: 1, fontSize: 32, xPercent: 50, yPercent: 50, color: "#FFFFFF", alignment: "center", animations: [], decorations: [], tokens: [], keyframes: [] },
      { kind: "text", clipId: "text-right", text: "Droite", startUs: 0, endUs: 1_000_000, trackIndex: 0, visible: true, order: 2, fontSize: 32, xPercent: 93, yPercent: 87, color: "#FFFFFF", alignment: "right", animations: [], decorations: [], tokens: [], keyframes: [] },
    ],
  };

  const html = makeSceneHtml(prepared, urlFor);
  for (const [alignment, x, y, transform] of [
    ["left", 7, 13, "translate(0,-50%)"],
    ["center", 50, 50, "translate(-50%,-50%)"],
    ["right", 93, 87, "translate(-100%,-50%)"],
  ]) {
    assert.ok(html.includes("left:" + x + "%;top:" + y + "%;" + "transform:" + transform));
    assert.ok(html.includes('"transform":"' + transform + '"'));
  }
});

test("Quiz Blur duplicates the active lower-track video as a blurred backdrop", () => {
  const prepared = {
    compositionId: "quiz-blur-scene",
    width: 1920,
    height: 1080,
    sourceWidth: 1920,
    sourceHeight: 1080,
    renderScale: 1,
    fps: 30,
    durationSeconds: 10,
    costProfile: "balanced",
    range: { startUs: 0, endUs: 10_000_000 },
    layers: [
      {
        kind: "video", clipId: "background-video", assetId: "video-asset",
        startUs: 0, endUs: 10_000_000, sourceInUs: 2_000_000, playbackRate: 1,
        trackIndex: 0, visible: true, order: 0, fitMode: "contain",
      },
      {
        kind: "quiz", clipId: "quiz-clip", startUs: 1_000_000, endUs: 6_000_000,
        trackIndex: 1, visible: true, order: 0, canvasBackgroundMode: "blur", fitMode: "contain",
        backgroundColor: "#0b2030", accentColor: "#65e6cf", secondaryColor: "#ffd166",
        draft: {
          templateId: "africa-flags-scanner", durationSeconds: 5,
          question: "Question de test ?", options: ["Alpha", "Bravo", "Charlie"],
          correctIndex: 0, explanation: "Explication de test.", countryId: "ghana",
        },
      },
    ],
  };

  const html = makeSceneHtml(prepared, urlFor);
  assert.match(html, /quiz-clip-blurred-lower-background-video/u);
  assert.match(html, /data-start="1" data-duration="5" data-track-index="1" data-media-start="3" data-volume="0"/u);
  assert.match(html, /filter:blur\(24px\) brightness\(\.7\);opacity:\.6/u);
  assert.doesNotMatch(html, /quiz-clip-canvas-background/u);
});

test("HyperFrames previews scale the whole source canvas to match Pixi proportions", () => {
  const prepared = {
    compositionId: "scaled-preview",
    width: 800,
    height: 450,
    sourceWidth: 1920,
    sourceHeight: 1080,
    renderScale: 800 / 1920,
    fps: 30,
    durationSeconds: 1,
    costProfile: "balanced",
    range: { startUs: 0, endUs: 1_000_000 },
    assets: new Map([["video", { path: "video.mp4" }]]),
    layers: [{
      kind: "video", clipId: "cover-shot", assetId: "video", startUs: 0, endUs: 1_000_000,
      sourceInUs: 0, trackIndex: 0, visible: true, order: 0, fitMode: "cover", keyframes: [],
    }],
  };

  const html = makeSceneHtml(prepared, urlFor);
  assert.match(html, /html,body\{margin:0;width:800px;height:450px;overflow:hidden\}/u);
  assert.ok(html.includes("#root{position:relative;width:800px;height:450px;overflow:hidden;contain:layout paint size}#scene{position:absolute;left:0px;top:0px;width:1920px;height:1080px;overflow:hidden;transform:scale(" + prepared.renderScale + ");transform-origin:0 0"));
  assert.match(html, /data-width="800" data-height="450"/u);
  assert.match(html, /object-fit:cover/u);
});

test("HyperFrames keeps invisible layers out of the baked scene", () => {
  const prepared = {
    compositionId: "disabled-clip-scene",
    width: 1920,
    height: 1080,
    sourceWidth: 1920,
    sourceHeight: 1080,
    renderScale: 1,
    fps: 30,
    durationSeconds: 1,
    costProfile: "balanced",
    range: { startUs: 0, endUs: 1_000_000 },
    assets: new Map([["video", { path: "video.mp4" }], ["poster", { path: "poster.png" }]]),
    layers: [
      {
        kind: "video", clipId: "active-shot", assetId: "video", startUs: 0, endUs: 1_000_000,
        sourceInUs: 0, trackIndex: 0, visible: true, order: 0, fitMode: "contain", keyframes: [],
      },
      {
        kind: "video", clipId: "switched-off-shot", assetId: "video", startUs: 0, endUs: 1_000_000,
        sourceInUs: 0, trackIndex: 1, visible: false, order: 0, fitMode: "contain", keyframes: [],
      },
      {
        kind: "image", clipId: "switched-off-poster", assetId: "poster", startUs: 0, endUs: 1_000_000,
        trackIndex: 2, visible: false, order: 0, fitMode: "contain", keyframes: [],
      },
    ],
  };

  const html = makeSceneHtml(prepared, urlFor);
  assert.match(html, /active-shot/u);
  assert.doesNotMatch(html, /switched-off/u);
});

test("HyperFrames audio plan trims previews and mixes voice, music, effects, envelopes and ducking", () => {
  const prepared = {
    range: { startUs: 1_500_000, endUs: 4_000_000 },
    durationSeconds: 2.5,
  };
  const sources = [
    {
      clipId: "music-1", assetId: "music", sourceKind: "audio", kind: "music", path: "C:/media/music.wav",
      startUs: 0, endUs: 5_000_000, sourceInUs: 1_000_000, durationUs: 5_000_000, playbackRate: 1,
      gain: 0.25, fadeInUs: 500_000, fadeOutUs: 800_000,
      envelope: [{ timeUs: 0, gain: 1 }, { timeUs: 4_000_000, gain: 0.8 }],
      ducking: { voice_clip_ids: ["voice-1"], target_gain: 0.3, attack_us: 100_000, release_us: 200_000 },
    },
    {
      clipId: "voice-1", assetId: "voice", sourceKind: "audio", kind: "voiceover", path: "C:/media/voice.wav",
      startUs: 1_000_000, endUs: 2_000_000, sourceInUs: 200_000, durationUs: 1_000_000, playbackRate: 1,
      gain: 1, fadeInUs: 0, fadeOutUs: 0, envelope: [], ducking: null,
    },
    {
      clipId: "effect-1", assetId: "effect", sourceKind: "audio", kind: "effect", path: "C:/media/hit.wav",
      startUs: 3_000_000, endUs: 3_500_000, sourceInUs: 0, durationUs: 500_000, playbackRate: 1,
      gain: 0.7, fadeInUs: 10_000, fadeOutUs: 40_000, envelope: [], ducking: null,
    },
  ];
  const plan = buildAudioMixPlan(prepared, sources, 1);
  assert.equal(plan.hasAudio, true);
  assert.equal(plan.tracks.length, 3);
  assert.equal(plan.tracks[0].outputStartUs, 0);
  assert.equal(plan.tracks[1].outputStartUs, 0);
  assert.equal(plan.tracks[2].outputStartUs, 1_500_000);
  assert.equal(plan.inputArgs.filter((argument) => argument === "-i").length, 3);
  assert.match(plan.filterComplex, /\[1:a:0\]/u);
  assert.match(plan.filterComplex, /\[2:a:0\]/u);
  assert.match(plan.filterComplex, /\[3:a:0\]/u);
  assert.match(plan.filterComplex, /amix=inputs=3/u);
  assert.match(plan.filterComplex, /aeval=exprs='val\(ch\)\*/u);
  assert.ok(plan.filterComplex.includes("if(lt((t+"));
  assert.doesNotMatch(plan.filterComplex, /volume=/u);
  assert.match(plan.filterComplex, /adelay=1500\|1500/u);

  const silence = buildAudioMixPlan(prepared, [], 1);
  assert.equal(silence.hasAudio, false);
  assert.deepEqual(silence.inputArgs, []);
});

test("HyperFrames bakes clip keyframes onto image and video layers, not only text and quiz", () => {
  const prepared = {
    compositionId: "composition-keyframe-parity",
    width: 1920,
    height: 1080,
    durationSeconds: 2,
    fps: 30,
    range: { startUs: 0, endUs: 2_000_000 },
    costProfile: "balanced",
    layers: [
      {
        kind: "image", clipId: "recap-frame-1", assetId: "asset-frame-1",
        startUs: 0, endUs: 1_000_000, trackIndex: 0, visible: true, order: 0,
        fitMode: "cover", canvasBackgroundMode: "none", effects: [],
        keyframes: [
          { property: "scale_x", frame: 0, value: 1, interpolation: { kind: "linear" } },
          { property: "scale_x", frame: 29, value: 1.05, interpolation: { kind: "linear" } },
          { property: "rotation_degrees", frame: 0, value: -4, interpolation: { kind: "linear" } },
        ],
      },
      {
        kind: "video", clipId: "recap-shot-1", assetId: "asset-shot-1",
        startUs: 1_000_000, endUs: 2_000_000, sourceInUs: 0, trackIndex: 1, visible: true,
        order: 0, playbackRate: 1, fitMode: "contain", canvasBackgroundMode: "none",
        effects: [], muted: true, visualVariations: {},
        keyframes: [
          { property: "opacity", frame: 0, value: 0, interpolation: { kind: "linear" } },
          { property: "opacity", frame: 14, value: 1, interpolation: { kind: "linear" } },
        ],
      },
    ],
  };
  const html = makeSceneHtml(prepared, (assetId) => "http://127.0.0.1:1/asset/" + assetId + "?token=local-test");
  const scene = JSON.parse(html.match(/const c=(\{.*?\});let current=0;/su)[1]);
  const image = scene.layers.find((layer) => layer.id === "recap-frame-1");
  const video = scene.layers.find((layer) => layer.id === "recap-shot-1-motion-wrapper");

  assert.deepEqual(image.keys.scale_x.map((key) => key.value), [1, 1.05]);
  assert.deepEqual(image.keys.rotation_degrees.map((key) => key.value), [-4]);
  assert.deepEqual(video.keys.opacity.map((key) => key.value), [0, 1]);
});

const motionSpec = (pattern) => ({
  pattern,
  accent: "#f7fbff",
  surface: "#101d2f",
  border: "#48d597",
  strokeWidth: 2,
});

test("HyperFrames paints every motion primitive without leaking invalid numbers", () => {
  assert.equal(MOTION_PATTERNS.length, 13);
  for (const pattern of MOTION_PATTERNS) {
    for (const progress of [0, 0.37, 1]) {
      const markup = motionPrimitiveMarkup(motionSpec(pattern), progress, progress);
      assert.ok(markup.startsWith("<"), `Le motif ${pattern} ne produit aucun élément SVG.`);
      assert.ok(markup.length > 40, `Le motif ${pattern} produit un balisage trop court.`);
      assert.doesNotMatch(markup, /NaN|Infinity|undefined/u, `Le motif ${pattern} écrit des coordonnées invalides.`);
    }
  }
});

test("HyperFrames animated text matches the native odometer and typewriter", () => {
  assert.equal(motionAnimatedText("typewriter_code", "migrate up", 0), "_");
  assert.equal(motionAnimatedText("typewriter_code", "migrate up", 0.5), "migra_");
  assert.equal(motionAnimatedText("typewriter_code", "migrate up", 1), "migrate up");
  assert.equal(motionAnimatedText("odometer_counter", "89,196", 0), "00,000");
  assert.equal(motionAnimatedText("odometer_counter", "89,196", 1), "89,196");
  const middle = motionAnimatedText("odometer_counter", "47,152,463,253", 0.5);
  assert.equal(middle.split(",").length - 1, 3);
  assert.equal(middle.replace(/\D/gu, "").length, 11);
  assert.ok(Number(middle.replace(/,/gu, "")) < 47152463253);
  assert.equal(motionAnimatedText("odometer_counter", "47,152,463,253", 1), "47,152,463,253");
  assert.equal(motionAnimatedText("odometer_counter", "STEP 03/07", 0.5), null);
  assert.equal(motionAnimatedText("terminal_window", "deploy()", 0.5), null);
});

test("HyperFrames hands each motion clip a runtime overlay wired to the scene clock", () => {
  const layer = (pattern, index) => ({
    clipId: "motion-" + index,
    kind: "text",
    visible: true,
    trackIndex: 0,
    order: index,
    startUs: 0,
    endUs: 6_000_000,
    text: "Déployer",
    color: "#f7fbff",
    fontSize: 48,
    alignment: "center",
    xPercent: 50,
    yPercent: 50,
    animations: [],
    decorations: [],
    tokens: [],
    effects: [],
    boxStyle: {
      widthPercent: 60, heightPercent: 20, backgroundColor: "#101d2f",
      borderColor: "#48d597", borderWidthPx: 2, proceduralPattern: pattern,
    },
  });
  const html = makeSceneHtml({
    compositionId: "motion-parity",
    width: 1920, height: 1080, fps: 24, durationSeconds: 6,
    range: { startUs: 0, endUs: 6_000_000 }, costProfile: "balanced",
    layers: [layer("terminal_window", 0), layer("angled_neon_badge", 1)],
  }, urlFor);
  assert.equal((html.match(/data-motion-svg=""/gu) || []).length, 2);
  assert.equal((html.match(/data-motion-text=""/gu) || []).length, 2);
  assert.doesNotMatch(html, /background:#101d2f;/u);
  assert.doesNotMatch(html, /border:2px solid #48d597/u);
  const script = html.match(/<script>([\s\S]*?)<\/script>/u)[1];
  assert.match(script, /function motionPrimitiveMarkup\(spec, progress, intro\)/u);
  assert.match(script, /if\(x\.motion\)updateMotion\(n,x\.motion,progress/u);
});

test("HyperFrames accepts a wide montage and rejects only the technical track ceiling", () => {
  const tracksOf = (count) => Array.from({ length: count }, (_, index) => ({
    track_id: `track-${index + 1}`,
    visible: true,
  }));

  const resolve = trackVisibility({ tracks: tracksOf(40) });
  assert.equal(resolve("track-40").index, 39);
  assert.equal(resolve("track-40").visible, true);

  const atCeiling = trackVisibility({ tracks: tracksOf(512) });
  assert.equal(atCeiling("track-512").index, 511);

  assert.throws(
    () => trackVisibility({ tracks: tracksOf(513) }),
    /limite de 512 pistes/u,
  );
});

test("HyperFrames admits validated static image sequencers and keeps malformed collections blocked", () => {
  const base = { schema_version: 13, render_engine: "hyperframes", revision: 1, width: 1920, height: 1080, assets: [], tracks: [{ track_id: "track-1", visible: true }], image_clips: [{}], video_clips: [], text_clips: [], quiz_clips: [], audio_clips: [], keyframes: [], text_audio: { animations: [] } };
  const sequence = {
    instance_id: "seq-1", track_id: "track-1", start_us: 250_000, duration_us: 1_200_000,
    layout: "full_bleed", pacing_mode: "fixed_cadence", cadence_us: 500_000, accent_color: "#EF476F",
    motion_style: "none", transition_style: "none", effect_style: "none",
    slots: [{ slot_id: "slot-0", index: 0, asset_id: null, duration_us: 1_200_000, crop_mode: "cover" }],
  };
  assert.doesNotThrow(() => validateUnsupportedFeatures(structuredClone(base)));
  assert.doesNotThrow(() => validateUnsupportedFeatures({ ...base, image_sequencers: [sequence] }));
  assert.throws(() => validateUnsupportedFeatures({ ...base, image_sequencers: [{ ...sequence, layout: "proof_stats" }] }), /proof_stats.*exige des valeurs/u);
  assert.throws(() => validateUnsupportedFeatures({ ...base, image_sequencers: null }), /liste des séquenceurs.*invalide/u);
});

test("sequencer projection preserves stored slot time, crop, track visibility and supported static layouts", () => {
  const slots = [
    { slot_id: "slot-0", index: 0, asset_id: "image-a", custom_label: "Hero", duration_us: 300_000, crop_mode: "cover" },
    { slot_id: "slot-1", index: 1, asset_id: "image-b", custom_label: "Détail", duration_us: 400_000, crop_mode: "contain" },
    { slot_id: "slot-2", index: 2, asset_id: null, custom_label: "Preuve", duration_us: 500_000, crop_mode: "cover" },
  ];
  for (const layout of RENDERED_IMAGE_SEQUENCER_LAYOUTS) {
    const composition = {
      assets: [
        { asset_id: "image-a", kind: "image" },
        { asset_id: "image-b", kind: "image" },
      ],
      image_clips: [], video_clips: [], text_clips: [], quiz_clips: [], audio_clips: [],
      image_sequencers: [{
        instance_id: "seq-1", track_id: "track-v2", start_us: 250_000, duration_us: 1_200_000,
        layout, pacing_mode: "equal_duration", cadence_us: 500_000, accent_color: "#EF476F",
        motion_style: "none", transition_style: "none", effect_style: "none", slots,
      }],
    };
    const layers = projectImageSequencers(composition, (trackId) => ({ index: trackId === "track-v2" ? 2 : -1, visible: true }));
    assert.equal(layers.length, 3, layout);
    assert.deepEqual(layers.map(({ startUs, endUs }) => [startUs, endUs]), [
      [250_000, 550_000], [550_000, 950_000], [950_000, 1_450_000],
    ], layout);
    assert.equal(layers[0].trackIndex, 2, layout);
    assert.equal(layers[0].cropMode, "cover", layout);
    assert.equal(layers[1].cropMode, "contain", layout);
    assert.equal(layers[0].visible, true, layout);

    const html = makeSceneHtml({
      compositionId: "sequencer-scene", width: 1920, height: 1080,
      sourceWidth: 1920, sourceHeight: 1080, renderScale: 1,
      fps: 30, durationSeconds: 1.2, costProfile: "balanced",
      range: { startUs: 0, endUs: 1_450_000 }, layers: [layers[0]],
    }, urlFor);
    assert.match(html, /class="clip image-sequencer" data-start="0\.25" data-duration="0\.3"/u, layout);
    assert.match(html, /data-sequencer-layout="[a-z_]+"/u, layout);
    assert.match(html, /object-fit:cover/u, layout);
  }
});

test("sequencer projection rejects non-contiguous timing, missing images and invisible tracks stay hidden", () => {
  const sequence = {
    instance_id: "seq-1", track_id: "track-v2", start_us: 0, duration_us: 1_000_000,
    layout: "full_bleed", pacing_mode: "fixed_cadence", cadence_us: 500_000, accent_color: "#EF476F",
    motion_style: "none", transition_style: "none", effect_style: "none",
    slots: [{ slot_id: "slot-0", index: 0, asset_id: "missing", duration_us: 1_000_000, crop_mode: "cover" }],
  };
  const composition = { assets: [], tracks: [{ track_id: "track-v2", visible: true }], image_sequencers: [sequence] };
  assert.throws(() => projectImageSequencers(composition), /image absente/u);
  assert.throws(() => projectImageSequencers({
    ...composition,
    assets: [{ asset_id: "missing", kind: "image" }],
    image_sequencers: [{ ...sequence, duration_us: 1_000_001 }],
  }), /somme des slots/u);
  const hidden = projectImageSequencers({
    ...composition,
    assets: [{ asset_id: "missing", kind: "image" }],
    tracks: [{ track_id: "track-v2", visible: false }],
  });
  assert.equal(hidden[0].visible, false);
});

test("proof_stats and reveal_cta remain blocked without explicit source values", () => {
  for (const layout of ["proof_stats", "reveal_cta"]) {
    const sequence = {
      instance_id: "seq-1", track_id: "track-1", start_us: 0, duration_us: 1_000_000,
      layout, pacing_mode: "fixed_cadence", cadence_us: 500_000, accent_color: "#EF476F",
      motion_style: "none", transition_style: "none", effect_style: "none",
      slots: [{ slot_id: "slot-0", index: 0, asset_id: null, duration_us: 1_000_000, crop_mode: "cover" }],
    };
    assert.throws(() => projectImageSequencers({ assets: [], image_sequencers: [sequence] }), /exige des valeurs|exige un texte/u, layout);
  }
});

const cssCodeMotion = {
  engine: "html_css_animated",
  entrySource: '<div class="card">Motion locale</div><style>.card{opacity:.8;transform:scale(1)}</style>',
  runtimeVersion: "html-css-1",
  runtimeSha256: "ae9565ca307e03c210be8d992319dfa2b073695a52097a14b64580827b12d5ee",
  deterministicSeed: 7,
  badgeLabel: "Animation locale",
};

test("VectorRig.Path renders SVG path with Trim Paths stroke-dasharray and stroke-dashoffset", () => {
  const markup = vectorRigMarkup({
    accent: "#38BDF8",
    vectorRig: {
      version: 1,
      elements: [{
        kind: "path",
        d: "M10 80 Q50 10 90 80",
        view_box: [0, 0, 100, 100],
        stroke: "accent",
        stroke_width: 4,
        trim_start: 0.1,
        trim_end: 0.6,
      }],
    },
  }, 0.5, 0.5);
  assert.match(markup, /<path d="M10 80 Q50 10 90 80"/u);
  assert.match(markup, /pathLength="1"/u);
  assert.match(markup, /stroke-dasharray="0\.5000 2"/u);
  assert.match(markup, /stroke-dashoffset="-0\.1000"/u);
});

test("CodeMotion validates pinned local runtimes and rejects active or remote source", () => {
  assert.deepEqual(normalizeCodeMotionSpec(cssCodeMotion), cssCodeMotion);
  assert.equal(codeMotionRuntimeSource(cssCodeMotion), 'globalThis.TrackContentCodeMotionRuntime = Object.freeze({\n  engine: "html_css_animated",\n  version: "html-css-1",\n});\n');
  assert.throws(() => normalizeCodeMotionSpec({ ...cssCodeMotion, entrySource: "<script>fetch('https://example.test')</script>" }), /interdite/u);
  assert.throws(() => normalizeCodeMotionSpec({ ...cssCodeMotion, entrySource: "<script>globalThis.renderAt=()=>{}</script>" }), /script/u);
  assert.throws(() => normalizeCodeMotionSpec({ ...cssCodeMotion, runtimeSha256: "0".repeat(64) }), /bundle local/u);

  const motionLocal = normalizeCodeMotionSpec({
    engine: "motion_local",
    entrySource: "// commentaire\nfunction renderAt(timeUs){TrackContentTimeline.set('.card',{x:timeUs/1000});}",
    runtimeVersion: "motion-timeline-1",
    runtimeSha256: "55d3ce2f02052ee18493d789a7fb4f3e2da57f6297b5c418278e4b8a757f94eb",
  });
  assert.ok(codeMotionRuntimeSource(motionLocal).length > 2_000);

  const gsapAuto = normalizeCodeMotionSpec({
    engine: "gsap_local",
    entrySource: "globalThis.init = (stage) => { gsap.to(stage, { opacity: 1, duration: 1 }); };",
  });
  assert.equal(gsapAuto.runtimeVersion, "gsap-3.14.2");
  assert.equal(gsapAuto.runtimeSha256, "c174bfce53a729418d57a8ad8625e7247c793a22fef8e2851e3cfa3de9cd8280");
  assert.ok(codeMotionRuntimeSource(gsapAuto).length > 60_000);
  assert.doesNotThrow(() => normalizeCodeMotionSpec({ ...cssCodeMotion, entrySource: '<svg><rect fill="url(#grad)"/></svg>' }));
  assert.throws(() => normalizeCodeMotionSpec({ ...cssCodeMotion, entrySource: 'background:url(https://example.test/a.png)' }), /interdite|SVG locales/u);

  const three = normalizeCodeMotionSpec({
    engine: "three_local",
    entrySource: 'import * as THREE from "three";function renderAt(timeUs, durationUs, width, height){const scene=new THREE.Scene();return {dispose(){}};}',
    runtimeVersion: "three-0.180.0",
    runtimeSha256: "e2b5ee6bccd38fd6d8a2428546b83c5f2426d84b152ef82be8055556e3b40eb6",
  });
  assert.ok(codeMotionRuntimeSource(three).length > 300_000);
  assert.throws(() => normalizeCodeMotionSpec({ ...three, entrySource: 'import * as THREE from "https://example.test/three.js";function renderAt(){}' }), /import statique local|interdite/u);
  assert.throws(() => normalizeCodeMotionSpec({ ...three, entrySource: 'import { Scene } from "three";function renderAt(){}' }), /import statique local/u);
});

test("CodeMotion scene requests sandbox frames after seek and forces screenshot capture", () => {
  const prepared = {
    compositionId: "code-motion-scene",
    width: 540,
    height: 960,
    sourceWidth: 540,
    sourceHeight: 960,
    renderScale: 1,
    fps: 30,
    durationSeconds: 1,
    costProfile: "balanced",
    range: { startUs: 0, endUs: 1_000_000 },
    assets: new Map(),
    layers: [{
      kind: "text", clipId: "code-title", text: "Présentation native", codeMotion: cssCodeMotion,
      codeMotionParams: { text: "Motion locale" }, startUs: 0, endUs: 1_000_000,
      trackIndex: 0, visible: true, order: 0, fontSize: 48, xPercent: 50, yPercent: 50,
      color: "#FFFFFF", alignment: "center", animations: [], decorations: [], tokens: [], keyframes: [],
    }],
  };
  const html = makeSceneHtml(prepared, urlFor);
  assert.match(html, /<iframe data-code-motion-frame="" data-code-motion-layer="code-title" sandbox="allow-scripts"/u);
  assert.doesNotMatch(html, /allow-same-origin/u);
  assert.match(html, /frame-src 'self' blob:/u);
  assert.match(html, /connect-src 'none'/u);
  assert.match(html, /codeMotionBridge\.requestFrame\(codeMotionBridge\.states\.get\(x\.id\),timeUs,durationUs\)/u);
  assert.match(html, /durationUs:\s*message\.durationUs/u);
  assert.match(html, /event\.origin !== "null"/u);
  assert.match(html, /__hfWaitForSeekCompletion/u);
  const scene = JSON.parse(html.match(/const c=(\{.*?\});let current=0;/su)[1]);
  assert.equal(scene.layers[0].codeMotion.entrySource, cssCodeMotion.entrySource);
  assert.equal(scene.layers[0].base.words.length, 0);
  for (const script of html.matchAll(/<script>([\s\S]*?)<\/script>/gu)) new Function(script[1]);

  const sandbox = buildCodeMotionSandboxHtml();
  assert.match(sandbox, /<script>\(function\(\)\{"use strict";/u);
  assert.match(sandbox, /default-src 'none'/u);
  assert.match(sandbox, /globalThis\.Date=fixedDate/u);
  assert.match(sandbox, /globalThis\.requestAnimationFrame=deferIdle/u);
  assert.doesNotMatch(sandbox, /allow-same-origin/u);

  const runtime = { browser: "browser.exe", ffmpeg: "ffmpeg.exe", ffprobe: "ffprobe.exe", root: "runtime" };
  assert.equal(runtimeEnvironment(runtime, { PRODUCER_FORCE_SCREENSHOT: "false" }, { codeMotion: true }).PRODUCER_FORCE_SCREENSHOT, "true");
  assert.equal(runtimeEnvironment(runtime, { PRODUCER_FORCE_SCREENSHOT: "false" }).PRODUCER_FORCE_SCREENSHOT, "false");
});

test("CodeMotion sandbox keeps its token private and renders deterministic clip time", () => {
  const messages = [];
  const listeners = new Map();
  const stage = { innerHTML: "", style: {}, replaceChildren() { this.innerHTML = ""; } };
  const parent = { postMessage(message) { messages.push(message); } };
  const animations = [{ pauseCalled: false, currentTime: -1, pause() { this.pauseCalled = true; } }];
  const context = {
    document: {
      getElementById(id) { return id === "stage" ? stage : null; },
      getAnimations() { return animations; },
    },
    parent,
    Date,
    Math,
    performance: { now() { return 99; } },
    addEventListener(type, listener) { listeners.set(type, listener); },
  };
  const sandbox = buildCodeMotionSandboxHtml();
  const script = sandbox.match(/<script>([\s\S]*?)<\/script>/u)[1];
  vm.runInNewContext(script, context);
  assert.equal(vm.runInNewContext("typeof token", context), "undefined");
  assert.equal(context.Date.now(), 0);
  assert.equal(context.performance.now(), 0);
  let idleCalled = false;
  context.requestAnimationFrame(() => { idleCalled = true; });
  assert.equal(idleCalled, false);

  const token = "private-token";
  const init = {
    protocol: "track-content-code-motion-v1", type: "init", token, spec: cssCodeMotion,
    params: { text: "Motion locale" }, runtimeSource: codeMotionRuntimeSource(cssCodeMotion),
  };
  const messageCount = messages.length;
  listeners.get("message")({ source: {}, data: init });
  assert.equal(messages.length, messageCount);
  listeners.get("message")({ source: parent, data: init });
  assert.equal(messages.at(-1).type, "ready");
  listeners.get("message")({
    source: parent,
    data: {
      protocol: "track-content-code-motion-v1", type: "render", token, requestId: 1,
      timeUs: 750_000, durationUs: 2_000_000, width: 540, height: 960, seed: 7,
    },
  });
  assert.equal(messages.at(-1).type, "rendered");
  assert.equal(animations[0].pauseCalled, true);
  assert.equal(animations[0].currentTime, 750);
  const firstRandom = context.Math.random();
  assert.equal(context.TrackContentCodeMotion.timeUs, 750_000);
  assert.equal(context.TrackContentCodeMotion.durationUs, 2_000_000);
  assert.equal(context.TrackContentCodeMotion.seed, 7);
  assert.equal(stage.innerHTML, cssCodeMotion.entrySource);
  listeners.get("message")({
    source: parent,
    data: {
      protocol: "track-content-code-motion-v1", type: "render", token, requestId: 2,
      timeUs: 1_250_000, durationUs: 2_000_000, width: 540, height: 960, seed: 7,
    },
  });
  assert.equal(context.Math.random(), firstRandom);
});

test("AE 80/20 scene renders new effects, blend modes, clip masks, and parent transform groups", () => {
  const prepared = {
    compositionId: "ae-compositing",
    width: 1080,
    height: 1920,
    sourceWidth: 1080,
    sourceHeight: 1920,
    renderScale: 1,
    fps: 30,
    durationSeconds: 2,
    costProfile: "balanced",
    range: { startUs: 0, endUs: 2_000_000 },
    assets: new Map([["img-1", { path: "a.png", sizeBytes: 10, sha256: "a".repeat(64) }]]),
    transformGroups: [{
      groupId: "grp-camera",
      memberClipIds: ["title-1", "img-clip-1"],
      startUs: 0,
      keyframes: [
        { property: "position_x", frame: 0, value: 0, interpolation: "linear" },
        { property: "position_x", frame: 30, value: 120, interpolation: "linear" },
      ],
    }],
    layers: [
      {
        kind: "image",
        clipId: "img-clip-1",
        assetId: "img-1",
        fitMode: "cover",
        canvasBackgroundMode: "none",
        effects: [
          { effect_id: "e1", kind: "drop_shadow", intensity: 0.6, enabled: true },
          { effect_id: "e2", kind: "vignette", intensity: 0.5, enabled: true },
        ],
        blendMode: "add",
        clipMask: { shape: "ellipse", x_percent: 50, y_percent: 50, width_percent: 70, height_percent: 70, corner_radius_px: 0, feather_px: 0, invert: false },
        startUs: 0,
        endUs: 2_000_000,
        trackIndex: 0,
        visible: true,
        order: 0,
        keyframes: [],
      },
      {
        kind: "text",
        clipId: "title-1",
        text: "Titre fusionné",
        effects: [
          { effect_id: "e3", kind: "glow", intensity: 0.8, enabled: true },
          { effect_id: "e4", kind: "color_adjust", intensity: 0.5, enabled: true },
        ],
        blendMode: "screen",
        clipMask: { shape: "rounded_rect", x_percent: 50, y_percent: 50, width_percent: 80, height_percent: 60, corner_radius_px: 24, feather_px: 8, invert: true },
        startUs: 0,
        endUs: 2_000_000,
        trackIndex: 1,
        visible: true,
        order: 1,
        fontSize: 64,
        xPercent: 50,
        yPercent: 50,
        color: "#FFFFFF",
        alignment: "center",
        bold: true,
        animations: [],
        decorations: [],
        tokens: [],
        keyframes: [],
      },
    ],
  };
  const html = makeSceneHtml(prepared, urlFor);
  assert.match(html, /drop-shadow\(0px 10\.80px 13\.20px rgba\(0,0,0,0\.43\)\)/u);
  assert.match(html, /data-vignette=""/u);
  assert.match(html, /mix-blend-mode:plus-lighter/u);
  assert.match(html, /mix-blend-mode:screen/u);
  assert.match(html, /clip-path:ellipse\(35\.000% 35\.000% at 50\.000% 50\.000%\)/u);
  assert.match(html, /<mask id="hf-mask-0"/u);
  assert.match(html, /"groupId":"grp-camera"/u);
  for (const script of html.matchAll(/<script>([\s\S]*?)<\/script>/gu)) new Function(script[1]);
});
