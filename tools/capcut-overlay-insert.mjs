#!/usr/bin/env node

// Insertion réutilisable de médias overlay sur UNE nouvelle piste CapCut,
// à des positions absolues (pas de concaténation). Patterns de sécurité
// identiques à capcut-production-export.mjs : verrou, empreinte, snapshots,
// restauration automatique, contrôle des 4 miroirs, pistes existantes intactes.
import { createHash } from "node:crypto";
import { copyFile, mkdir, open, readFile, readdir, rename, rm, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { capcutRunning } from "./capcut-control-service.mjs";
import { defaultCapcutRoots, discoverCapcutProjects } from "./capcut-project-service.mjs";
import { probeVideo } from "./video-media-probe.mjs";

const ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const PROJECTS_ROOT = path.join(ROOT, "project");
const SUPPORTED_SCHEMA = 360000;
const MEDIA_DIRECTORY = "track-content-production";
const TIMELINE_NAMES = new Set(["draft_content.json", "template-2.tmp"]);
const ALLOWED_EXTENSIONS = new Set([".mov", ".mp4", ".webm"]);

function finite(value, fallback = 0) {
  const number = Number(value);
  return Number.isFinite(number) ? number : fallback;
}

function microseconds(seconds) {
  return Math.max(0, Math.round(finite(seconds) * 1_000_000));
}

function normalizePath(value) {
  return String(value || "").replaceAll("/", "\\").toLowerCase();
}

function inside(parent, child) {
  const relative = path.relative(path.resolve(parent), path.resolve(child));
  return relative === "" || (!relative.startsWith(`..${path.sep}`) && relative !== ".." && !path.isAbsolute(relative));
}

function deterministicId(prefix, seed) {
  return `${prefix}-${createHash("sha1").update(seed).digest("hex").slice(0, 16)}`;
}

async function readJson(filePath) {
  try {
    return JSON.parse(await readFile(filePath, "utf8"));
  } catch {
    return null;
  }
}

async function writeJsonAtomic(filePath, value) {
  const temporaryPath = `${filePath}.track-content-${process.pid}-${Date.now()}.tmp`;
  try {
    await writeFile(temporaryPath, `${JSON.stringify(value)}\n`, "utf8");
    await rename(temporaryPath, filePath);
  } catch (error) {
    await rm(temporaryPath, { force: true }).catch(() => undefined);
    throw error;
  }
}

async function timelineFiles(projectPath) {
  const files = [];
  for (const entry of await readdir(projectPath, { withFileTypes: true })) {
    if (!entry.isFile() || !TIMELINE_NAMES.has(entry.name)) continue;
    files.push(path.join(projectPath, entry.name));
  }
  const nestedRoot = path.join(projectPath, "Timelines");
  try {
    for (const entry of await readdir(nestedRoot, { withFileTypes: true })) {
      if (!entry.isDirectory()) continue;
      for (const name of TIMELINE_NAMES) {
        const candidate = path.join(nestedRoot, entry.name, name);
        const info = await stat(candidate).catch(() => null);
        if (info?.isFile()) files.push(candidate);
      }
    }
  } catch {
    // pas de dossier Timelines : un seul miroir
  }
  return files;
}

async function fingerprint(files) {
  const hash = createHash("sha256");
  for (const filePath of files.sort()) {
    hash.update(await readFile(filePath));
  }
  return hash.digest("hex");
}

function parseArgs(argv) {
  const manifestFlag = argv.indexOf("--manifest");
  const manifestPath = manifestFlag >= 0 ? argv[manifestFlag + 1] : "";
  if (!manifestPath) throw new Error("Utilisation : pnpm run capcut:overlay-insert -- --manifest <chemin-overlay-manifest.json>");
  return path.resolve(manifestPath);
}

function findTrack(data, trackName) {
  return (Array.isArray(data?.tracks) ? data.tracks : []).find((track) => String(track?.name || "") === trackName) || null;
}

function projectIdentity(infoText) {
  const match = (pattern) => infoText.match(pattern)?.[1]?.trim() || "";
  return {
    localProjectId: match(/^- Identifiant local du dossier\s*:\s*`([^`]+)`/m),
    title: match(/^- Titre exact du projet\s*:\s*`([^`]+)`/m),
    capcutTitle: match(/^- Titre CapCut vérifié\s*:\s*`([^`]+)`/m),
    projectId: match(/Identifiant Studio \(`projectId`\)\s*:\s*`([^`]+)`/),
    draftId: match(/Identifiant CapCut \(`draftId`\)\s*:\s*`([^`]+)`/),
  };
}

function validateOverlayManifest(manifest, manifestPath) {
  if (Number(manifest?.schemaVersion) !== 1) throw new Error("Version de manifeste overlay non prise en charge (schemaVersion 1 attendu).");
  if (!/^\d{8,}$/.test(String(manifest?.localProjectId || ""))) throw new Error("Identifiant de dossier-projet invalide ou manquant (champ localProjectId).");
  if (!String(manifest?.projectId || "") || !String(manifest?.draftId || "") || !String(manifest?.title || "") || !String(manifest?.trackName || "").trim() || String(manifest.trackName).length > 120) {
    throw new Error("Le manifeste ne contient pas l'identité complète du projet lié.");
  }
  const projectDirectory = path.join(PROJECTS_ROOT, String(manifest.localProjectId));
  if (!inside(projectDirectory, manifestPath)) throw new Error("Le manifeste doit rester dans son dossier de production.");
  const canvas = manifest.canvas || {};
  if (Number(canvas.fps) !== 30) throw new Error("Seule la cadence 30 i/s est prise en charge.");
  const clips = manifest.scenes || [];
  if (!Array.isArray(clips) || clips.length < 1 || clips.length > 100) throw new Error("Le manifeste doit contenir de 1 à 100 scènes.");
  let totalDuration = 0;
  const validated = clips.map((scene, index) => {
    const expectedScene = index + 1;
    const durationSeconds = Number(scene.durationSeconds);
    const startSeconds = Number(scene.startSeconds);
    if (Number(scene.scene) !== expectedScene) throw new Error(`La scène ${expectedScene} n'est pas dans l'ordre.`);
    if (!Number.isFinite(durationSeconds) || durationSeconds <= 0 || durationSeconds > 600) throw new Error(`Scène ${expectedScene} : durée invalide.`);
    if (!Number.isFinite(startSeconds) || startSeconds < 0) throw new Error(`Scène ${expectedScene} : position invalide.`);
    if (typeof scene.hasAudio !== "boolean") throw new Error(`Scène ${expectedScene} : hasAudio doit être un booléen.`);
    const mediaPath = path.resolve(projectDirectory, String(scene.file || ""));
    const extension = path.extname(mediaPath).toLowerCase();
    if (!inside(projectDirectory, mediaPath) || !ALLOWED_EXTENSIONS.has(extension)) {
      throw new Error(`Chemin média de la scène ${expectedScene} invalide ou extension non prise en charge.`);
    }
    totalDuration = Math.max(totalDuration, startSeconds + durationSeconds);
    return { ...scene, durationSeconds, startSeconds, mediaPath };
  });
  return { projectDirectory, canvas, clips: validated, totalDuration };
}

function insertOverlayTrackData(source, { trackName, draftId, clips, mediaPaths, width, height }) {
  if (finite(source?.version) !== SUPPORTED_SCHEMA) {
    throw new Error(`Schéma CapCut ${source?.version || "inconnu"} non pris en charge (attendu ${SUPPORTED_SCHEMA}).`);
  }
  if (!Array.isArray(source?.tracks) || !source.tracks.some((track) => String(track?.type || "") === "video")) {
    throw new Error("Le projet CapCut ne possède aucune piste vidéo exploitable.");
  }
  if (source.canvas_config?.ratio !== "16:9" && source.canvas_config?.ratio !== "original") {
    throw new Error("Le canevas du projet CapCut n'est pas un format paysage 16:9.");
  }
  if (Number(source.canvas_config?.width) !== width || Number(source.canvas_config?.height) !== height) {
    throw new Error("Les dimensions du canevas CapCut ne correspondent pas au manifeste overlay.");
  }
  if (findTrack(source, trackName)) throw new Error(`La piste « ${trackName} » existe déjà; aucun remplacement n'est permis.`);

  const next = JSON.parse(JSON.stringify(source));
  const oldTrackSignature = JSON.stringify(source.tracks);
  const oldMaterialSignature = JSON.stringify(source.materials?.videos || []);
  const oldTrackCount = next.tracks.length;
  const oldVideoMaterialCount = next.materials.videos.length;

  const videoRenderIndexes = next.tracks
    .filter((track) => String(track?.type || "") === "video")
    .map((track) => finite(track.render_index, 0));
  const renderIndex = videoRenderIndexes.length ? Math.max(...videoRenderIndexes) : 0;

  const trackId = deterministicId("track", `${draftId}|${trackName}`);
  const usedIds = new Set();
  const addedMaterials = [];
  const segments = [];

  for (const [index, clip] of clips.entries()) {
    const durationUs = microseconds(clip.durationSeconds);
    const startUs = microseconds(clip.startSeconds);
    const idSeed = `${draftId}|${trackName}|overlay-${clip.scene}`;
    const materialId = deterministicId("material", `${idSeed}|material`);
    const segmentId = deterministicId("segment", `${idSeed}|segment`);
    if (usedIds.has(materialId) || usedIds.has(segmentId)) throw new Error(`Un identifiant de la scène ${clip.scene} existe déjà dans le brouillon.`);
    usedIds.add(materialId);
    usedIds.add(segmentId);
    const mediaPath = mediaPaths[index];
    const fileName = path.basename(mediaPath);
    addedMaterials.push({
      id: materialId,
      type: "video",
      material_name: fileName,
      path: mediaPath,
      duration: durationUs,
      width,
      height,
      has_audio: clip.hasAudio === true,
      has_alpha: true,
      reverse: false,
      speed: 1,
    });
    segments.push({
      id: segmentId,
      material_id: materialId,
      source_timerange: { start: 0, duration: durationUs },
      target_timerange: { start: startUs, duration: durationUs },
      render_timerange: { start: 0, duration: 0 },
      speed: 1,
      volume: clip.hasAudio === true ? 1 : 0,
      visible: true,
      clip: { scale: { x: 1, y: 1 }, transform: { x: 0, y: 0 }, rotation: 0, alpha: 1, flip: { horizontal: false, vertical: false } },
      extra_material_refs: [],
    });
  }

  if (JSON.stringify(source.tracks) !== oldTrackSignature || JSON.stringify(source.materials?.videos || []) !== oldMaterialSignature) {
    throw new Error("La base du brouillon a changé pendant la préparation.");
  }
  next.materials.videos.push(...addedMaterials);
  next.tracks.push({
    id: trackId,
    type: "video",
    name: trackName,
    is_default_name: false,
    flag: 1,
    attribute: 0,
    render_index: renderIndex + 1,
    segments,
  });
  next.duration = Math.max(finite(next.duration), microseconds(finite(clips.reduce((max, c) => Math.max(max, c.startSeconds + c.durationSeconds), 0))));
  next.update_time = Math.floor(Date.now() / 1000);
  if (JSON.stringify(next.tracks.slice(0, oldTrackCount)) !== oldTrackSignature
    || JSON.stringify(next.materials.videos.slice(0, oldVideoMaterialCount)) !== oldMaterialSignature) {
    throw new Error("Le calcul de piste modifierait une piste ou un média préexistant.");
  }
  const reference = {
    startUs: microseconds(clips[0].startSeconds),
    endUs: microseconds(clips.reduce((max, c) => Math.max(max, c.startSeconds + c.durationSeconds), 0)),
  };
  return { data: next, trackId, segmentCount: segments.length, materialIds: addedMaterials.map((m) => m.id), segmentIds: segments.map((s) => s.id), startUs: reference.startUs, endUs: reference.endUs };
}

function updateMetaData(meta, mediaPaths, clips, projectPath, width, height) {
  const next = JSON.parse(JSON.stringify(meta));
  const groups = Array.isArray(next.draft_materials) ? next.draft_materials : [];
  let videos = groups.find((group) => finite(group?.type, -1) === 0);
  if (!videos) {
    videos = { type: 0, value: [] };
    groups.push(videos);
  }
  if (!Array.isArray(videos.value)) videos.value = [];
  const known = new Set(videos.value.map((item) => String(item?.id || "")));
  for (const [index, clip] of clips.entries()) {
    const mediaPath = mediaPaths[index];
    const id = deterministicId("meta", `${projectPath}|${mediaPath}`);
    if (known.has(id)) continue;
    const durationUs = microseconds(clip.durationSeconds);
    videos.value.push({
      id,
      type: 0,
      metetype: "video",
      file_Path: mediaPath.replaceAll("\\", "/"),
      extra_info: path.basename(mediaPath),
      duration: durationUs,
      width,
      height,
      roughcut_time_range: { start: microseconds(clip.startSeconds), duration: durationUs },
      sub_time_range: { start: -1, duration: -1 },
    });
    known.add(id);
  }
  next.draft_materials = groups;
  return next;
}

async function ensureMediaNotSharedAcrossDrafts(targetProject, targetPaths) {
  const projects = await discoverCapcutProjects(defaultCapcutRoots());
  const targetSet = new Set(targetPaths.map(normalizePath));
  for (const candidate of projects) {
    if (String(candidate.draftId) === String(targetProject.draftId)) continue;
    const data = await readJson(candidate.draftPath);
    for (const material of Array.isArray(data?.materials?.videos) ? data.materials.videos : []) {
      if (targetSet.has(normalizePath(material?.path || material?.media_path))) {
        throw new Error(`Un média overlay est déjà référencé par le brouillon CapCut « ${candidate.name} ».`);
      }
    }
  }
}

async function restore(snapshots) {
  for (const [filePath, bytes] of snapshots) {
    const temporaryPath = `${filePath}.track-content-restore-${process.pid}-${Date.now()}.tmp`;
    await writeFile(temporaryPath, bytes);
    await rename(temporaryPath, filePath);
  }
}

async function insertOverlays(manifestPath) {
  const manifest = await readJson(manifestPath);
  if (!manifest) throw new Error("Le manifeste overlay est illisible.");
  const { projectDirectory, canvas, clips, totalDuration } = validateOverlayManifest(manifest, manifestPath);
  const identity = projectIdentity(await readFile(path.join(projectDirectory, "Info.md"), "utf8"));
  if (!manifest.localProjectId) manifest.localProjectId = identity.localProjectId;
  if (identity.localProjectId !== manifest.localProjectId || identity.title !== identity.capcutTitle || identity.title !== manifest.title || identity.projectId !== manifest.projectId || identity.draftId !== manifest.draftId) {
    throw new Error("Le titre ou les identifiants du manifeste ne correspondent pas exactement au dossier Studio/CapCut.");
  }
  for (const clip of clips) {
    const info = await stat(clip.mediaPath).catch(() => null);
    if (!info?.isFile() || info.size < 8_000) throw new Error(`Le média de la scène ${clip.scene} est absent ou incomplet.`);
    const media = probeVideo(clip.mediaPath);
    if (media.width !== canvas.width || media.height !== canvas.height || media.fps !== canvas.fps) {
      throw new Error(`Les dimensions ou la cadence réelles de la scène ${clip.scene} ne correspondent pas au manifeste.`);
    }
    if (media.durationSeconds + 0.05 < clip.durationSeconds) {
      throw new Error(`La durée réelle de la scène ${clip.scene} est plus courte que sa fenêtre.`);
    }
  }
  if (capcutRunning().open) throw new Error("CapCut est ouvert. Ferme-le avant d'ajouter la piste overlay au brouillon courant.");

  const projects = await discoverCapcutProjects(defaultCapcutRoots());
  const matches = projects.filter((project) => String(project.draftId) === String(manifest.draftId));
  if (matches.length !== 1) throw new Error("Le brouillon CapCut sélectionné n'est pas présent une seule fois dans la bibliothèque locale.");
  const project = matches[0];
  if (String(project.name) !== manifest.title) throw new Error("Le titre CapCut ne correspond pas exactement au titre du projet Studio.");
  const lockPath = path.join(project.projectPath, ".track-content-overlay.lock");
  let lockHandle;
  try {
    lockHandle = await open(lockPath, "wx");
  } catch {
    throw new Error("Une autre opération overlay protège déjà ce brouillon CapCut.");
  }

  const mediaRoot = path.join(project.projectPath, MEDIA_DIRECTORY);
  const trackSlug = String(manifest.trackName).normalize("NFKD").replace(/[\u0300-\u036f]/g, "").replace(/[^a-z0-9]+/gi, "-").replace(/^-|-$/g, "").toLowerCase().slice(0, 48) || "overlay";
  const targetPaths = clips.map((clip) => path.join(mediaRoot, `${trackSlug}-${String(clip.scene).padStart(3, "0")}${path.extname(clip.mediaPath).toLowerCase()}`));
  const snapshots = new Map();
  const copiedPaths = [];
  try {
    if (capcutRunning().open) throw new Error("CapCut s'est ouvert pendant le contrôle; aucune timeline n'a été modifiée.");
    const files = await timelineFiles(project.projectPath);
    if (!files.length) throw new Error("Aucune timeline CapCut exploitable n'a été trouvée dans le brouillon sélectionné.");
    const sourceFingerprint = await fingerprint(files);
    const before = [];
    for (const filePath of files) {
      const bytes = await readFile(filePath);
      const data = JSON.parse(bytes.toString("utf8"));
      before.push({ filePath, data });
      snapshots.set(filePath, bytes);
    }
    const metaPath = path.join(project.projectPath, "draft_meta_info.json");
    const metaBytes = await readFile(metaPath).catch(() => null);
    const meta = metaBytes ? JSON.parse(metaBytes.toString("utf8")) : null;
    if (!meta) throw new Error("Les métadonnées du brouillon CapCut sont absentes ou illisibles.");
    snapshots.set(metaPath, metaBytes);

    await ensureMediaNotSharedAcrossDrafts(project, targetPaths);
    await mkdir(mediaRoot, { recursive: true });
    for (const [index, clip] of clips.entries()) {
      const targetPath = targetPaths[index];
      const existing = await stat(targetPath).catch(() => null);
      if (existing) {
        const [sourceBytes, targetBytes] = await Promise.all([readFile(clip.mediaPath), readFile(targetPath)]);
        if (!createHash("sha256").update(sourceBytes).digest("hex").equals(createHash("sha256").update(targetBytes).digest("hex"))) {
          throw new Error(`Le média interne ${path.basename(targetPath)} existe déjà avec un contenu différent.`);
        }
      } else {
        await copyFile(clip.mediaPath, targetPath);
        copiedPaths.push(targetPath);
      }
    }

    const currentFingerprint = await fingerprint(files);
    if (currentFingerprint !== sourceFingerprint) throw new Error("La timeline a changé pendant les contrôles; aucune écriture n'a été conservée.");
    const expected = [];
    for (const item of before) {
      const result = insertOverlayTrackData(item.data, { trackName: manifest.trackName, draftId: manifest.draftId, clips, mediaPaths: targetPaths, width: canvas.width, height: canvas.height });
      expected.push({ ...item, ...result });
    }
    const reference = expected[0];
    for (const item of expected.slice(1)) {
      if (item.trackId !== reference.trackId || item.segmentCount !== reference.segmentCount || item.startUs !== reference.startUs || item.endUs !== reference.endUs
        || JSON.stringify(item.materialIds) !== JSON.stringify(reference.materialIds)
        || JSON.stringify(item.segmentIds) !== JSON.stringify(reference.segmentIds)) {
        throw new Error("Les miroirs de timeline ne produisent pas les mêmes identifiants; insertion annulée.");
      }
    }
    if (capcutRunning().open) throw new Error("CapCut s'est ouvert avant l'écriture; aucune timeline n'a été modifiée.");
    for (const item of expected) await writeJsonAtomic(item.filePath, item.data);
    const afterFiles = await timelineFiles(project.projectPath);
    if (afterFiles.length !== files.length) throw new Error("Le nombre de miroirs de timeline a changé pendant l'écriture.");

    let expectedTrackCount = null;
    for (const filePath of afterFiles) {
      const afterData = await readJson(filePath);
      const track = afterData && findTrack(afterData, manifest.trackName);
      if (!afterData || !track || track.segments?.length !== clips.length) throw new Error("La piste ou tous ses segments sont absents après l'écriture.");
      if (afterData.tracks.length !== before[0].data.tracks.length + 1) throw new Error("Une piste autre que la nouvelle piste a été détectée.");
      if (expectedTrackCount === null) expectedTrackCount = afterData.tracks.length;
      else if (expectedTrackCount !== afterData.tracks.length) throw new Error("Les miroirs CapCut divergent après l'écriture.");
      const existingTracksPreserved = JSON.stringify(afterData.tracks.slice(0, before[0].data.tracks.length)) === JSON.stringify(before[0].data.tracks);
      if (!existingTracksPreserved) throw new Error("Une piste CapCut préexistante a changé; restauration automatique.");
      const segmentCount = track.segments.length;
      if (segmentCount !== clips.length) throw new Error("Le nombre de segments overlay ne correspond pas au manifeste.");
      for (const [index, clip] of clips.entries()) {
        const segment = track.segments[index];
        if (finite(segment?.target_timerange?.start) !== microseconds(clip.startSeconds)) {
          throw new Error(`Le segment ${index + 1} ne commence pas à la position prévue (${clip.startSeconds}s).`);
        }
        if (finite(segment?.target_timerange?.duration) !== microseconds(clip.durationSeconds)) {
          throw new Error(`Le segment ${index + 1} n'a pas la durée prévue (${clip.durationSeconds}s).`);
        }
      }
    }
    const updatedMeta = updateMetaData(meta, targetPaths, clips, project.projectPath, canvas.width, canvas.height);
    await writeJsonAtomic(metaPath, updatedMeta);
    const metaAfter = await readJson(metaPath);
    if (!metaAfter || !Array.isArray(metaAfter.draft_materials)) throw new Error("Les métadonnées CapCut n'ont pas été enregistrées correctement.");
    return {
      draftId: project.draftId,
      title: project.name,
      projectPath: project.projectPath,
      trackName: manifest.trackName,
      trackId: reference.trackId,
      segmentCount: clips.length,
      overlaySeconds: Number(totalDuration.toFixed(3)),
      mediaPaths: targetPaths,
      placements: clips.map((clip) => ({ scene: clip.scene, startSeconds: clip.startSeconds, durationSeconds: clip.durationSeconds })),
      audit: {
        schema: SUPPORTED_SCHEMA,
        existingTracksUntouched: true,
        existingSegmentsUntouched: true,
        timelineMirrorsInSync: true,
        timelineMirrorCount: files.length,
        videosEmbeddedInDraft: true,
        alphaVideos: true,
      },
    };
  } catch (error) {
    if (snapshots.size) await restore(snapshots).catch((restoreError) => {
      throw new Error(`${error instanceof Error ? error.message : String(error)} La restauration automatique a échoué : ${restoreError instanceof Error ? restoreError.message : String(restoreError)}`);
    });
    for (const filePath of copiedPaths) await rm(filePath, { force: true }).catch(() => undefined);
    throw error;
  } finally {
    await lockHandle?.close().catch(() => undefined);
    await rm(lockPath, { force: true }).catch(() => undefined);
  }
}

const manifestPath = parseArgs(process.argv.slice(2));
const result = await insertOverlays(manifestPath);
console.log(JSON.stringify(result, null, 2));
