#!/usr/bin/env node

// Assemble a project's rendered clips on one new CapCut track.
// Existing tracks and materials are snapshotted and restored if a mirror diverges.
import { createHash } from "node:crypto";
import { copyFile, lstat, mkdir, open, readFile, readdir, realpath, rename, rm, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { capcutRunning } from "./capcut-control-service.mjs";
import { defaultCapcutRoots, discoverCapcutProjects } from "./capcut-project-service.mjs";
import { verifyResourceLease } from "./resource-scheduler.mjs";
import { probeVideo } from "./video-media-probe.mjs";
import { assertNoSymlinkPath } from "./project-path-guards.mjs";
import { getMediaRoot } from "./media-path-resolver.mjs";
import { resolvePrimaryWorktreeRoot } from "./worktree-runtime.mjs";

const ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const PROJECTS_ROOT = path.join(resolvePrimaryWorktreeRoot(ROOT), "project");
const SUPPORTED_SCHEMA = 360000;
const MEDIA_DIRECTORY = "track-content-production";
const TIMELINE_NAMES = new Set(["draft_content.json", "template-2.tmp"]);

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

async function timelineFiles(root) {
  const found = [];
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
      else if (TIMELINE_NAMES.has(entry.name) && await readJson(candidate)) found.push(candidate);
    }
  }
  await visit(root);
  return found.sort((left, right) => left.localeCompare(right));
}

async function fingerprint(files) {
  const hash = createHash("sha256");
  for (const filePath of files) {
    hash.update(path.basename(filePath));
    hash.update(await readFile(filePath));
  }
  return hash.digest("hex");
}

function parseArgs(argv) {
  const values = {};
  for (let index = 0; index < argv.length; index += 2) {
    const flag = argv[index];
    const value = argv[index + 1];
    if (!["--manifest", "--project-id"].includes(flag) || !value || value.startsWith("--") || Object.hasOwn(values, flag)) {
      throw new Error("Utilisation : pnpm run agent:scripts -- run capcut.production-export --project-id <projectId> --input projectId=<projectId> --input manifestPath=project/<id>/production/capcut-manifest.json");
    }
    values[flag] = value;
  }
  if (!values["--manifest"] || !values["--project-id"]) {
    throw new Error("Le manifeste et le projectId Studio explicite sont obligatoires.");
  }
  return { manifestPath: path.resolve(values["--manifest"]), projectId: values["--project-id"] };
}

function findTrack(data, trackName) {
  return (Array.isArray(data?.tracks) ? data.tracks : []).find((track) => String(track?.name || "") === trackName) || null;
}

function trackEnd(data) {
  let end = 0;
  for (const track of Array.isArray(data?.tracks) ? data.tracks : []) {
    for (const segment of Array.isArray(track?.segments) ? track.segments : []) {
      end = Math.max(end, finite(segment?.target_timerange?.start) + finite(segment?.target_timerange?.duration));
    }
  }
  return end;
}

