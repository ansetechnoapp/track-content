import assert from "node:assert/strict";
import { mkdtemp, mkdir, readFile, rm, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { DatabaseSync } from "node:sqlite";

test("Desktop visual mirror appends an idempotent overlay track to the exact linked draft", { timeout: 60_000 }, async (t) => {
  const root = await mkdtemp(path.join(os.tmpdir(), "track-content-visual-append-"));
  t.after(() => rm(root, { recursive: true, force: true }));
  const previousEnv = Object.fromEntries(["LOCALAPPDATA", "APPDATA", "TRACK_CONTENT_DESKTOP_DATA_DIR", "TRACK_AGENT_ARTIFACT_PROJECT_ID"].map((key) => [key, process.env[key]]));
  const local = path.join(root, "AppData", "Local");
  const dataRoot = path.join(local, "TrackContent", "Desktop");
  const projectPath = path.join(local, "CapCut", "User Data", "Projects", "com.lveditor.draft", "draft-synthetic");
  const mediaPath = path.join(root, "reuse.mp4");
  const timelinePath = path.join(projectPath, "draft_content.json");
  const mirrorPath = path.join(projectPath, "template-2.tmp");
  const infoPath = path.join(projectPath, "draft_info.json");
  try {
    process.env.LOCALAPPDATA = local;
    process.env.APPDATA = "";
    process.env.TRACK_CONTENT_DESKTOP_DATA_DIR = dataRoot;
    delete process.env.TRACK_AGENT_ARTIFACT_PROJECT_ID;
    await mkdir(projectPath, { recursive: true });
    await mkdir(dataRoot, { recursive: true });
    await writeFile(mediaPath, "synthetic video placeholder");
    const original = {
      id: "draft-synthetic", name: "Projet synthétique", duration: 4_000_000, fps: 30,
      canvas_config: { width: 1080, height: 1920 },
      materials: { videos: [{ id: "source-material", material_name: "reuse.mp4", path: mediaPath, duration: 4_000_000, width: 1080, height: 1920 }] },
      tracks: [{ id: "track-source", type: "video", name: "Piste originale", render_index: 0, segments: [
        { id: "segment-source", material_id: "source-material", source_timerange: { start: 0, duration: 2_000_000 }, target_timerange: { start: 1_000_000, duration: 2_000_000 }, visible: true, clip: { flip: { horizontal: false, vertical: false }, transform: { x: 0, y: 0 } } },
      ] }],
    };
    const originalText = `${JSON.stringify(original, null, 2)}\n`;
    await Promise.all([
      writeFile(timelinePath, originalText),
      writeFile(mirrorPath, originalText),
      writeFile(infoPath, originalText),
      writeFile(path.join(projectPath, "draft_meta_info.json"), `${JSON.stringify({ draft_id: "draft-synthetic", draft_name: "Projet synthétique", tm_duration: 4_000_000 }, null, 2)}\n`),
    ]);
    const database = new DatabaseSync(path.join(dataRoot, "track-content.db"));
    database.exec(`
      CREATE TABLE projects(project_id TEXT PRIMARY KEY, title TEXT NOT NULL, archived_at_ms INTEGER);
      CREATE TABLE capcut_links(project_id TEXT PRIMARY KEY, draft_id TEXT UNIQUE, studio_title TEXT, capcut_title TEXT);
      INSERT INTO projects VALUES('project-a', 'Projet synthétique', NULL);
      INSERT INTO capcut_links VALUES('project-a', 'draft-synthetic', 'Projet synthétique', 'Projet synthétique');
    `);
    database.close();

    const runner = await import(`../tools/capcut-visual-variation-native-runner.mjs?synthetic=${Date.now()}`);
    const service = await import(`../tools/capcut-visual-variation-service.mjs?synthetic=${Date.now()}`);
    const report = await service.inspectVisualVariationProject("draft-synthetic");
    const media = report.media.find((item) => item.occurrenceCount > 0);
    assert.ok(media, "La source synthétique doit être visible dans le brouillon.");
    const args = (desiredHorizontal) => [
      "--action", "mirror", "--project-id", "project-a", "--draft-id", "draft-synthetic", "--project-title", "Projet synthétique",
      "--media-ids", JSON.stringify([media.mediaId]), "--desired-horizontal", String(desiredHorizontal), "--target-action", "mirror",
    ];

    const first = await runner.runVisualVariation(args(true), process.env);
    assert.equal(first.result.safeAppend, true);
    assert.equal(first.result.target.draftId, "draft-synthetic");
    assert.equal(first.result.audit.sameDraft, true);
    assert.equal(first.result.audit.existingTracksPreserved, true);
    assert.equal(first.result.audit.timelinesInSync, true);
    assert.equal(first.result.audit.appendedTrackVerified, true);
    assert.ok(first.result.mirror.trackName.startsWith("Track Content · Variation miroir · "));

    const firstTimeline = JSON.parse(await readFile(timelinePath, "utf8"));
    assert.deepEqual(firstTimeline.tracks[0], original.tracks[0]);
    assert.equal(firstTimeline.tracks.length, 2);
    assert.equal(firstTimeline.tracks[1].segments.length, 1);
    assert.equal(firstTimeline.tracks[1].segments[0].clip.flip.horizontal, true);
    assert.equal(firstTimeline.tracks[1].segments[0].target_timerange.start, 1_000_000);
    assert.equal(new Set(await Promise.all([timelinePath, mirrorPath, infoPath].map(async (file) => (await readFile(file)).toString("hex")))).size, 1);

    let revokedAuthorizationChecks = 0;
    await assert.rejects(service.applyHorizontalMirror({
      projectId: "project-a", draftId: "draft-synthetic", title: "Projet synthétique", contentOrigin: "mixed",
      reusedMediaIds: [media.mediaId], desiredHorizontal: false, targetMode: "append-current", dataRoot,
      appendAuthorization: () => { revokedAuthorizationChecks += 1; if (revokedAuthorizationChecks === 2) throw new Error("synthetic append authorization revoked"); },
    }), /synthetic append authorization revoked/u);
    assert.equal(revokedAuthorizationChecks, 2);
    assert.equal(JSON.parse(await readFile(timelinePath, "utf8")).tracks.length, 2, "l’autorisation révoquée doit restaurer la transaction");

    const repeated = await runner.runVisualVariation(args(true), process.env);
    assert.equal(repeated.result.alreadyApplied, true);
    assert.equal(JSON.parse(await readFile(timelinePath, "utf8")).tracks.length, 2);

    const reset = await runner.runVisualVariation(args(false), process.env);
    assert.equal(reset.result.safeAppend, true);
    assert.equal(reset.result.alreadyApplied, false);
    const resetTimeline = JSON.parse(await readFile(timelinePath, "utf8"));
    assert.equal(resetTimeline.tracks.length, 3);
    assert.deepEqual(resetTimeline.tracks[0], original.tracks[0]);
    assert.equal(resetTimeline.tracks[1].segments[0].clip.flip.horizontal, true);
    assert.equal(resetTimeline.tracks[2].segments[0].clip.flip.horizontal, false);

    const repeatedReset = await runner.runVisualVariation(args(false), process.env);
    assert.equal(repeatedReset.result.alreadyApplied, true);
    assert.equal(JSON.parse(await readFile(timelinePath, "utf8")).tracks.length, 3);
    const check = new DatabaseSync(path.join(dataRoot, "track-content.db"), { readOnly: true });
    assert.equal(check.prepare("SELECT draft_id FROM capcut_links WHERE project_id='project-a'").get().draft_id, "draft-synthetic");
    check.close();
    assert.ok(first.artifacts[0].storageRef.startsWith(dataRoot));
  } finally {
    for (const [key, value] of Object.entries(previousEnv)) {
      if (value === undefined) delete process.env[key]; else process.env[key] = value;
    }
  }
});
