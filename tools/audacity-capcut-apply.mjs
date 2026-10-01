import { existsSync } from "node:fs";
import { copyFile, cp, mkdir, readFile, readdir, rename, rm, stat, writeFile } from "node:fs/promises";
import { createHash, randomUUID } from "node:crypto";
import path from "node:path";
import { capcutRunning } from "./capcut-control-service.mjs";
import { discoverCapcutProjects } from "./capcut-project-service.mjs";
import { validateWordCues } from "./word-subtitles.mjs";
import { audacityPipelineRoot, getRunInternal, markRunCapcut, setRunCapcutState } from "./audacity-pipeline-service.mjs";

const capcutApplyLocks = new Map();

function withCapcutApplyLock(key, work) {
  const previous = capcutApplyLocks.get(key) || Promise.resolve();
  const current = previous.then(() => work()).finally(() => {
    if (capcutApplyLocks.get(key) === current) capcutApplyLocks.delete(key);
  });
  capcutApplyLocks.set(key, current);
  return current;
}

/**
 * Écriture additive d'un run audio validé dans le projet CapCut lié.
 *
 * Garde-fous, dans l'ordre :
 *  1. CapCut fermé ;
 *  2. titre CapCut exactement identique au titre Studio ;
 *  3. draftId = celui du projet lié ;
 *  4. toutes les timelines/miroirs lisibles ;
 *  5. sauvegarde complète du projet + root_meta_info.json ;
 *  6. empreinte du projet mémorisée.
 *
 * L'écriture ajoute UNIQUEMENT : une piste audio, une piste texte si les cues
 * sont validés, et les nouveaux médias dans les métadonnées. Les pistes,
 * médias, effets et minutages existants sont conservés. Toute erreur déclenche
 * une restauration complète depuis la sauvegarde.
 */

const BACKUP_ROOT = audacityCapcutBackupRoot();
const TRACK_NAME_PREFIX = "TRACK CONTENT · VOIX · ";
const TEXT_TRACK_PREFIX = "TRACK CONTENT · MOTS SYNCHRONISÉS · ";

function us(value) {
  const parsed = Number(value);
  const rounded = Number.isFinite(parsed) ? Math.round(parsed) : 0;
  return Number.isSafeInteger(rounded) ? Math.max(0, rounded) : 0;
}

function clone(value) { return JSON.parse(JSON.stringify(value)); }

function normalizedPath(value) {
  const raw = String(value || "").trim();
  return raw ? path.normalize(raw.replaceAll("/", path.sep)) : "";
}

function trackNameFor(profile, takeId) {
  return `${TRACK_NAME_PREFIX}${String(profile || "NATURELLE").toUpperCase()} · ${takeId}`;
}

function textTrackNameFor(takeId) {
  return `${TEXT_TRACK_PREFIX}${takeId}`;
}

async function json(file) {
  try { return JSON.parse(await readFile(file, "utf8")); } catch { return null; }
}

async function writeJsonAtomic(file, value) {
  const temp = `${file}.audacity-apply-${process.pid}-${Date.now()}.tmp`;
  try {
    await writeFile(temp, `${JSON.stringify(value)}\n`, "utf8");
    await rename(temp, file);
  } catch (error) {
    await rm(temp, { force: true }).catch(() => undefined);
    throw error;
  }
}

const TIMELINE_NAMES = new Set(["draft_content.json", "template-2.tmp", "draft_info.json"]);

async function timelineFiles(projectPath) {
  const files = [];
  async function visit(dir, depth = 0) {
    if (depth > 4) return;
    let entries = [];
    try { entries = await readdir(dir, { withFileTypes: true }); } catch { return; }
    for (const entry of entries) {
      const candidate = path.join(dir, entry.name);
      if (entry.isDirectory()) await visit(candidate, depth + 1);
      else if (TIMELINE_NAMES.has(entry.name)) {
        const parsed = await json(candidate);
        if (parsed && Array.isArray(parsed.tracks)) files.push(candidate);
        else if (parsed) files.push(candidate);
      }
    }
  }
  await visit(projectPath);
  return files;
}

function projectFingerprint(paths) {
  return createHash("sha256").update(paths.join("|")).digest("hex");
}

