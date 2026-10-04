import { cp, mkdir, readdir, readFile, rm, writeFile } from "node:fs/promises";
import { createHash, randomUUID } from "node:crypto";
import path from "node:path";
import { cloneSpeechCapcutProject } from "./capcut-comparison-service.mjs";
import { defaultCapcutRoots, normalizePath } from "./capcut-project-service.mjs";
import { capcutRunning } from "./capcut-control-service.mjs";
import { inspectFrameAnimationProject } from "./capcut-frame-animation-service.mjs";

const ROOT = process.env.TRACK_CONTENT_DESKTOP_DATA_DIR
  ? path.join(path.resolve(process.env.TRACK_CONTENT_DESKTOP_DATA_DIR), "capcut-compilation", "jobs")
  : path.join(process.cwd(), "work", "capcut-compilation");
const jobs = new Map();
const MAX_DURATION = 180;
const MIN_DURATION = 5;
const TIMELINE_NAMES = new Set(["draft_content.json", "template-2.tmp", "draft_info.json"]);

const TEMPLATE_DEFAULTS = Object.freeze({
  "quick-cuts": { version: 1, id: "quick-cuts", name: "Coupes rapides", kind: "quick-cuts", clipSeconds: 1.15, rhythm: "alternating", transition: "cut" },
  "dynamic-pulse": { version: 1, id: "dynamic-pulse", name: "Rythme dynamique", kind: "dynamic-pulse", clipSeconds: 1.65, rhythm: "build", transition: "flash" },
  "clean-cards": { version: 1, id: "clean-cards", name: "Cartes propres", kind: "clean-cards", clipSeconds: 2.25, rhythm: "steady", transition: "border" },
});

function number(value, fallback = 0) {
  const parsed = Number(value);
  return Number.isFinite(parsed) ? parsed : fallback;
}

function microseconds(value) {
  return Math.max(0, Math.round(number(value) * 1_000_000));
}

