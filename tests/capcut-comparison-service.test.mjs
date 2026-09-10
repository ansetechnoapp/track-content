import assert from "node:assert/strict";
import { mkdir, readFile, readdir, stat, writeFile } from "node:fs/promises";
import { mkdtemp } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import test from "node:test";
import ffmpegStatic from "ffmpeg-static";

import { cloneSpeechCapcutProject, createComparisonCapcutProject, createSpeechCapcutProject } from "../tools/capcut-comparison-service.mjs";
import { discoverCapcutProjects } from "../tools/capcut-project-service.mjs";

function segment(id = "SEGMENT") {
  return {
    id,
    source_timerange: { start: 0, duration: 1_000_000 },
    target_timerange: { start: 0, duration: 1_000_000 },
    render_timerange: { start: 0, duration: 0 },
    speed: 1,
    volume: 1,
    clip: { scale: { x: 1, y: 1 }, rotation: 0, transform: { x: 0, y: 0 }, flip: { vertical: false, horizontal: false }, alpha: 1 },
    extra_material_refs: [],
    keyframe_refs: [],
    common_keyframes: [],
    material_id: "VIDEO-MATERIAL",
    visible: true,
  };
}

function draft() {
  return {
    id: "TEMPLATE-TIMELINE",
    version: 360000,
    new_version: "181.0.0",
    name: "",
    duration: 1_000_000,
    fps: 30,
    canvas_config: { ratio: "9:16", width: 1080, height: 1920, background: null },
    platform: { app_source: "cc", app_version: "9.2.0", os: "windows" },
    last_modified_platform: { app_source: "cc", app_version: "9.2.0", os: "windows" },
    tracks: [
      { id: "VIDEO-A", type: "video", segments: [segment("A-SEGMENT")] },
      { id: "VIDEO-B", type: "video", segments: [segment("B-SEGMENT")] },
    ],
    materials: {
      videos: [{ id: "VIDEO-MATERIAL", type: "video", duration: 20_000_000, path: "C:/old/source.mp4", material_name: "source.mp4", width: 576, height: 1024, has_audio: true, crop: { upper_left_x: 0, upper_left_y: 0, upper_right_x: 1, upper_right_y: 0, lower_left_x: 0, lower_left_y: 1, lower_right_x: 1, lower_right_y: 1 } }],
      texts: [],
      material_animations: [],
    },
  };
}

function comparison(sourceAPath, sourceBPath, audioPath = "") {
  return {
    targetDurationSeconds: 25,
    width: 1080,
    height: 1920,
    frameRate: 30,
    sourceA: { label: "A", localPath: sourceAPath, fileName: "a.mp4", durationSeconds: 20, width: 576, height: 1024 },
    sourceB: { label: "B", localPath: sourceBPath, fileName: "b.mp4", durationSeconds: 20, width: 720, height: 1280 },
    priceA: { min: 10000, max: 20000, currency: "EUR" },
    priceB: { min: 30000, max: 40000, currency: "EUR" },
    audio: { enabled: Boolean(audioPath), label: "Voix test", localPath: audioPath, fileName: "audio.mp3", startSeconds: 0, volume: 0.7, fadeInSeconds: 0.2, fadeOutSeconds: 0.5 },
    hook: "Choisis A ou B.",
    reveal: "A vaut [prix A min]–[prix A max] EUR et B vaut [prix B min]–[prix B max] EUR.",
    cta: "Écris ton choix.",
    timeline: [
      { id: "one", startSeconds: 0, endSeconds: 5, layout: "text-only", caption: "Hook", sourceAStartSeconds: 0, sourceBStartSeconds: 0 },
      { id: "two", startSeconds: 5, endSeconds: 10, layout: "split", caption: "Split", sourceAStartSeconds: 0, sourceBStartSeconds: 0 },
      { id: "three", startSeconds: 10, endSeconds: 15, layout: "source-a-overlay-on-b-full", caption: "A overlay B", sourceAStartSeconds: 5, sourceBStartSeconds: 8 },
      { id: "four", startSeconds: 15, endSeconds: 17, layout: "source-a-full", caption: "A", sourceAStartSeconds: 10, sourceBStartSeconds: 0 },
      { id: "five", startSeconds: 17, endSeconds: 20, layout: "source-b-full", caption: "B", sourceAStartSeconds: 0, sourceBStartSeconds: 10 },
      { id: "six", startSeconds: 20, endSeconds: 25, layout: "text-only", caption: "Fin", sourceAStartSeconds: 0, sourceBStartSeconds: 0 },
    ],
  };
}