function validateManifest(manifest, manifestPath, projectDirectory) {
  if (Number(manifest?.schema) !== 1) throw new Error("Version de manifeste de production non prise en charge.");
  if (!/^\d{8,}$/.test(String(manifest?.localProjectId || ""))) throw new Error("Identifiant de dossier de production invalide.");
  const supportedCanvas = manifest?.format === "9:16"
    ? { width: 1080, height: 1920 }
    : manifest?.format === "16:9"
      ? { width: 1920, height: 1080 }
      : null;
  if (!supportedCanvas || Number(manifest?.width) !== supportedCanvas.width || Number(manifest?.height) !== supportedCanvas.height || Number(manifest?.fps) !== 30) {
    throw new Error("Le manifeste doit être 9:16 en 1080×1920 ou 16:9 en 1920×1080, à 30 i/s.");
  }
  if (!Array.isArray(manifest?.clips) || manifest.clips.length < 1 || manifest.clips.length > 100) {
    throw new Error("Le manifeste doit contenir de 1 à 100 clips.");
  }
  if (!String(manifest?.projectId || "") || !String(manifest?.draftId || "") || !String(manifest?.title || "") || !String(manifest?.trackName || "").trim() || String(manifest.trackName).length > 120) {
    throw new Error("Le manifeste ne contient pas l’identité complète du projet lié.");
  }
  if (!inside(projectDirectory, manifestPath)) throw new Error("Le manifeste doit rester dans son dossier de production.");
  let totalSeconds = 0;
  const clips = manifest.clips.map((clip, index) => {
    const expectedScene = index + 1;
    const durationSeconds = Number(clip?.durationSeconds);
    if (Number(clip?.scene) !== expectedScene || !Number.isFinite(durationSeconds) || durationSeconds <= 0 || durationSeconds > 600) {
      throw new Error(`Le clip ${expectedScene} ne respecte pas l’ordre ou sa durée est invalide.`);
    }
    if (Number(clip?.width) !== Number(manifest.width) || Number(clip?.height) !== Number(manifest.height) || Number(clip?.fps) !== Number(manifest.fps) || typeof clip?.hasAudio !== "boolean") {
      throw new Error(`Le clip ${expectedScene} doit correspondre au format et à la cadence du manifeste; hasAudio doit être un booléen.`);
    }
    if (clip?.sourceDurationSeconds !== undefined && (!Number.isFinite(Number(clip.sourceDurationSeconds)) || Number(clip.sourceDurationSeconds) < durationSeconds)) {
      throw new Error(`La durée source déclarée du clip ${expectedScene} est invalide ou plus courte que son segment.`);
    }
    const file = String(clip?.file || "");
    let mediaRoot;
    let mediaPath;
    if (manifest.mediaStorage === "media-hub") {
      mediaRoot = getMediaRoot();
      if (path.isAbsolute(file)) throw new Error(`Le chemin MP4 de la scène ${expectedScene} doit être relatif au hub partagé.`);
      mediaPath = path.resolve(mediaRoot, file);
      if (!inside(path.join(mediaRoot, String(manifest.localProjectId)), mediaPath)) {
        throw new Error(`Le chemin MP4 de la scène ${expectedScene} sort de medias/${manifest.localProjectId}.`);
      }
    } else if (!manifest.mediaStorage || manifest.mediaStorage === "project") {
      mediaRoot = projectDirectory;
      mediaPath = path.resolve(projectDirectory, file);
      if (!inside(projectDirectory, mediaPath)) throw new Error(`Chemin MP4 de la scène ${expectedScene} invalide ou extérieur au dossier de production.`);
    } else {
      throw new Error(`Stockage média non pris en charge : ${manifest.mediaStorage}.`);
    }
    if (path.extname(mediaPath).toLowerCase() !== ".mp4") throw new Error(`Le fichier de la scène ${expectedScene} doit être un MP4.`);
    totalSeconds += durationSeconds;
    return { ...clip, durationSeconds, mediaPath, mediaRoot };
  });
  if (!Number.isFinite(Number(manifest.durationSeconds)) || Math.abs(totalSeconds - Number(manifest.durationSeconds)) > 0.01) {
    throw new Error("La durée totale du manifeste ne correspond pas à la somme des durées des clips.");
  }
  if (new Set(clips.map((clip) => normalizePath(clip.mediaPath))).size !== clips.length) throw new Error("Chaque scène doit utiliser son propre fichier MP4.");
  return { projectDirectory, clips, supportedCanvas };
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

function isBlankDraft(source) {
  const hasSegments = (Array.isArray(source?.tracks) ? source.tracks : []).some((track) => Array.isArray(track?.segments) && track.segments.length > 0);
  const hasMaterials = Object.values(source?.materials || {}).some((collection) => Array.isArray(collection)
    ? collection.length > 0
    : collection != null && (typeof collection !== "object" || Object.keys(collection).length > 0));
  return !hasSegments && !hasMaterials;
}

function appendProductionTrackData(source, { trackName, draftId, clips, mediaPaths, format, width, height }) {
  if (finite(source?.version) !== SUPPORTED_SCHEMA) {
    throw new Error(`Schéma CapCut ${source?.version || "inconnu"} non pris en charge (attendu ${SUPPORTED_SCHEMA}).`);
  }
  if (!Array.isArray(source?.tracks) || !source.tracks.some((track) => String(track?.type || "") === "video")) {
    throw new Error("Le projet CapCut ne possède aucune piste vidéo exploitable.");
  }
  const canvasMatches = source.canvas_config?.ratio === format
    && Number(source.canvas_config?.width) === width
    && Number(source.canvas_config?.height) === height;
  const canvasChanged = !canvasMatches;
  if (canvasChanged && !isBlankDraft(source)) {
    throw new Error("Le canevas CapCut diffère du manifeste et la timeline contient déjà du contenu; change le format dans CapCut avant l’export.");
  }
  if (findTrack(source, trackName)) throw new Error(`La piste « ${trackName} » existe déjà; aucun remplacement n’est permis.`);

  const next = JSON.parse(JSON.stringify(source));
  if (canvasChanged) next.canvas_config = { ...next.canvas_config, ratio: format, width, height };
  next.materials = next.materials || {};
  if (!Array.isArray(next.materials.videos)) next.materials.videos = [];
  const oldTrackCount = source.tracks.length;
  const oldVideoMaterialCount = source.materials?.videos?.length || 0;
  const oldTrackSignature = JSON.stringify(source.tracks);
  const oldMaterialSignature = JSON.stringify(source.materials?.videos || []);
  const usedIds = new Set();
  for (const track of next.tracks) {
    usedIds.add(String(track?.id || ""));
    for (const segment of Array.isArray(track?.segments) ? track.segments : []) usedIds.add(String(segment?.id || ""));
  }
  for (const collection of Object.values(next.materials)) {
    if (Array.isArray(collection)) for (const material of collection) usedIds.add(String(material?.id || ""));
  }

  const trackId = deterministicId("track", `${draftId}|${trackName}`);
  if (usedIds.has(trackId)) throw new Error("L’identifiant réservé à la piste existe déjà dans le brouillon.");
  let renderIndex = -1;
  for (const track of next.tracks) if (String(track?.type || "") === "video") renderIndex = Math.max(renderIndex, finite(track?.render_index, -1));
  const segments = [];
  const addedMaterials = [];
  const appendStartUs = trackEnd(source);
  let cursorUs = appendStartUs;
  for (const [index, clip] of clips.entries()) {
    const durationUs = microseconds(clip.durationSeconds);
    const idSeed = `${draftId}|${trackName}|clip-${clip.scene}`;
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
      has_audio: clip.hasAudio,
      reverse: false,
      speed: 1,
    });
    segments.push({
      id: segmentId,
      material_id: materialId,
      source_timerange: { start: 0, duration: durationUs },
      target_timerange: { start: cursorUs, duration: durationUs },
      render_timerange: { start: 0, duration: 0 },
      speed: 1,
      volume: 1,
      visible: true,
      clip: { scale: { x: 1, y: 1 }, transform: { x: 0, y: 0 }, rotation: 0, alpha: 1, flip: { horizontal: false, vertical: false } },
      extra_material_refs: [],
    });
    cursorUs += durationUs;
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
  next.duration = Math.max(finite(next.duration), cursorUs);
  next.update_time = Math.floor(Date.now() / 1000);
  if (JSON.stringify(next.tracks.slice(0, oldTrackCount)) !== oldTrackSignature
    || JSON.stringify(next.materials.videos.slice(0, oldVideoMaterialCount)) !== oldMaterialSignature) {
    throw new Error("Le calcul de piste modifierait une piste ou un média préexistant.");
  }
  return { data: next, trackId, segmentCount: segments.length, durationUs: cursorUs - appendStartUs, startUs: appendStartUs, endUs: cursorUs, canvasChanged, materialIds: addedMaterials.map((material) => material.id), segmentIds: segments.map((segment) => segment.id) };
}

