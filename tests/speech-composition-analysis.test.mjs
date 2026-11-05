import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { execFileSync, spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import {
  analyzeCompositionSpeechFile,
  applyInaSpeechFilter,
  DEFAULT_COMPOSITION_SPEECH_OPTIONS,
  normalizeCompositionSpeechSegments,
  resolveCompositionSpeechOptions,
  splitSpeechByVisualContext,
  whisperTimeoutMsForDuration,
} from "../tools/speech-composition-analysis.mjs";
import { normalizeSegments } from "../tools/speech-detection.mjs";
import { visualSampleCoverageIsComplete } from "../tools/visual-human-detection.mjs";

test("native analysis defaults and speech normalization match the former web workflow", async () => {
  const legacyUis = await Promise.all([
    readFile(new URL("../app/components/speech-remover.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/capcut-speech-studio.tsx", import.meta.url), "utf8"),
  ]);
  for (const legacyUi of legacyUis) {
    assert.match(legacyUi, /useState<Sensitivity>\("normal"\)/u);
    assert.match(legacyUi, /useState\(false\);\s*const \[mergeShortGaps, setMergeShortGaps\] = useState\(true\)/u);
  }
  assert.deepEqual(DEFAULT_COMPOSITION_SPEECH_OPTIONS, {
    sensitivity: "normal",
    keepAmbiguous: false,
    mergeShortGaps: true,
  });
  assert.deepEqual(resolveCompositionSpeechOptions(), DEFAULT_COMPOSITION_SPEECH_OPTIONS);

  const raw = {
    transcription: [
      { offsets: { from: 0, to: 1200 }, text: "Bonjour tout le monde", confidence: 0.88, no_speech_prob: 0.03 },
      { offsets: { from: 1400, to: 2800 }, text: "et bienvenue ici", confidence: 0.87, no_speech_prob: 0.03 },
    ],
  };
  const formerWorkflow = normalizeSegments(raw, 4, "normal", true, false, true, true);
  const nativeWorkflow = normalizeCompositionSpeechSegments(raw, 4, { ...DEFAULT_COMPOSITION_SPEECH_OPTIONS, hasVad: true });
  assert.deepEqual(nativeWorkflow, formerWorkflow);
  assert.equal(nativeWorkflow.length, 1, "la fusion historique des micro-coupures reste active");
});

test("visual speech categories preserve the former three-track classification contract", () => {
  const input = [{ start: -1, end: 5, text: "bonjour" }, { start: 5, end: 7, text: "oui" }];
  const visualRanges = [{ start: -1, end: 0.5 }, { start: 1.5, end: 3 }, { start: 2.5, end: 4.5 }, { start: 6, end: 9 }];
  const expected = [
    { start: 0, end: 0.5, visualContext: "human-visible" },
    { start: 0.5, end: 1.5, visualContext: "non-human-visible" },
    { start: 1.5, end: 4.5, visualContext: "human-visible" },
    { start: 4.5, end: 5, visualContext: "non-human-visible" },
    { start: 5, end: 6, visualContext: "non-human-visible" },
    { start: 6, end: 6.5, visualContext: "human-visible" },
  ];
  const classified = splitSpeechByVisualContext(input, visualRanges, 6.5, "used")
    .map(({ start, end, visualContext }) => ({ start, end, visualContext }));
  assert.deepEqual(classified, expected);
  assert.ok(classified.every(({ visualContext }) => ["human-visible", "non-human-visible"].includes(visualContext)));

  const unavailable = splitSpeechByVisualContext(input, [], 6.5, "unavailable");
  assert.ok(unavailable.every(({ visualContext }) => visualContext === "unknown"));
});

test("composition speech options reject malformed boolean values", () => {
  assert.throws(() => resolveCompositionSpeechOptions({ keepAmbiguous: "true" }), /réglages .*invalides/u);
  assert.throws(() => resolveCompositionSpeechOptions({ mergeShortGaps: 1 }), /réglages .*invalides/u);
});

test("Whisper timeout scales with the selected clip duration and remains bounded", () => {
  assert.equal(whisperTimeoutMsForDuration(60, { baseTimeoutMs: 900_000, overrideTimeoutMs: Number.NaN }), 900_000);
  assert.equal(
    whisperTimeoutMsForDuration(1268.692, { baseTimeoutMs: 900_000, overrideTimeoutMs: Number.NaN }),
    5_374_768,
  );
  assert.equal(
    whisperTimeoutMsForDuration(1268.692, { baseTimeoutMs: 900_000, overrideTimeoutMs: 20 * 60_000 }),
    20 * 60_000,
  );
  assert.equal(
    whisperTimeoutMsForDuration(10_000, { baseTimeoutMs: 900_000, overrideTimeoutMs: Number.NaN }),
    4 * 60 * 60_000,
  );
});

test("speech segments split at visual-context boundaries", () => {
  const segments = splitSpeechByVisualContext(
    [{ start: 1, end: 5, text: "bonjour", confidence: 0.91 }],
    [{ start: 2, end: 3 }, { start: 2.5, end: 4 }],
    8,
    "used",
  );

  assert.deepEqual(segments.map(({ start, end, visualContext }) => ({ start, end, visualContext })), [
    { start: 1, end: 2, visualContext: "non-human-visible" },
    { start: 2, end: 4, visualContext: "human-visible" },
    { start: 4, end: 5, visualContext: "non-human-visible" },
  ]);
  assert.ok(segments.every((segment) => segment.text === "bonjour"));
});

test("an unavailable visual detector leaves speech unclassified for manual review", () => {
  const segments = splitSpeechByVisualContext(
    [{ start: -1, end: 3, text: "à vérifier" }, { start: 4, end: 4 }],
    [],
    2,
    "unavailable",
  );

  assert.equal(segments.length, 1);
  assert.equal(segments[0].start, 0);
  assert.equal(segments[0].end, 2);
  assert.equal(segments[0].visualContext, "unknown");
});

test("partial visual samples are not treated as proof that no person is visible", () => {
  assert.equal(visualSampleCoverageIsComplete({ duration: 10, sampleFps: 1, sampleCount: 10 }), true);
  assert.equal(visualSampleCoverageIsComplete({ duration: 10, sampleFps: 1, sampleCount: 9 }), false);
  assert.equal(visualSampleCoverageIsComplete({ duration: 10, sampleFps: 1, sampleCount: 0 }), false);
  assert.equal(visualSampleCoverageIsComplete({ duration: Number.NaN, sampleFps: 1, sampleCount: 10 }), false);
});

test("missing, empty or nonoverlapping INA output preserves confirmed Whisper segments for review", () => {
  const transcript = [{ start: 1, end: 2, text: "bonjour" }];
  for (const inaSegments of [null, [], [{ label: "music", start: 0, end: 3 }]]) {
    const result = applyInaSpeechFilter(transcript, inaSegments);
    assert.equal(result.used, false);
    assert.deepEqual(result.segments, transcript);
  }
});

test("the Desktop speech analyzer stays isolated from CapCut and the server monolith", async () => {
  const source = await readFile(new URL("../tools/speech-composition-analysis.mjs", import.meta.url), "utf8");
  const runner = await readFile(new URL("../tools/speech-composition-runner.mjs", import.meta.url), "utf8");
  const packager = await readFile(new URL("../native/track-content-desktop/packaging/Build-DesktopPackage.ps1", import.meta.url), "utf8");
  assert.doesNotMatch(source, /capcut|speech-removal-server|import\s+\w+\s+from\s+["']ffmpeg-static["']/iu);
  assert.match(runner, /from\s+["']\.\/speech-composition-analysis\.mjs["']/u);
  assert.match(runner, /keepAmbiguous:\s*request\.keepAmbiguous/u);
  assert.match(runner, /mergeShortGaps:\s*request\.mergeShortGaps/u);
  assert.doesNotMatch(runner, /withResourceLease/u);
  assert.match(source, /whisperTimeoutMsForDuration\(audioDurationSeconds\)/u);
  assert.match(source, /tempDir, whisperTimeoutMs\)/u);
  assert.match(packager, /tools\/speech-composition-analysis\.mjs/u);
});

test("a silent video returns a Reste report without a heavyweight resource lease", async (context) => {
  let ffmpeg = process.env.FFMPEG_BIN || process.env.TRACK_CONTENT_DESKTOP_FFMPEG_PATH;
  const bundledFfmpeg = fileURLToPath(new URL("../native/track-content-desktop/runtime/ffmpeg.exe", import.meta.url));
  if (!ffmpeg && existsSync(bundledFfmpeg)) ffmpeg = bundledFfmpeg;
  if (!ffmpeg) {
    try {
      const optionalFfmpeg = await import("ffmpeg-static");
      ffmpeg = optionalFfmpeg.default;
    } catch { /* A system FFmpeg may still be available. */ }
  }
  if (!ffmpeg && spawnSync("ffmpeg", ["-version"], { stdio: "ignore" }).status === 0) ffmpeg = "ffmpeg";
  if (!ffmpeg || !existsSync(ffmpeg) && ffmpeg !== "ffmpeg") {
    context.skip("FFmpeg n’est pas disponible pour créer la courte vidéo muette de test.");
    return;
  }

  const tempDir = await mkdtemp(path.join(os.tmpdir(), "track-content-silent-speech-test-"));
  const videoPath = path.join(tempDir, "silent.mp4");
  const previousEnv = {
    ffmpeg: process.env.FFMPEG_BIN,
    freeMemory: process.env.TRACK_RESOURCE_MIN_FREE_MIB,
  };
  try {
    execFileSync(ffmpeg, [
      "-hide_banner", "-loglevel", "error", "-y",
      "-f", "lavfi", "-i", "color=c=black:s=96x64:d=1",
      "-an", "-c:v", "mpeg4", "-pix_fmt", "yuv420p", videoPath,
    ], { stdio: "ignore", windowsHide: true, timeout: 30_000 });
    process.env.FFMPEG_BIN = ffmpeg;
    process.env.TRACK_RESOURCE_MIN_FREE_MIB = "999999999";

    const sourceSha256 = createHash("sha256").update(await readFile(videoPath)).digest("hex");
    const analysis = await analyzeCompositionSpeechFile({
      sourcePath: videoPath,
      sourceSha256,
      sourceStartUs: 0,
      sourceDurationUs: 500_000,
    });

    assert.equal(analysis.segments.length, 0);
    assert.equal(analysis.visualHuman.status, "not-needed-no-audio");
    assert.match(analysis.warnings.join(" "), /Reste/u);
  } finally {
    if (previousEnv.ffmpeg === undefined) delete process.env.FFMPEG_BIN;
    else process.env.FFMPEG_BIN = previousEnv.ffmpeg;
    if (previousEnv.freeMemory === undefined) delete process.env.TRACK_RESOURCE_MIN_FREE_MIB;
    else process.env.TRACK_RESOURCE_MIN_FREE_MIB = previousEnv.freeMemory;
    await rm(tempDir, { recursive: true, force: true });
  }
});
