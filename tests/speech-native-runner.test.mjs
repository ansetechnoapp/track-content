import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { DatabaseSync } from "node:sqlite";
import test from "node:test";
import { assertSeparationHealth, SUPPORTED_SPEECH_ANALYSIS_VERSION, parseArgs, readReviewedRequest, speechAnalysisSource, speechVideoSources, verifyDesktopLinkAt } from "../tools/speech-native-runner.mjs";
import { getAgentScript, validateAgentScriptInputs } from "../tools/agent-script-registry.mjs";

async function withDesktopDatabase(callback) {
  const dataDir = await mkdtemp(path.join(tmpdir(), "track-content-speech-desktop-"));
  const database = new DatabaseSync(path.join(dataDir, "track-content.db"));
  database.exec(`
    CREATE TABLE projects (project_id TEXT PRIMARY KEY, title TEXT NOT NULL, current_revision INTEGER NOT NULL, archived_at_ms INTEGER);
    CREATE TABLE capcut_links (project_id TEXT PRIMARY KEY, draft_id TEXT NOT NULL UNIQUE, studio_title TEXT NOT NULL, capcut_title TEXT NOT NULL);
    INSERT INTO projects VALUES ('project-a', 'Projet A', 4, NULL);
    INSERT INTO capcut_links VALUES ('project-a', 'draft-a', 'Projet A', 'Projet A');
  `);
  database.close();
  try { await callback(dataDir); }
  finally { await rm(dataDir, { recursive: true, force: true }); }
}

test("speech native runner requires explicit source selection for preflight and analysis", () => {
  const base = ["--project-id", "project-a", "--draft-id", "draft-a", "--project-title", "Projet A"];
  assert.throws(() => parseArgs(["--action", "analyze", ...base]), /sourceMediaId/);
  assert.deepEqual(parseArgs(["--action", "inspect", ...base]).sourceMediaId, "");
  assert.equal(parseArgs(["--action", "preflight", ...base, "--source-media-id", "media-1", "--keep-ambiguous", "false"]).keepAmbiguous, false);
  assert.throws(() => parseArgs(["--action", "analyze", ...base, "--source-media-id", "media-1", "--keep-ambiguous", "yes"]), /true ou false/);
});

test("speech frame preview is limited to a selected source and a finite timestamp", () => {
  const base = ["--project-id", "project-a", "--draft-id", "draft-a", "--project-title", "Projet A", "--source-media-id", "media-1"];
  const parsed = parseArgs(["--action", "preview-frame", ...base, "--timestamp-seconds", "12.375"]);
  assert.equal(parsed.timestampSeconds, 12.375);
  assert.throws(() => parseArgs(["--action", "preview-frame", ...base]), /repère visuel est obligatoire/);
  assert.throws(() => parseArgs(["--action", "preview-frame", ...base, "--timestamp-seconds", "Infinity"]), /entre 0 et 86400/);
  assert.throws(() => parseArgs(["--action", "preview-frame", "--project-id", "project-a", "--draft-id", "draft-a", "--project-title", "Projet A", "--timestamp-seconds", "1"]), /sourceMediaId/);
  assert.throws(() => parseArgs(["--action", "preflight", ...base, "--timestamp-seconds", "1"]), /ne s’utilise qu’avec preview-frame/);
});

test("speech separation requires a hash-bound Desktop review request", () => {
  const base = ["--project-id", "project-a", "--draft-id", "draft-a", "--project-title", "Projet A", "--source-media-id", "media-1"];
  assert.throws(() => parseArgs(["--action", "separate-copy", ...base]), /demande Paroles enregistrée/);
  const parsed = parseArgs(["--action", "separate-copy", ...base, "--review-request-path", "C:/Desktop/requests/speech/review.json", "--review-request-sha256", "a".repeat(64)]);
  assert.equal(parsed.action, "separate-copy");
  assert.equal(parsed.reviewRequestSha256, "a".repeat(64));
  assert.throws(() => parseArgs(["--action", "separate-copy", ...base, "--review-request-path", "review.json", "--review-request-sha256", "short"]), /SHA-256/);
});

test("speech separation validates the engine version independently of CLI parameters", () => {
  assert.doesNotThrow(() => assertSeparationHealth({ ready: true, ffmpeg: true, analysisVersion: SUPPORTED_SPEECH_ANALYSIS_VERSION }));
  assert.throws(() => assertSeparationHealth({ ready: true, ffmpeg: true, analysisVersion: "obsolete" }), /Version reçue : obsolete/);
  assert.throws(() => assertSeparationHealth({ ready: false, ffmpeg: true, analysisVersion: SUPPORTED_SPEECH_ANALYSIS_VERSION, message: "Whisper absent" }), /Whisper absent/);
  assert.throws(() => assertSeparationHealth({ ready: true, ffmpeg: false, analysisVersion: SUPPORTED_SPEECH_ANALYSIS_VERSION }), /n’est pas prêt/);
});

