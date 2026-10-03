import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { pathToFileURL } from "node:url";
import test from "node:test";
import { DatabaseSync } from "node:sqlite";
let moduleImportId = 0;

async function importCompilationTool(filename) {
  const packageRoot = process.env.TRACK_CONTENT_TEST_PACKAGE_ROOT;
  const target = packageRoot
    ? pathToFileURL(path.join(packageRoot, "tools", filename)).href
    : new URL(`../tools/${filename}`, import.meta.url).href;
  return import(`${target}?test=${++moduleImportId}`);
}

test("le runner Compilation n’accepte que ses options fermées et les quatre durées du module", async () => {
  const { parseArgs, parseMediaIds } = await importCompilationTool("capcut-compilation-native-runner.mjs");
  const parsed = parseArgs([
    "--action", "preflight", "--project-id", "studio-1", "--draft-id", "draft-1", "--project-title", "Projet",
    "--media-ids", '["media-1"]', "--duration", "45", "--output-title", "Projet compilation", "--template-json", "{}",
  ]);
  assert.equal(parsed.action, "preflight");
  assert.equal(parsed.duration, "45");
  assert.deepEqual(parseMediaIds(parsed["media-ids"]), ["media-1"]);
  assert.throws(() => parseArgs(["--action", "run", "--shell", "cmd"]), /Options refusées/);
  assert.throws(() => parseArgs([
    "--action", "run", "--project-id", "p", "--draft-id", "d", "--project-title", "t", "--duration", "17",
  ]), /15, 30, 45 ou 60/);
  assert.throws(() => parseMediaIds('["media-1","media-1"]'), /double/);
});

test("le chemin de données accepte uniquement le dossier TrackContent Desktop du compte", async () => {
  const { desktopDataRoot } = await importCompilationTool("capcut-compilation-native-runner.mjs");
  const env = { LOCALAPPDATA: "C:\\Users\\kevin\\AppData\\Local", TRACK_CONTENT_DESKTOP_DATA_DIR: "C:\\Users\\kevin\\AppData\\Local\\TrackContent\\Desktop" };
  assert.equal(desktopDataRoot(env), path.resolve(env.TRACK_CONTENT_DESKTOP_DATA_DIR));
  assert.throws(() => desktopDataRoot({ ...env, TRACK_CONTENT_DESKTOP_DATA_DIR: "C:\\Temp\\outside" }), /doit correspondre/);
});

test("la liaison Compilation exige le projectId, le draftId unique et les deux titres exacts", async () => {
  const { verifyNativeProjectLink } = await importCompilationTool("capcut-compilation-native-runner.mjs");
  const root = await mkdtemp(path.join(os.tmpdir(), "track-compilation-link-"));
  try {
    const database = new DatabaseSync(path.join(root, "track-content.db"));
    database.exec("CREATE TABLE projects(project_id TEXT PRIMARY KEY,title TEXT NOT NULL,archived_at_ms INTEGER); CREATE TABLE capcut_links(project_id TEXT PRIMARY KEY,draft_id TEXT NOT NULL,studio_title TEXT NOT NULL,capcut_title TEXT NOT NULL);");
    database.prepare("INSERT INTO projects(project_id,title) VALUES(?,?)").run("project-1", "Projet exact");
    database.prepare("INSERT INTO capcut_links VALUES(?,?,?,?)").run("project-1", "draft-1", "Projet exact", "Projet exact");
    database.close();
    assert.deepEqual(verifyNativeProjectLink({ dataRoot: root, projectId: "project-1", draftId: "draft-1", projectTitle: "Projet exact" }), {
      projectId: "project-1", draftId: "draft-1", title: "Projet exact",
    });
    assert.throws(() => verifyNativeProjectLink({ dataRoot: root, projectId: "project-1", draftId: "other", projectTitle: "Projet exact" }), /draftId refusé/);
    assert.throws(() => verifyNativeProjectLink({ dataRoot: root, projectId: "project-1", draftId: "draft-1", projectTitle: "Projet proche" }), /strictement identiques/);
    assert.throws(() => verifyNativeProjectLink({ dataRoot: root, projectId: "project-1", draftId: "draft-1", projectTitle: "Projet exact", ownerProjectId: "other" }), /ne correspondent pas/);
    const archive = new DatabaseSync(path.join(root, "track-content.db"));
    archive.prepare("UPDATE projects SET archived_at_ms=? WHERE project_id=?").run(Date.now(), "project-1");
    archive.close();
    assert.throws(() => verifyNativeProjectLink({ dataRoot: root, projectId: "project-1", draftId: "draft-1", projectTitle: "Projet exact" }), /est archivé/);
  } finally { await rm(root, { recursive: true, force: true }); }
});

