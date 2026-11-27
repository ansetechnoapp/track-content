import { execFileSync } from "node:child_process";
import { mkdtemp, mkdir, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";

const root = process.cwd();
const profile = await mkdtemp(path.join(os.tmpdir(), "track-fable-flow-"));
const projectRoot = path.join(profile, "canonical-projects");
const projectDir = path.join(projectRoot, "00000099");
const data = path.join(profile, "TrackContent", "Desktop");
await mkdir(projectDir, { recursive: true });
await mkdir(data, { recursive: true });
await writeFile(path.join(projectRoot, "Index.md"), "# Projets synthétiques\n");
await writeFile(path.join(projectRoot, "AGENTS.md"), "# Registre synthétique\n");
await writeFile(path.join(projectDir, "Info.md"), "# Informations du projet synthétique\n\n- Identifiant local du dossier : `00000099`\n- Titre exact du projet : `Diagnostic Fable`\n- Identifiant Studio (`projectId`) : `gui-fixture`\n");
const executable = process.env.TRACK_CONTENT_DIAGNOSTIC_EXECUTABLE
  || path.join(root, "native/track-content-desktop/target/debug/track-content-desktop.exe");
const env = { ...process.env, TRACK_CONTENT_PROJECT_ROOT: projectRoot, TRACK_CONTENT_DESKTOP_DATA_DIR: data };
const call = (...args) => JSON.parse(execFileSync(executable, args, { cwd: root, env, encoding: "utf8" }));
const createPath = path.join(profile, "create.json");
await writeFile(createPath, JSON.stringify({ project_id: "gui-fixture", name: "Diagnostic Fable", local_test_project: true, aspect_ratio: "9:16" }));
const created = call("editing-studio", "timeline", "create", createPath).composition;
const applyPath = path.join(profile, "apply.json");
await writeFile(applyPath, JSON.stringify({ project_id: "gui-fixture", composition_id: created.composition_id, expected_revision: created.revision, template_id: "fable-css-wave-card", start_us: 0, parameters: { titre: "TITRE MODIFIÉ" } }));
const applied = call("editing-studio", "template", "apply", applyPath);
const composition = call("editing-studio", "timeline", "show", "gui-fixture", created.composition_id).composition;
const title = composition.text_clips.find((clip) => clip.text === "TITRE MODIFIÉ");
if (!title || composition.graphic_clips.length !== 3 || composition.text_clips.length !== 6 || composition.video_clips.length !== 0) {
  throw new Error("La composition insérée ne possède pas les composants attendus.");
}
const editPath = path.join(profile, "edit.json");
await writeFile(editPath, JSON.stringify({ project_id: "gui-fixture", composition_id: created.composition_id, expected_revision: composition.revision, operations: [{ action: "update_text_clip", clip_id: title.clip_id, text: "TITRE RÉÉDITÉ" }, { action: "set_render_engine", render_engine: "hyperframes" }] }));
call("editing-studio", "timeline", "edit", editPath);
const edited = call("editing-studio", "timeline", "show", "gui-fixture", created.composition_id).composition;
if (!edited.text_clips.some((clip) => clip.clip_id === title.clip_id && clip.text === "TITRE RÉÉDITÉ")) {
  throw new Error("La modification du texte n’a pas été conservée.");
}
const restorePath = path.join(profile, "restore-title.json");
await writeFile(restorePath, JSON.stringify({
  project_id: "gui-fixture",
  composition_id: created.composition_id,
  expected_revision: edited.revision,
  operations: [{ action: "update_text_clip", clip_id: title.clip_id, text: "a css animation" }],
}));
call("editing-studio", "timeline", "edit", restorePath);
const baseline = call("editing-studio", "timeline", "show", "gui-fixture", created.composition_id).composition;
if (!baseline.text_clips.some((clip) => clip.clip_id === title.clip_id && clip.text === "a css animation")) {
  throw new Error("Le titre source n’a pas été restauré pour la comparaison visuelle.");
}
const durationUs = Math.max(0, ...[...baseline.graphic_clips, ...baseline.text_clips, ...baseline.image_clips, ...baseline.video_clips, ...baseline.audio_clips]
  .map((clip) => (clip.start_us ?? clip.offset_us ?? 0) + clip.duration_us));
const playbookCreatePath = path.join(profile, "create-playbook.json");
await writeFile(playbookCreatePath, JSON.stringify({ project_id: "gui-fixture", name: "Diagnostic Fable Playbook", local_test_project: true, aspect_ratio: "9:16" }));
const playbookCreated = call("editing-studio", "timeline", "create", playbookCreatePath).composition;
const playbookApplyPath = path.join(profile, "apply-playbook.json");
await writeFile(playbookApplyPath, JSON.stringify({ project_id: "gui-fixture", composition_id: playbookCreated.composition_id, expected_revision: playbookCreated.revision, template_id: "fable-5-2-reel-playbook", start_us: 0 }));
call("editing-studio", "template", "apply", playbookApplyPath);
const playbookComposition = call("editing-studio", "timeline", "show", "gui-fixture", playbookCreated.composition_id).composition;
const playbookDurationUs = Math.max(0, ...[
  ...playbookComposition.graphic_clips,
  ...playbookComposition.text_clips,
  ...playbookComposition.image_clips,
  ...playbookComposition.video_clips,
  ...playbookComposition.audio_clips,
].map((clip) => (clip.start_us ?? clip.offset_us ?? 0) + clip.duration_us));
baseline.fps_num = 60;
baseline.fps_den = 1;
baseline.text_audio ??= {};
baseline.text_audio.creative ??= {};
baseline.text_audio.creative.cost_profile = "light";
const renderDir = path.join(data, "editing-studio", "gui-fixture", "compositions", created.composition_id);
await mkdir(renderDir, { recursive: true });
await writeFile(path.join(renderDir, "manifest.json"), JSON.stringify(baseline));
console.log(JSON.stringify({
  profile,
  data,
  renderDir,
  compositionId: created.composition_id,
  appliedRevision: applied.saved_revision,
  editedRevision: edited.revision,
  baselineRevision: baseline.revision,
  graphicClips: baseline.graphic_clips.length,
  textClips: baseline.text_clips.length,
  videoClips: baseline.video_clips.length,
  editedText: "TITRE RÉÉDITÉ",
  baselineTitle: "a css animation",
  playbook: {
    graphicClips: playbookComposition.graphic_clips.length,
    textClips: playbookComposition.text_clips.length,
    videoClips: playbookComposition.video_clips.length,
    durationUs: playbookDurationUs,
  },
  preview: { width: 360, height: 640, fps: 60, durationUs, costProfile: "light" },
}, null, 2));
