import assert from "node:assert/strict";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { DatabaseSync } from "node:sqlite";
import { runLocalCommand } from "../../../tools/local-process.mjs";

const packageRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../..");
const installRoot = process.env.TRACK_CONTENT_TEST_PACKAGE_ROOT || packageRoot;
const dataRoot = process.env.TRACK_CONTENT_DESKTOP_DATA_DIR;
const localAppData = process.env.LOCALAPPDATA;
const projectId = "package-smoke";
const projectTitle = "Package smoke test";
const draftId = "PACKAGE-SMOKE-DRAFT";
const draftDirectory = path.join(localAppData, "CapCut", "User Data", "Projects", "com.lveditor.draft", "package-smoke-draft");
const timelinePath = path.join(draftDirectory, "draft_content.json");
const mirrorPath = path.join(draftDirectory, "template-2.tmp");
const ffmpeg = process.env.TRACK_CONTENT_DESKTOP_FFMPEG_PATH;

assert.ok(dataRoot && localAppData && ffmpeg, "Les chemins isolés Desktop, CapCut et FFmpeg doivent être définis par le smoke PowerShell.");
const status = await runLocalCommand(ffmpeg, ["-hide_banner", "-encoders"], {
  timeoutMs: 10_000,
  maxStdoutBytes: 100_000,
  maxStderrBytes: 30_000,
  resources: { profile: "light", memoryMiB: 128, cpuThreads: 1, locks: [] },
});
assert.equal(status.code, 0, status.stderr);
const encoderText = `${status.stdout}\n${status.stderr}`;
const encoder = /\blibx264\b/.test(encoderText) ? "libx264"
  : /\blibopenh264\b/.test(encoderText) ? "libopenh264"
    : /\bmpeg4\b/.test(encoderText) ? "mpeg4" : "h264_mf";