function safeName(value, fallback = "compilation") {
  return String(value || fallback)
    .normalize("NFKD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/[^a-zA-Z0-9_-]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 64) || fallback;
}

function clone(value) {
  return value === undefined ? undefined : JSON.parse(JSON.stringify(value));
}

async function readJson(filePath) {
  try { return JSON.parse(await readFile(filePath, "utf8")); } catch { return null; }
}

async function writeJsonAtomic(filePath, value) {
  const temporary = `${filePath}.track-content-${process.pid}-${Date.now()}.tmp`;
  await writeFile(temporary, `${JSON.stringify(value)}\n`, "utf8");
  try {
    // CapCut runs on Windows; replacing an existing JSON through copy is more
    // reliable there than relying on rename semantics across file locks.
    await cp(temporary, filePath, { force: true });
  } catch (error) {
    await rm(temporary, { force: true }).catch(() => undefined);
    throw error;
  }
  await rm(temporary, { force: true });
}

async function timelineFiles(directory) {
  const files = [];
  async function visit(current, depth = 0) {
    if (depth > 4) return;
    let entries = [];
    try { entries = await readdir(current, { withFileTypes: true }); } catch { return; }
    for (const entry of entries) {
      const candidate = path.join(current, entry.name);
      if (entry.isDirectory()) await visit(candidate, depth + 1);
      else if (TIMELINE_NAMES.has(entry.name) && await readJson(candidate)) files.push(candidate);
    }
  }
  await visit(directory);
  return files;
}

async function canonicalTimeline(projectPath) {
  const files = await timelineFiles(projectPath);
  for (const file of files) {
    const data = await readJson(file);
    if (data && Array.isArray(data.tracks) && data.materials && typeof data.materials === "object") return { data, files };
  }
  throw new Error("Aucune timeline CapCut exploitable n’a été trouvée.");
}

export function normalizeCompilationTemplate(candidate = {}) {
  const input = candidate && typeof candidate === "object" ? candidate : {};
  const preset = TEMPLATE_DEFAULTS[input.id] || TEMPLATE_DEFAULTS["quick-cuts"];
  const rhythms = new Set(["steady", "alternating", "build"]);
  const transitions = new Set(["cut", "flash", "border"]);
  return {
    version: 1,
    id: String(input.id || preset.id).slice(0, 80),
    name: String(input.name || preset.name).trim().slice(0, 80) || preset.name,
    kind: ["quick-cuts", "dynamic-pulse", "clean-cards", "custom"].includes(input.kind) ? input.kind : preset.kind,
    clipSeconds: Math.min(4, Math.max(0.6, number(input.clipSeconds, preset.clipSeconds))),
    rhythm: rhythms.has(input.rhythm) ? input.rhythm : preset.rhythm,
    transition: transitions.has(input.transition) ? input.transition : preset.transition,
  };
}

function visibleOccurrences(media) {
  return (Array.isArray(media?.occurrences) ? media.occurrences : [])
    .filter((item) => item?.visible !== false && number(item?.sourceDuration) > 0)
    .sort((a, b) => number(a.targetStart) - number(b.targetStart));
}

function segmentLength(template, index) {
  if (template.rhythm === "alternating") return template.clipSeconds * (index % 2 ? 0.72 : 1.28);
  if (template.rhythm === "build") return template.clipSeconds * (0.72 + Math.min(0.68, index * 0.035));
  return template.clipSeconds;
}

export function buildCompilationSegments(report, mediaIds, template, duration) {
  const selected = mediaIds
    .map((id) => report.media.find((media) => media.mediaId === id))
    .filter((media) => media && media.available && media.readable && visibleOccurrences(media).length);
  if (!selected.length) throw new Error("Sélectionne au moins une vidéo lisible dans le projet CapCut.");

  const cursors = selected.map((media) => ({ media, occurrences: visibleOccurrences(media), occurrenceIndex: 0, offset: 0 }));
  const segments = [];
  let targetStart = 0;
  let cursorIndex = 0;
  let guard = 0;
  while (targetStart < duration - 0.001 && guard < 2000) {
    guard += 1;
    const cursor = cursors[cursorIndex % cursors.length];
    cursorIndex += 1;
    const occurrence = cursor.occurrences[cursor.occurrenceIndex];
    if (!occurrence) {
      cursor.occurrenceIndex = 0;
      cursor.offset = 0;
      continue;
    }
    const available = Math.max(0, number(occurrence.sourceDuration) - cursor.offset);
    if (available <= 0.02) {
      cursor.occurrenceIndex += 1;
      cursor.offset = 0;
      continue;
    }
    const take = Math.min(available, segmentLength(template, segments.length), duration - targetStart);
    if (take <= 0.02) break;
    segments.push({
      mediaId: cursor.media.mediaId,
      sourceName: cursor.media.name,
      sourceStart: number(occurrence.sourceStart) + cursor.offset,
      sourceDuration: take,
      targetStart,
      targetDuration: take,
    });
    cursor.offset += take;
    targetStart += take;
  }
  if (!segments.length || targetStart < MIN_DURATION - 0.01) throw new Error("Les vidéos sélectionnées ne contiennent pas assez de portions visibles.");
  return { segments, duration: Number(targetStart.toFixed(3)), selected };
}

function materialForMedia(media, videos) {
  const mediaPath = normalizePath(media?.path || "");
  return videos.find((material) => mediaPath && normalizePath(material?.path || material?.media_path || "") === mediaPath)
    || videos.find((material) => String(material?.material_name || "") === String(media?.name || ""))
    || null;
}

function materialId(material) {
  return String(material?.id || material?.material_id || material?.unique_id || material?.local_id || material?.local_material_id || "").trim();
}

export function buildCompilationTimeline(sourceData, plan, template, outputTitle = sourceData.name, trackName = `COMPILATION · ${template.name}`) {
  const sourceVideos = Array.isArray(sourceData.materials?.videos) ? sourceData.materials.videos : [];
  const mediaById = new Map(plan.selected.map((media) => [media.mediaId, materialForMedia(media, sourceVideos)]));
  if ([...mediaById.values()].some((material) => !materialId(material))) throw new Error("Une vidéo sélectionnée ne peut pas être reliée à son matériau CapCut.");

  const sourceTracks = Array.isArray(sourceData.tracks) ? sourceData.tracks : [];
  const videoTracks = sourceTracks.filter((track) => track?.type === "video");
  const prototypeTrack = videoTracks[0] || { id: `track-${randomUUID()}`, type: "video", render_index: 0, segments: [] };
  const targetOffset = Math.max(0, number(sourceData.duration) / 1_000_000);
  const prototypeSegment = Array.isArray(prototypeTrack.segments) ? prototypeTrack.segments[0] : null;
  const segments = plan.segments.map((item) => {
    const base = clone(prototypeSegment) || {};
    for (const key of ["keyframe_refs", "common_keyframes", "template_id", "digital_human_template_group_id", "enable_adjust_mask"]) delete base[key];
    const clip = clone(base.clip) || {};
    return {
      ...base,
      id: randomUUID().toUpperCase(),
      material_id: materialId(mediaById.get(item.mediaId)),
      source_timerange: { start: microseconds(item.sourceStart), duration: microseconds(item.sourceDuration) },
      target_timerange: { start: microseconds(targetOffset + item.targetStart), duration: microseconds(item.targetDuration) },
      speed: 1,
      volume: 1,
      last_nonzero_volume: 1,
      reverse: false,
      visible: true,
      clip,
      extra_material_refs: [],
    };
  });
  const renderIndex = videoTracks.reduce((maximum, item) => Math.max(maximum, number(item.render_index, -1)), -1) + 1;
  const track = { ...clone(prototypeTrack), id: `track-${randomUUID()}`, name: String(trackName || `COMPILATION · ${template.name}`).trim(), render_index: renderIndex, segments };
  const next = clone(sourceData);
  next.name = String(outputTitle || sourceData.name || "Compilation");
  next.tracks = [...sourceTracks.map(clone), track];
  next.duration = Math.max(number(sourceData.duration), microseconds(targetOffset + plan.duration));
  next.update_time = Math.floor(Date.now() / 1000);
  next.materials = { ...(next.materials || {}) };
  const existingVideos = Array.isArray(next.materials.videos) ? next.materials.videos : [];
  const knownVideoIds = new Set(existingVideos.map(materialId).filter(Boolean));
  next.materials.videos = [...existingVideos, ...[...new Map([...mediaById.values()].map((material) => [materialId(material), clone(material)])).values()]
    .filter((material) => !knownVideoIds.has(materialId(material)))];
  return { data: next, materials: [...mediaById.values()] };
}

async function updateDraftMetadata(projectPath, plan, materials, totalDuration) {
  const filePath = path.join(projectPath, "draft_meta_info.json");
  const metadata = await readJson(filePath);
  if (!metadata) return;
  const groups = Array.isArray(metadata.draft_materials) ? clone(metadata.draft_materials) : [];
  const videoGroup = groups.find((group) => number(group?.type, -1) === 0) || { type: 0, value: [] };
  if (!Array.isArray(videoGroup.value)) videoGroup.value = [];
  const knownPaths = new Set(videoGroup.value.map((item) => normalizePath(item?.file_Path || "")).filter(Boolean));
  const selectedValues = materials.map((material) => ({
    id: randomUUID().toUpperCase(),
    type: 0,
    metetype: "video",
    file_Path: String(material.path || material.media_path || "").replaceAll("\\", "/"),
    extra_info: String(material.material_name || path.basename(material.path || "video")),
    duration: number(material.duration),
    width: number(material.width),
    height: number(material.height),
    roughcut_time_range: { start: 0, duration: number(material.duration) },
    sub_time_range: { start: -1, duration: -1 },
  })).filter((item) => !knownPaths.has(normalizePath(item.file_Path)));
  videoGroup.value.push(...selectedValues);
  metadata.draft_materials = groups.some((group) => number(group?.type, -1) === 0)
    ? groups.map((group) => number(group?.type, -1) === 0 ? videoGroup : group)
    : [videoGroup, ...groups];
  metadata.tm_duration = Math.max(number(metadata.tm_duration), microseconds(totalDuration));
  await writeJsonAtomic(filePath, metadata);
}

async function cleanupCompilationCopy(copy) {
  if (!copy?.projectPath) return;
  const normalizedCopy = normalizePath(copy.projectPath);
  // Only remove folders produced by cloneSpeechCapcutProject. This keeps a
  // malformed recovery record from ever targeting an arbitrary CapCut draft.
  if (!/-copie-\d+-[a-f0-9]{8}$/i.test(path.basename(copy.projectPath))) return;
  const roots = defaultCapcutRoots();
  const root = roots.find((candidate) => {
    const normalizedRoot = normalizePath(candidate);
    return normalizedCopy === normalizedRoot || normalizedCopy.startsWith(`${normalizedRoot}\\`);
  });
  if (!root) return;
  await rm(copy.projectPath, { recursive: true, force: true }).catch(() => undefined);
  if (copy.rootMetadataBackup) {
    await cp(copy.rootMetadataBackup, path.join(root, "root_meta_info.json"), { force: true }).catch(() => undefined);
    await rm(copy.rootMetadataBackup, { force: true }).catch(() => undefined);
  }
}

function isWithinCapcutRoot(projectPath) {
  const normalizedProject = normalizePath(projectPath);
  return defaultCapcutRoots().some((root) => {
    const normalizedRoot = normalizePath(root);
    return normalizedProject === normalizedRoot || normalizedProject.startsWith(`${normalizedRoot}\\`);
  });
}

function safeRelativePath(projectPath, filePath) {
  const relative = path.relative(projectPath, filePath);
  if (!relative || path.isAbsolute(relative) || relative === ".." || relative.startsWith(`..${path.sep}`)) {
    throw new Error("Le fichier de sauvegarde sort du dossier du brouillon CapCut.");
  }
  return relative;
}

export async function createCompilationAppendBackup(job, projectPath, files) {
  if (!isWithinCapcutRoot(projectPath)) throw new Error("Le brouillon lié ne se trouve plus dans un dossier CapCut reconnu.");
  const backupDirectory = path.join(job.directory, "append-backup");
  await mkdir(backupDirectory, { recursive: true });
  const records = [];
  try {
    for (const [index, filePath] of [...new Set(files)].entries()) {
      const relativePath = safeRelativePath(projectPath, filePath);
      const backupPath = path.join(backupDirectory, `${index}.bak`);
      await cp(filePath, backupPath, { force: false, errorOnExist: true });
      records.push({ relativePath, backupName: `${index}.bak` });
    }
    const backup = { projectPath, draftId: job.draftId, directory: backupDirectory, files: records };
    job.appendRecovery = backup;
    await persistJob(job);
    return backup;
  } catch (error) {
    await rm(backupDirectory, { recursive: true, force: true }).catch(() => undefined);
    throw error;
  }
}

export async function restoreCompilationAppendBackup(job) {
  const backup = job.appendRecovery;
  if (!backup) return;
  if (capcutRunning().open) throw new Error("Ferme CapCut avant de restaurer la sauvegarde transactionnelle.");
  if (backup.draftId !== job.draftId || normalizePath(backup.projectPath) !== normalizePath(job.appendProjectPath || backup.projectPath)
    || !isWithinCapcutRoot(backup.projectPath)) {
    throw new Error("La sauvegarde transactionnelle ne correspond plus au brouillon lié.");
  }
  const expectedBackupDirectory = path.resolve(job.directory, "append-backup");
  if (path.resolve(backup.directory) !== expectedBackupDirectory) throw new Error("Le chemin de sauvegarde transactionnelle est invalide.");
  for (const entry of backup.files || []) {
    const relativePath = String(entry.relativePath || "");
    if (!relativePath || path.isAbsolute(relativePath) || relativePath === ".." || relativePath.startsWith(`..${path.sep}`)) {
      throw new Error("Le chemin relatif de la sauvegarde transactionnelle est invalide.");
    }
    const backupPath = path.resolve(backup.directory, String(entry.backupName || ""));
    if (path.dirname(backupPath) !== expectedBackupDirectory) throw new Error("Un fichier de sauvegarde transactionnelle est hors du dossier du job.");
    const destination = path.resolve(backup.projectPath, relativePath);
    safeRelativePath(backup.projectPath, destination);
    await mkdir(path.dirname(destination), { recursive: true });
    await cp(backupPath, destination, { force: true });
  }
  job.appendRecovery = null;
  job.appendProjectPath = "";
  job.appendNeedsCommit = false;
}

async function verifyAppendTarget(job, report) {
  if (capcutRunning().open) throw new Error("CapCut doit rester fermé pendant l’ajout au brouillon lié.");
  const current = await inspectFrameAnimationProject(job.draftId);
  if (current.draftId !== job.draftId || current.name !== report.name
    || normalizePath(current.projectPath) !== normalizePath(report.projectPath)) {
    throw new Error("Le brouillon CapCut ou son chemin a changé depuis le précontrôle.");
  }
  if (typeof job.appendAuthorization === "function") await job.appendAuthorization();
}

async function verifyAppendedTimeline(target, originalTimeline, expectedTrackName) {
  const result = await canonicalTimeline(target.projectPath);
  const originalTracksPreserved = JSON.stringify(result.data.tracks.slice(0, originalTimeline.data.tracks.length))
    === JSON.stringify(originalTimeline.data.tracks);
  const appendedTrack = result.data.tracks.at(-1);
  const mirrorHashes = await Promise.all(result.files.map(async (file) => createHash("sha256").update(await readFile(file)).digest("hex")));
  const mirrorsInSync = mirrorHashes.length > 0 && new Set(mirrorHashes).size === 1;
  if (!originalTracksPreserved || appendedTrack?.name !== expectedTrackName || !mirrorsInSync) {
    throw new Error("La nouvelle piste n’a pas passé la vérification des pistes existantes et des miroirs; la sauvegarde sera restaurée.");
  }
  return { originalTracksPreserved, appendedTrack: appendedTrack.name, mirrorsInSync };
}

function publicJob(job) {
  return Object.fromEntries(Object.entries(job).filter(([key]) => !["directory", "copyRecoveryPath", "copyRecoveryBackup", "appendAuthorization", "appendRecovery", "appendProjectPath"].includes(key)));
}

function persistedJob(job) {
  return Object.fromEntries(Object.entries(job).filter(([key]) => !["directory", "appendAuthorization"].includes(key)));
}

async function persistJob(job) {
  await mkdir(job.directory, { recursive: true });
  await writeJsonAtomic(path.join(job.directory, "job.json"), persistedJob(job));
  const indexDirectory = path.join(ROOT, "latest");
  await mkdir(indexDirectory, { recursive: true });
  const indexName = `${createHash("sha256").update(job.projectId).digest("hex")}.json`;
  await writeJsonAtomic(path.join(indexDirectory, indexName), {
    jobId: job.jobId, projectId: job.projectId, draftId: job.draftId,
    status: job.status, phase: job.phase, progress: job.progress,
    error: job.error || "", outputTitle: job.outputTitle, duration: job.duration,
    segments: job.segments, copy: job.copy, target: job.target || null,
    createdAt: job.createdAt, completedAt: job.completedAt || null,
  });
}

async function renderJob(job, report) {
  let copy = null;
  const nativeAppend = job.targetMode === "append-current";
  try {
    job.status = "running";
    job.phase = nativeAppend ? "Préparation du brouillon CapCut lié" : "Préparation de la copie CapCut";
    await persistJob(job);
    if (job.cancelRequested) throw Object.assign(new Error("Annulation demandée avant l’écriture CapCut."), { code: "ABORT_ERR" });
    const source = await canonicalTimeline(report.projectPath);
    const plan = buildCompilationSegments(report, job.mediaIds, job.template, job.duration);
    job.progress = 0.18;
    job.phase = nativeAppend ? "Plan prêt, préparation de la sauvegarde" : "Plans prêts, création de la copie CapCut";
    await persistJob(job);
    let target;
    let compilation;
    if (nativeAppend) {
      await verifyAppendTarget(job, report);
      target = { draftId: job.draftId, name: report.name, projectPath: report.projectPath };
      compilation = buildCompilationTimeline(source.data, plan, job.template, source.data.name, job.outputTitle);
      const metadataPath = path.join(report.projectPath, "draft_meta_info.json");
      const filesToBackup = [...source.files];
      if (await readJson(metadataPath)) filesToBackup.push(metadataPath);
      job.appendProjectPath = report.projectPath;
      await createCompilationAppendBackup(job, report.projectPath, filesToBackup);
      await verifyAppendTarget(job, report);
      job.target = target;
    } else {
      const roots = defaultCapcutRoots();
      const normalizedSource = normalizePath(report.projectPath);
      const capcutRoot = roots.find((root) => {
        const normalizedRoot = normalizePath(root);
        return normalizedSource === normalizedRoot || normalizedSource.startsWith(`${normalizedRoot}\\`);
      }) || roots[0];
      const desktopBackupRoot = process.env.TRACK_CONTENT_DESKTOP_DATA_DIR
        ? path.join(path.resolve(process.env.TRACK_CONTENT_DESKTOP_DATA_DIR), "backups", "capcut-compilation")
        : undefined;
      copy = await cloneSpeechCapcutProject({ sourceProjectPath: report.projectPath, title: job.outputTitle, capcutRoot, ...(desktopBackupRoot ? { backupRoot: desktopBackupRoot } : {}) });
      job.copyRecoveryPath = copy.projectPath;
      job.copyRecoveryBackup = copy.rootMetadataBackup || "";
      job.copy = { draftId: copy.draftId, name: copy.name, projectPath: copy.projectPath };
      target = copy;
      compilation = buildCompilationTimeline(source.data, plan, job.template, job.outputTitle);
      if (job.cancelRequested) throw Object.assign(new Error("Annulation demandée après la création de la copie CapCut."), { code: "ABORT_ERR" });
    }
    job.progress = 0.55;
    job.phase = nativeAppend ? "Ajout de la piste de compilation" : "Organisation de la timeline CapCut";
    await persistJob(job);
    if (job.cancelRequested) throw Object.assign(new Error("Annulation demandée avant l’écriture de la timeline."), { code: "ABORT_ERR" });
    if (nativeAppend) await verifyAppendTarget(job, report);
    const targetTimeline = await canonicalTimeline(target.projectPath);
    for (const file of targetTimeline.files) {
      const data = await readJson(file);
      if (data && Array.isArray(data.tracks)) await writeJsonAtomic(file, compilation.data);
    }
    job.progress = 0.86;
    job.phase = "Mise à jour des informations du brouillon";
    await persistJob(job);
    await updateDraftMetadata(target.projectPath, plan, compilation.materials, number(compilation.data.duration) / 1_000_000);
    if (job.cancelRequested) throw Object.assign(new Error("Annulation demandée avant la validation CapCut."), { code: "ABORT_ERR" });
    if (nativeAppend) await verifyAppendTarget(job, report);
    if (nativeAppend) await verifyAppendedTimeline(target, source, job.outputTitle);
    job.duration = plan.duration;
    job.timelineDuration = number(compilation.data.duration) / 1_000_000;
    job.segments = plan.segments;
    job.copyRecoveryPath = "";
    job.copyRecoveryBackup = "";
    if (nativeAppend) {
      job.appendNeedsCommit = true;
      job.phase = "Piste ajoutée au brouillon lié";
      job.progress = 1;
      job.status = "completed";
      job.completedAt = new Date().toISOString();
      await persistJob(job);
      return;
    }
    job.status = "completed";
    job.phase = "Copie CapCut prête";
    job.progress = 1;
  } catch (error) {
    await cleanupCompilationCopy(copy);
    let rollbackError = null;
    const rollbackBackupDirectory = job.appendRecovery?.directory;
    if (nativeAppend && job.appendRecovery) {
      try { await restoreCompilationAppendBackup(job); }
      catch (restoreError) { rollbackError = restoreError; }
    }
    job.copy = null;
    job.copyRecoveryPath = "";
    job.copyRecoveryBackup = "";
    job.status = error?.code === "ABORT_ERR" ? "cancelled" : "failed";
    job.phase = job.status === "cancelled" ? "Annulée" : "Échec";
    const message = error instanceof Error ? error.message : String(error);
    job.error = rollbackError
      ? `${message} La restauration automatique a échoué : ${rollbackError.message}. La sauvegarde reste dans ${job.appendRecovery?.directory || "le dossier du job"}. Ferme CapCut puis relance l’action pour reprendre la récupération.`
      : message;
    await persistJob(job);
    if (!rollbackError && rollbackBackupDirectory) await rm(rollbackBackupDirectory, { recursive: true, force: true }).catch(() => undefined);
    return;
  }
  job.completedAt = new Date().toISOString();
  await persistJob(job);
}

export async function createCompilationJob(request = {}) {
  const projectId = String(request.projectId || "").trim();
  if (!projectId) throw new Error("Le projet Studio actif est obligatoire.");
  const draftId = String(request.draftId || "").trim();
  if (!draftId) throw new Error("Le projet CapCut actif est obligatoire.");
  const report = await inspectFrameAnimationProject(draftId);
  const mediaIds = Array.isArray(request.mediaIds) ? [...new Set(request.mediaIds.map((id) => String(id).trim()).filter(Boolean))].slice(0, 100) : [];
  if (!mediaIds.length) throw new Error("Sélectionne au moins une vidéo.");
  const template = normalizeCompilationTemplate(request.template);
  const targetMode = request.targetMode === undefined ? "copy" : String(request.targetMode);
  if (!new Set(["copy", "append-current"]).has(targetMode)) throw new Error("Le mode cible Compilation est invalide.");
  const requestedDuration = Math.min(MAX_DURATION, Math.max(MIN_DURATION, number(request.duration, 30)));
  const plan = buildCompilationSegments(report, mediaIds, template, requestedDuration);
  const outputTitle = request.outputTitle === undefined ? report.name : String(request.outputTitle);
  if (!outputTitle.trim()) throw new Error(targetMode === "append-current" ? "Le nom de la piste de compilation est obligatoire." : "Le nom de la copie CapCut est obligatoire.");
  if (outputTitle !== outputTitle.trim()) throw new Error("Le nom de sortie ne doit pas contenir d’espace au début ou à la fin.");
  // eslint-disable-next-line no-control-regex -- Reject control characters in the CapCut track/project name.
  if (outputTitle.length > 120 || /[\u0000-\u001f]/u.test(outputTitle)) throw new Error("Le nom de sortie ne peut pas dépasser 120 caractères ni contenir de caractères de contrôle.");
  const jobId = `compilation-${randomUUID()}`;
  const directory = path.join(ROOT, jobId);
  const job = {
    jobId,
    projectId,
    draftId,
    status: "queued",
    phase: "En attente",
    progress: 0,
    duration: plan.duration,
    template,
    mediaIds,
    segments: plan.segments,
    outputTitle,
    targetMode,
    target: null,
    fileName: `${safeName(outputTitle)}-plan.json`,
    copy: null,
    copyRecoveryPath: "",
    copyRecoveryBackup: "",
    appendRecovery: null,
    appendProjectPath: "",
    appendNeedsCommit: false,
    appendAuthorization: typeof request.appendAuthorization === "function" ? request.appendAuthorization : null,
    error: "",
    createdAt: new Date().toISOString(),
    completedAt: null,
    directory,
  };
  jobs.set(jobId, job);
  await persistJob(job);
  void renderJob(job, report);
  return publicJob(job);
}

export function previewCompilation(report, request = {}) {
  const mediaIds = Array.isArray(request.mediaIds)
    ? [...new Set(request.mediaIds.map((id) => String(id).trim()).filter(Boolean))].slice(0, 100)
    : [];
  const template = normalizeCompilationTemplate(request.template);
  const requestedDuration = Math.min(MAX_DURATION, Math.max(MIN_DURATION, number(request.duration, 30)));
  return { ...buildCompilationSegments(report, mediaIds, template, requestedDuration), template, requestedDuration };
}

export async function cancelCompilationJob(jobId) {
  const job = jobs.get(String(jobId || ""));
  if (!job || !["queued", "running"].includes(job.status)) return job ? publicJob(job) : null;
  job.cancelRequested = true;
  job.phase = "Annulation demandée";
  await persistJob(job);
  return publicJob(job);
}

export async function commitCompilationAppend(jobId) {
  const job = jobs.get(String(jobId || ""));
  if (!job || job.targetMode !== "append-current" || job.status !== "completed" || !job.appendNeedsCommit || !job.appendRecovery) {
    throw new Error("Le job Compilation n’a pas d’ajout transactionnel à valider.");
  }
  await verifyAppendTarget(job, { name: job.target?.name, projectPath: job.target?.projectPath });
  const backupDirectory = job.appendRecovery.directory;
  const appendRecovery = job.appendRecovery;
  const appendProjectPath = job.appendProjectPath;
  job.appendRecovery = null;
  job.appendProjectPath = "";
  job.appendNeedsCommit = false;
  try { await persistJob(job); }
  catch (error) {
    job.appendRecovery = appendRecovery;
    job.appendProjectPath = appendProjectPath;
    job.appendNeedsCommit = true;
    throw error;
  }
  await rm(backupDirectory, { recursive: true, force: true }).catch(() => undefined);
  return publicJob(job);
}

export async function rollbackCompilationAppend(jobId, reason = "Le contrôle final du runner a échoué.") {
  const job = jobs.get(String(jobId || ""));
  if (!job || job.targetMode !== "append-current" || !job.appendNeedsCommit || !job.appendRecovery) return job ? publicJob(job) : null;
  const backupDirectory = job.appendRecovery.directory;
  await restoreCompilationAppendBackup(job);
  job.target = null;
  job.appendNeedsCommit = false;
  job.status = "failed";
  job.phase = "Échec · brouillon restauré";
  job.error = String(reason || "Le contrôle final a échoué.");
  job.completedAt = new Date().toISOString();
  await persistJob(job);
  await rm(backupDirectory, { recursive: true, force: true }).catch(() => undefined);
  return publicJob(job);
}

export function getCompilationJob(jobId) {
  const job = jobs.get(jobId);
  return job ? publicJob(job) : null;
}

export async function hydrateCompilationJobs() {
  await mkdir(ROOT, { recursive: true });
  let entries = [];
  try { entries = await readdir(ROOT, { withFileTypes: true }); } catch { return; }
  for (const entry of entries.filter((item) => item.isDirectory())) {
    const directory = path.join(ROOT, entry.name);
    try {
      const job = JSON.parse(await readFile(path.join(directory, "job.json"), "utf8"));
      if (!job?.jobId) continue;
      job.directory = directory;
      const interruptedWrite = Boolean(job.appendRecovery);
      if (interruptedWrite) {
        const backupDirectory = job.appendRecovery.directory;
        try { await restoreCompilationAppendBackup(job); }
        catch (error) {
          throw Object.assign(new Error(`La récupération du brouillon CapCut interrompu est requise avant toute autre écriture : ${error.message}`), { code: "CAPCUT_APPEND_RECOVERY" });
        }
        job.target = null;
        job.appendNeedsCommit = false;
        job.status = "failed";
        job.phase = "Échec · brouillon restauré";
        job.error = "Le processus natif s’est arrêté avant de valider le reçu; le brouillon lié a été restauré depuis sa sauvegarde.";
        job.completedAt = new Date().toISOString();
        await persistJob(job);
        await rm(backupDirectory, { recursive: true, force: true }).catch(() => undefined);
      }
      if (job.status === "queued" || job.status === "running") {
        if (job.appendRecovery) {
          try { await restoreCompilationAppendBackup(job); }
          catch (error) {
            throw Object.assign(new Error(`La récupération du brouillon CapCut interrompu est requise avant toute autre écriture : ${error.message}`), { code: "CAPCUT_APPEND_RECOVERY" });
          }
        }
        if (job.copyRecoveryPath) {
          await cleanupCompilationCopy({ projectPath: job.copyRecoveryPath, rootMetadataBackup: job.copyRecoveryBackup });
        }
        job.copy = null;
        job.target = null;
        job.copyRecoveryPath = "";
        job.copyRecoveryBackup = "";
        job.appendRecovery = null;
        job.appendProjectPath = "";
        job.appendAuthorization = null;
        job.status = "failed";
        job.phase = "Échec";
        job.error = "Compilation interrompue par l’arrêt du service local.";
        job.completedAt = new Date().toISOString();
        await persistJob(job);
      }
      jobs.set(job.jobId, job);
    } catch (error) {
      if (error?.code === "CAPCUT_APPEND_RECOVERY") throw error;
      /* Ignore an incomplete job record. */
    }
  }
}
