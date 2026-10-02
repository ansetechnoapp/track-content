import { copyFile, cp, mkdir, readFile, readdir, rename, rm, stat, writeFile } from "node:fs/promises";
import { createHash, randomUUID } from "node:crypto";
import path from "node:path";

import { capcutRunning } from "./capcut-control-service.mjs";
import { cloneSpeechCapcutProject } from "./capcut-comparison-service.mjs";
import { defaultCapcutRoots, discoverCapcutProjects } from "./capcut-project-service.mjs";
import { validateWordCues, wordTimingAudit } from "./word-subtitles.mjs";

const MEDIA_ROOT = path.join(process.cwd(), "work", "capcut-control", "voice-sync-media");
const TIMELINE_NAMES = new Set(["draft_content.json", "template-2.tmp"]);
const VOICE_SYNC_IDEMPOTENCY_TTL_MS = 10 * 60 * 1000;
const VOICE_SYNC_OPERATION_ID_PATTERN = /^voice-sync-[a-z0-9-]{8,120}$/i;
const voiceSyncOperations = new Map();

async function json(file) { try { return JSON.parse(await readFile(file, "utf8")); } catch { return null; } }
async function atomicJson(file, value) {
  const temp = `${file}.voice-sync-${process.pid}-${Date.now()}.tmp`;
  try {
    await writeFile(temp, `${JSON.stringify(value)}\n`, "utf8");
    await rename(temp, file);
  } catch (error) {
    await rm(temp, { force: true }).catch(() => undefined);
    throw error;
  }
}
async function timelines(root) {
  const files = [];
  async function visit(dir, depth = 0) {
    if (depth > 4) return;
    let entries = [];
    try { entries = await readdir(dir, { withFileTypes: true }); } catch { return; }
    for (const entry of entries) {
      const candidate = path.join(dir, entry.name);
      if (entry.isDirectory()) await visit(candidate, depth + 1);
      else if (TIMELINE_NAMES.has(entry.name) && await json(candidate)) files.push(candidate);
    }
  }
  await visit(root);
  return files;
}
function us(value) {
  const parsed = Number(value);
  const rounded = Number.isFinite(parsed) ? Math.round(parsed) : 0;
  return Number.isSafeInteger(rounded) ? Math.max(0, rounded) : 0;
}
function bytes(value) {
  const parsed = Number(value);
  const rounded = Number.isFinite(parsed) ? Math.round(parsed) : 0;
  return Number.isSafeInteger(rounded) ? Math.max(0, rounded) : 0;
}
function clone(value) { return JSON.parse(JSON.stringify(value)); }
function content(text, existingContent = "") {
  let parsed;
  try { parsed = JSON.parse(existingContent); } catch { parsed = null; }
  if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) parsed = {};
  parsed.text = text;
  parsed.styles = Array.isArray(parsed.styles) && parsed.styles.length
    ? parsed.styles.map((style) => ({ ...style, range: [0, text.length] }))
    : [{ fill: { content: { render_type: "solid", solid: { color: [1, 1, 1] } } }, size: 8, bold: true, range: [0, text.length] }];
  return JSON.stringify(parsed);
}
function textMaterial(prototype, text, durationUs, id = randomUUID().toUpperCase()) {
  const durationMs = Math.max(1, Math.round(us(durationUs) / 1_000));
  const material = {
    ...clone(prototype || {}),
    id,
    // Caption-generated CapCut projects use `subtitle`; ordinary text drafts
    // use `text`. Preserve the source dialect so the clone renders in both.
    type: prototype?.type === "subtitle" ? "subtitle" : "text",
    content: content(text, prototype?.content),
    base_content: "",
    name: "MOT PAR MOT",
    recognize_text: text,
    words: { start_time: [0], end_time: [durationMs], text: [text] },
    current_words: { start_time: [], end_time: [], text: [] },
    text_color: "#FFFFFF",
    text_alpha: 1,
    font_size: 8,
    alignment: 1,
    global_alpha: 1,
    is_rich_text: false,
  };
  return material;
}
function textSegment(prototype, materialId, cue, offsetUs, id = randomUUID().toUpperCase()) {
  const segment = { ...clone(prototype || { type: "text", clip: {} }), id, source_timerange: null, target_timerange: { start: us(cue.startUs + offsetUs), duration: us(cue.durationUs) }, material_id: materialId, extra_material_refs: [], render_index: 20000, track_render_index: 90, volume: 1, visible: true, clip: { scale: { x: 1, y: 1 }, rotation: 0, transform: { x: 0, y: -0.55 }, flip: { vertical: false, horizontal: false }, alpha: 1 } };
  return segment;
}
function audioMaterial(prototype, audioPath, durationUs, id = randomUUID().toUpperCase()) {
  return { ...clone(prototype || {}), id, type: prototype?.type === "extract_music" ? "extract_music" : "audio", duration: durationUs, path: audioPath, media_path: "", material_name: "voix-propre.wav", name: "VOIX OFF · MOTS SYNCHRONISÉS", has_audio: true, volume: 1, local_id: "", material_id: "", source: 0, is_copyright: false };
}
function audioSegment(prototype, materialId, durationUs, offsetUs, id = randomUUID().toUpperCase()) {
  return { ...clone(prototype || { type: "audio" }), id, source_timerange: { start: 0, duration: durationUs }, target_timerange: { start: offsetUs, duration: durationUs }, render_timerange: { start: 0, duration: 0 }, speed: 1, volume: 1, last_nonzero_volume: 1, material_id: materialId, extra_material_refs: [], keyframe_refs: [], common_keyframes: [], visible: true, render_index: 19000, track_render_index: 89, fade_in_duration: 0, fade_out_duration: 0 };
}
function projectForDraft(projects, draftId) { return projects.find((item) => String(item.draftId) === String(draftId)); }
function fingerprint({ draftId, title, audioPath, cues, offsetUs }) { return createHash("sha256").update(JSON.stringify({ draftId, title, audioPath, cues, offsetUs })).digest("hex"); }