process.env.FFMPEG_BIN = ffmpeg;
const fixtureDirectory = await mkdtemp(path.join(os.tmpdir(), "track-content-package-capcut-"));
try {
  const sources = [path.join(fixtureDirectory, "package-smoke-0.mp4"), path.join(fixtureDirectory, "package-smoke-1.mp4")];
  const generated = await runLocalCommand(ffmpeg, [
    "-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "color=c=blue:s=320x180:r=30:d=2",
    "-an", "-c:v", encoder, "-threads", "1", "-pix_fmt", "yuv420p", "-y", sources[0],
  ], { timeoutMs: 30_000, resources: { profile: "render", memoryMiB: 512, cpuThreads: 1, locks: ["heavy-render"] } });
  assert.equal(generated.code, 0, generated.stderr);
  await writeFile(sources[1], await readFile(sources[0]));

  const initial = JSON.parse(await readFile(timelinePath, "utf8"));
  initial.materials.videos = sources.map((source, index) => ({
    id: `MEDIA-${index}`, material_name: path.basename(source), path: source, duration: 2_000_000, width: 320, height: 180,
  }));
  const initialText = `${JSON.stringify(initial, null, 2)}\n`;
  await Promise.all([writeFile(timelinePath, initialText), writeFile(mirrorPath, initialText)]);
  const originalTracks = structuredClone(initial.tracks);

  const visualService = await import(pathToFileURL(path.join(installRoot, "tools/capcut-visual-variation-service.mjs")));
  const visualRunner = await import(pathToFileURL(path.join(installRoot, "tools/capcut-visual-variation-native-runner.mjs")));
  const visualReport = await visualService.inspectVisualVariationProject(draftId);
  const visualMedia = visualReport.media.find((media) => media.fileName === path.basename(sources[0]));
  assert.ok(visualMedia?.occurrenceCount, "Le projet synthétique doit exposer la première source à Variation visuelle.");
  const visualResult = await visualRunner.runVisualVariation([
    "--action", "mirror", "--project-id", projectId, "--draft-id", draftId, "--project-title", projectTitle,
    "--media-ids", JSON.stringify([visualMedia.mediaId]), "--desired-horizontal", "true", "--target-action", "mirror",
  ], process.env);
  assert.equal(visualResult.result.safeAppend, true);
  assert.equal(visualResult.result.target.draftId, draftId);
  assert.equal(visualResult.result.audit.existingTracksPreserved, true);
  assert.equal(visualResult.result.audit.timelinesInSync, true);

  const frameService = await import(pathToFileURL(path.join(installRoot, "tools/capcut-frame-animation-service.mjs")));
  const frameRunner = await import(pathToFileURL(path.join(installRoot, "tools/capcut-frame-animation-native-runner.mjs")));
  const frameReport = await frameService.inspectFrameAnimationProject(draftId);
  const frameMedia = frameReport.media.find((media) => media.fileName === path.basename(sources[1]) && media.occurrenceCount > 0);
  assert.ok(frameMedia && frameMedia.blockers.length === 0, "La seconde source synthétique doit être décodable et visible.");
  const contextArgs = ["--project-id", projectId, "--draft-id", draftId, "--project-title", projectTitle,
    "--media-ids", JSON.stringify([frameMedia.mediaId]), "--capture-density", "manual", "--capture-count", "30",
    "--duration", "1", "--template-json", JSON.stringify({ layout: "flipbook", order: "chronological", motion: "none", transition: "cut" })];
  const capture = await frameRunner.runFrameAnimation(["--action", "capture", ...contextArgs], process.env);
  assert.equal(capture.status, "ready");
  assert.equal(capture.captures.length, 30);
  const render = await frameRunner.runFrameAnimation([
    "--action", "render", ...contextArgs, "--session-id", capture.sessionId, "--output-title", "Package smoke captures",
  ], process.env);
  assert.equal(render.status, "completed");
  assert.equal(render.outputs.length, 1);
  const database = new DatabaseSync(path.join(dataRoot, "track-content.db"), { readOnly: true });
  const link = database.prepare(`SELECT p.title, l.draft_id, l.studio_title, l.capcut_title
    FROM projects p JOIN capcut_links l ON l.project_id=p.project_id WHERE p.project_id=?`).get(projectId);
  database.close();
  assert.equal(link.title, projectTitle);
  assert.equal(link.draft_id, draftId);
  assert.equal(link.studio_title, projectTitle);
  assert.equal(link.capcut_title, projectTitle);
  const inserted = await frameRunner.runFrameAnimation([
    "--action", "insert", ...contextArgs, "--render-id", render.renderId, "--output-title", "Package smoke captures",
    "--target-action", "insert",
  ], process.env);
  assert.equal(inserted.status, "completed");
  assert.equal(inserted.result.safeAppend, true);
  assert.equal(inserted.result.target.draftId, draftId);
  assert.equal(inserted.result.target.name, projectTitle);
  assert.equal(inserted.result.audit.sameDraft, true);
  assert.equal(inserted.result.audit.existingTracksPreserved, true);
  assert.equal(inserted.result.audit.appendedTrack, "Package smoke captures");
  assert.equal(inserted.result.audit.mirrorsInSync, true);
  assert.ok(inserted.artifacts.length > 0, "Le runner empaqueté doit conserver le reçu de résultat.");
  assert.deepEqual(JSON.parse(await readFile(timelinePath, "utf8")).tracks.slice(0, originalTracks.length), originalTracks);
  const timeline = JSON.parse(await readFile(timelinePath, "utf8"));
  assert.equal(timeline.tracks.at(-1).name, "Package smoke captures");
  const frameTrack = timeline.tracks.at(-1);
  const frameMaterial = timeline.materials.videos.find((material) => material.id === frameTrack.segments[0].material_id);
  assert.ok(frameMaterial?.path.startsWith(path.join(draftDirectory, "track-content-frame-animation")));
  assert.ok((await readFile(frameMaterial.path)).length > 0, "Le média final doit être copié dans le brouillon temporaire.");
  assert.equal(timeline.tracks.filter((track) => String(track.name || "").startsWith("Track Content · Variation miroir · ")).length, 1);
  assert.equal((await readFile(timelinePath)).toString("hex"), (await readFile(mirrorPath)).toString("hex"));
  const finalLinkDb = new DatabaseSync(path.join(dataRoot, "track-content.db"), { readOnly: true });
  assert.equal(finalLinkDb.prepare("SELECT draft_id FROM capcut_links WHERE project_id=?").get(projectId).draft_id, draftId);
  finalLinkDb.close();
  process.stdout.write("Paquet CapCut validé : miroir et animation des captures ajoutés comme nouvelles pistes du draft lié; pistes antérieures, draftId et miroirs vérifiés.\n");
} finally {
  await rm(fixtureDirectory, { recursive: true, force: true });
}