test("speech separation preserves confirmed visual categories from the Desktop review", async () => {
  const dataDir = await mkdtemp(path.join(tmpdir(), "track-content-speech-review-"));
  try {
    const sourcePath = path.join(dataDir, "artifacts", "speech", "project-a", "source.mp4");
    const requestPath = path.join(dataDir, "requests", "speech", "review.json");
    await mkdir(path.dirname(sourcePath), { recursive: true });
    await mkdir(path.dirname(requestPath), { recursive: true });
    const sourceBytes = Buffer.from("fixture-video-source");
    await writeFile(sourcePath, sourceBytes);
    const requestBytes = Buffer.from(JSON.stringify({
      format: "track-content-speech-review-request-v1", schema_version: 1,
      project_id: "project-a", draft_id: "draft-a", expected_revision: 4,
      source_media_id: "media-1", analysis_version: "word-timecodes-v6-visual-context-speech-only",
      source_path: sourcePath, source_sha256: createHash("sha256").update(sourceBytes).digest("hex"), duration_seconds: 10,
      segments: [{ segment_id: "segment-1", start_seconds: 1, end_seconds: 2, text: "bonjour", confidence: 0.9,
        reason: "", sources: [], visual_context: "human-visible", decision: "remove" }],
    }));
    await writeFile(requestPath, requestBytes);
    const result = await readReviewedRequest(dataDir, {
      reviewRequestPath: requestPath, reviewRequestSha256: createHash("sha256").update(requestBytes).digest("hex"),
      projectId: "project-a", draftId: "draft-a", expectedRevision: 4, sourceMediaId: "media-1",
      analysisVersion: "word-timecodes-v6-visual-context-speech-only",
    });
    assert.equal(result.editableSegments[0].visualContext, "human-visible");
    assert.equal(result.editableSegments[0].review, "remove");
    await assert.rejects(readReviewedRequest(dataDir, {
      reviewRequestPath: requestPath, reviewRequestSha256: createHash("sha256").update(requestBytes).digest("hex"),
      projectId: "project-a", draftId: "draft-a", expectedRevision: 5, sourceMediaId: "media-1",
      analysisVersion: "word-timecodes-v6-visual-context-speech-only",
    }), /ne correspond plus/);
  } finally {
    await rm(dataDir, { recursive: true, force: true });
  }
});

test("speech preflight retains the selected media identity needed by source verification", () => {
  assert.deepEqual(speechAnalysisSource({
    mediaId: "video-1",
    fileName: "source.mp4",
    path: "C:/CapCut/source.mp4",
    duration: 12,
  }), {
    mediaId: "video-1",
    fileName: "source.mp4",
    path: "C:/CapCut/source.mp4",
  });
  assert.equal(speechAnalysisSource({ fileName: "missing-id.mp4" }), null);
});

test("speech source, frame preview, preflight, analysis and copy separation commands are registered with resource leases", () => {
  const base = { projectId: "project-a", draftId: "draft-a", projectTitle: "Projet A" };
  const inspect = getAgentScript("speech.sources");
  const preview = getAgentScript("speech.preview-frame");
  const preflight = getAgentScript("speech.preflight");
  const analyze = getAgentScript("speech.analyze");
  const separateCopy = getAgentScript("speech.separate-copy");
  assert.ok(inspect && preview && preflight && analyze && separateCopy);
  assert.deepEqual(validateAgentScriptInputs(inspect, base), base);
  const previewInputs = { ...base, sourceMediaId: "video-1", timestampSeconds: "12.375" };
  assert.deepEqual(validateAgentScriptInputs(preview, previewInputs), previewInputs);
  assert.equal(preview.risk, "read");
  assert.equal(preview.resources.memoryMiB, 512);
  assert.equal(preview.resources.cpuThreads, 1);
  assert.ok(preview.resources.locks.includes("heavy-render"));
  const analysisInputs = {
    ...base,
    sourceMediaId: "video-1",
    sensitivity: "normal",
    keepAmbiguous: "true",
    mergeShortGaps: "true",
  };
  assert.deepEqual(validateAgentScriptInputs(analyze, analysisInputs), analysisInputs);
  assert.equal(analyze.desktopApprovalOnly, true);
  assert.equal(analyze.resources.memoryMiB, 6144);
  assert.ok(analyze.resources.locks.includes("heavy-render"));
  assert.ok(analyze.resources.locks.includes("capcut-write"));
  const separationInputs = {
    ...base, sourceMediaId: "video-1", reviewRequestPath: "C:/Desktop/requests/speech/review.json", reviewRequestSha256: "a".repeat(64),
  };
  assert.deepEqual(validateAgentScriptInputs(separateCopy, separationInputs), separationInputs);
  assert.equal(separateCopy.desktopApprovalOnly, true);
  assert.equal(separateCopy.resources.memoryMiB, 512);
  assert.equal(separateCopy.resources.cpuThreads, 1);
  assert.ok(separateCopy.resources.locks.includes("capcut-write"));
});

test("speech source catalog contains only addressable video materials", () => {
  const sources = speechVideoSources([
    { mediaId: "video-1", fileName: "source.mp4", duration: 12, width: 1080, height: 1920 },
    { mediaId: "audio-1", fileName: "voice.wav", duration: 12 },
    { mediaId: "empty-1", fileName: "empty.mov", duration: 0 },
    { fileName: "missing-id.mp4", duration: 5 },
  ]);
  assert.deepEqual(sources.map((source) => source.mediaId), ["video-1"]);
  assert.equal(sources[0].duration, 12);
});

test("speech runner enforces an active exact-titled native CapCut link", async () => {
  await withDesktopDatabase(async (dataDir) => {
    assert.deepEqual(verifyDesktopLinkAt(dataDir, { projectId: "project-a", draftId: "draft-a", projectTitle: "Projet A" }), {
      projectId: "project-a", projectTitle: "Projet A", draftId: "draft-a", expectedRevision: 4,
    });
    assert.throws(() => verifyDesktopLinkAt(dataDir, { projectId: "project-a", draftId: "other-draft", projectTitle: "Projet A" }), /liaison CapCut/);
    assert.throws(() => verifyDesktopLinkAt(dataDir, { projectId: "project-a", draftId: "draft-a", projectTitle: "Projet A similaire" }), /titre .*exactement/);
  });
});