function textFromMaterial(material) {
  try {
    const parsed = JSON.parse(String(material?.content || ""));
    return String(parsed?.text || "").trim();
  } catch {
    return "";
  }
}

function normalizedPath(value) {
  const raw = String(value || "").trim();
  return raw ? path.normalize(raw.replaceAll("/", path.sep)) : "";
}

function voiceSyncDraftMaterial(audioPath, durationUs) {
  const now = Math.floor(Date.now() / 1000);
  const normalizedAudioPath = String(audioPath).replaceAll("\\", "/");
  return {
    ai_group_type: "",
    create_time: now,
    duration: durationUs,
    enter_from: 0,
    extra_info: "voix-propre.wav",
    file_Path: normalizedAudioPath,
    height: 0,
    id: randomUUID(),
    import_time: now,
    import_time_ms: Date.now() * 1000,
    item_source: 1,
    material_color_tag: "",
    md5: "",
    metetype: "music",
    roughcut_time_range: { duration: durationUs, start: 0 },
    sub_time_range: { duration: -1, start: -1 },
    type: 0,
    width: 0,
  };
}

/** Register the staged WAV everywhere CapCut expects imported media metadata. */
export async function registerVoiceSyncMedia(projectPath, audioPath, { durationUs, timelineDurationUs = durationUs, byteCount = 0 } = {}) {
  const draftMetaPath = path.join(projectPath, "draft_meta_info.json");
  const draftMeta = await json(draftMetaPath);
  if (!draftMeta || typeof draftMeta !== "object") throw new Error("Les métadonnées du brouillon CapCut sont illisibles.");
  const normalizedAudioPath = normalizedPath(audioPath);
  const groups = Array.isArray(draftMeta.draft_materials) ? clone(draftMeta.draft_materials) : [];
  let primary = groups.find((group) => Array.isArray(group?.value) && Number(group?.type) === 0);
  if (!primary) {
    primary = { type: 0, value: [] };
    groups.unshift(primary);
  }
  primary.value = Array.isArray(primary.value) ? primary.value : [];
  const existing = groups
    .flatMap((group) => Array.isArray(group?.value) ? group.value : [])
    .find((material) => normalizedPath(material?.file_Path) === normalizedAudioPath);
  if (!existing) primary.value.push(voiceSyncDraftMaterial(audioPath, us(durationUs)));
  draftMeta.draft_materials = groups;
  const previousSize = us(draftMeta.draft_timeline_materials_size_ ?? draftMeta.draft_timeline_materials_size);
  const addedBytes = existing ? 0 : bytes(byteCount);
  const nextSize = previousSize + addedBytes;
  draftMeta.draft_timeline_materials_size_ = nextSize;
  draftMeta.draft_timeline_materials_size = nextSize;
  draftMeta.tm_duration = us(timelineDurationUs);
  await atomicJson(draftMetaPath, draftMeta);

  const rootMetaPath = path.join(path.dirname(projectPath), "root_meta_info.json");
  const rootMeta = await json(rootMetaPath);
  if (rootMeta && Array.isArray(rootMeta.all_draft_store)) {
    const projectKey = normalizedPath(projectPath);
    const index = rootMeta.all_draft_store.findIndex((entry) => normalizedPath(entry?.draft_fold_path) === projectKey);
    if (index >= 0) {
      const nextEntry = { ...rootMeta.all_draft_store[index] };
      // Keep the home-screen index exactly aligned with the draft metadata;
      // deriving it from the root copy would drift after an interrupted retry.
      nextEntry.draft_timeline_materials_size_ = nextSize;
      nextEntry.draft_timeline_materials_size = nextSize;
      nextEntry.tm_duration = us(timelineDurationUs);
      rootMeta.all_draft_store = [...rootMeta.all_draft_store];
      rootMeta.all_draft_store[index] = nextEntry;
      await atomicJson(rootMetaPath, rootMeta);
    }
  }
  return { registered: !existing, rootUpdated: Boolean(rootMeta?.all_draft_store?.some((entry) => normalizedPath(entry?.draft_fold_path) === normalizedPath(projectPath))), draftMaterialCount: primary.value.length, byteCount: addedBytes, timelineDurationUs: us(timelineDurationUs) };
}

