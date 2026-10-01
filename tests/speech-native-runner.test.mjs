import assert from "node:assert/strict";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { DatabaseSync } from "node:sqlite";
import test from "node:test";
import { parseArgs, speechAnalysisSource, speechVideoSources, verifyDesktopLinkAt } from "../tools/speech-native-runner.mjs";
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

test("speech source, preflight and analysis commands are registered with a Desktop approval and shared render lease", () => {
  const base = { projectId: "project-a", draftId: "draft-a", projectTitle: "Projet A" };
  const inspect = getAgentScript("speech.sources");
  const preflight = getAgentScript("speech.preflight");
  const analyze = getAgentScript("speech.analyze");
  assert.ok(inspect && preflight && analyze);
  assert.deepEqual(validateAgentScriptInputs(inspect, base), base);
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