test("compile un comparatif en nouveau brouillon CapCut à deux pistes actives et trois textes", async () => {
  const root = await mkdtemp(path.join(tmpdir(), "track-content-capcut-comparison-"));
  const templatePath = path.join(root, "template");
  const timelinePath = path.join(templatePath, "Timelines", "TEMPLATE-TIMELINE");
  const backupRoot = path.join(root, "backups");
  await mkdir(timelinePath, { recursive: true });
  await writeFile(path.join(root, "root_meta_info.json"), JSON.stringify({ all_draft_store: [], draft_ids: 1, root_path: root }), "utf8");
  await writeFile(path.join(templatePath, "draft_content.json"), JSON.stringify(draft()), "utf8");
  await writeFile(path.join(templatePath, "draft_meta_info.json"), JSON.stringify({ draft_name: "template", draft_id: "DRAFT-TEMPLATE", draft_fold_path: templatePath }), "utf8");
  await writeFile(path.join(templatePath, "timeline_layout.json"), JSON.stringify({ dockItems: [] }), "utf8");
  await writeFile(path.join(templatePath, "draft_biz_config.json"), JSON.stringify({ timeline_settings: {}, track_settings: {} }), "utf8");
  await writeFile(path.join(templatePath, "draft_settings"), "draft_last_edit_time=1\n", "utf8");
  for (const name of ["draft_content.json", "template-2.tmp"]) await writeFile(path.join(timelinePath, name), JSON.stringify(draft()), "utf8");
  const sourceA = path.join(root, "a.mp4");
  const sourceB = path.join(root, "b.mp4");
  const audio = path.join(root, "audio.mp3");
  await writeFile(sourceA, "source-a", "utf8");
  await writeFile(sourceB, "source-b", "utf8");
  await writeFile(audio, "audio", "utf8");
  const originalTemplate = await readFile(path.join(templatePath, "draft_content.json"), "utf8");

  const createOptions = {
    capcutRoot: root,
    backupRoot,
    launch: false,
    title: "Comparatif test",
    comparison: comparison(sourceA, sourceB, audio),
    sourceMedia: [
      { path: sourceA, duration: 20, width: 576, height: 1024, hasAudio: true },
      { path: sourceB, duration: 20, width: 720, height: 1280, hasAudio: true },
    ],
    audioMedia: { path: audio, duration: 20, width: 0, height: 0, hasAudio: true },
    requestId: "comparison-idempotency-test",
  };
  const [result, replayed] = await Promise.all([
    createComparisonCapcutProject(createOptions),
    createComparisonCapcutProject({ ...createOptions, comparison: comparison(sourceA, sourceB, audio) }),
  ]);
  assert.equal(replayed.draftId, result.draftId);
  assert.equal(replayed.projectPath, result.projectPath);
  assert.equal((await readdir(root)).filter((name) => name.startsWith("Comparatif-test-")).length, 1);
  await assert.rejects(
    () => createComparisonCapcutProject({ ...createOptions, title: "Autre montage" }),
    /clé de création CapCut/,
  );

  const generated = JSON.parse(await readFile(path.join(result.projectPath, "draft_content.json"), "utf8"));
  const videoTracks = generated.tracks.filter((track) => track.type === "video");
  const textTracks = generated.tracks.filter((track) => track.type === "text");
  assert.equal(result.videoTrackCount, 2);
  assert.equal(result.audioTrackCount, 1);
  assert.equal(result.timelineId, "TEMPLATE-TIMELINE");
  assert.equal(result.textSegmentCount, 3);
  assert.equal(result.textTrackCount, 2);
  assert.equal(result.emptyVideoTrackCount, 1);
  assert.equal(generated.canvas_config.width, 1080);
  assert.equal(generated.canvas_config.height, 1920);
  assert.deepEqual(videoTracks.map((track) => track.segments.length), [0, 3, 3]);
  assert.equal(videoTracks[0].segments.length, 0);
  assert.equal(videoTracks[1].segments[0].target_timerange.start, 5_000_000);
  assert.equal(videoTracks[2].segments[0].target_timerange.start, 5_000_000);
  assert.equal(videoTracks[1].segments[0].clip.transform.y, 0.5);
  assert.equal(videoTracks[2].segments[0].clip.transform.y, -0.5);
  assert.equal(videoTracks[1].segments[0].clip.scale.x, 1);
  assert.equal(videoTracks[1].segments[1].clip.scale.x, 0.5);
  assert.equal(videoTracks[2].segments[1].clip.scale.x, 1);
  assert.equal(videoTracks[1].segments[0].uniform_scale.on, false);
  assert.ok(textTracks.every((track) => track.segments.every((item) => generated.materials.texts.some((material) => material.id === item.material_id))));
  assert.deepEqual(textTracks.map((track) => track.segments.length), [1, 2]);
  assert.equal(textTracks[0].segments[0].target_timerange.start, 20_000_000);
  assert.equal(textTracks[1].segments[1].target_timerange.start, 24_000_000);
  const audioTrack = generated.tracks.find((track) => track.type === "audio");
  assert.ok(audioTrack);
  assert.equal(audioTrack.segments[0].volume, 0.7);
  assert.equal(generated.materials.audios[0].path, audio);
  const generatedMeta = JSON.parse(await readFile(path.join(result.projectPath, "draft_meta_info.json"), "utf8"));
  assert.equal(generatedMeta.draft_timeline_materials_size_, 21);
  assert.equal(generatedMeta.draft_timeline_materials_size, 21);
  assert.match(generated.materials.texts.map((material) => material.content).join("\n"), /10000/);
  assert.equal(JSON.parse(await readFile(path.join(result.projectPath, "Timelines", result.timelineId, "draft_content.json"), "utf8")).id, result.timelineId);
  assert.equal(await readFile(path.join(templatePath, "draft_content.json"), "utf8"), originalTemplate);
  assert.equal((await readdir(backupRoot)).length, 1);
  assert.equal((await stat(result.projectPath)).isDirectory(), true);
});

