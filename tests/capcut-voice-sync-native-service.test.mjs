import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { DatabaseSync } from "node:sqlite";
import { spawnSync } from "node:child_process";
import { mkdtemp, mkdir, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";
import ffmpegStatic from "ffmpeg-static";
import { applyDesktopVoiceSync, buildDesktopVoiceSyncPlan, normalizeDesktopVoiceSyncRequest } from "../tools/capcut-voice-sync-native-service.mjs";
import { withResourceLease } from "../tools/resource-scheduler.mjs";

const resources = { profile: "light", memoryMiB: 512, cpuThreads: 1, locks: ["capcut-write"] };
const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");

function ffmpeg(args) {
  const result = spawnSync(ffmpegStatic, args, { encoding: "utf8", windowsHide: true, timeout: 30_000, maxBuffer: 1024 * 1024 });
  if (result.error || result.status !== 0) throw new Error((result.stderr || result.error?.message || "FFmpeg failed").trim());
  return `${result.stderr || ""}\n${result.stdout || ""}`;
}

function database(root, projectId, title, draftId, audio, report) {
  const file = path.join(root, "track-content.db");
  const db = new DatabaseSync(file);
  db.exec(`
    CREATE TABLE projects(project_id TEXT PRIMARY KEY,title TEXT NOT NULL,current_revision INTEGER NOT NULL,archived_at_ms INTEGER);
    CREATE TABLE capcut_links(project_id TEXT PRIMARY KEY,draft_id TEXT UNIQUE,studio_title TEXT,capcut_title TEXT);
    CREATE TABLE artifacts(artifact_id TEXT PRIMARY KEY,project_id TEXT,tool_id TEXT,kind TEXT,name TEXT,mime_type TEXT,storage_ref TEXT,sha256 TEXT,metadata_json TEXT);
  `);
  db.prepare("INSERT INTO projects VALUES(?,?,?,NULL)").run(projectId, title, 4);
  db.prepare("INSERT INTO capcut_links VALUES(?,?,?,?)").run(projectId, draftId, title, title);
  const artifact = db.prepare("INSERT INTO artifacts VALUES(?,?,?,?,?,?,?,?,?)");
  artifact.run("audio-artifact-01", projectId, "voice", "audio", "Narration", "audio/mpeg", audio.path, audio.sha256, JSON.stringify({ requestId: "tts-request-01" }));
  artifact.run("report-artifact-01", projectId, "voice", "report", "Rapport Edge TTS", "application/json", report.path, report.sha256, JSON.stringify({ requestId: "tts-request-01" }));
  db.close();
}

async function makeFixture(t, operationId = "voice-sync-test-12345678") {
  const temp = await mkdtemp(path.join(tmpdir(), "track-content-voice-sync-native-"));
  t.after(async () => rm(temp, { recursive: true, force: true }));
  const dataRoot = path.join(temp, "Desktop");
  const capcutRoot = path.join(temp, "CapCut", "Projects");
  const projectId = "project-voice-native-01";
  const draftId = "draft-voice-native-01";
  const title = "Projet voix temporaire";
  const projectKey = sha256(Buffer.from(projectId, "utf8")).slice(0, 24);
  const artifactDir = path.join(dataRoot, "artifacts", "voice", projectKey, "tts-tts-request-01");
  const projectPath = path.join(capcutRoot, "draft-voice-native-01");
  await Promise.all([mkdir(artifactDir, { recursive: true }), mkdir(projectPath, { recursive: true })]);

  const audioPath = path.join(artifactDir, "narration.mp3");
  const audioOutput = ffmpeg(["-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=48000", "-t", "1", "-c:a", "libmp3lame", "-q:a", "9", "-y", audioPath]);
  const duration = Number(audioOutput.match(/time=(\d{2}:\d{2}:\d{2}\.\d+)/)?.[1]?.split(":").reduce((total, part) => total * 60 + Number(part), 0)) || 1;
  const audioBytes = await readFile(audioPath);
  const durationSeconds = Math.max(0.95, duration);
  const durationUs = Math.round(durationSeconds * 1_000_000);
  const report = {
    format: "track-content-voice-tts-report-v1",
    schemaVersion: 1,
    projectId,
    requestId: "tts-request-01",
    engine: "edge-tts",
    textAudit: { wordCount: 2 },
    audioAudit: { byteCount: audioBytes.length, durationSeconds, sha256: sha256(audioBytes) },
    wordCues: [
      { index: 0, text: "Bonjour", startUs: 50_000, durationUs: 250_000 },
      { index: 1, text: "monde", startUs: 450_000, durationUs: 300_000 },
    ],
  };
  const reportPath = path.join(artifactDir, "rapport.json");
  await writeFile(reportPath, JSON.stringify(report));

  const originalTimeline = {
    id: draftId,
    name: title,
    duration: 5_000_000,
    tracks: [{ id: "track-existing", type: "video", name: "Piste vidéo existante", segments: [{ id: "segment-existing", material_id: "video-existing", target_timerange: { start: 0, duration: 3_000_000 } }] }],
    materials: { videos: [{ id: "video-existing", path: "C:/media/existing.mp4" }], audios: [], texts: [] },
  };
  const timelineBytes = Buffer.from(`${JSON.stringify(originalTimeline)}\n`, "utf8");
  await writeFile(path.join(projectPath, "draft_content.json"), timelineBytes);
  await writeFile(path.join(projectPath, "template-2.tmp"), timelineBytes);
  const draftMeta = { draft_id: draftId, draft_name: title, tm_duration: 5_000_000, draft_timeline_materials_size_: audioBytes.length, draft_materials: [{ type: 0, value: [] }] };
  await writeFile(path.join(projectPath, "draft_meta_info.json"), JSON.stringify(draftMeta));
  const rootMeta = { all_draft_store: [{ draft_fold_path: projectPath.replaceAll("\\", "/"), draft_name: title, draft_id: draftId, tm_duration: 5_000_000, draft_timeline_materials_size_: audioBytes.length }] };
  await writeFile(path.join(capcutRoot, "root_meta_info.json"), JSON.stringify(rootMeta));

  const audio = { path: audioPath, sha256: sha256(audioBytes) };
  const reportBytes = Buffer.from(JSON.stringify(report));
  const reportArtifact = { path: reportPath, sha256: sha256(reportBytes) };
  database(dataRoot, projectId, title, draftId, audio, reportArtifact);
  const request = {
    schema_version: 1,
    project_id: projectId,
    draft_id: draftId,
    project_title: title,
    expected_revision: 4,
    audio_artifact_id: "audio-artifact-01",
    report_artifact_id: "report-artifact-01",
    offset_seconds: 0.25,
    operation_id: operationId,
  };
  const dependencies = { dataRoot, capcutRoots: [capcutRoot], capcutOpen: () => false, ffmpegPath: ffmpegStatic };
  const originals = new Map();
  for (const name of ["draft_content.json", "template-2.tmp", "draft_meta_info.json"]) {
    originals.set(path.join(projectPath, name), await readFile(path.join(projectPath, name)));
  }
  originals.set(path.join(capcutRoot, "root_meta_info.json"), await readFile(path.join(capcutRoot, "root_meta_info.json")));
  return { dataRoot, capcutRoot, projectPath, projectId, draftId, title, request, dependencies, originals };
}

async function applyUnderScheduler(fixture, plan, dependencies = fixture.dependencies) {
  return withResourceLease(resources, async () => {
    const previousLease = process.env.TRACK_CONTENT_RESOURCE_LEASE;
    process.env.TRACK_CONTENT_RESOURCE_LEASE = JSON.stringify({ id: "test-capcut-write", resources });
    try { return await applyDesktopVoiceSync(fixture.request, plan.fingerprint, { ...dependencies, lease: resources }); }
    finally {
      if (previousLease === undefined) delete process.env.TRACK_CONTENT_RESOURCE_LEASE;
      else process.env.TRACK_CONTENT_RESOURCE_LEASE = previousLease;
    }
  }, { waitTimeoutMs: 120_000 });
}

test("Desktop voice sync uses a strict versioned request and exact offset in its plan", () => {
  const request = {
    schema_version: 1, project_id: "project-a", draft_id: "draft-a", project_title: "Projet A", expected_revision: 1,
    audio_artifact_id: "audio-a", report_artifact_id: "report-a", offset_seconds: 1.234567, operation_id: "voice-sync-12345678",
  };
  assert.equal(normalizeDesktopVoiceSyncRequest(request).offsetUs, 1_234_567);
  assert.throws(() => normalizeDesktopVoiceSyncRequest({ ...request, extra: true }), /champ inconnu/);
  assert.throws(() => normalizeDesktopVoiceSyncRequest({ ...request, offset_seconds: -1 }), /offset_seconds/);
});

test("preflight refuses a changed Desktop revision before writing the CapCut copy", async (t) => {
  const fixture = await makeFixture(t);
  const db = new DatabaseSync(path.join(fixture.dataRoot, "track-content.db"));
  db.prepare("UPDATE projects SET current_revision=5 WHERE project_id=?").run(fixture.projectId);
  db.close();
  await assert.rejects(() => buildDesktopVoiceSyncPlan(fixture.request, fixture.dependencies), /révision Desktop a changé/);
  for (const [file, before] of fixture.originals) assert.deepEqual(await readFile(file), before);
});

test("Desktop appends an audited voice track to the linked CapCut copy and retries from its receipt", async (t) => {
  const fixture = await makeFixture(t);
  const plan = await buildDesktopVoiceSyncPlan(fixture.request, fixture.dependencies);
  assert.equal(plan.ready, true);
  assert.equal(plan.offsetSeconds, 0.25);
  const receipt = await applyUnderScheduler(fixture, plan);
  assert.equal(receipt.status, "completed");
  assert.equal(receipt.changedCurrentDraft, true);
  assert.equal(receipt.preservedExistingTracks, true);
  assert.equal(receipt.cueCount, 2);
  assert.equal(receipt.timelineAudit.ok, true);
  const timeline = JSON.parse(await readFile(path.join(fixture.projectPath, "draft_content.json"), "utf8"));
  assert.equal(timeline.tracks.length, 3);
  assert.equal(timeline.tracks[0].id, "track-existing");
  assert.equal(timeline.tracks.some((track) => track.name === receipt.textTrackName), true);
  assert.equal(timeline.tracks.some((track) => track.name === receipt.audioTrackName), true);
  assert.deepEqual(JSON.parse(await readFile(path.join(fixture.projectPath, "draft_content.json"), "utf8")), JSON.parse(await readFile(path.join(fixture.projectPath, "template-2.tmp"), "utf8")));
  const backupManifest = JSON.parse(await readFile(path.join(receipt.backup.path, "backup-manifest.json"), "utf8"));
  assert.equal(backupManifest.sourceFingerprint, receipt.sourceFingerprint);
  assert.equal(backupManifest.files.length, 4);
  for (const entry of backupManifest.files) assert.equal(sha256(await readFile(path.join(receipt.backup.path, entry.backupName))), entry.sha256);
  const artifact = receipt.artifacts[0];
  assert.equal(sha256(await readFile(artifact.storageRef)), artifact.sha256);
  const repeated = await applyUnderScheduler(fixture, plan);
  assert.equal(repeated.operationId, receipt.operationId);
  assert.equal((await readdir(path.join(fixture.projectPath, "Track Content", "Voice Sync"))).length, 1);
});

test("Desktop voice sync restores every CapCut mirror after a failure following timeline writes", async (t) => {
  const fixture = await makeFixture(t, "voice-sync-rollback-12345678");
  const plan = await buildDesktopVoiceSyncPlan(fixture.request, fixture.dependencies);
  await assert.rejects(() => applyUnderScheduler(fixture, plan, {
    ...fixture.dependencies,
    afterTimelineWrite: () => { throw new Error("injected test failure after mirror persistence"); },
  }), /restaurés depuis/);
  for (const [file, before] of fixture.originals) assert.deepEqual(await readFile(file), before);
  assert.equal(await readFile(path.join(fixture.projectPath, "Track Content", "Voice Sync", fixture.request.operation_id, "narration.wav")).then(() => true, () => false), false);
  const backupRoot = path.join(fixture.dataRoot, "capcut", "voice-sync-backups", sha256(Buffer.from(fixture.projectId, "utf8")).slice(0, 24));
  assert.equal((await readdir(backupRoot)).includes(fixture.request.operation_id), true);
});

test("cancelling after the timeline write restores the linked draft and removes staged audio", async (t) => {
  const fixture = await makeFixture(t, "voice-sync-cancel-12345678");
  const plan = await buildDesktopVoiceSyncPlan(fixture.request, fixture.dependencies);
  const cancellationMarker = path.join(path.dirname(fixture.dataRoot), "cancel-voice-sync");
  const previousMarker = process.env.TRACK_AGENT_CANCEL_FILE;
  process.env.TRACK_AGENT_CANCEL_FILE = cancellationMarker;
  t.after(() => {
    if (previousMarker === undefined) delete process.env.TRACK_AGENT_CANCEL_FILE;
    else process.env.TRACK_AGENT_CANCEL_FILE = previousMarker;
  });
  await assert.rejects(() => applyUnderScheduler(fixture, plan, {
    ...fixture.dependencies,
    afterTimelineWrite: async () => {
      await writeFile(cancellationMarker, "cancel");
      await new Promise((resolve) => setTimeout(resolve, 150));
    },
  }), /Annulation demandée/);
  for (const [file, before] of fixture.originals) assert.deepEqual(await readFile(file), before);
  assert.equal(await readFile(path.join(fixture.projectPath, "Track Content", "Voice Sync", fixture.request.operation_id, "narration.wav")).then(() => true, () => false), false);
  const backupRoot = path.join(fixture.dataRoot, "capcut", "voice-sync-backups", sha256(Buffer.from(fixture.projectId, "utf8")).slice(0, 24));
  assert.equal((await readdir(backupRoot)).includes(fixture.request.operation_id), true);
});