export function auditVoiceSyncMetadata(metadata, { audioPath, durationUs, timelineDurationUs = durationUs } = {}) {
  const normalizedAudioPath = normalizedPath(audioPath);
  const materials = (Array.isArray(metadata?.draft_materials) ? metadata.draft_materials : [])
    .flatMap((group) => Array.isArray(group?.value) ? group.value : []);
  const matches = materials.filter((material) => normalizedPath(material?.file_Path) === normalizedAudioPath);
  const entry = matches.length === 1 ? matches[0] : null;
  const checks = {
    oneRegisteredAudio: Boolean(normalizedAudioPath) && matches.length === 1,
    audioType: entry?.metetype === "music",
    audioDuration: Number(entry?.duration) === us(durationUs),
    timelineDuration: Number(metadata?.tm_duration) === us(timelineDurationUs),
  };
  return { ok: Object.values(checks).every(Boolean), checks, matchCount: matches.length };
}

/**
 * Build one deterministic timeline payload. The same payload is written to
 * every CapCut mirror so a retry cannot produce divergent random IDs.
 */
export function buildVoiceSyncTimeline(data, {
  cues,
  audioPath,
  offsetUs = 0,
  audioDurationUs = 0,
  trackNames = {
    text: "VOIX OFF · MOTS SYNCHRONISÉS · BAS SÉCURISÉ",
    audio: "VOIX OFF · MOTS SYNCHRONISÉS",
  },
  replaceManagedTracks = true,
}) {
  const normalized = validateWordCues(cues);
  if (!normalized.length) throw new Error("Aucun timecode mot par mot valide n’est disponible pour CapCut.");
  const next = clone(data || {});
  const groups = next.materials && typeof next.materials === "object" ? next.materials : (next.materials = {});
  const texts = Array.isArray(groups.texts) ? groups.texts : (groups.texts = []);
  const audios = Array.isArray(groups.audios) ? groups.audios : (groups.audios = []);
  next.tracks = Array.isArray(next.tracks) ? next.tracks : [];
  const existingText = texts[0] || null;
  const existingAudio = audios[0] || null;
  const textPrototype = next.tracks.find((track) => track?.type === "text")?.segments?.[0] || null;
  const audioPrototype = next.tracks.find((track) => track?.type === "audio")?.segments?.[0] || null;
  const textTrackPrototype = next.tracks.find((track) => track?.type === "text") || { type: "text", segments: [] };
  const audioTrackPrototype = next.tracks.find((track) => track?.type === "audio") || { type: "audio", segments: [] };
  const textMaterials = normalized.map((cue) => textMaterial(existingText, cue.text, cue.durationUs));
  const textSegments = normalized.map((cue, index) => textSegment(textPrototype, textMaterials[index].id, cue, us(offsetUs)));
  if (!trackNames || typeof trackNames.text !== "string" || !trackNames.text.trim()
    || typeof trackNames.audio !== "string" || !trackNames.audio.trim() || trackNames.text === trackNames.audio) {
    throw new Error("Les noms des pistes de synchronisation vocale sont invalides.");
  }
  const textTrack = { ...clone(textTrackPrototype), id: randomUUID().toUpperCase(), type: "text", name: trackNames.text, segments: textSegments, track_render_index: 90 };
  const cueEndUs = normalized.at(-1) ? normalized.at(-1).startUs + normalized.at(-1).durationUs : 1;
  const requestedAudioDurationUs = us(audioDurationUs);
  if (requestedAudioDurationUs > 0 && requestedAudioDurationUs < cueEndUs) throw new Error("La durée audio contrôlée est plus courte que le dernier mot synchronisé.");
  const durationUs = Math.max(1, requestedAudioDurationUs || cueEndUs);
  const audio = audioMaterial(existingAudio, audioPath, durationUs);
  const audioTrack = { ...clone(audioTrackPrototype), type: "audio", id: randomUUID().toUpperCase(), name: trackNames.audio, segments: [audioSegment(audioPrototype, audio.id, durationUs, us(offsetUs))], track_render_index: 89 };
  if (replaceManagedTracks) {
    const managedNames = new Set([trackNames.text, trackNames.audio]);
    const staleMaterialIds = new Set(next.tracks
      .filter((track) => managedNames.has(String(track?.name || "")))
      .flatMap((track) => Array.isArray(track?.segments) ? track.segments.map((segment) => String(segment?.material_id || "")) : [])
      .filter(Boolean));
    next.tracks = next.tracks.filter((track) => !managedNames.has(String(track?.name || "")));
    const remainingMaterialIds = new Set(next.tracks.flatMap((track) => Array.isArray(track?.segments) ? track.segments.map((segment) => String(segment?.material_id || "")) : []).filter(Boolean));
    texts.splice(0, texts.length, ...texts.filter((material) => !staleMaterialIds.has(String(material?.id || "")) || remainingMaterialIds.has(String(material?.id || ""))));
    audios.splice(0, audios.length, ...audios.filter((material) => !staleMaterialIds.has(String(material?.id || "")) || remainingMaterialIds.has(String(material?.id || ""))));
  }
  texts.push(...textMaterials);
  audios.push(audio);
  next.tracks.push(textTrack, audioTrack);
  next.duration = Math.max(us(next.duration), durationUs + us(offsetUs));
  return { data: next, normalized, durationUs, textTrack, audioTrack, textMaterials, audio };
}