test("construit le cycle A puis B puis deux plans sans matérialiser les segments cachés", async () => {
  const root = await mkdtemp(path.join(tmpdir(), "track-content-capcut-aligned-sources-"));
  const templatePath = path.join(root, "template");
  const timelinePath = path.join(templatePath, "Timelines", "TEMPLATE-TIMELINE");
  const backupRoot = path.join(root, "backups");
  await mkdir(timelinePath, { recursive: true });
  await writeFile(path.join(root, "root_meta_info.json"), JSON.stringify({ all_draft_store: [], draft_ids: 1, root_path: root }), "utf8");
  await writeFile(path.join(templatePath, "draft_content.json"), JSON.stringify(draft()), "utf8");
  await writeFile(path.join(templatePath, "draft_meta_info.json"), JSON.stringify({ draft_name: "template", draft_id: "DRAFT-TEMPLATE", draft_fold_path: templatePath }), "utf8");
  await writeFile(path.join(templatePath, "timeline_layout.json"), JSON.stringify({ dockItems: [] }), "utf8");
  await writeFile(path.join(templatePath, "draft_biz_config.json"), JSON.stringify({ timeline_settings: {}, track_settings: {} }), "utf8");
  await writeFile(path.join(templatePath, "draft_settings"), "draft_last_edit_time=1\n", "utf8");
  for (const name of ["draft_content.json", "template-2.tmp"]) await writeFile(path.join(timelinePath, name), JSON.stringify(draft()), "utf8");
  const sourceA = path.join(root, "a.mp4");
  const sourceB = path.join(root, "b.mp4");
  await writeFile(sourceA, "source-a", "utf8");
  await writeFile(sourceB, "source-b", "utf8");
  const aligned = { ...comparison(sourceA, sourceB), timelineMode: "full-sources-aligned-v1" };

  const result = await createComparisonCapcutProject({
    capcutRoot: root,
    backupRoot,
    launch: false,
    title: "Comparatif sources complètes",
    comparison: aligned,
    sourceMedia: [
      { path: sourceA, duration: 20, width: 576, height: 1024, hasAudio: true },
      { path: sourceB, duration: 23, width: 720, height: 1280, hasAudio: true },
    ],
  });

  const generated = JSON.parse(await readFile(path.join(result.projectPath, "draft_content.json"), "utf8"));
  const videoTracks = generated.tracks.filter((track) => track.type === "video");
  assert.equal(result.durationSeconds, 47);
  assert.equal(result.timelineSegmentCount, 14);
  assert.deepEqual(videoTracks.map((track) => track.segments.length), [0, 7, 8]);
  assert.deepEqual(videoTracks[1].segments.map((item) => [item.target_timerange.start, item.source_timerange.start, item.source_timerange.duration]), [
    [5_000_000, 0, 3_000_000], [11_000_000, 3_000_000, 3_000_000], [14_000_000, 6_000_000, 3_000_000],
    [20_000_000, 9_000_000, 3_000_000], [23_000_000, 12_000_000, 3_000_000], [29_000_000, 15_000_000, 3_000_000], [32_000_000, 18_000_000, 2_000_000],
  ]);
  assert.deepEqual(videoTracks[2].segments.map((item) => [item.target_timerange.start, item.source_timerange.start, item.source_timerange.duration]), [
    [8_000_000, 0, 3_000_000], [11_000_000, 3_000_000, 3_000_000], [17_000_000, 6_000_000, 3_000_000],
    [20_000_000, 9_000_000, 3_000_000], [26_000_000, 12_000_000, 3_000_000], [29_000_000, 15_000_000, 3_000_000],
    [34_000_000, 18_000_000, 3_000_000], [37_000_000, 21_000_000, 2_000_000],
  ]);
  assert.equal(videoTracks[1].segments.every((item) => item.visible !== false), true);
  assert.equal(videoTracks[2].segments.every((item) => item.visible !== false), true);
});