async function fullProjectBackup(projectPath) {
  const stamp = new Date().toISOString().replace(/[:.]/g, "-");
  const backupDirectory = path.join(BACKUP_ROOT, `${path.basename(projectPath)}-${stamp}`);
  await mkdir(backupDirectory, { recursive: true });
  // Sauvegarde complète du dossier projet (timelines + draft_meta_info) et du
  // root_meta_info.json du répertoire parent.
  await cp(projectPath, path.join(backupDirectory, "project"), { recursive: true });
  const rootMetaPath = path.join(path.dirname(projectPath), "root_meta_info.json");
  let rootMetaBackup = "";
  if (existsSync(rootMetaPath)) {
    rootMetaBackup = path.join(backupDirectory, "root_meta_info.json");
    await copyFile(rootMetaPath, rootMetaBackup);
  }
  const files = await timelineFiles(projectPath);
  const manifest = {
    format: "track-content-capcut-backup",
    version: 1,
    createdAt: new Date().toISOString(),
    projectPath,
    fingerprint: projectFingerprint([projectPath, ...files]),
    timelines: files,
    rootMetaBackup,
  };
  await writeFile(path.join(backupDirectory, "backup.json"), `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
  return { backupDirectory, manifest };
}

async function restoreFromBackup(backupDirectory) {
  const manifest = await json(path.join(backupDirectory, "backup.json"));
  if (!manifest?.projectPath) throw new Error("La sauvegarde CapCut est illisible : restauration manuelle nécessaire.");
  const restored = path.join(backupDirectory, "project");
  if (!existsSync(restored)) throw new Error("La sauvegarde CapCut est incomplète : restauration manuelle nécessaire.");
  await rm(manifest.projectPath, { recursive: true, force: true });
  await cp(restored, manifest.projectPath, { recursive: true });
  if (manifest.rootMetaBackup && existsSync(manifest.rootMetaBackup)) {
    await copyFile(manifest.rootMetaBackup, path.join(path.dirname(manifest.projectPath), "root_meta_info.json"));
  }
  return { restored: manifest.projectPath, timelines: manifest.timelines.length };
}

function audioMaterial(audioPath, durationUs, name) {
  // Dialecte timeline (draft_content.json / miroirs) : identique au service
  // voix-off validé — type chaîne, champ path, has_audio. Le dialecte
  // draft_meta_info.json (type numérique, metetype, file_Path) est géré
  // séparément par registerMediaInDraftMetadata.
  return {
    id: randomUUID().toUpperCase(),
    type: "audio",
    duration: durationUs,
    path: String(audioPath),
    media_path: "",
    material_name: name,
    name,
    has_audio: true,
    volume: 1,
    local_id: "",
    material_id: "",
    source: 0,
    is_copyright: false,
  };
}

function textMaterialFor(text, durationMs) {
  return {
    id: randomUUID().toUpperCase(),
    type: "text",
    content: JSON.stringify({ text, styles: [{ fill: { content: { render_type: "solid", solid: { color: [1, 1, 1] } } }, size: 8, bold: true, range: [0, text.length] }] }),
    base_content: "",
    name: "MOT",
    recognize_text: "",
    words: { start_time: [0], end_time: [durationMs], text: [text] },
    current_words: { start_time: [], end_time: [], text: [] },
    text_color: "#FFFFFF",
    text_alpha: 1,
    font_size: 8,
    alignment: 1,
    global_alpha: 1,
    is_rich_text: false,
  };
}

/**
 * Construction additive de la timeline. Aucune piste existante n'est touchée :
 * on ajoute une piste audio et (si cues validés) une piste texte, plus les
 * matériaux correspondants.
 */
export function buildAdditiveTimeline(data, { audioPath, durationUs, cues = [], trackName, textTrackName }) {
  const next = clone(data || {});
  if (!Array.isArray(next.tracks)) next.tracks = [];
  if (!next.materials || typeof next.materials !== "object") next.materials = {};
  const audios = Array.isArray(next.materials.audios) ? next.materials.audios : (next.materials.audios = []);
  const texts = Array.isArray(next.materials.texts) ? next.materials.texts : (next.materials.texts = []);

  // Idempotence : une piste du même nom est remplacée à l'identique.
  const staleTrackNames = new Set([trackName, ...(cues.length ? [textTrackName] : [])]);
  const staleTracks = next.tracks.filter((track) => staleTrackNames.has(String(track?.name || "")));
  const staleMaterialIds = new Set(staleTracks.flatMap((track) => Array.isArray(track?.segments) ? track.segments.map((segment) => String(segment?.material_id || "")) : []).filter(Boolean));
  next.tracks = next.tracks.filter((track) => !staleTrackNames.has(String(track?.name || "")));
  next.materials.audios = audios.filter((material) => !staleMaterialIds.has(String(material?.id || "")));
  next.materials.texts = texts.filter((material) => !staleMaterialIds.has(String(material?.id || "")));

  const audioMaterialEntry = audioMaterial(audioPath, us(durationUs), trackName);
  const audioTrack = {
    id: randomUUID().toUpperCase(),
    type: "audio",
    name: trackName,
    segments: [{
      id: randomUUID().toUpperCase(),
      source_timerange: { start: 0, duration: us(durationUs) },
      target_timerange: { start: 0, duration: us(durationUs) },
      render_timerange: { start: 0, duration: 0 },
      speed: 1,
      volume: 1,
      last_nonzero_volume: 1,
      material_id: audioMaterialEntry.id,
      extra_material_refs: [],
      keyframe_refs: [],
      common_keyframes: [],
      visible: true,
      render_index: 19000,
      track_render_index: 89,
      fade_in_duration: 0,
      fade_out_duration: 0,
      clip: null,
    }],
    track_render_index: 89,
  };

  const addedTextMaterials = [];
  if (cues.length) {
    const textSegments = cues.map((cue) => {
      const material = textMaterialFor(cue.text, Math.max(1, Math.round(us(cue.durationUs) / 1000)));
      addedTextMaterials.push(material);
      return {
        id: randomUUID().toUpperCase(),
        source_timerange: null,
        target_timerange: { start: us(cue.startUs), duration: us(cue.durationUs) },
        material_id: material.id,
        extra_material_refs: [],
        render_index: 20000,
        track_render_index: 90,
        volume: 1,
        visible: true,
        clip: { scale: { x: 1, y: 1 }, rotation: 0, transform: { x: 0, y: -0.55 }, flip: { vertical: false, horizontal: false }, alpha: 1 },
      };
    });
    const textTrack = {
      id: randomUUID().toUpperCase(),
      type: "text",
      name: textTrackName,
      segments: textSegments,
      track_render_index: 90,
    };
    next.tracks.push(textTrack);
    next.materials.texts.push(...addedTextMaterials);
  }
  next.tracks.push(audioTrack);
  next.materials.audios.push(audioMaterialEntry);
  const previousDuration = us(next.duration);
  next.duration = Math.max(previousDuration, us(durationUs));
  return { data: next, audioMaterialEntry, addedTextMaterials };
}

export function auditAdditiveTimeline(data, { audioPath, durationUs, cues = [], trackName, textTrackName, existingTrackCount, existingAudioMaterialCount, existingTextMaterialCount }) {
  const tracks = Array.isArray(data?.tracks) ? data.tracks : [];
  const audioTracks = tracks.filter((track) => track?.name === trackName);
  const textTracks = tracks.filter((track) => track?.name === textTrackName);
  const audioMaterials = Array.isArray(data?.materials?.audios) ? data.materials.audios : [];
  const textMaterials = Array.isArray(data?.materials?.texts) ? data.materials.texts : [];
  const audioSegment = audioTracks.length === 1 && Array.isArray(audioTracks[0].segments) ? audioTracks[0].segments[0] : null;
  const audioMaterialEntry = audioSegment ? audioMaterials.find((material) => String(material?.id || "") === String(audioSegment?.material_id || "")) : null;
  const textSegments = textTracks.length === 1 && Array.isArray(textTracks[0].segments) ? textTracks[0].segments : [];
  const checks = {
    audioTrackAddedOnce: audioTracks.length === 1,
    audioSegmentMatches: Boolean(audioMaterialEntry) && normalizedPath(audioMaterialEntry.path || audioMaterialEntry.file_Path) === normalizedPath(audioPath) && Number(audioSegment?.target_timerange?.duration) === us(durationUs),
    textTrackState: cues.length ? textTracks.length === 1 && textSegments.length === cues.length : textTracks.length === 0,
    existingTracksPreserved: tracks.length >= (existingTrackCount ?? 0),
    existingAudioMaterialsPreserved: audioMaterials.length >= (existingAudioMaterialCount ?? 0),
    existingTextMaterialsPreserved: textMaterials.length >= (existingTextMaterialCount ?? 0),
  };
  return { ok: Object.values(checks).every(Boolean), checks };
}

function capcutMetadataRegistration(projectPath, audioPath, { durationUs, byteCount }) {
  return registerMediaInDraftMetadata(projectPath, audioPath, { durationUs, byteCount });
}

async function registerMediaInDraftMetadata(projectPath, audioPath, { durationUs, byteCount }) {
  const draftMetaPath = path.join(projectPath, "draft_meta_info.json");
  const draftMeta = await json(draftMetaPath);
  if (!draftMeta || typeof draftMeta !== "object") throw new Error("Les métadonnées du brouillon CapCut sont illisibles.");
  const normalizedAudio = normalizedPath(audioPath);
  const groups = Array.isArray(draftMeta.draft_materials) ? clone(draftMeta.draft_materials) : [];
  let primary = groups.find((group) => Array.isArray(group?.value) && Number(group?.type) === 0);
  if (!primary) {
    primary = { type: 0, value: [] };
    groups.unshift(primary);
  }
  primary.value = Array.isArray(primary.value) ? primary.value : [];
  const existing = primary.value.find((material) => normalizedPath(material?.file_Path) === normalizedAudio);
  if (!existing) {
    const now = Math.floor(Date.now() / 1000);
    primary.value.push({
      ai_group_type: "",
      create_time: now,
      duration: us(durationUs),
      enter_from: 0,
      extra_info: path.basename(audioPath),
      file_Path: String(audioPath).replaceAll("\\", "/"),
      height: 0,
      id: randomUUID(),
      import_time: now,
      import_time_ms: Date.now() * 1000,
      item_source: 1,
      material_color_tag: "",
      md5: "",
      metetype: "music",
      roughcut_time_range: { duration: us(durationUs), start: 0 },
      sub_time_range: { duration: -1, start: -1 },
      type: 0,
      width: 0,
    });
  }
  draftMeta.draft_materials = groups;
  const previousSize = us(draftMeta.draft_timeline_materials_size_ ?? draftMeta.draft_timeline_materials_size);
  const nextSize = existing ? previousSize : previousSize + us(byteCount);
  draftMeta.draft_timeline_materials_size_ = nextSize;
  draftMeta.draft_timeline_materials_size = nextSize;
  draftMeta.tm_duration = Math.max(us(draftMeta.tm_duration), us(durationUs));
  await writeJsonAtomic(draftMetaPath, draftMeta);

  const rootMetaPath = path.join(path.dirname(projectPath), "root_meta_info.json");
  const rootMeta = await json(rootMetaPath);
  let rootUpdated = false;
  if (rootMeta && Array.isArray(rootMeta.all_draft_store)) {
    const projectKey = normalizedPath(projectPath);
    const index = rootMeta.all_draft_store.findIndex((entry) => normalizedPath(entry?.draft_fold_path) === projectKey);
    if (index >= 0) {
      const nextEntry = { ...rootMeta.all_draft_store[index] };
      nextEntry.draft_timeline_materials_size_ = nextSize;
      nextEntry.draft_timeline_materials_size = nextSize;
      nextEntry.tm_duration = Math.max(us(nextEntry.tm_duration), us(durationUs));
      rootMeta.all_draft_store = [...rootMeta.all_draft_store];
      rootMeta.all_draft_store[index] = nextEntry;
      await writeJsonAtomic(rootMetaPath, rootMeta);
      rootUpdated = true;
    }
  }
  return { registered: !existing, rootUpdated };
}

export async function preflightAudacityCapcutApply({ runId, projectId, title, draftId, variantProfile }) {
  const run = getRunInternal(runId);
  if (!run) throw new Error("Le run audio est introuvable.");
  if (String(projectId || "") !== String(run.projectId || "")) throw new Error("Le run audio n'appartient pas au projet Studio demandé.");
  if (run.state !== "approved") throw new Error("La validation humaine est obligatoire avant toute écriture CapCut.");
  if (run.approval?.variantProfile && String(variantProfile) !== String(run.approval.variantProfile)) {
    throw new Error("La variante validée ne correspond pas à celle demandée pour l'écriture CapCut.");
  }
  const variant = run.variants.find((item) => item.profile === String(variantProfile || run.approval?.variantProfile || ""));
  if (!variant || variant.state !== "ready") throw new Error("La variante validée est introuvable ou en échec.");
  const capcut = capcutRunning();
  if (capcut.open) throw new Error("CapCut est ouvert. Ferme-le avant toute écriture dans le projet lié.");
  const projects = await discoverCapcutProjects();
  const matches = projects.filter((project) => String(project.draftId || "") === String(draftId || ""));
  if (matches.length > 1) throw new Error("Plusieurs dossiers CapCut portent ce draftId. Corrigez le registre avant toute opération.");
  const project = matches[0];
  if (!project) throw new Error("Le projet CapCut lié est introuvable ou a été déplacé.");
  if (String(project.name) !== String(title)) {
    throw new Error(`Liaison refusée : le titre CapCut « ${project.name} » doit être exactement identique au titre Studio « ${title} ».`);
  }
  const files = await timelineFiles(project.projectPath);
  if (!files.length) throw new Error("Aucune timeline CapCut lisible : toutes les copies/miroirs doivent être lisibles avant écriture.");
  const audioPath = variant.fileName ? path.join(runDirectoryFor(run), variant.fileName) : "";
  if (!existsSync(audioPath)) throw new Error("Le fichier audio de la variante validée est introuvable.");
  const audioStats = await stat(audioPath);
  if (!audioStats.isFile() || audioStats.size <= 0) throw new Error("Le fichier audio de la variante est vide.");
  const transcriptionApproved = Boolean(run.transcription?.wordTimecodesComplete && run.approval?.transcriptionApproved);
  let cues = [];
  if (transcriptionApproved) {
    const cuesJson = await json(path.join(runDirectoryFor(run), "word-cues.json"));
    cues = validateWordCues(cuesJson?.cues || []);
  }
  return {
    runId: run.runId,
    projectId,
    takeId: run.takeId,
    variantProfile: variant.profile,
    draftId: project.draftId,
    projectPath: project.projectPath,
    title: project.name,
    timelineFiles: files,
    audioPath,
    audioDurationUs: us(variant.durationSeconds * 1_000_000),
    cues,
    textTrackAllowed: cues.length > 0,
    fingerprint: projectFingerprint([project.projectPath, ...files]),
    audioFingerprint: variant.fingerprint,
  };
}

export function audacityCapcutBackupRoot({ pipelineRoot = audacityPipelineRoot() } = {}) {
  return path.join(path.dirname(path.resolve(pipelineRoot)), "audacity-capcut-backups");
}

export function audacityCapcutRunDirectory(run, { pipelineRoot = audacityPipelineRoot() } = {}) {
  return path.join(path.resolve(pipelineRoot), run.projectId, run.takeId, run.runId);
}

function runDirectoryFor(run) {
  return audacityCapcutRunDirectory(run);
}

async function applyUnlocked(plan) {
  const { projectPath, audioPath, audioDurationUs, cues, variantProfile, takeId } = plan;
  const trackName = trackNameFor(variantProfile, takeId);
  const textTrackName = textTrackNameFor(takeId);
  const backup = await fullProjectBackup(projectPath);
  const files = await timelineFiles(projectPath);
  const before = await Promise.all(files.map((file) => json(file)));
  const primaryIndex = before.findIndex((data) => data && Array.isArray(data.tracks));
  if (primaryIndex < 0) {
    await restoreFromBackup(backup.backupDirectory);
    throw new Error("La timeline CapCut principale est illisible : écriture annulée et restauration effectuée.");
  }
  const existingTrackCount = before.reduce((total, data) => total + (Array.isArray(data?.tracks) ? data.tracks.length : 0), 0);
  const existingAudioMaterialCount = before.reduce((total, data) => total + (Array.isArray(data?.materials?.audios) ? data.materials.audios.length : 0), 0);
  const existingTextMaterialCount = before.reduce((total, data) => total + (Array.isArray(data?.materials?.texts) ? data.materials.texts.length : 0), 0);
  try {
    const built = buildAdditiveTimeline(before[primaryIndex], { audioPath, durationUs: audioDurationUs, cues, trackName, textTrackName });
    const audit = auditAdditiveTimeline(built.data, { audioPath, durationUs: audioDurationUs, cues, trackName, textTrackName, existingTrackCount, existingAudioMaterialCount, existingTextMaterialCount });
    if (!audit.ok) throw new Error(`L'audit interne de la timeline additive a échoué : ${JSON.stringify(audit.checks)}`);
    // Le même payload déterministe est écrit dans chaque miroir.
    for (const file of files) {
      const data = await json(file);
      if (data && Array.isArray(data.tracks)) {
        const mirrorBuilt = buildAdditiveTimeline(data, { audioPath, durationUs: audioDurationUs, cues, trackName, textTrackName });
        await writeJsonAtomic(file, mirrorBuilt.data);
      }
    }
    const audioStats = await stat(audioPath);
    const registration = await capcutMetadataRegistration(projectPath, audioPath, { durationUs: audioDurationUs, byteCount: audioStats.size });
    if (!registration.rootUpdated) throw new Error("L'index CapCut (root_meta_info.json) n'a pas pu être mis à jour.");
    // Audit post-écriture de chaque miroir.
    const afterFiles = await timelineFiles(projectPath);
    const audits = [];
    for (const file of afterFiles) {
      const data = await json(file);
      if (!data || !Array.isArray(data.tracks)) throw new Error("Un miroir CapCut est devenu illisible après écriture.");
      audits.push(auditAdditiveTimeline(data, { audioPath, durationUs: audioDurationUs, cues, trackName, textTrackName, existingTrackCount, existingAudioMaterialCount, existingTextMaterialCount }));
    }
    const failedAudit = audits.find((audit) => !audit.ok);
    if (failedAudit) throw new Error(`La vérification CapCut après écriture a échoué : ${JSON.stringify(failedAudit.checks)}`);
    return { trackName, textTrackName, timelineCount: files.length, registration, audit: { ok: true, mirrorCount: audits.length } };
  } catch (error) {
    await restoreFromBackup(backup.backupDirectory).catch(() => undefined);
    throw error;
  }
}