/** Verify the exact word intervals and media references after every write. */
export function auditVoiceSyncTimeline(data, {
  cues,
  audioPath,
  offsetUs = 0,
  audioDurationUs = 0,
  trackNames = {
    text: "VOIX OFF · MOTS SYNCHRONISÉS · BAS SÉCURISÉ",
    audio: "VOIX OFF · MOTS SYNCHRONISÉS",
  },
}) {
  const normalized = validateWordCues(cues);
  if (!normalized.length) throw new Error("Aucun timecode mot par mot valide n’est disponible pour l’audit CapCut.");
  const tracks = Array.isArray(data?.tracks) ? data.tracks : [];
  const textTracks = tracks.filter((track) => track?.name === trackNames.text);
  const audioTracks = tracks.filter((track) => track?.name === trackNames.audio);
  const textMaterials = new Map((Array.isArray(data?.materials?.texts) ? data.materials.texts : []).map((material) => [String(material?.id || ""), material]));
  const textSegments = textTracks.length === 1 && Array.isArray(textTracks[0].segments) ? textTracks[0].segments : [];
  const cueEndUs = normalized.at(-1) ? normalized.at(-1).startUs + normalized.at(-1).durationUs : 1;
  const expectedAudioDurationUs = Math.max(1, us(audioDurationUs) || cueEndUs);
  const wordsMatch = textSegments.length === normalized.length && textSegments.every((segment, index) => {
    const cue = normalized[index];
    const target = segment?.target_timerange || {};
    const transform = segment?.clip?.transform || {};
    const material = textMaterials.get(String(segment?.material_id || ""));
    const wordData = material?.words || {};
    return (material?.type === "text" || material?.type === "subtitle")
      && String(textFromMaterial(material)) === cue.text
      && Array.isArray(wordData.text) && String(wordData.text[0] || "") === cue.text
      && Array.isArray(wordData.start_time) && Number(wordData.start_time[0]) === 0
      && Array.isArray(wordData.end_time) && Number(wordData.end_time[0]) >= Math.max(1, Math.round(us(cue.durationUs) / 1_000))
      && Number(target.start) === us(cue.startUs + offsetUs)
      && Number(target.duration) === us(cue.durationUs)
      && Number(transform.x) === 0
      && Number(transform.y) === -0.55;
  });
  const audioMaterials = Array.isArray(data?.materials?.audios) ? data.materials.audios : [];
  const audioSegments = audioTracks.length === 1 && Array.isArray(audioTracks[0].segments) ? audioTracks[0].segments : [];
  const audioMaterialEntry = audioSegments.length === 1 ? audioMaterials.find((material) => String(material?.id || "") === String(audioSegments[0]?.material_id || "")) : null;
  const audioMatch = Boolean(audioMaterialEntry)
    && Boolean(normalizedPath(audioPath))
    && (audioMaterialEntry.type === "audio" || audioMaterialEntry.type === "extract_music")
    && normalizedPath(audioMaterialEntry.path) === normalizedPath(audioPath)
    && Number(audioSegments[0]?.target_timerange?.start) === us(offsetUs)
    && Number(audioSegments[0]?.target_timerange?.duration) === expectedAudioDurationUs;
  const checks = {
    oneTextTrack: textTracks.length === 1,
    oneAudioTrack: audioTracks.length === 1,
    wordSegments: wordsMatch,
    audioSegment: audioMatch,
  };
  return { ok: Object.values(checks).every(Boolean), checks, textSegmentCount: textSegments.length, audioSegmentCount: audioSegments.length };
}