test("place l’intro motion réelle sur la piste basse et évite le texte hook dupliqué", async () => {
  const root = await mkdtemp(path.join(tmpdir(), "track-content-capcut-intro-motion-"));
  const templatePath = path.join(root, "template");
  const timelinePath = path.join(templatePath, "Timelines", "TEMPLATE-TIMELINE");
  const backupRoot = path.join(root, "backups");
  await mkdir(timelinePath, { recursive: true });
  await writeFile(path.join(root, "root_meta_info.json"), JSON.stringify({ all_draft_store: [], draft_ids: 1, root_path: root }), "utf8");
  await writeFile(path.join(templatePath, "draft_content.json"), JSON.stringify(draft()), "utf8");
  await writeFile(path.join(templatePath, "draft_meta_info.json"), JSON.stringify({ draft_name: "template", draft_id: "DRAFT-TEMPLATE", draft_fold_path: templatePath }), "utf8");
  await writeFile(path.join(templatePath, "timeline_layout.json"), JSON.stringify({ dockItems: [] }), "utf8");
  await writeFile(path.join(templatePath, "draft_biz_config.json"), JSON.stringify({ timeline_settings: {}, track_settings: {} }), "utf8");
  await writeFile(path.join(templatePath, "draft_settings"), "draft_last_edit_time=1\n", "utf8");
  for (const name of ["draft_content.json", "template-2.tmp"]) await writeFile(path.join(timelinePath, name), JSON.stringify(draft()), "utf8");
  const sourceA = path.join(root, "a.mp4");
  const sourceB = path.join(root, "b.mp4");
  await writeFile(sourceA, "source-a", "utf8");
  await writeFile(sourceB, "source-b", "utf8");
  const intro = { enabled: true, label: "Intro motion réelle", localPath: sourceA, fileName: "intro-motion.webm", durationSeconds: 4.98, width: 720, height: 1280, notes: "" };

  const result = await createComparisonCapcutProject({
    capcutRoot: root,
    backupRoot,
    launch: false,
    title: "Comparatif intro motion",
    comparison: { ...comparison(sourceA, sourceB), introMotion: intro },
    sourceMedia: [
      { path: sourceA, duration: 20, width: 576, height: 1024, hasAudio: true },
      { path: sourceB, duration: 20, width: 720, height: 1280, hasAudio: true },
    ],
    introMotionMedia: { path: sourceA, duration: 4.98, width: 720, height: 1280, hasAudio: false },
  });

  const generated = JSON.parse(await readFile(path.join(result.projectPath, "draft_content.json"), "utf8"));
  const videoTracks = generated.tracks.filter((track) => track.type === "video");
  assert.equal(result.videoTrackCount, 3);
  assert.equal(result.emptyVideoTrackCount, 0);
  assert.equal(videoTracks[0].name, "INTRO · MOTION OPTIONNELLE");
  assert.equal(videoTracks[0].segments[0].target_timerange.start, 0);
  assert.equal(videoTracks[0].segments[0].target_timerange.duration, 5_000_000);
  assert.equal(videoTracks[1].segments[0].target_timerange.start, 5_000_000);
  assert.equal(result.textSegmentCount, 2);
  assert.ok(generated.materials.videos.some((material) => material.material_name === "intro-motion.webm"));
});

