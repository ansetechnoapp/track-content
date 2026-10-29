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
  calculateFrameRange,
  createTrackMutePredicate,
  cropAudioTrackToRange,
  isSupportedCompositionSchemaVersion,
  parseAudioAnalysis,
  parseStreamFrameRate,
  resolveTextAudioAnchorTimeUs,
  selectH264Encoder,
  validateVideoTrackOverlaps,
} from "./studio-composition-render.mjs";
import {
  appendIvfChunk,
  createStateSignal,
  rendererManifest,
  validateRendererReceipt,
} from "./studio-composition-render-browser.mjs";

test("the render runner accepts the current composition schema", () => {
  assert.equal(isSupportedCompositionSchemaVersion(4), true);
  assert.equal(isSupportedCompositionSchemaVersion(3), true);
  assert.equal(isSupportedCompositionSchemaVersion(2), true);
  assert.equal(isSupportedCompositionSchemaVersion(1), true);
  assert.equal(isSupportedCompositionSchemaVersion(5), true);
  assert.equal(isSupportedCompositionSchemaVersion(6), true);
  assert.equal(isSupportedCompositionSchemaVersion(7), false);
});

test("export audio filtering follows track mute state and clip overrides", () => {
  const isMuted = createTrackMutePredicate({
    tracks: [
      { track_id: "music", muted: true },
      { trackId: "voice", muted: false },
    ],
  });
  assert.equal(isMuted({ track_id: "music" }), true);
  assert.equal(isMuted({ trackId: "voice" }), false);
  assert.equal(isMuted({ track_id: "voice", muted: true }), true);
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

test("the renderer receipt must come from the verified CEF WebGL2 and WebCodecs surface", () => {
  const prepared = {
    frameCount: 12,
    width: 576,
    height: 1024,
    fpsNum: 24,
    fpsDen: 1,
    range: { startUs: 500_000, endUs: 1_000_000 },
  };
  const receipt = {
    surface: "tools_cef",
    backend: "webgl2",
    pixiVersion: "8.19.0",
    frameCount: 12,
    width: 576,
    height: 1024,
    fpsNum: 24,
    fpsDen: 1,
    startUs: 500_000,
    endUs: 1_000_000,
    codec: "vp8",
    encoder: { codec: "vp8" },
  };
  assert.equal(validateRendererReceipt(receipt, prepared), receipt);
  assert.throws(() => validateRendererReceipt({ ...receipt, surface: "studio_webview2" }, prepared), /CEF\/WebGL 2\/WebCodecs/u);
  assert.throws(() => validateRendererReceipt({ ...receipt, endUs: 1_000_001 }, prepared), /CEF\/WebGL 2\/WebCodecs/u);
});

test("renderer manifests preserve text clip track order for overlay rendering", () => {
  const manifest = rendererManifest({
    tracks: [{ track_id: "video" }, { track_id: "titles" }],
    video_clips: [{ clip_id: "video-clip", asset_id: "video-asset", track_id: "video" }],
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

  const context = { window: {} };
  const rendererSource = readFileSync(new URL("../native/track-content-desktop/src/editing_studio/composition-renderer.js", import.meta.url), "utf8");
  vm.runInNewContext(rendererSource, context);
  assert.equal(context.window.TCCompositionRenderer.normalizeComposition(manifest).durationUs, 4_800_000);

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
});

test("the CEF renderer emits a valid IVF header for deterministic VP8 frames", () => {
  const context = { window: {} };
  const rendererSource = readFileSync(new URL("../native/track-content-desktop/src/editing_studio/composition-renderer.js", import.meta.url), "utf8");
  vm.runInNewContext(rendererSource, context);
  const header = Buffer.from(context.window.TCCompositionRenderer.makeIvfHeader(576, 1024, 24, 1, 144));
  assert.equal(header.length, 32);
  assert.equal(header.toString("ascii", 0, 4), "DKIF");
  assert.equal(header.readUInt16LE(6), 32);
  assert.equal(header.toString("ascii", 8, 12), "VP80");
  assert.equal(header.readUInt16LE(12), 576);
  assert.equal(header.readUInt16LE(14), 1024);
  assert.equal(header.readUInt32LE(16), 24);
  assert.equal(header.readUInt32LE(20), 1);
  assert.equal(header.readUInt32LE(24), 144);
});

test("the first uploaded VP8 chunk appends after the reserved IVF header", async () => {
  const directory = mkdtempSync(path.join(tmpdir(), "studio-ivf-upload-"));
  const rawPath = path.join(directory, "render.ivf");
  const header = Buffer.from("DKIF-header");
  const firstChunk = Buffer.from([0x11, 0x22, 0x33]);
  try {
    writeFileSync(rawPath, header, { flag: "wx" });
    await appendIvfChunk(rawPath, firstChunk);
    assert.deepEqual(readFileSync(rawPath), Buffer.concat([header, firstChunk]));
  } finally {
    const tempRoot = `${path.resolve(tmpdir())}${path.sep}`;
    const resolvedDirectory = path.resolve(directory);
    assert.ok(resolvedDirectory.startsWith(tempRoot), "temporary IVF fixture stays under os.tmpdir()");
    rmSync(resolvedDirectory, { recursive: true, force: true });
  }
});

test("render state notifications can be re-armed after the IVF upload completes", async () => {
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

test("the local H.264 conversion selects a bundled software encoder", () => {
  assert.deepEqual(selectH264Encoder(" V....D libopenh264 OpenH264\n"), { name: "libopenh264", mode: "bitrate" });
  assert.deepEqual(selectH264Encoder(" V....D libopenh264 OpenH264\n V....D libx264 H.264\n"), {
    name: "libx264", mode: "crf", quality: 16, preset: "veryfast",
  });
  assert.throws(() => selectH264Encoder(" V....D h264_mf Media Foundation\n"), /ni libx264 ni libopenh264/u);
});

test("the packaged FFmpeg converts a VP8 IVF stream into a complete H.264 stream", {
  skip: !existsSync(new URL("../native/track-content-desktop/runtime/ffmpeg.exe", import.meta.url)),
}, () => {
  const ffmpeg = fileURLToPath(new URL("../native/track-content-desktop/runtime/ffmpeg.exe", import.meta.url));
  const ffprobe = fileURLToPath(new URL("../native/track-content-desktop/runtime/ffprobe.exe", import.meta.url));
  const temp = mkdtempSync(path.join(tmpdir(), "tc-text-audio-codec-"));
  const ivf = path.join(temp, "sample.ivf");
  const h264 = path.join(temp, "sample.h264");
  try {
    const input = spawnSync(ffmpeg, [
      "-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "color=c=0x0f4a42:s=360x360:r=12:d=1",
      "-frames:v", "12", "-c:v", "libvpx", "-deadline", "realtime", "-b:v", "1000000", "-an", "-f", "ivf", ivf,
    ], { encoding: "utf8", timeout: 30_000 });
    assert.equal(input.status, 0, input.stderr || input.error?.message || "VP8 fixture generation failed");
    const converted = spawnSync(ffmpeg, [
      "-hide_banner", "-loglevel", "error", "-nostdin", "-y", "-i", ivf,
      "-map", "0:v:0", "-an", "-frames:v", "12", "-c:v", "libopenh264",
      "-rc_mode", "bitrate", "-b:v", "1000000", "-pix_fmt", "yuv420p", "-f", "h264", h264,
    ], { encoding: "utf8", timeout: 30_000 });
    assert.equal(converted.status, 0, converted.stderr || converted.error?.message || "VP8-to-H.264 conversion failed");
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

test("the packaged FFmpeg mux preserves a 30 fps composition cadence", {
  skip: !existsSync(new URL("../native/track-content-desktop/runtime/ffmpeg.exe", import.meta.url)),
}, () => {
  const ffmpeg = fileURLToPath(new URL("../native/track-content-desktop/runtime/ffmpeg.exe", import.meta.url));
  const ffprobe = fileURLToPath(new URL("../native/track-content-desktop/runtime/ffprobe.exe", import.meta.url));
  const temp = mkdtempSync(path.join(tmpdir(), "tc-text-audio-mux-"));
  const ivf = path.join(temp, "sample.ivf");
  const intermediate = path.join(temp, "sample.mkv");
  const mp4 = path.join(temp, "sample.mp4");
  try {
    const input = spawnSync(ffmpeg, [
      "-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "color=c=0x0f4a42:s=360x360:r=30:d=6",
      "-frames:v", "180", "-c:v", "libvpx", "-deadline", "realtime", "-b:v", "4000000", "-an", "-f", "ivf", ivf,
    ], { encoding: "utf8", timeout: 30_000 });
    assert.equal(input.status, 0, input.stderr || input.error?.message || "VP8/IVF cadence fixture generation failed");
    const converted = spawnSync(ffmpeg, [
      "-hide_banner", "-loglevel", "error", "-nostdin", "-y", "-i", ivf,
      "-map", "0:v:0", "-an", "-frames:v", "180", "-c:v", "libopenh264", "-rc_mode", "bitrate",
      "-b:v", "4000000", "-pix_fmt", "yuv420p", "-f", "matroska", intermediate,
    ], { encoding: "utf8", timeout: 30_000 });
    assert.equal(converted.status, 0, converted.stderr || converted.error?.message || "30 fps H.264 conversion failed");
    const muxed = spawnSync(ffmpeg, [
      "-hide_banner", "-loglevel", "error", "-nostdin", "-y", "-i", intermediate,
      "-map", "0:v:0", "-an", "-c:v", "copy", "-r", "30/1", "-fps_mode", "cfr", "-t", "6", mp4,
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

test("the WebView2 playback controller remains valid JavaScript", () => {
  const playerHtml = readFileSync(new URL("../native/track-content-desktop/src/editing_studio/player.html", import.meta.url), "utf8");
  const inlineScript = playerHtml.match(/<script>([\s\S]*?)<\/script>/u)?.[1];
  assert.ok(inlineScript, "player.html must keep its local inline controller");
  assert.doesNotThrow(() => new vm.Script(inlineScript));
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
  const errors = [];
  let renderCalls = 0;

  class Container {
    constructor() { this.children = []; }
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
          load: async () => ({ width: 640, height: 360 }),
          unload: async (url) => { unloadedAssets.push(url); },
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
    imageClips: [
      { id: "photo", url: "http://fixture/photo.png", startUs: 1_000_000, durationUs: 3_000_000, trackIndex: 1 },
    ],
    textClips: [],
    audioClips: [],
    keyframes: [],
  });

  const result = await renderer.seekAndRender(2_000_000);

  assert.equal(videos.length, 2);
  assert.equal(sprites.length, 3);
  assert.deepEqual(sprites.map((sprite) => sprite.visible), [true, true, true]);
  assert.deepEqual(sprites.map((sprite) => sprite.zIndex).sort((left, right) => left - right), [0, 5, 12]);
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
  assert.deepEqual(unloadedAssets, ["http://fixture/photo.png", "http://fixture/photo.png"]);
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