export async function findCapcutVoiceSource(draftId) {
  const roots = defaultCapcutRoots();
  const projects = await discoverCapcutProjects(roots);
  const project = projectForDraft(projects, draftId);
  if (!project) throw new Error("Le brouillon CapCut sélectionné est introuvable.");
  const data = await json(project.draftPath);
  if (!data || !Array.isArray(data.tracks)) throw new Error("La timeline CapCut est illisible.");
  return { project, data };
}

export async function preflightCapcutVoiceSync({ draftId, title, cues, audioPath, offsetUs = 0, audioDurationSeconds = 0, operationId = "" }) {
  const requestedOperationId = String(operationId || "");
  if (requestedOperationId && !VOICE_SYNC_OPERATION_ID_PATTERN.test(requestedOperationId)) throw new Error("L’identifiant de synchronisation CapCut est invalide.");
  const capcut = capcutRunning();
  if (capcut.open) throw new Error("CapCut est ouvert. Ferme-le avant de préparer la copie sûre.");
  const { project, data } = await findCapcutVoiceSource(draftId);
  if (String(project.name) !== String(title)) throw new Error(`Liaison refusée : le titre CapCut « ${project.name} » doit être exactement identique au titre Studio « ${title} ».`);
  const timelineDurationUs = us(data.duration);
  const normalized = validateWordCues(cues, timelineDurationUs);
  if (!normalized.length) throw new Error("Aucun timecode mot par mot valide n’est disponible pour CapCut.");
  const audioStat = await stat(audioPath).catch(() => null);
  if (!audioStat?.isFile() || audioStat.size <= 0) throw new Error("Le fichier audio propre est introuvable.");
  const cueEndUs = normalized.at(-1) ? normalized.at(-1).startUs + normalized.at(-1).durationUs : 0;
  const requestedAudioDurationUs = Number.isFinite(Number(audioDurationSeconds)) && Number(audioDurationSeconds) > 0 ? us(Number(audioDurationSeconds) * 1_000_000) : 0;
  const durationUs = requestedAudioDurationUs || cueEndUs;
  if (durationUs < cueEndUs) throw new Error("La durée audio contrôlée est plus courte que le dernier mot synchronisé.");
  if (timelineDurationUs > 0 && durationUs + us(offsetUs) > timelineDurationUs + 100_000) throw new Error("Les sous-titres dépassent la durée de la timeline CapCut.");
  return { operationId: requestedOperationId || `voice-sync-${randomUUID()}`, fingerprint: fingerprint({ draftId, title, audioPath, cues: normalized, offsetUs: us(offsetUs) }), source: { draftId: project.draftId, projectPath: project.projectPath, name: project.name }, cueCount: normalized.length, durationSeconds: Number((durationUs / 1_000_000).toFixed(3)), offsetSeconds: Number((us(offsetUs) / 1_000_000).toFixed(3)), timing: wordTimingAudit(normalized, timelineDurationUs / 1_000_000) };
}