export async function applyAudacityRunToCapcut(options) {
  const lockKey = `${String(options?.projectId || "")}::${String(options?.draftId || "")}`;
  return withCapcutApplyLock(lockKey, async () => {
    try {
      const plan = await preflightAudacityCapcutApply(options);
      await setRunCapcutState(options.runId, "writing-capcut");
      const result = await applyUnlocked(plan);
      await markRunCapcut(options.runId, {
        status: "verified",
        draftId: plan.draftId,
        projectPath: plan.projectPath,
        variantProfile: plan.variantProfile,
        trackName: result.trackName,
        textTrackName: result.textTrackName,
        timelineCount: result.timelineCount,
        appliedAt: new Date().toISOString(),
        fingerprintBefore: plan.fingerprint,
      });
      await setRunCapcutState(options.runId, "verified");
      return {
        runId: plan.runId,
        draftId: plan.draftId,
        projectPath: plan.projectPath,
        variantProfile: plan.variantProfile,
        trackName: result.trackName,
        textTrackName: result.textTrackName,
        timelineCount: result.timelineCount,
        audit: result.audit,
        idempotent: true,
      };
    } catch (error) {
      await setRunCapcutState(options.runId, "failed", error instanceof Error ? error.message : "L'écriture CapCut a échoué.").catch(() => undefined);
      throw error;
    }
  });
}

export { TRACK_NAME_PREFIX, TEXT_TRACK_PREFIX, trackNameFor, textTrackNameFor };
