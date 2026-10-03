import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdtemp, mkdir, readFile, rm, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { DatabaseSync } from "node:sqlite";
import test from "node:test";

async function importComparisonTool(filename) {
  const packageRoot = process.env.TRACK_CONTENT_TEST_PACKAGE_ROOT;
  const target = packageRoot
    ? pathToFileURL(path.join(packageRoot, "tools", filename)).href
    : new URL(`../tools/${filename}`, import.meta.url).href;
  return import(`${target}?synthetic=${Date.now()}`);
}

test("comparison appends transactionally to the exact synthetic CapCut draft and reuses only linked media", async (t) => {
  const root = await mkdtemp(path.join(os.tmpdir(), "track-content-comparison-append-"));
  t.after(() => rm(root, { recursive: true, force: true }));
  const previousEnv = Object.fromEntries(["LOCALAPPDATA", "APPDATA", "TRACK_CONTENT_DESKTOP_DATA_DIR"].map((key) => [key, process.env[key]]));
  const local = path.join(root, "AppData", "Local");
  const dataRoot = path.join(local, "TrackContent", "Desktop");
  const projectPath = path.join(local, "CapCut", "User Data", "Projects", "com.lveditor.draft", "draft-synthetic");
  const externalSource = path.join(root, "external.mp4");
  const sourceA = path.join(projectPath, "source-a.mp4");
  const sourceB = path.join(projectPath, "source-b.mp4");
  const oldSource = path.join(projectPath, "old-source.mp4");
  const timelinePaths = [
    path.join(projectPath, "draft_content.json"),
    path.join(projectPath, "template-2.tmp"),
    path.join(projectPath, "draft_info.json"),
  ];
  try {
    process.env.LOCALAPPDATA = local;
    process.env.APPDATA = "";
    process.env.TRACK_CONTENT_DESKTOP_DATA_DIR = dataRoot;
    await mkdir(projectPath, { recursive: true });
    await writeFile(sourceA, "synthetic-video-a", "utf8");
    await writeFile(sourceB, "synthetic-video-b", "utf8");
    await writeFile(oldSource, "synthetic-existing-video", "utf8");
    await writeFile(externalSource, "external-video", "utf8");
    const initial = {
      id: "timeline-synthetic",
      name: "Projet synthétique",
      version: 360000,
      duration: 2_000_000,
      fps: 30,
      canvas_config: { width: 1080, height: 1920, ratio: "9:16" },
      tracks: [{ id: "old-track", type: "video", name: "Piste conservée", render_index: 0, segments: [
        { id: "old-segment", material_id: "old-material", target_timerange: { start: 0, duration: 2_000_000 } },
      ] }],
      materials: {
        videos: [
          { id: "material-a", type: "video", path: sourceA, material_name: "source-a.mp4", duration: 8_000_000, width: 576, height: 1024, has_audio: false },
          { id: "material-b", type: "video", path: sourceB, material_name: "source-b.mp4", duration: 8_000_000, width: 576, height: 1024, has_audio: false },
          { id: "old-material", type: "video", path: oldSource, material_name: "old-source.mp4", duration: 8_000_000, width: 576, height: 1024, has_audio: false },
        ],
        audios: [], texts: [], material_animations: [],
      },
    };
    const originalText = `${JSON.stringify(initial, null, 2)}\n`;
    await Promise.all(timelinePaths.map((file) => writeFile(file, originalText, "utf8")));
    await writeFile(path.join(projectPath, "draft_meta_info.json"), JSON.stringify({
      draft_id: "draft-synthetic", draft_name: "Projet synthétique", draft_fold_path: projectPath, tm_duration: 2_000_000,
    }, null, 2));
    await writeFile(path.join(projectPath, "draft_biz_config.json"), JSON.stringify({ track_settings: { "old-track": { height: 99 } }, timeline_settings: {} }, null, 2));
    await writeFile(path.join(projectPath, "draft_settings"), "draft_last_edit_time=1\n", "utf8");

    const { appendComparisonToCurrent } = await importComparisonTool("capcut-comparison-service.mjs");
    const { commitCapcutAppendTransaction } = await importComparisonTool("capcut-append-transaction-service.mjs");
    const comparison = {
      targetDurationSeconds: 4, width: 1080, height: 1920, frameRate: 30,
      sourceA: { sourceId: "asset:source-a", projectId: "project-comparison-append", label: "A", localPath: sourceA, fileName: "source-a.mp4", durationSeconds: 8, sha256: createHash("sha256").update("synthetic-video-a").digest("hex"), mediaRegistryId: "media:source-a" },
      sourceB: { sourceId: "asset:source-b", projectId: "project-comparison-append", label: "B", localPath: sourceB, fileName: "source-b.mp4", durationSeconds: 8, sha256: createHash("sha256").update("synthetic-video-b").digest("hex") },
      audio: { enabled: false }, introMotion: { enabled: false },
      capcutSettings: { width: 720, height: 1280, frameRate: 25, sourceAudioMuted: true, addTextOverlays: false, openAfterCreate: false },
      hook: "Comparaison", reveal: "A puis B", cta: "Choisis.",
      timeline: [
        { id: "a", startSeconds: 0, endSeconds: 2, layout: "source-a-full", sourceAStartSeconds: 0, sourceBStartSeconds: 0, caption: "A" },
        { id: "b", startSeconds: 2, endSeconds: 4, layout: "source-b-full", sourceAStartSeconds: 0, sourceBStartSeconds: 2, caption: "B" },
      ],
    };
    const snapshotsBefore = await Promise.all(timelinePaths.map((file) => readFile(file, "utf8")));
    const capcutStatus = () => ({ open: false, detectable: true });
    const auth = async () => undefined;
    await assert.rejects(
      () => appendComparisonToCurrent({
        comparison: { ...comparison, sourceA: { ...comparison.sourceA, localPath: externalSource, sha256: createHash("sha256").update("external-video").digest("hex") } },
        projectId: "project-comparison-append",
        draftId: "draft-synthetic", projectTitle: "Projet synthétique", dataRoot,
        appendAuthorization: auth, capcutStatus,
      }),
      /n’est pas déjà présente dans le brouillon CapCut lié/,
    );
    assert.deepEqual(await Promise.all(timelinePaths.map((file) => readFile(file, "utf8"))), snapshotsBefore);

    await assert.rejects(
      () => appendComparisonToCurrent({
        comparison: { ...comparison, sourceA: { ...comparison.sourceA, sha256: "0".repeat(64) } },
        projectId: "project-comparison-append",
        draftId: "draft-synthetic", projectTitle: "Projet synthétique", dataRoot,
        appendAuthorization: auth, capcutStatus,
      }),
      /SHA-256 actuel de la source A/,
    );
    assert.deepEqual(await Promise.all(timelinePaths.map((file) => readFile(file, "utf8"))), snapshotsBefore);

    const preflight = await appendComparisonToCurrent({
      comparison, projectId: "project-comparison-append", draftId: "draft-synthetic", projectTitle: "Projet synthétique", dataRoot,
      appendAuthorization: auth, capcutStatus, preflightOnly: true,
    });
    assert.equal(preflight.status, "ready");
    assert.equal(preflight.audit.importedMediaCount, 0);
    assert.equal(preflight.audit.projectSettingsPreserved, true);
    assert.deepEqual(preflight.draftSettings.canvasConfig, initial.canvas_config);
    assert.equal(preflight.draftSettings.fps, initial.fps);
    assert.equal(preflight.sourceBindings.a.sha256, comparison.sourceA.sha256);
    assert.equal(preflight.sourceBindings.a.materialId, "material-a");
    assert.equal(preflight.appliedSettings.canvasAndFrameRate, "preserved");
    assert.equal(preflight.formatIntent.linkedDraftProfileApplied, false);
    assert.deepEqual(preflight.formatIntent.legacyCapCutProfile, { width: 720, height: 1280, frameRate: 25 });
    assert.deepEqual(await Promise.all(timelinePaths.map((file) => readFile(file, "utf8"))), snapshotsBefore);

    const result = await appendComparisonToCurrent({
      comparison, projectId: "project-comparison-append", draftId: "draft-synthetic", projectTitle: "Projet synthétique", dataRoot,
      appendAuthorization: auth, capcutStatus,
    });
    assert.equal(result.safeAppend, true);
    assert.equal(result.audit.sameDraft, true);
    assert.equal(result.audit.existingTracksPreserved, true);
    assert.equal(result.audit.existingVideoMaterialsPreserved, true);
    assert.equal(result.audit.mirrorsInSync, true);
    assert.equal(result.audit.importedMediaCount, 0);
    assert.equal(result.audit.projectSettingsPreserved, true);
    assert.equal(result.inserted.startSeconds, 2);
    assert.equal(result.inserted.durationSeconds, 4);
    const next = JSON.parse(await readFile(timelinePaths[0], "utf8"));
    assert.deepEqual(next.tracks[0], initial.tracks[0]);
    assert.equal(next.tracks.length, 3);
    assert.equal(next.tracks[1].segments[0].target_timerange.start, 2_000_000);
    assert.equal(next.tracks[1].segments[0].material_id, "material-a");
    assert.equal(next.tracks[2].segments[0].target_timerange.start, 4_000_000);
    assert.equal(next.tracks[2].segments[0].material_id, "material-b");
    assert.deepEqual(next.materials.videos, initial.materials.videos);
    assert.equal(next.duration, 6_000_000);
    assert.equal(next.fps, initial.fps);
    assert.deepEqual(next.canvas_config, initial.canvas_config);
    const mirrorTexts = await Promise.all(timelinePaths.map((file) => readFile(file, "utf8")));
    assert.equal(new Set(mirrorTexts).size, 1);
    const biz = JSON.parse(await readFile(path.join(projectPath, "draft_biz_config.json"), "utf8"));
    assert.deepEqual(biz.track_settings["old-track"], { height: 99 });
    assert.ok(next.tracks.slice(1).every((track) => biz.track_settings[track.id]?.height === 85.5));
    await commitCapcutAppendTransaction(dataRoot, result.transaction);

    const projectId = "project-comparison-append";
    const projectKey = createHash("sha256").update(projectId).digest("hex").slice(0, 24);
    const manifestDir = path.join(dataRoot, "artifacts", "comparison", projectKey, "comparison-test");
    const manifestPath = path.join(manifestDir, "manifest.json");
    await mkdir(manifestDir, { recursive: true });
    const manifest = {
      format: "track-content-comparison-plan", schemaVersion: 1, projectId, projectTitle: "Projet synthétique",
      preflight: { ready: true }, comparison,
    };
    const manifestBytes = Buffer.from(`${JSON.stringify(manifest, null, 2)}\n`, "utf8");
    await writeFile(manifestPath, manifestBytes);
    const database = new DatabaseSync(path.join(dataRoot, "track-content.db"));
    database.exec(`
      CREATE TABLE projects (project_id TEXT PRIMARY KEY, title TEXT NOT NULL, current_revision INTEGER NOT NULL, archived_at_ms INTEGER DEFAULT NULL);
      CREATE TABLE capcut_links (project_id TEXT PRIMARY KEY, draft_id TEXT NOT NULL, studio_title TEXT NOT NULL, capcut_title TEXT NOT NULL);
      CREATE TABLE artifacts (artifact_id TEXT PRIMARY KEY, project_id TEXT NOT NULL, tool_id TEXT NOT NULL, name TEXT NOT NULL, mime_type TEXT NOT NULL, storage_ref TEXT NOT NULL, sha256 TEXT NOT NULL, metadata_json TEXT NOT NULL);
      CREATE TABLE project_revisions (project_id TEXT NOT NULL, revision INTEGER NOT NULL, content_json TEXT NOT NULL);
    `);
    database.prepare("INSERT INTO projects (project_id, title, current_revision) VALUES (?, ?, ?)").run(projectId, "Projet synthétique", 1);
    database.prepare("INSERT INTO capcut_links VALUES (?, ?, ?, ?)").run(projectId, "draft-synthetic", "Projet synthétique", "Projet synthétique");
    database.prepare("INSERT INTO artifacts VALUES (?, ?, ?, ?, ?, ?, ?, ?)").run(
      "comparison-manifest", projectId, "comparison", "manifest.json", "application/json", manifestPath,
      createHash("sha256").update(manifestBytes).digest("hex"), JSON.stringify({ expectedRevision: 1 }),
    );
    database.prepare("INSERT INTO project_revisions VALUES (?, ?, ?)").run(projectId, 1, JSON.stringify({ media: [
      { mediaId: "media:source-a", kind: "video", sourceRef: sourceA },
    ] }));
    database.close();
    const { runComparisonAppend } = await importComparisonTool("capcut-comparison-native-runner.mjs");
    const cliArgs = [
      "--action", "preflight", "--project-id", projectId, "--draft-id", "draft-synthetic",
      "--project-title", "Projet synthétique", "--request-path", manifestPath, "--track-title", "COMPARAISON",
    ];
    const beforeRunner = await Promise.all(timelinePaths.map((file) => readFile(file, "utf8")));
    const report = await runComparisonAppend(cliArgs, { LOCALAPPDATA: local, TRACK_CONTENT_DESKTOP_DATA_DIR: dataRoot }, {
      capcutStatus: () => ({ open: false, detectable: true }),
      getResourceSchedulerStatus: async () => ({
        limits: { totalMemoryMiB: 32768, minimumFreeMemoryMiB: 8192, cpuThreads: 4 },
        availableMemoryMiB: 24000,
        active: [],
      }),
    });
    assert.equal(report.status, "ready");
    assert.equal(report.append.audit.importedMediaCount, 0);
    assert.equal(report.append.audit.projectSettingsPreserved, true);
    assert.equal(report.sourceA.capcutMaterialId, "material-a");
    assert.equal(report.currentDraftSettings.fps, initial.fps);
    assert.equal(report.append.inserted.startSeconds, 6);
    assert.equal(report.artifacts.length, 1);
    assert.deepEqual(await Promise.all(timelinePaths.map((file) => readFile(file, "utf8"))), beforeRunner);

    const insertManifest = { ...manifest, comparison: { ...comparison, capcutSettings: { ...comparison.capcutSettings, openAfterCreate: true } } };
    const insertBytes = Buffer.from(`${JSON.stringify(insertManifest, null, 2)}\n`, "utf8");
    await writeFile(manifestPath, insertBytes);
    const insertDb = new DatabaseSync(path.join(dataRoot, "track-content.db"));
    insertDb.prepare("UPDATE artifacts SET sha256=? WHERE artifact_id='comparison-manifest'").run(createHash("sha256").update(insertBytes).digest("hex"));
    insertDb.close();
    const inserted = await runComparisonAppend([
      "--action", "insert", ...cliArgs.slice(2),
    ], { LOCALAPPDATA: local, TRACK_CONTENT_DESKTOP_DATA_DIR: dataRoot }, {
      capcutStatus: () => ({ open: false, detectable: true }),
      openCapcutDraftExact: async ({ draftId, projectTitle }) => {
        assert.equal(draftId, "draft-synthetic");
        assert.equal(projectTitle, "Projet synthétique");
        return { launched: true, executable: "synthetic-capcut.exe" };
      },
      getResourceSchedulerStatus: async () => ({
        limits: { totalMemoryMiB: 32768, minimumFreeMemoryMiB: 8192, cpuThreads: 4 },
        availableMemoryMiB: 24000,
        active: [],
      }),
    });
    assert.equal(inserted.status, "completed");
    assert.equal(inserted.capcutLaunch.status, "launched");
    assert.equal(inserted.capcutLaunch.executable, "synthetic-capcut.exe");
    assert.equal(inserted.artifacts.length, 2);
    const afterInsertSettings = JSON.parse(await readFile(timelinePaths[0], "utf8"));
    assert.equal(afterInsertSettings.fps, initial.fps);
    assert.deepEqual(afterInsertSettings.canvas_config, initial.canvas_config);

    const wrongSourceBinding = { ...manifest, comparison: { ...comparison, sourceA: { ...comparison.sourceA, projectId: "another-project" } } };
    const wrongSourceBytes = Buffer.from(`${JSON.stringify(wrongSourceBinding, null, 2)}\n`, "utf8");
    await writeFile(manifestPath, wrongSourceBytes);
    const hashDatabase = new DatabaseSync(path.join(dataRoot, "track-content.db"));
    hashDatabase.prepare("UPDATE artifacts SET sha256=? WHERE artifact_id='comparison-manifest'").run(createHash("sha256").update(wrongSourceBytes).digest("hex"));
    hashDatabase.close();
    await assert.rejects(() => runComparisonAppend(cliArgs, { LOCALAPPDATA: local, TRACK_CONTENT_DESKTOP_DATA_DIR: dataRoot }, {
      capcutStatus: () => ({ open: false, detectable: true }),
      getResourceSchedulerStatus: async () => ({ limits: { totalMemoryMiB: 32768, minimumFreeMemoryMiB: 8192, cpuThreads: 4 }, availableMemoryMiB: 24000, active: [] }),
    }), /La source A n’est pas liée au projectId actif/);
    await writeFile(manifestPath, `${JSON.stringify({ ...manifest, comparison: { ...comparison, hook: "Manifeste altéré" } })}\n`, "utf8");
    await assert.rejects(() => runComparisonAppend(cliArgs, { LOCALAPPDATA: local, TRACK_CONTENT_DESKTOP_DATA_DIR: dataRoot }, {
      capcutStatus: () => ({ open: false, detectable: true }),
      getResourceSchedulerStatus: async () => ({ limits: { totalMemoryMiB: 32768, minimumFreeMemoryMiB: 8192, cpuThreads: 4 }, availableMemoryMiB: 24000, active: [] }),
    }), /SHA-256 du manifeste diffère de son reçu SQLite/);
  } finally {
    for (const [key, value] of Object.entries(previousEnv)) {
      if (value === undefined) delete process.env[key]; else process.env[key] = value;
    }
  }
});