async function rollbackCopy(copy, mediaDirectory) {
  if (mediaDirectory) await rm(mediaDirectory, { recursive: true, force: true }).catch(() => undefined);
  if (!copy?.projectPath) return;
  await rm(copy.projectPath, { recursive: true, force: true }).catch(() => undefined);
  if (copy.rootMetadataBackup) {
    const root = path.dirname(copy.projectPath);
    await cp(copy.rootMetadataBackup, path.join(root, "root_meta_info.json"), { force: true }).catch(() => undefined);
    await rm(copy.rootMetadataBackup, { force: true }).catch(() => undefined);
  }
}

async function applyCapcutVoiceSyncUnlocked(options, plan) {
  const { title, cues, audioPath, offsetUs = 0, audioDurationSeconds = 0 } = options;
  const normalized = validateWordCues(cues);
  const source = plan.source;
  let copy = null;
  let mediaDirectory = "";
  try {
    copy = await cloneSpeechCapcutProject({ sourceProjectPath: source.projectPath, title });
    mediaDirectory = path.join(MEDIA_ROOT, copy.draftId);
    await mkdir(mediaDirectory, { recursive: true });
    const stagedAudio = path.join(mediaDirectory, "voix-propre.wav");
    await copyFile(audioPath, stagedAudio);
    const files = await timelines(copy.projectPath);
    if (!files.length) throw new Error("Aucune timeline CapCut exploitable dans la copie sûre.");
    const sourceTimeline = (await Promise.all(files.map((file) => json(file)))).find(Boolean);
    if (!sourceTimeline) throw new Error("Les miroirs de timeline CapCut sont illisibles.");
    const built = buildVoiceSyncTimeline(sourceTimeline, {
      cues: normalized,
      audioPath: stagedAudio,
      offsetUs,
      audioDurationUs: Number.isFinite(Number(audioDurationSeconds)) && Number(audioDurationSeconds) > 0 ? us(Number(audioDurationSeconds) * 1_000_000) : 0,
    });
    for (const file of files) await atomicJson(file, built.data);
    const stagedStat = await stat(stagedAudio);
    const metadataRegistration = await registerVoiceSyncMedia(copy.projectPath, stagedAudio, {
      durationUs: built.durationUs,
      timelineDurationUs: built.data.duration,
      byteCount: stagedStat.size,
    });
    const metadataAudit = auditVoiceSyncMetadata(await json(path.join(copy.projectPath, "draft_meta_info.json")), {
      audioPath: stagedAudio,
      durationUs: built.durationUs,
      timelineDurationUs: built.data.duration,
    });
    if (!metadataAudit.ok || !metadataRegistration.rootUpdated) {
      throw new Error(`La vérification des métadonnées CapCut a détecté une incohérence après écriture (${JSON.stringify({ ...metadataAudit.checks, rootUpdated: metadataRegistration.rootUpdated })}). La copie partielle a été annulée automatiquement.`);
    }
    const audits = await Promise.all(files.map(async (file) => auditVoiceSyncTimeline(await json(file), {
      cues: normalized,
      audioPath: stagedAudio,
      offsetUs,
      audioDurationUs: built.durationUs,
    })));
    const failedAudit = audits.find((audit) => !audit?.ok);
    if (failedAudit) throw new Error(`La vérification CapCut a détecté une incohérence après écriture (${JSON.stringify(failedAudit.checks)}). La copie partielle a été annulée automatiquement.`);
    return { ...plan, result: { draftId: copy.draftId, projectPath: copy.projectPath, title, audioPath: stagedAudio, textTrackCount: 1, textSegmentCount: normalized.length, audioTrackCount: 1, protectedSourceDraftId: source.draftId, safeCopy: true, audit: { ok: true, timelineCount: files.length, textSegmentCount: normalized.length, audioSegmentCount: 1, metadata: metadataAudit } } };
  } catch (error) {
    await rollbackCopy(copy, mediaDirectory);
    throw error;
  }
}