test("crée un brouillon CapCut réel depuis un rush et le retrouve par draftId", async () => {
  const root = await mkdtemp(path.join(tmpdir(), "track-content-capcut-speech-create-"));
  const templatePath = path.join(root, "template");
  const timelinePath = path.join(templatePath, "Timelines", "TEMPLATE-TIMELINE");
  const backupRoot = path.join(root, "backups");
  await mkdir(timelinePath, { recursive: true });
  await writeFile(path.join(root, "root_meta_info.json"), JSON.stringify({ all_draft_store: [], draft_ids: 1, root_path: root }), "utf8");
  await writeFile(path.join(templatePath, "draft_content.json"), JSON.stringify(draft()), "utf8");
  await writeFile(path.join(templatePath, "draft_meta_info.json"), JSON.stringify({ draft_name: "template", draft_id: "DRAFT-TEMPLATE", draft_fold_path: templatePath }), "utf8");
  for (const name of ["draft_content.json", "template-2.tmp"]) await writeFile(path.join(timelinePath, name), JSON.stringify(draft()), "utf8");
  const source = path.join(root, "rush.mp4");
  const generated = spawnSync(ffmpegStatic, ["-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i", "color=c=black:s=576x1024:r=30", "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=16000", "-t", "1", "-pix_fmt", "yuv420p", "-c:v", "mpeg4", "-c:a", "aac", source], { windowsHide: true });
  assert.equal(generated.status, 0, generated.stderr?.toString());

  const result = await createSpeechCapcutProject({ capcutRoot: root, backupRoot, launch: false, title: "Rush paroles" , sourcePath: source });
  assert.ok(result.draftId);
  assert.equal(result.videoTrackCount, 1);
  assert.equal(result.audioTrackCount, 0);
  assert.equal(await stat(result.projectPath).then((info) => info.isDirectory()), true);
  assert.equal(await stat(result.sourcePath).then((info) => info.isFile()), true);
  const inventory = await discoverCapcutProjects([root]);
  const selected = inventory.find((project) => project.draftId === result.draftId);
  assert.ok(selected, "le brouillon créé doit être détectable avec son draftId");
  assert.equal(selected.projectPath, result.projectPath);
  const timeline = JSON.parse(await readFile(path.join(result.projectPath, "draft_content.json"), "utf8"));
  assert.equal(timeline.tracks.filter((track) => track.type === "video").length, 1);
  assert.equal(timeline.materials.videos.length, 1);
});

