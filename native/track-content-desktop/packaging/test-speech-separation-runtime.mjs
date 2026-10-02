import assert from "node:assert/strict";
import { createHash, randomUUID } from "node:crypto";
import { access, copyFile, mkdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { DatabaseSync } from "node:sqlite";
import { fileURLToPath, pathToFileURL } from "node:url";
import { runLocalCommand } from "../../../tools/local-process.mjs";

// This harness may only run against the temporary profile seeded by the
// package smoke. It never discovers or operates on the real user's drafts.
const installRoot = process.env.TRACK_CONTENT_TEST_PACKAGE_ROOT || path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../..");
const dataRoot = path.resolve(process.env.TRACK_CONTENT_DESKTOP_DATA_DIR || ".");
const localAppData = path.resolve(process.env.LOCALAPPDATA || ".");
assert.match(localAppData, /track-content-runtime-package-test-[a-f0-9]+[\\/]LocalAppData$/i);
assert.equal(dataRoot, path.join(localAppData, "TrackContent", "Desktop"));
const ffmpeg = process.env.TRACK_CONTENT_DESKTOP_FFMPEG_PATH;
assert.ok(ffmpeg);
process.env.FFMPEG_BIN = ffmpeg;
const draftId = "PACKAGE-SMOKE-DRAFT";
const projectId = "package-smoke";
const title = "Package smoke test";
const sourceDirectory = path.join(localAppData, "CapCut", "User Data", "Projects", "com.lveditor.draft", "package-smoke-draft");
const sourceTimeline = path.join(sourceDirectory, "draft_content.json");
const sourceMirror = path.join(sourceDirectory, "template-2.tmp");
const originals = await Promise.all([readFile(sourceTimeline), readFile(sourceMirror)]);
const resources = { profile: "write", memoryMiB: 512, cpuThreads: 1, locks: ["capcut-write"] };
const runner = path.join(installRoot, "tools", "speech-native-runner.mjs");
const base = ["--project-id", projectId, "--draft-id", draftId, "--project-title", title];
const invoke = (args) => runLocalCommand(process.execPath, ["--disable-warning=ExperimentalWarning", runner, ...args], {
  cwd: installRoot, resources, timeoutMs: 180_000, maxStdoutBytes: 2_000_000, maxStderrBytes: 100_000,
});
const inspected = await invoke(["--action", "inspect", ...base]);
assert.equal(inspected.code, 0, inspected.stderr);
const catalog = JSON.parse(inspected.stdout);
let source;
for (const candidate of catalog.sources) {
  try { await access(candidate.path); source = candidate; } catch { /* media from an earlier fixture may be gone */ }
}
assert.ok(source && source.duration > 0, "La fixture doit exposer un média vidéo disponible dans le catalogue lié.");
const revision = (await import(pathToFileURL(runner))).verifyDesktopLinkAt(dataRoot, { projectId, draftId, projectTitle: title }).expectedRevision;
const caseId = randomUUID();
const sourceCopy = path.join(dataRoot, "artifacts", "speech", "separation-smoke", caseId, "source.mp4");
const requestPath = path.join(dataRoot, "requests", "speech", `smoke-${caseId}.json`);
await mkdir(path.dirname(sourceCopy), { recursive: true });
await mkdir(path.dirname(requestPath), { recursive: true });
await copyFile(source.path, sourceCopy);
const sourceHash = createHash("sha256").update(await readFile(sourceCopy)).digest("hex");
const duration = source.duration;
const request = {
  format: "track-content-speech-review-request-v1", schema_version: 1,
  project_id: projectId, draft_id: draftId, expected_revision: revision,
  source_path: sourceCopy, source_media_id: source.mediaId, source_sha256: sourceHash,
  analysis_version: "word-timecodes-v6-visual-context-speech-only", duration_seconds: duration,
  sensitivity: "normal", keep_ambiguous: true, merge_short_gaps: true,
  segments: [
    { segment_id: "fixture-human", start_seconds: duration * 0.1, end_seconds: duration * 0.2, visual_context: "human-visible" },
    { segment_id: "fixture-non-human", start_seconds: duration * 0.4, end_seconds: duration * 0.6, visual_context: "non-human-visible" },
  ].map((segment) => ({ ...segment, text: "fixture", confidence: 0.99, reason: "synthetic review", sources: ["fixture"], decision: "remove" })),
};
const bytes = Buffer.from(JSON.stringify(request));
await writeFile(requestPath, bytes, { flag: "wx" });
const requestHash = createHash("sha256").update(bytes).digest("hex");
const args = ["--action", "separate-copy", ...base, "--source-media-id", source.mediaId,
  "--review-request-path", requestPath, "--review-request-sha256", requestHash];
const rejected = await invoke([...args.slice(0, -1), "0".repeat(64)]);
assert.notEqual(rejected.code, 0);
assert.match(rejected.stderr, /demande Paroles a changé/);
assert.deepEqual(await readFile(sourceTimeline), originals[0]);
const startedAt = new Date().toISOString();
const completed = await invoke(args);
const completedAt = new Date().toISOString();
assert.equal(completed.code, 0, completed.stderr);
const receipt = JSON.parse(completed.stdout);
assert.equal(receipt.format, "track-content-speech-separation-output-v1");
assert.equal(receipt.state.automationMode, "working-copy");
assert.notEqual(receipt.draftId, draftId);
assert.equal(receipt.copy.title, title);
assert.equal(receipt.categoryCount, 3);
assert.ok(receipt.createdTrackCount >= 3);
const reportBytes = await readFile(receipt.reportPath);
assert.equal(createHash("sha256").update(reportBytes).digest("hex"), receipt.reportSha256);
const report = JSON.parse(reportBytes);
assert.equal(report.sourceTimelineSha256Before, report.sourceTimelineSha256After);
assert.equal(report.applied.existing_tracks_preserved, true);
assert.equal(report.preflight.source.result.preflight.ok, true);
assert.equal(report.preflight.copy.result.preflight.ok, true);
const copied = JSON.parse(await readFile(path.join(receipt.copy.projectPath, "draft_content.json"), "utf8"));
const backup = JSON.parse(await readFile(path.join(receipt.backup, "draft_content.json"), "utf8"));
assert.deepEqual(copied.tracks.slice(0, backup.tracks.length), backup.tracks);
assert.equal(copied.tracks.length - backup.tracks.length, receipt.createdTrackCount);
assert.deepEqual(await readFile(path.join(receipt.copy.projectPath, "template-2.tmp")), await readFile(path.join(receipt.copy.projectPath, "draft_content.json")));
const segmentIds = copied.tracks.flatMap((track) => track.segments || []).map((segment) => segment.id);
assert.equal(new Set(segmentIds).size, segmentIds.length);
assert.deepEqual(await readFile(sourceTimeline), originals[0]);
assert.deepEqual(await readFile(sourceMirror), originals[1]);
const database = new DatabaseSync(path.join(dataRoot, "track-content.db"), { readOnly: true });
try {
  assert.equal(database.prepare("SELECT draft_id FROM capcut_links WHERE project_id=?").get(projectId).draft_id, draftId);
} finally { database.close(); }
// The runner returns a receipt. Only the GUI approval transaction can relink.
await writeFile(path.join(dataRoot, "artifacts", "speech", "separation-smoke", caseId, "validation.json"), JSON.stringify({
  format: "track-content-speech-separation-smoke-v1", startedAt, completedAt,
  receipt, checks: { rejectedChangedRequest: true, sourceTimelineUnchanged: true, copyOriginalTracksPreserved: true,
    uniqueSegmentIds: true, synchronizedMirrors: true, desktopLinkUnchangedByRunner: true, guiApprovalTested: false },
}, null, 2), { flag: "wx" });
console.log("Paquet Paroles validé : séparation sur copie, pistes préservées, empreintes et refus de demande modifiée.");