export async function applyCapcutVoiceSync(options = {}) {
  const requestedOperationId = String(options.operationId || "");
  const operationId = requestedOperationId || `voice-sync-${randomUUID()}`;
  const normalized = validateWordCues(options.cues);
  const expectedFingerprint = fingerprint({ draftId: options.draftId, title: options.title, audioPath: options.audioPath, cues: normalized, offsetUs: us(options.offsetUs) });
  const existing = voiceSyncOperations.get(operationId);
  if (existing) {
    if (existing.fingerprint !== expectedFingerprint) throw new Error("La clé de synchronisation CapCut est déjà utilisée pour une autre voix ou un autre décalage.");
    return existing.promise;
  }
  // A double click can produce two different preflight ids. Coalesce those
  // requests by content as well as by the explicit id before either can clone.
  const sameContent = [...voiceSyncOperations.values()].find((entry) => entry.fingerprint === expectedFingerprint);
  if (sameContent) return sameContent.promise;
  // Reserve the key before awaiting preflight. This closes the race where two
  // simultaneous clicks could both clone the same source draft.
  const entry = { fingerprint: expectedFingerprint, promise: null };
  const promise = (async () => {
    const plan = await preflightCapcutVoiceSync({ ...options, operationId });
    if (plan.fingerprint !== expectedFingerprint) throw new Error("Le contenu de la synchronisation a changé entre les contrôles.");
    return applyCapcutVoiceSyncUnlocked({ ...options, operationId }, { ...plan, operationId });
  })();
  entry.promise = promise;
  voiceSyncOperations.set(operationId, entry);
  void promise.then(
    () => setTimeout(() => { if (voiceSyncOperations.get(operationId) === entry) voiceSyncOperations.delete(operationId); }, VOICE_SYNC_IDEMPOTENCY_TTL_MS).unref?.(),
    () => { if (voiceSyncOperations.get(operationId) === entry) voiceSyncOperations.delete(operationId); },
  );
  return promise;
}