test("la timeline compilation conserve les pistes et matériaux puis ajoute sa piste en fin de timeline", async () => {
  const { buildCompilationTimeline, normalizeCompilationTemplate, previewCompilation } = await importCompilationTool("capcut-compilation-service.mjs");
  const template = normalizeCompilationTemplate({ id: "quick-cuts" });
  const source = {
    name: "Projet lié",
    duration: 20_000_000,
    canvas_config: { width: 720, height: 1280 },
    config: { video_mute: true },
    tracks: [{ id: "source-track", type: "video", render_index: 0, segments: [{ id: "source-segment", material_id: "source-video", clip: {} }] }],
    materials: { videos: [{ id: "source-video", path: "C:\\media\\a.mp4" }], audios: [{ id: "audio-1" }], texts: [{ id: "text-1" }] },
  };
  const report = { media: [{ mediaId: "media-1", name: "a.mp4", path: "C:\\media\\a.mp4", available: true, readable: true, occurrences: [{ visible: true, sourceStart: 0, sourceDuration: 40, targetStart: 0 }] }] };
  const plan = previewCompilation(report, { mediaIds: ["media-1"], template, duration: 15 });
  const sourceSnapshot = structuredClone(source);
  const result = buildCompilationTimeline(source, plan, plan.template).data;
  assert.deepEqual(source, sourceSnapshot, "la timeline source doit rester inchangée");
  assert.equal(result.tracks.length, 2);
  assert.deepEqual(result.tracks[0], source.tracks[0]);
  assert.equal(result.tracks[1].name, "COMPILATION · Coupes rapides");
  assert.equal(result.tracks[1].segments[0].target_timerange.start, 20_000_000);
  assert.equal(result.duration, 35_000_000);
  assert.deepEqual(result.canvas_config, source.canvas_config);
  assert.deepEqual(result.config, source.config);
  assert.deepEqual(result.materials.audios, source.materials.audios);
  assert.deepEqual(result.materials.texts, source.materials.texts);
  assert.equal(result.materials.videos.length, 1, "le matériau déjà présent n’est pas dupliqué");

  const currentDraft = buildCompilationTimeline(source, plan, plan.template, source.name, "Compilation manuelle").data;
  assert.equal(currentDraft.name, "Projet lié", "l’identité exacte du projet CapCut lié reste inchangée");
  assert.equal(currentDraft.tracks.at(-1).name, "Compilation manuelle");
  assert.deepEqual(currentDraft.tracks[0], source.tracks[0]);
});

test("la sauvegarde transactionnelle restaure les timelines et métadonnées d’un brouillon synthétique", async () => {
  const temporary = await mkdtemp(path.join(os.tmpdir(), "track-compilation-append-"));
  const previous = {
    TRACK_CONTENT_DESKTOP_DATA_DIR: process.env.TRACK_CONTENT_DESKTOP_DATA_DIR,
    LOCALAPPDATA: process.env.LOCALAPPDATA,
    APPDATA: process.env.APPDATA,
  };
  const dataRoot = path.join(temporary, "Desktop");
  const projectPath = path.join(temporary, "CapCut", "User Data", "Projects", "com.lveditor.draft", "draft-synthetic");
  const timelineA = path.join(projectPath, "draft_content.json");
  const timelineB = path.join(projectPath, "Timelines", "timeline-1", "template-2.tmp");
  const metadata = path.join(projectPath, "draft_meta_info.json");
  try {
    process.env.TRACK_CONTENT_DESKTOP_DATA_DIR = dataRoot;
    process.env.LOCALAPPDATA = temporary;
    process.env.APPDATA = "";
    const { createCompilationAppendBackup, restoreCompilationAppendBackup } = await importCompilationTool("capcut-compilation-service.mjs");
    await Promise.all([
      mkdir(path.dirname(timelineB), { recursive: true }),
      mkdir(path.join(dataRoot, "jobs"), { recursive: true }),
    ]);
    const originals = ["timeline draft_content v1", "timeline template-2 v1", "draft metadata v1"];
    await Promise.all([
      writeFile(timelineA, originals[0]), writeFile(timelineB, originals[1]), writeFile(metadata, originals[2]),
    ]);
    const job = {
      jobId: "compilation-synthetic-rollback", projectId: "project-synthetic", draftId: "draft-synthetic",
      status: "running", phase: "Test synthétique", directory: path.join(dataRoot, "jobs", "compilation-synthetic-rollback"),
      appendProjectPath: projectPath, appendRecovery: null,
    };
    await createCompilationAppendBackup(job, projectPath, [timelineA, timelineB, metadata]);
    await Promise.all([
      writeFile(timelineA, "mutated timeline A"), writeFile(timelineB, "mutated timeline B"), writeFile(metadata, "mutated metadata"),
    ]);
    await restoreCompilationAppendBackup(job);
    const restored = await Promise.all([readFile(timelineA, "utf8"), readFile(timelineB, "utf8"), readFile(metadata, "utf8")]);
    assert.deepEqual(restored, originals);
    assert.equal(job.appendRecovery, null);
    await assert.rejects(
      createCompilationAppendBackup(job, projectPath, [path.join(temporary, "outside.json")]),
      /sort du dossier du brouillon/,
    );
  } finally {
    process.env.TRACK_CONTENT_DESKTOP_DATA_DIR = previous.TRACK_CONTENT_DESKTOP_DATA_DIR;
    process.env.LOCALAPPDATA = previous.LOCALAPPDATA;
    process.env.APPDATA = previous.APPDATA;
    await rm(temporary, { recursive: true, force: true });
  }
});

