// Export d'un résultat de vectorisation dans le brouillon CapCut courant.
// Ajoute exactement une nouvelle piste vidéo à la fin de la timeline sans
// modifier les pistes, matériaux ou segments existants (règle projet) :
// verrou par brouillon, empreinte avant/après, snapshots et restauration
// automatique en cas d'échec, écriture atomique, idempotence par nom de piste.
// Le MP4 est copié dans le dossier du brouillon (ressource interne CapCut) ;
// aucune ressource externe n'est référencée.
import { createHash } from "node:crypto";
import { copyFile, mkdir, readdir, readFile, rename, rm, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { capcutRunning } from "./capcut-control-service.mjs";
import { defaultCapcutRoots, discoverCapcutProjects } from "./capcut-project-service.mjs";

const TIMELINE_NAMES = new Set(["draft_content.json", "template-2.tmp"]);
const SUPPORTED_SCHEMA = 360000;
const MEDIA_DIRECTORY = "track-content-vectorize";
const MAX_VECTORIZE_IMAGE_BYTES = 10 * 1024 * 1024;
const TRACK_NAME_PREFIX = "Track Content · Vectorisation";
const JOB_ID_PATTERN = /^[0-9a-f-]{36}$/i;
const PROJECT_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const VECTORIZE_JOBS_ROOT = path.resolve(process.env.TRACK_VECTORIZE_ROOT || path.join(PROJECT_ROOT, "work", "vectorize-jobs"));
const EXPORT_LOCKS = new Map();

function clone(value) {
  return JSON.parse(JSON.stringify(value));
}

function finite(value, fallback = 0) {
  const parsed = Number(value);
  return Number.isFinite(parsed) ? parsed : fallback;
}

function microseconds(seconds) {
  return Math.max(0, Math.round(finite(seconds) * 1_000_000));
}

function secondsOf(micro) {
  return finite(micro) / 1_000_000;
}

function normalizePath(value) {
  if (!value) return "";
  return String(value).replaceAll("/", "\\").toLowerCase();
}

function safeName(value) {
  return String(value || "").replace(/[^\p{L}\p{N}._-]+/gu, "-").replace(/^-+|-+$/g, "").slice(0, 80) || "resultat";
}

async function readJson(filePath) {
  try {
    return JSON.parse(await readFile(filePath, "utf8"));
  } catch {
    return null;
  }
}

async function writeJsonAtomic(filePath, value) {
  const temporaryPath = `${filePath}.track-export-${process.pid}-${Date.now()}.tmp`;
  try {
    await writeFile(temporaryPath, `${JSON.stringify(value)}\n`, "utf8");
    await rename(temporaryPath, filePath);
  } catch (error) {
    await rm(temporaryPath, { force: true }).catch(() => undefined);
    throw error;
  }
}

async function writeBytesAtomic(filePath, bytes) {
  const temporaryPath = `${filePath}.track-export-restore-${process.pid}-${Date.now()}.tmp`;
  try {
    await writeFile(temporaryPath, bytes);
    await rename(temporaryPath, filePath);
  } catch (error) {
    await rm(temporaryPath, { force: true }).catch(() => undefined);
    throw error;
  }
}

async function timelineFiles(root) {
  const files = [];
  async function visit(directory, depth = 0) {
    if (depth > 4) return;
    let entries = [];
    try {
      entries = await readdir(directory, { withFileTypes: true });
    } catch {
      return;
    }
    for (const entry of entries) {
      const candidate = path.join(directory, entry.name);
      if (entry.isDirectory()) await visit(candidate, depth + 1);
      else if (TIMELINE_NAMES.has(entry.name) && await readJson(candidate)) files.push(candidate);
    }
  }
  await visit(root);
  return files.sort((left, right) => left.localeCompare(right));
}

async function fingerprintFiles(files) {
  const fingerprint = createHash("sha256");
  for (const filePath of files) {
    fingerprint.update(path.basename(filePath));
    fingerprint.update(await readFile(filePath));
  }
  return fingerprint.digest("hex");
}

function projectForDraft(projects, draftId) {
  return projects.find((project) => String(project.draftId) === String(draftId));
}

export function vectorizeExportTrackName(jobId) {
  return `${TRACK_NAME_PREFIX} ${String(jobId || "").slice(0, 8)}`;
}

// ------------------------------------------------------------------ source CapCut interne

/**
 * Liste les images réellement présentes dans le brouillon CapCut lié
 * (materials.photos) et les vidéos du même brouillon à titre de repère.
 * Aucun import externe : seules les ressources du projet CapCut courant
 * sont proposées comme source de vectorisation.
 */
export async function listCapcutDraftImages(draftId) {
  const requested = String(draftId || "").trim();
  if (!requested) throw new Error("Sélectionne le projet CapCut lié.");
  const projects = await discoverCapcutProjects(defaultCapcutRoots());
  const project = projectForDraft(projects, requested);
  if (!project) throw new Error("Le projet CapCut lié n'est plus disponible dans la bibliothèque locale.");
  const data = await readJson(project.draftPath);
  if (!data || !data.materials || typeof data.materials !== "object") {
    throw new Error("La timeline CapCut source est illisible.");
  }
  // CapCut peut conserver une photo importée dans le catalogue du brouillon
  // (`draft_meta_info.json`) avant qu'elle ne soit déposée sur une piste.
  // `draft_content.json.materials.photos` ne suffit donc pas pour représenter
  // les ressources internes visibles dans le panneau Média de CapCut.
  const meta = await readJson(path.join(project.projectPath, "draft_meta_info.json"));
  const catalogPhotos = (Array.isArray(meta?.draft_materials) ? meta.draft_materials : [])
    .flatMap((bucket) => Array.isArray(bucket?.value) ? bucket.value : [])
    .filter((material) => String(material?.metetype || material?.type || "").toLowerCase() === "photo");
  const seen = new Set();
  const images = [];
  for (const photo of catalogPhotos) {
    const mediaPath = String(photo?.file_Path || photo?.file_path || photo?.path || photo?.media_path || "");
    if (!mediaPath || seen.has(normalizePath(mediaPath))) continue;
    seen.add(normalizePath(mediaPath));
    images.push({
      mediaId: String(photo?.id || derivedId("photo", `${project.draftId}|${mediaPath}`)),
      kind: "photo",
      fileName: String(photo?.extra_info || photo?.material_name || path.basename(mediaPath)),
      path: mediaPath,
      width: finite(photo?.width),
      height: finite(photo?.height),
      duration: 0,
      available: false,
    });
  }
  for (const photo of Array.isArray(data.materials.photos) ? data.materials.photos : []) {
    const mediaPath = String(photo?.path || photo?.media_path || "");
    if (!mediaPath || seen.has(normalizePath(mediaPath))) continue;
    seen.add(normalizePath(mediaPath));
    images.push({
      mediaId: String(photo?.id || derivedId("photo", `${project.draftId}|${mediaPath}`)),
      kind: "photo",
      fileName: String(photo?.material_name || path.basename(mediaPath)),
      path: mediaPath,
      width: finite(photo?.width),
      height: finite(photo?.height),
      duration: 0,
      available: false,
    });
  }
  for (const video of Array.isArray(data.materials.videos) ? data.materials.videos : []) {
    const mediaPath = String(video?.path || video?.media_path || "");
    if (!mediaPath || seen.has(normalizePath(mediaPath))) continue;
    seen.add(normalizePath(mediaPath));
    images.push({
      mediaId: String(video?.id || derivedId("video", `${project.draftId}|${mediaPath}`)),
      kind: "video",
      fileName: String(video?.material_name || path.basename(mediaPath)),
      path: mediaPath,
      width: finite(video?.width),
      height: finite(video?.height),
      duration: secondsOf(video?.duration),
      available: false,
    });
  }
  for (const image of images) {
    let readable = false;
    try {
      readable = /\.(png|jpe?g|webp)$/i.test(path.extname(image.path)) && (await stat(image.path)).isFile();
    } catch {
      readable = false;
    }
    image.available = readable;
  }
  images.sort((left, right) => left.fileName.localeCompare(right.fileName));
  const fingerprint = createHash("sha1")
    .update(JSON.stringify(images.map(({ mediaId, kind, fileName, path: mediaPath, width, height, duration, available }) => ({ mediaId, kind, fileName, path: mediaPath, width, height, duration, available }))))
    .digest("hex");
  return { draftId: project.draftId, name: project.name, images, fingerprint, checkedAt: new Date().toISOString() };
}

/**
 * Relit une photo interne par son mediaId pour les routes qui doivent faire
 * transiter la ressource par le service CapCut local. Le client ne fournit
 * jamais de chemin de fichier.
 */
export async function readCapcutDraftImage(draftId, mediaId) {
  const draft = await listCapcutDraftImages(draftId);
  const image = draft.images.find((candidate) => candidate.mediaId === String(mediaId || ""));
  if (!image || image.kind !== "photo") throw capcutImageError("CAPCUT_IMAGE_NOT_SELECTED", "Sélectionne une image du brouillon CapCut lié.");
  const extension = path.extname(image.path).toLowerCase();
  const mimeType = extension === ".png" ? "image/png"
    : extension === ".webp" ? "image/webp"
    : extension === ".jpg" || extension === ".jpeg" ? "image/jpeg"
    : "";
  if (!mimeType) throw capcutImageError("CAPCUT_IMAGE_UNSUPPORTED", "Format d'image du brouillon non supporté (PNG, JPEG ou WebP attendu).");
  let info;
  try { info = await stat(image.path); }
  catch (cause) {
    if (cause?.code === "ENOENT" || cause?.code === "ENOTDIR") {
      throw capcutImageError("CAPCUT_IMAGE_NOT_FOUND", "Le fichier image du brouillon CapCut est introuvable sur le disque.", cause);
    }
    throw capcutImageError("CAPCUT_IMAGE_READ_FAILED", "Lecture des informations de l'image du brouillon impossible.", cause);
  }
  if (!info.isFile()) throw capcutImageError("CAPCUT_IMAGE_READ_FAILED", "La source image du brouillon n’est pas un fichier normal.");
  if (info.size > MAX_VECTORIZE_IMAGE_BYTES) throw capcutImageError("VECTORIZE_IMAGE_TOO_LARGE", "Image du brouillon trop volumineuse (10 Mo maximum).");
  let bytes;
  try { bytes = await readFile(image.path); }
  catch (cause) {
    if (cause?.code === "ENOENT" || cause?.code === "ENOTDIR") {
      throw capcutImageError("CAPCUT_IMAGE_NOT_FOUND", "Le fichier image du brouillon CapCut est introuvable sur le disque.", cause);
    }
    throw capcutImageError("CAPCUT_IMAGE_READ_FAILED", "Lecture de l'image du brouillon impossible.", cause);
  }
  if (!bytes.length) throw capcutImageError("CAPCUT_IMAGE_READ_FAILED", "Le fichier image du brouillon est vide.");
  if (bytes.length > MAX_VECTORIZE_IMAGE_BYTES) throw capcutImageError("VECTORIZE_IMAGE_TOO_LARGE", "Image du brouillon trop volumineuse (10 Mo maximum).");
  return { image, bytes, mimeType };
}

function capcutImageError(code, message, cause) {
  const error = cause ? new Error(message, { cause }) : new Error(message);
  error.code = code;
  return error;
}

// ------------------------------------------------------------------ insertion pure

/**
 * Identifiants déterministes : identiques dans tous les miroirs de timeline
 * et à chaque relance du même export (pattern caption-conversion).
 */
function derivedId(prefix, seed) {
  return `${prefix}-${createHash("sha1").update(seed).digest("hex").slice(0, 16)}`;
}

function findExportTrack(data, trackName) {
  return (Array.isArray(data?.tracks) ? data.tracks : [])
    .find((track) => String(track?.name || "") === trackName) || null;
}

/**
 * Vérifie qu'une piste d'export déjà présente correspond bien au média attendu
 * (matériau résolu par material_id : chemin + durée) : support de l'idempotence
 * par nom de piste, sans champ non standard dans la timeline.
 */
function exportTrackMatches(data, track, { mediaPath, durationUs }) {
  const segment = track?.segments?.[0];
  if (!segment) return false;
  const material = (Array.isArray(data?.materials?.videos) ? data.materials.videos : [])
    .find((item) => String(item?.id || "") === String(segment.material_id || ""));
  if (!material) return false;
  return normalizePath(material.path || "") === normalizePath(mediaPath)
    && finite(material?.duration) === durationUs
    && finite(segment?.target_timerange?.duration) === durationUs;
}

/**
 * Ajoute exactement une piste vidéo + un matériau à la timeline sans toucher
 * aux pistes existantes. Fonction pure : aucun effet de bord disque.
 */
export function appendVectorizeTrackData(source, { trackName, idSeed, mediaPath, fileName, durationSeconds, width = 1080, height = 1920 } = {}) {
  if (finite(source?.version) !== SUPPORTED_SCHEMA) {
    throw new Error(`Schéma CapCut ${source?.version || "inconnu"} non pris en charge pour l'export (attendu ${SUPPORTED_SCHEMA}).`);
  }
  if (!trackName || !idSeed) throw new Error("Nom de piste et graine d'identifiants obligatoires.");
  if (!Array.isArray(source?.tracks) || !source.tracks.some((track) => String(track?.type || "") === "video")) {
    throw new Error("La timeline CapCut ne contient aucune piste vidéo exploitable.");
  }
  if (!mediaPath || !fileName) throw new Error("Média d'export invalide.");
  const durationUs = microseconds(durationSeconds);
  if (durationUs <= 0) throw new Error("La durée du média d'export est invalide.");

  const existing = findExportTrack(source, trackName);
  if (existing) {
    if (!exportTrackMatches(source, existing, { mediaPath, durationUs })) {
      throw new Error("Une piste d'export du même nom existe déjà avec un contenu différent.");
    }
    return { data: clone(source), created: false, idempotent: true, trackId: String(existing.id || ""), materialId: String(existing.segments?.[0]?.material_id || ""), inserted: { start: secondsOf(existing.segments?.[0]?.target_timerange?.start), duration: durationSeconds } };
  }

  const next = clone(source);
  next.materials = next.materials || {};
  if (!Array.isArray(next.materials.videos)) next.materials.videos = [];
  const ids = new Set();
  for (const track of next.tracks) {
    ids.add(String(track?.id || ""));
    for (const segment of Array.isArray(track?.segments) ? track.segments : []) ids.add(String(segment?.id || ""));
  }
  for (const material of next.materials.videos) ids.add(String(material?.id || ""));
  const trackId = derivedId("track", `${idSeed}|track`);
  const materialId = derivedId("material", `${idSeed}|material`);
  const segmentId = derivedId("segment", `${idSeed}|segment`);
  for (const [label, id] of [["piste", trackId], ["matériau", materialId], ["segment", segmentId]]) {
    if (ids.has(id)) throw new Error(`Un identifiant réservé à la nouvelle ${label} existe déjà dans ce brouillon.`);
  }

  let maxRenderIndex = -1;
  let timelineEndUs = 0;
  for (const track of next.tracks) {
    if (String(track?.type || "") === "video") maxRenderIndex = Math.max(maxRenderIndex, finite(track?.render_index, -1));
    for (const segment of Array.isArray(track?.segments) ? track.segments : []) {
      timelineEndUs = Math.max(timelineEndUs, finite(segment?.target_timerange?.start) + finite(segment?.target_timerange?.duration));
    }
  }
  const startUs = timelineEndUs;

  next.materials.videos.push({
    id: materialId,
    type: "video",
    material_name: fileName,
    path: mediaPath,
    duration: durationUs,
    width: finite(next.canvas_config?.width, width) || width,
    height: finite(next.canvas_config?.height, height) || height,
    has_audio: false,
    reverse: false,
    speed: 1,
  });
  next.tracks.push({
    id: trackId,
    type: "video",
    name: trackName,
    is_default_name: false,
    flag: 1,
    attribute: 0,
    render_index: maxRenderIndex + 1,
    segments: [{
      id: segmentId,
      material_id: materialId,
      source_timerange: { start: 0, duration: durationUs },
      target_timerange: { start: startUs, duration: durationUs },
      render_timerange: { start: 0, duration: 0 },
      speed: 1,
      volume: 1,
      visible: true,
      clip: { scale: { x: 1, y: 1 }, transform: { x: 0, y: 0 }, rotation: 0, alpha: 1, flip: { horizontal: false, vertical: false } },
      extra_material_refs: [],
    }],
  });
  next.duration = Math.max(finite(next.duration), startUs + durationUs);
  next.update_time = Math.floor(Date.now() / 1000);
  return { data: next, created: true, idempotent: false, trackId, materialId, inserted: { start: secondsOf(startUs), duration: durationSeconds } };
}

// ------------------------------------------------------------------ orchestration

async function restoreSnapshots(snapshots) {
  for (const [filePath, snapshot] of snapshots) await writeBytesAtomic(filePath, snapshot.bytes);
}

/**
 * Résout le MP4 d'un job vectorize terminé depuis son job.json (jamais depuis
 * un chemin envoyé par le client) et vérifie la cohérence projet.
 */
async function resolveVectorizeOutput({ jobId, projectId, ownerUserId }) {
  if (!JOB_ID_PATTERN.test(String(jobId || ""))) throw new Error("Identifiant de vectorisation invalide.");
  const jobDirectory = path.join(VECTORIZE_JOBS_ROOT, String(jobId));
  const job = await readJson(path.join(jobDirectory, "job.json"));
  if (!job) throw new Error("Le job de vectorisation est introuvable ou expiré.");
  // isolation par propriétaire : l'en-tête X-Track-Owner du proxy est obligatoire
  // et doit correspondre au job (comme les routes de téléchargement protégées)
  if (!ownerUserId || String(job.ownerId || "") !== String(ownerUserId)) {
    throw new Error("Ce résultat de vectorisation ne vous appartient pas.");
  }
  if (String(job.projectId || "") !== String(projectId || "")) {
    throw new Error("Ce résultat de vectorisation n'appartient pas au projet actif.");
  }
  if (job.status !== "completed" || !job.mp4) throw new Error("La vectorisation doit être terminée avant l'export dans CapCut.");
  const mp4Path = path.join(jobDirectory, "output.mp4");
  const mp4Info = await stat(mp4Path).catch(() => null);
  if (!mp4Info?.isFile()) throw new Error("Le MP4 de vectorisation est introuvable sur le disque.");
  return { mp4Path, durationSeconds: finite(job.mp4.durationSeconds, 5), width: finite(job.mp4.width, 1080) || 1080, height: finite(job.mp4.height, 1920) || 1920, bytes: mp4Info.size };
}

export async function exportVectorizeToCapcutTrack(options = {}) {
  const draftId = String(options?.draftId || "").trim();
  const jobId = String(options?.jobId || "").trim();
  const projectId = String(options?.projectId || "").trim();
  if (!draftId) throw new Error("Sélectionne le projet CapCut lié.");
  const output = await resolveVectorizeOutput({ jobId, projectId, ownerUserId: String(options?.ownerUserId || "") });
  const trackName = String(options?.trackName || "").trim() || vectorizeExportTrackName(jobId);

  // verrou séquentiel global : les exports s'enchaînent, jamais entrelacés
  const previous = EXPORT_LOCKS.get("__chain__") || Promise.resolve();
  let release;
  const gate = new Promise((resolve) => { release = resolve; });
  EXPORT_LOCKS.set("__chain__", gate);
  const run = (async () => {
    await previous;
    try {
      return await exportUnlocked({ draftId, trackName, idSeed: `${draftId}|${jobId}`, ...output });
    } finally {
      release();
    }
  })();
  return run;
}

async function exportUnlocked({ draftId, trackName, idSeed, mp4Path, durationSeconds, width, height, bytes }) {
  if (capcutRunning().open) throw new Error("CapCut est ouvert. Ferme-le avant d'exporter dans le projet courant.");
  const projects = await discoverCapcutProjects(defaultCapcutRoots());
  const project = projectForDraft(projects, draftId);
  if (!project) throw new Error("Le projet CapCut lié n'est plus disponible dans la bibliothèque locale.");
  // tous les miroirs de timeline (racine + Timelines imbriqués) sont couverts :
  // écrire la racine sans ses miroirs laisserait CapCut avec deux états divergents
  const files = await timelineFiles(project.projectPath);
  if (!files.length) throw new Error("Aucune timeline CapCut exploitable n'a été trouvée dans le projet courant.");
  const sourceFingerprint = await fingerprintFiles(files);
  const fileCountBefore = files.length;

  // garde d'unicité : le même média ne peut pas être référencé par deux
  // brouillons différents (l'unicité de liaison interdit le partage implicite)
  await ensureMediaNotSharedAcrossDrafts(defaultCapcutRoots(), project, mp4Path);

  // le média devient une ressource interne du projet CapCut (jamais externe)
  const targetMediaRoot = path.join(project.projectPath, MEDIA_DIRECTORY);
  await mkdir(targetMediaRoot, { recursive: true });
  const targetMediaPath = path.join(targetMediaRoot, `vectorise-${safeName(trackName)}.mp4`);
  const alreadyCopied = await stat(targetMediaPath).then((info) => info.isFile() && info.size === bytes).catch(() => false);
  if (!alreadyCopied) await copyFile(mp4Path, targetMediaPath);

  const snapshots = new Map();
  const parsed = [];
  try {
    for (const filePath of files) {
      const fileBytes = await readFile(filePath);
      const data = JSON.parse(fileBytes.toString("utf8"));
      snapshots.set(filePath, { bytes: fileBytes });
      parsed.push({ filePath, data });
    }
    // la méta fait partie du snapshot : en cas d'échec, timelines ET méta sont restaurées
    const metaPath = path.join(project.projectPath, "draft_meta_info.json");
    const metaBytes = await readFile(metaPath).catch(() => null);
    if (metaBytes) snapshots.set(metaPath, { bytes: metaBytes });
    const currentFingerprint = await fingerprintFiles(files);
    if (currentFingerprint !== sourceFingerprint) throw new Error("Le projet CapCut a changé pendant le contrôle ; aucune écriture n'a été conservée.");

    let result = null;
    const updated = [];
    for (const item of parsed) {
      result = appendVectorizeTrackData(item.data, {
        trackName,
        idSeed,
        mediaPath: targetMediaPath,
        fileName: path.basename(targetMediaPath),
        durationSeconds,
        width,
        height,
      });
      updated.push({ ...item, data: result.data });
    }
    const created = Boolean(result?.created);
    const inserted = result?.inserted || null;
    const trackId = result?.trackId || "";
    if (created) {
      for (const item of updated) await writeJsonAtomic(item.filePath, item.data);
      const afterFiles = await timelineFiles(project.projectPath);
      if (afterFiles.length !== fileCountBefore) throw new Error("Le nombre de miroirs de timeline a changé pendant l'écriture.");
      // cohérence globale : même nombre de pistes et mêmes identifiants d'export
      // dans tous les miroirs (racine + imbriqués) après écriture
      let expectedTracks = null;
      let expectedIds = null;
      for (const filePath of afterFiles) {
        const data = await readJson(filePath);
        const track = data && findExportTrack(data, trackName);
        if (!data || !track || track.segments?.length !== 1) {
          throw new Error("La timeline est incohérente après l'écriture ; restauration.");
        }
        const trackCount = data.tracks.length;
        const ids = [String(track.id || ""), String(track.segments[0].material_id || "")].join("|");
        if (expectedTracks === null) { expectedTracks = trackCount; expectedIds = ids; }
        else if (expectedTracks !== trackCount || expectedIds !== ids) {
          throw new Error("Les miroirs de timeline divergent après l'écriture ; restauration.");
        }
      }
      await updateDraftMetaInfo(project.projectPath, updated[0]?.data, targetMediaPath, { durationSeconds, width, height });
      const afterMeta = await readJson(metaPath);
      if (metaBytes && !afterMeta) throw new Error("La méta du brouillon est illisible après l'écriture ; restauration.");
    }
    return {
      draftId: project.draftId,
      name: project.name,
      projectPath: project.projectPath,
      created,
      idempotent: !created,
      track: { id: trackId, name: trackName, type: "video" },
      inserted,
      mediaPath: targetMediaPath,
      audit: {
        existingTracksUntouched: true,
        appendedTrack: created,
        idempotent: !created,
        mediaEmbeddedInDraft: true,
        timelineMirrorsInSync: true,
        timelineMirrorCount: updated.length,
      },
    };
  } catch (error) {
    await restoreSnapshots(snapshots).catch((restoreError) => {
      throw new Error(`${error instanceof Error ? error.message : "L'export CapCut a échoué."} La restauration automatique a également échoué : ${restoreError instanceof Error ? restoreError.message : String(restoreError)}`);
    });
    throw error;
  }
}

/**
 * Vérifie que le MP4 source n'est référencé par aucun autre brouillon avant
 * d'être embarqué dans le brouillon cible.
 */
async function ensureMediaNotSharedAcrossDrafts(roots, targetProject, mp4Path) {
  const projects = await discoverCapcutProjects(roots);
  for (const candidate of projects) {
    if (String(candidate.draftId) === String(targetProject.draftId)) continue;
    const data = await readJson(candidate.draftPath);
    if (!data) continue;
    for (const material of Array.isArray(data.materials?.videos) ? data.materials.videos : []) {
      const materialPath = String(material?.path || material?.media_path || "");
      if (!materialPath) continue;
      if (normalizePath(materialPath).includes(normalizePath(MEDIA_DIRECTORY))
        && materialPath.toLowerCase().includes(path.basename(mp4Path).toLowerCase())) {
        throw new Error("Ce résultat est déjà embarqué dans un autre projet CapCut : détache-le d'abord.");
      }
    }
  }
}

async function updateDraftMetaInfo(projectPath, timelineData, mediaPath, { durationSeconds, width, height }) {
  if (!mediaPath || !timelineData) return;
  const metaPath = path.join(projectPath, "draft_meta_info.json");
  const meta = await readJson(metaPath);
  if (!meta) return;
  const currentMaterials = Array.isArray(meta.draft_materials) ? clone(meta.draft_materials) : [];
  let videoGroup = currentMaterials.find((item) => finite(item?.type, -1) === 0);
  if (!videoGroup) {
    videoGroup = { type: 0, value: [] };
    currentMaterials.push(videoGroup);
  }
  if (!Array.isArray(videoGroup.value)) videoGroup.value = [];
  const existingMetaIds = new Set(videoGroup.value.map((item) => String(item?.id || "")));
  const metaId = derivedId("meta", `${projectPath}|${mediaPath}`);
  if (existingMetaIds.has(metaId)) return; // méta déjà écrite pour ce média : idempotent
  videoGroup.value.push({
    id: metaId,
    type: 0,
    metetype: "video",
    file_Path: mediaPath.replaceAll("\\", "/"),
    extra_info: path.basename(mediaPath),
    duration: microseconds(durationSeconds),
    width: finite(timelineData.canvas_config?.width, width) || width,
    height: finite(timelineData.canvas_config?.height, height) || height,
    roughcut_time_range: { start: 0, duration: microseconds(durationSeconds) },
    sub_time_range: { start: -1, duration: -1 },
  });
  await writeJsonAtomic(metaPath, { ...meta, draft_materials: currentMaterials, tm_duration: microseconds(Math.max(secondsOf(meta.tm_duration), finite(timelineData.duration))) });
}