test("clone un brouillon speech sans modifier l’original et conserve son identité CapCut", async () => {
  const root = await mkdtemp(path.join(tmpdir(), "track-content-capcut-speech-copy-"));
  const templatePath = path.join(root, "template");
  const timelinePath = path.join(templatePath, "Timelines", "TEMPLATE-TIMELINE");
  const backupRoot = path.join(root, "backups");
  await mkdir(timelinePath, { recursive: true });
  await writeFile(path.join(root, "root_meta_info.json"), JSON.stringify({ all_draft_store: [], draft_ids: 1, root_path: root }), "utf8");
  await writeFile(path.join(templatePath, "draft_content.json"), JSON.stringify(draft()), "utf8");
  await writeFile(path.join(templatePath, "draft_meta_info.json"), JSON.stringify({ draft_name: "template", draft_id: "DRAFT-TEMPLATE", draft_fold_path: templatePath }), "utf8");
  for (const name of ["draft_content.json", "template-2.tmp"]) await writeFile(path.join(timelinePath, name), JSON.stringify(draft()), "utf8");
  const source = path.join(root, "rush.mp4");
  const generated = spawnSync(ffmpegStatic, ["-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i", "color=c=black:s=576x1024:r=30", "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=16000", "-t", "1", "-pix_fmt", "yuv420p", "-c:v", "mpeg4", "-c:a", "aac", source], { windowsHide: true });
  assert.equal(generated.status, 0, generated.stderr?.toString());

  const original = await createSpeechCapcutProject({ capcutRoot: root, backupRoot, launch: false, title: "Rush original", sourcePath: source });
  const originalTimeline = await readFile(path.join(original.projectPath, "draft_content.json"), "utf8");
  const copy = await cloneSpeechCapcutProject({ capcutRoot: root, backupRoot, sourceProjectPath: original.projectPath, title: "Rush copie de travail" });

  assert.notEqual(copy.draftId, original.draftId);
  assert.notEqual(copy.projectPath, original.projectPath);
  assert.equal(JSON.parse(await readFile(path.join(original.projectPath, "draft_content.json"), "utf8")).name, "Rush original");
  assert.equal(await readFile(path.join(original.projectPath, "draft_content.json"), "utf8"), originalTimeline);
  assert.equal(JSON.parse(await readFile(path.join(copy.projectPath, "draft_content.json"), "utf8")).name, "Rush copie de travail");
  const inventory = await discoverCapcutProjects([root]);
  const copied = inventory.find((project) => project.draftId === copy.draftId);
  assert.ok(copied);
  assert.equal(copied.name, "Rush copie de travail");
  assert.equal(copied.projectPath, copy.projectPath);
  assert.equal(inventory.filter((project) => project.draftId === original.draftId).length, 1);
});

test("annule la création speech et restaure l’index si la sauvegarde atomique échoue", async () => {
  const root = await mkdtemp(path.join(tmpdir(), "track-content-capcut-speech-rollback-"));
  const templatePath = path.join(root, "template");
  const timelinePath = path.join(templatePath, "Timelines", "TEMPLATE-TIMELINE");
  await mkdir(timelinePath, { recursive: true });
  const rootMetadata = JSON.stringify({ all_draft_store: [], draft_ids: 1, root_path: root });
  await writeFile(path.join(root, "root_meta_info.json"), rootMetadata, "utf8");
  await writeFile(path.join(templatePath, "draft_content.json"), JSON.stringify(draft()), "utf8");
  await writeFile(path.join(templatePath, "draft_meta_info.json"), JSON.stringify({ draft_name: "template", draft_id: "DRAFT-TEMPLATE", draft_fold_path: templatePath }), "utf8");
  for (const name of ["draft_content.json", "template-2.tmp"]) await writeFile(path.join(timelinePath, name), JSON.stringify(draft()), "utf8");
  const source = path.join(root, "rush.mp4");
  const generated = spawnSync(ffmpegStatic, ["-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i", "color=c=black:s=576x1024:r=30", "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=16000", "-t", "1", "-pix_fmt", "yuv420p", "-c:v", "mpeg4", "-c:a", "aac", source], { windowsHide: true });
  assert.equal(generated.status, 0, generated.stderr?.toString());
  const backupFile = path.join(root, "backup-file");
  await writeFile(backupFile, "not a directory", "utf8");

  await assert.rejects(createSpeechCapcutProject({ capcutRoot: root, backupRoot: backupFile, launch: false, title: "Rush rollback", sourcePath: source }));
  assert.equal(await readFile(path.join(root, "root_meta_info.json"), "utf8"), rootMetadata);
  const inventory = await discoverCapcutProjects([root]);
  assert.equal(inventory.length, 1, "le dossier partiellement créé doit être supprimé");
  assert.equal(inventory[0].projectPath, templatePath);
});