function updateMetaData(meta, timeline, mediaPaths, clips, projectPath, width, height) {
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
      roughcut_time_range: { start: 0, duration: durationUs },
      sub_time_range: { start: -1, duration: -1 },
    });
    known.add(id);
  }
  next.draft_materials = groups;
  next.tm_duration = Math.max(finite(next.tm_duration), microseconds(finite(timeline.duration) / 1_000_000));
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
        throw new Error(`Une scène est déjà référencée par le brouillon CapCut « ${candidate.name} ».`);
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

async function resolveCanonicalProject(projectId) {
  if (!projectId || /[\r\n\0]/u.test(projectId)) throw new Error("Le projectId Studio explicite est absent ou invalide.");
  const matches = [];
  for (const entry of await readdir(PROJECTS_ROOT, { withFileTypes: true })) {
    if (!entry.isDirectory() || entry.isSymbolicLink() || !/^\d{8,}$/u.test(entry.name)) continue;
    const projectDirectory = path.join(PROJECTS_ROOT, entry.name);
    const infoPath = path.join(projectDirectory, "Info.md");
    const infoStat = await lstat(infoPath).catch((error) => error?.code === "ENOENT" ? null : Promise.reject(error));
    if (!infoStat?.isFile() || infoStat.isSymbolicLink()) continue;
    const identity = projectIdentity(await readFile(infoPath, "utf8"));
    if (identity.projectId === projectId) matches.push({ localProjectId: entry.name, projectDirectory, identity });
  }
  if (matches.length !== 1) throw new Error(matches.length ? "Le projectId Studio apparaît dans plusieurs dossiers canoniques." : `Aucun dossier canonique ne porte le projectId Studio ${projectId}.`);
  const canonical = matches[0];
  if (!canonical.identity.title || canonical.identity.title !== canonical.identity.capcutTitle || !canonical.identity.draftId) {
    throw new Error("Info.md ne contient pas un titre exact et une liaison Studio/CapCut complète.");
  }
  canonical.realProjectDirectory = await assertNoSymlinkPath(PROJECTS_ROOT, canonical.projectDirectory, "directory", "Dossier-projet canonique");
  await assertNoSymlinkPath(canonical.realProjectDirectory, path.join(canonical.projectDirectory, "Info.md"), "file", "Info.md");
  return canonical;
}

