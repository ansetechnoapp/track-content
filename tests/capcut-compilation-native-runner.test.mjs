import assert from "node:assert/strict";
import { mkdtemp, rm } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { DatabaseSync } from "node:sqlite";
import {
  desktopDataRoot,
  parseArgs,
  parseMediaIds,
  verifyNativeProjectLink,
} from "../tools/capcut-compilation-native-runner.mjs";
import {
  buildCompilationTimeline,
  normalizeCompilationTemplate,
  previewCompilation,
} from "../tools/capcut-compilation-service.mjs";

test("le runner Compilation n’accepte que ses options fermées et les quatre durées du module", () => {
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

test("le chemin de données accepte uniquement le dossier TrackContent Desktop du compte", () => {
  const env = { LOCALAPPDATA: "C:\\Users\\kevin\\AppData\\Local", TRACK_CONTENT_DESKTOP_DATA_DIR: "C:\\Users\\kevin\\AppData\\Local\\TrackContent\\Desktop" };
  assert.equal(desktopDataRoot(env), path.resolve(env.TRACK_CONTENT_DESKTOP_DATA_DIR));
  assert.throws(() => desktopDataRoot({ ...env, TRACK_CONTENT_DESKTOP_DATA_DIR: "C:\\Temp\\outside" }), /doit correspondre/);
});

test("la liaison Compilation exige le projectId, le draftId unique et les deux titres exacts", async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), "track-compilation-link-"));
  try {
    const database = new DatabaseSync(path.join(root, "track-content.db"));
    database.exec("CREATE TABLE projects(project_id TEXT PRIMARY KEY,title TEXT NOT NULL); CREATE TABLE capcut_links(project_id TEXT PRIMARY KEY,draft_id TEXT NOT NULL,studio_title TEXT NOT NULL,capcut_title TEXT NOT NULL);");
    database.prepare("INSERT INTO projects VALUES(?,?)").run("project-1", "Projet exact");
    database.prepare("INSERT INTO capcut_links VALUES(?,?,?,?)").run("project-1", "draft-1", "Projet exact", "Projet exact");
    database.close();
    assert.deepEqual(verifyNativeProjectLink({ dataRoot: root, projectId: "project-1", draftId: "draft-1", projectTitle: "Projet exact" }), {
      projectId: "project-1", draftId: "draft-1", title: "Projet exact",
    });
    assert.throws(() => verifyNativeProjectLink({ dataRoot: root, projectId: "project-1", draftId: "other", projectTitle: "Projet exact" }), /draftId refusé/);
    assert.throws(() => verifyNativeProjectLink({ dataRoot: root, projectId: "project-1", draftId: "draft-1", projectTitle: "Projet proche" }), /strictement identiques/);
    assert.throws(() => verifyNativeProjectLink({ dataRoot: root, projectId: "project-1", draftId: "draft-1", projectTitle: "Projet exact", ownerProjectId: "other" }), /ne correspondent pas/);
  } finally { await rm(root, { recursive: true, force: true }); }
});

test("la copie compilation conserve les pistes et matériaux source puis ajoute sa propre piste", () => {
  const template = normalizeCompilationTemplate({ id: "quick-cuts" });
  const source = {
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
});