function resolveCanonicalManifestPath(inputPath, canonical) {
  const requested = path.resolve(inputPath);
  if (inside(canonical.projectDirectory, requested)) return requested;
  const branchProjectDirectory = path.join(ROOT, "project", canonical.localProjectId);
  if (inside(branchProjectDirectory, requested)) {
    return path.join(canonical.projectDirectory, path.relative(branchProjectDirectory, requested));
  }
  throw new Error("Le manifeste doit rester sous le dossier de production du projet canonique.");
}

async function exportProduction(manifestPath, projectId) {
  if (process.env.TRACK_AGENT_SCRIPT_PROJECT_ID && process.env.TRACK_AGENT_SCRIPT_PROJECT_ID !== projectId) {
    throw new Error("Le projectId transmis à l’export ne correspond pas au projet de l’approbation.");
  }
  const lockKey = String(projectId).replace(/[^a-zA-Z0-9._-]/gu, "_").slice(0, 100);
  await verifyResourceLease({ profile: "write", memoryMiB: 512, cpuThreads: 1, locks: ["capcut-write", `project-write:${lockKey}`] });
  const canonical = await resolveCanonicalProject(projectId);
  const canonicalManifestPath = resolveCanonicalManifestPath(manifestPath, canonical);
  const productionDirectory = await assertNoSymlinkPath(canonical.realProjectDirectory, path.join(canonical.realProjectDirectory, "production"), "directory", "Dossier production");
  const realManifestPath = await assertNoSymlinkPath(productionDirectory, canonicalManifestPath, "file", "Manifeste de production");
  const manifest = await readJson(realManifestPath);
  if (!manifest) throw new Error("Le manifeste de production est illisible.");
  if (manifest.localProjectId !== canonical.localProjectId) throw new Error("Le manifeste vise un autre dossier-projet que le projectId Studio autorisé.");
  const { projectDirectory, clips, supportedCanvas } = validateManifest(manifest, realManifestPath, canonical.realProjectDirectory);
  const identity = canonical.identity;
  if (identity.localProjectId !== manifest.localProjectId || identity.title !== manifest.title || identity.projectId !== projectId || identity.projectId !== manifest.projectId || identity.draftId !== manifest.draftId) {
    throw new Error("Le titre ou les identifiants du manifeste ne correspondent pas exactement au dossier Studio/CapCut.");
  }
  for (const clip of clips) {
    const mediaRoot = clip.mediaRoot === canonical.realProjectDirectory
      ? canonical.realProjectDirectory
      : clip.mediaRoot;
    const realMediaPath = await assertNoSymlinkPath(mediaRoot, clip.mediaPath, "file", `MP4 de la scène ${clip.scene}`);
    const mediaInfo = await stat(realMediaPath);
    if (mediaInfo.size < 8_000) throw new Error(`Le MP4 du clip ${clip.scene} est incomplet.`);
    clip.mediaPath = realMediaPath;
    const media = probeVideo(clip.mediaPath);
    if (media.width !== manifest.width || media.height !== manifest.height || media.fps !== manifest.fps
      || media.hasAudio !== clip.hasAudio || media.durationSeconds + 0.05 < clip.durationSeconds
      || (clip.sourceDurationSeconds !== undefined && Math.abs(media.durationSeconds - Number(clip.sourceDurationSeconds)) > 0.05)) {
      throw new Error(`Les propriétés réelles du MP4 du clip ${clip.scene} ne correspondent pas à son manifeste.`);
    }
  }
  if (capcutRunning().open) throw new Error("CapCut est ouvert. Ferme-le avant d’ajouter la nouvelle piste au brouillon courant.");

  const projects = await discoverCapcutProjects(defaultCapcutRoots());
  const matches = projects.filter((project) => String(project.draftId) === String(manifest.draftId));
  if (matches.length !== 1) throw new Error("Le brouillon CapCut sélectionné n’est pas présent une seule fois dans la bibliothèque locale.");
  const project = matches[0];
  if (String(project.name) !== manifest.title) throw new Error("Le titre CapCut ne correspond pas exactement au titre du projet Studio.");
  const lockPath = path.join(project.projectPath, ".track-content-production.lock");
  let lockHandle;
  try {
    lockHandle = await open(lockPath, "wx");
  } catch {
    throw new Error("Une autre opération de production protège déjà ce brouillon CapCut.");
  }

  const mediaRoot = path.join(project.projectPath, MEDIA_DIRECTORY);
  const trackSlug = String(manifest.trackName).normalize("NFKD").replace(/[\u0300-\u036f]/g, "").replace(/[^a-z0-9]+/gi, "-").replace(/^-|-$/g, "").toLowerCase().slice(0, 48) || "production";
  const targetPaths = clips.map((clip) => path.join(mediaRoot, `${trackSlug}-${String(clip.scene).padStart(3, "0")}.mp4`));
  const snapshots = new Map();
  const copiedPaths = [];
  try {
    if (capcutRunning().open) throw new Error("CapCut s’est ouvert pendant le contrôle; aucune timeline n’a été modifiée.");
    const files = await timelineFiles(project.projectPath);
    if (!files.length) throw new Error("Aucune timeline CapCut exploitable n’a été trouvée dans le brouillon sélectionné.");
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
    if (currentFingerprint !== sourceFingerprint) throw new Error("La timeline a changé pendant les contrôles; aucune écriture n’a été conservée.");
    const expected = [];
    for (const item of before) {
      const result = appendProductionTrackData(item.data, { trackName: manifest.trackName, draftId: manifest.draftId, clips, mediaPaths: targetPaths, format: manifest.format, width: supportedCanvas.width, height: supportedCanvas.height });
      expected.push({ ...item, ...result });
    }
    const reference = expected[0];
    for (const item of expected.slice(1)) {
      if (item.trackId !== reference.trackId || item.segmentCount !== reference.segmentCount || item.startUs !== reference.startUs || item.durationUs !== reference.durationUs || item.canvasChanged !== reference.canvasChanged
        || JSON.stringify(item.data.canvas_config) !== JSON.stringify(reference.data.canvas_config)
        || JSON.stringify(item.materialIds) !== JSON.stringify(reference.materialIds)
        || JSON.stringify(item.segmentIds) !== JSON.stringify(reference.segmentIds)) {
        throw new Error("Les miroirs de timeline ne produisent pas les mêmes identifiants; export annulé.");
      }
    }
    if (capcutRunning().open) throw new Error("CapCut s’est ouvert avant l’écriture; aucune timeline n’a été modifiée.");
    for (const item of expected) await writeJsonAtomic(item.filePath, item.data);
    const afterFiles = await timelineFiles(project.projectPath);
    if (afterFiles.length !== files.length) throw new Error("Le nombre de miroirs de timeline a changé pendant l’écriture.");

    let expectedTrackCount = null;
    for (const filePath of afterFiles) {
      const afterData = await readJson(filePath);
      const track = afterData && findTrack(afterData, manifest.trackName);
      if (!afterData || !track || track.segments?.length !== clips.length) throw new Error("La piste ou tous ses clips sont absents après l’écriture.");
      if (afterData.canvas_config?.ratio !== manifest.format || Number(afterData.canvas_config?.width) !== supportedCanvas.width || Number(afterData.canvas_config?.height) !== supportedCanvas.height) {
        throw new Error("Le canevas CapCut ne correspond pas au format du manifeste après l’écriture.");
      }
      if (afterData.tracks.length !== before[0].data.tracks.length + 1) throw new Error("Une piste autre que la nouvelle piste a été détectée.");
      if (expectedTrackCount === null) expectedTrackCount = afterData.tracks.length;
      else if (expectedTrackCount !== afterData.tracks.length) throw new Error("Les miroirs CapCut divergent après l’écriture.");
      const existingTracksPreserved = JSON.stringify(afterData.tracks.slice(0, before[0].data.tracks.length)) === JSON.stringify(before[0].data.tracks);
      if (!existingTracksPreserved) throw new Error("Une piste CapCut préexistante a changé; restauration automatique.");
      const trackDurationUs = track.segments.reduce((sum, segment) => sum + finite(segment.target_timerange?.duration), 0);
      if (trackDurationUs !== microseconds(manifest.durationSeconds)) {
        throw new Error("La durée de la nouvelle piste CapCut ne correspond pas au manifeste.");
      }
      if (finite(track.segments[0]?.target_timerange?.start) !== reference.startUs) {
        throw new Error("La nouvelle piste ne commence pas après la fin de la timeline existante.");
      }
    }
    const updatedMeta = updateMetaData(meta, expected[0].data, targetPaths, clips, project.projectPath, manifest.width, manifest.height);
    await writeJsonAtomic(metaPath, updatedMeta);
    const metaAfter = await readJson(metaPath);
    if (!metaAfter || !Array.isArray(metaAfter.draft_materials)) throw new Error("Les métadonnées CapCut n’ont pas été enregistrées correctement.");
    return {
      draftId: project.draftId,
      title: project.name,
      projectPath: project.projectPath,
      trackName: manifest.trackName,
      trackId: reference.trackId,
      segmentCount: clips.length,
      durationSeconds: manifest.durationSeconds,
      format: manifest.format,
      width: supportedCanvas.width,
      height: supportedCanvas.height,
      canvasChangedForBlankDraft: reference.canvasChanged,
      appendedAfterSeconds: Number((reference.startUs / 1_000_000).toFixed(3)),
      mediaPaths: targetPaths,
      audit: {
        schema: SUPPORTED_SCHEMA,
        existingTracksUntouched: true,
        existingSegmentsUntouched: true,
        canvasChangedOnlyForBlankDraft: reference.canvasChanged,
        timelineMirrorsInSync: true,
        timelineMirrorCount: files.length,
        videosEmbeddedInDraft: true,
        audioPresentInEachVideo: clips.map((clip) => clip.hasAudio),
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

const args = parseArgs(process.argv.slice(2));
const result = await exportProduction(args.manifestPath, args.projectId);
console.log(JSON.stringify(result, null, 2));
