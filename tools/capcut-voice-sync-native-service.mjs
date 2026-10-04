import { createHash, randomUUID } from "node:crypto";
import { DatabaseSync } from "node:sqlite";
import { existsSync } from "node:fs";
import { access, lstat, mkdir, open, readFile, realpath, rename, rm, statfs, writeFile } from "node:fs/promises";
import { spawnSync } from "node:child_process";
import path from "node:path";
import { pathToFileURL } from "node:url";
import ffmpegStatic from "ffmpeg-static";
import { auditVoiceSyncMetadata, auditVoiceSyncTimeline, buildVoiceSyncTimeline, registerVoiceSyncMedia } from "./capcut-voice-sync-service.mjs";
import { capcutRunning } from "./capcut-control-service.mjs";
import { defaultCapcutRoots, discoverCapcutProjects, normalizePath } from "./capcut-project-service.mjs";
import { runLocalCommand } from "./local-process.mjs";
import { validateWordCues } from "./word-subtitles.mjs";

const MAX_REQUEST_BYTES = 256 * 1024;
const MAX_REPORT_BYTES = 8 * 1024 * 1024;
const MAX_AUDIO_BYTES = 256 * 1024 * 1024;
const TIMELINE_NAMES = ["draft_content.json", "template-2.tmp"];
const TRACK_PREFIX = "Track Content · Voix synchronisée · ";
const TEXT_PREFIX = "Track Content · Mots synchronisés · ";
const WRITE_RESOURCES = Object.freeze({ profile: "light", memoryMiB: 512, cpuThreads: 1, locks: ["capcut-write"] });
const OPERATION_ID = /^voice-sync-[A-Za-z0-9-]{8,100}$/;
const ID = /^[A-Za-z0-9][A-Za-z0-9._-]{0,199}$/;

function sha256(value) { return createHash("sha256").update(value).digest("hex"); }

function stableStringify(value) {
  if (Array.isArray(value)) return `[${value.map(stableStringify).join(",")}]`;
  if (!value || typeof value !== "object") return JSON.stringify(value);
  return `{${Object.keys(value).sort().map((key) => `${JSON.stringify(key)}:${stableStringify(value[key])}`).join(",")}}`;
}

function dataRoot() {
  const localAppData = process.env.LOCALAPPDATA;
  if (!localAppData) throw new Error("LOCALAPPDATA est requis pour vérifier le projet et sauvegarder ses miroirs.");
  const expected = path.resolve(localAppData, "TrackContent", "Desktop");
  const configured = process.env.TRACK_CONTENT_DESKTOP_DATA_DIR;
  if (configured && path.normalize(path.resolve(configured)).toLowerCase() !== path.normalize(expected).toLowerCase()) {
    throw new Error("Les données Desktop configurées ne correspondent pas au profil Windows courant.");
  }
  return expected;
}

function strictKeys(value, allowed, label) {
  if (!value || typeof value !== "object" || Array.isArray(value)) throw new Error(`${label} doit être un objet JSON.`);
  const unknown = Object.keys(value).find((key) => !allowed.includes(key));
  if (unknown) throw new Error(`${label} contient un champ inconnu : ${unknown}.`);
}

export function normalizeDesktopVoiceSyncRequest(value, expectedProjectId = "") {
  strictKeys(value, ["schema_version", "project_id", "draft_id", "project_title", "expected_revision", "audio_artifact_id", "report_artifact_id", "offset_seconds", "operation_id"], "Demande de synchronisation vocale CapCut");
  if (value.schema_version !== 1) throw new Error("schema_version doit être égal à 1.");
  for (const [key, label] of [["project_id", "project_id"], ["draft_id", "draft_id"], ["audio_artifact_id", "audio_artifact_id"], ["report_artifact_id", "report_artifact_id"]]) {
    if (typeof value[key] !== "string" || !ID.test(value[key])) throw new Error(`${label} natif invalide.`);
  }
  if (expectedProjectId && value.project_id !== expectedProjectId) throw new Error("project_id ne correspond pas au projet actif du Desktop.");
  if (typeof value.project_title !== "string" || !value.project_title.trim() || value.project_title !== value.project_title.trim() || value.project_title.length > 240) {
    throw new Error("project_title doit être le titre exact, sans espaces périphériques.");
  }
  if (!Number.isSafeInteger(value.expected_revision) || value.expected_revision < 1) throw new Error("expected_revision doit être un entier positif.");
  if (!Number.isFinite(value.offset_seconds) || value.offset_seconds < 0 || value.offset_seconds > 86_400) throw new Error("offset_seconds doit être compris entre 0 et 86 400.");
  if (typeof value.operation_id !== "string" || !OPERATION_ID.test(value.operation_id)) throw new Error("operation_id doit être un identifiant voice-sync valide.");
  if (value.audio_artifact_id === value.report_artifact_id) throw new Error("Les identifiants audio et rapport doivent être distincts.");
  const normalized = { ...value };
  Object.defineProperty(normalized, "offsetUs", { value: Math.round(value.offset_seconds * 1_000_000), enumerable: false });
  return normalized;
}

function openDesktopDatabase(root) {
  const file = path.join(root, "track-content.db");
  if (!existsSync(file)) throw new Error("La base locale Track Content Desktop est absente.");
  return new DatabaseSync(file, { readOnly: true });
}

function readDesktopContext(root, request) {
  const database = openDesktopDatabase(root);
  try {
    const project = database.prepare(`
      SELECT p.project_id,p.title,p.current_revision,l.draft_id,l.studio_title,l.capcut_title
      FROM projects p JOIN capcut_links l ON l.project_id=p.project_id
      WHERE p.project_id=?1 AND p.archived_at_ms IS NULL
    `).get(request.project_id);
    if (!project) throw new Error(`Le projet Desktop ${request.project_id} n’existe pas ou ne possède pas de liaison CapCut active.`);
    if (project.draft_id !== request.draft_id) throw new Error("draft_id ne correspond pas à la liaison CapCut persistante du projet.");
    if (project.title !== request.project_title || project.studio_title !== request.project_title || project.capcut_title !== request.project_title) {
      throw new Error("La liaison exige les titres Desktop/Studio/CapCut strictement identiques.");
    }
    if (project.current_revision !== request.expected_revision) throw new Error("La révision Desktop a changé depuis la préparation de la synchronisation.");
    const loadArtifact = (artifactId) => {
      const row = database.prepare(`
        SELECT artifact_id,project_id,tool_id,kind,name,mime_type,storage_ref,sha256,metadata_json
        FROM artifacts WHERE artifact_id=?1
      `).get(artifactId);
      if (!row || row.project_id !== request.project_id || row.tool_id !== "voice") throw new Error(`Le résultat vocal ${artifactId} n’appartient pas au projet Desktop actif.`);
      let metadata;
      try { metadata = JSON.parse(row.metadata_json); } catch { throw new Error(`Les métadonnées du résultat ${artifactId} sont illisibles.`); }
      return { ...row, metadata };
    };
    const audio = loadArtifact(request.audio_artifact_id);
    const reportArtifact = loadArtifact(request.report_artifact_id);
    if (audio.kind !== "audio" || reportArtifact.kind !== "report") throw new Error("La synchronisation exige un artefact audio et le rapport de narration associé.");
    if (!audio.metadata?.requestId || audio.metadata.requestId !== reportArtifact.metadata?.requestId) throw new Error("L’audio et le rapport ne proviennent pas de la même génération Edge TTS.");
    return { project, audio, reportArtifact };
  } finally {
    database.close();
  }
}

async function readVerifiedDesktopFile(root, artifact, expectedName, requestId, maxBytes = MAX_REPORT_BYTES) {
  const projectKey = sha256(Buffer.from(artifact.project_id, "utf8")).slice(0, 24);
  const expectedPath = path.join(root, "artifacts", "voice", projectKey, `tts-${requestId}`, expectedName);
  const expected = path.normalize(expectedPath).toLowerCase();
  if (path.normalize(path.resolve(artifact.storage_ref)).toLowerCase() !== expected) throw new Error(`Le chemin de ${expectedName} ne correspond pas au résultat Edge TTS enregistré.`);
  const info = await lstat(expectedPath).catch(() => null);
  if (!info?.isFile() || info.isSymbolicLink() || info.size <= 0 || info.size > maxBytes) throw new Error(`${expectedName} doit être un fichier Desktop ordinaire et non vide et respecter la limite de taille.`);
  const [canonicalRoot, canonicalPath] = await Promise.all([realpath(root), realpath(expectedPath)]);
  if (!canonicalPath.startsWith(canonicalRoot + path.sep)) throw new Error(`${expectedName} sort de la bibliothèque Desktop.`);
  const bytes = await readFile(canonicalPath);
  const actual = sha256(bytes);
  if (actual.toLowerCase() !== String(artifact.sha256).toLowerCase()) throw new Error(`L’empreinte SHA-256 de ${expectedName} ne correspond pas à SQLite.`);
  return { path: canonicalPath, bytes, sha256: actual };
}

async function readVoiceTtsArtifacts(root, context, request) {
  const requestId = context.audio.metadata.requestId;
  const audioFile = await readVerifiedDesktopFile(root, context.audio, "narration.mp3", requestId, MAX_AUDIO_BYTES);
  const reportFile = await readVerifiedDesktopFile(root, context.reportArtifact, "rapport.json", requestId);
  let report;
  try { report = JSON.parse(reportFile.bytes.toString("utf8")); } catch { throw new Error("Le rapport Edge TTS enregistré n’est pas un JSON valide."); }
  if (report.format !== "track-content-voice-tts-report-v1" || report.projectId !== request.project_id || report.requestId !== requestId) {
    throw new Error("Le rapport Edge TTS ne correspond pas au projet et à l’audio sélectionnés.");
  }
  if (String(report.audioAudit?.sha256 || "").toLowerCase() !== audioFile.sha256.toLowerCase()
    || report.audioAudit?.byteCount !== audioFile.bytes.length) throw new Error("Le MP3 et le rapport Edge TTS ne partagent pas la même empreinte audio.");
  const reportedDurationUs = Math.round(Number(report.audioAudit.durationSeconds) * 1_000_000);
  if (!Number.isSafeInteger(reportedDurationUs) || reportedDurationUs <= 0) throw new Error("La durée mesurée dans le rapport Edge TTS est invalide.");
  const cues = validateWordCues(report.wordCues, reportedDurationUs);
  if (cues.length === 0 || cues.length !== report.textAudit?.wordCount) throw new Error("Le rapport Edge TTS ne contient pas un timecode valide par mot.");
  return { audioFile, reportFile, report, cues, requestId, durationUs: Math.round(Number(report.audioAudit.durationSeconds) * 1_000_000) };
}

function resolveDraftRoot(projectPath, roots) {
  const draft = path.resolve(projectPath).toLowerCase();
  const candidates = roots.map((root) => path.resolve(root)).filter((root) => draft.startsWith(root.toLowerCase() + path.sep.toLowerCase()));
  candidates.sort((left, right) => right.length - left.length);
  if (candidates.length === 0) throw new Error("Le brouillon CapCut n’est pas dans une racine locale reconnue.");
  return candidates[0];
}

function timelinePaths(projectPath) {
  return TIMELINE_NAMES.map((name) => path.join(projectPath, name));
}

async function readProjectSnapshot(projectPath, draftRoot) {
  const resolvedDraftRoot = await realpath(draftRoot);
  const resolvedProjectPath = await realpath(projectPath);
  const relativeProjectPath = path.relative(resolvedDraftRoot, resolvedProjectPath);
  if (!relativeProjectPath || relativeProjectPath === ".." || relativeProjectPath.startsWith(`..${path.sep}`) || path.isAbsolute(relativeProjectPath)) {
    throw new Error("Le brouillon CapCut n’est plus dans sa racine locale reconnue.");
  }
  const timelineFiles = [];
  for (const filePath of timelinePaths(resolvedProjectPath)) {
    const info = await lstat(filePath).catch(() => null);
    if (!info) continue;
    if (!info.isFile() || info.isSymbolicLink()) throw new Error(`Le miroir CapCut ${path.basename(filePath)} n’est pas un fichier ordinaire.`);
    const bytes = await readFile(filePath);
    let data;
    try { data = JSON.parse(bytes.toString("utf8")); } catch { throw new Error(`Le miroir CapCut ${path.basename(filePath)} est un JSON illisible.`); }
    if (!Array.isArray(data?.tracks) || !data?.materials) throw new Error(`Le miroir CapCut ${path.basename(filePath)} ne contient pas une timeline exploitable.`);
    timelineFiles.push({ path: await realpath(filePath), bytes, data, sha256: sha256(bytes) });
  }
  if (!timelineFiles.some((file) => path.basename(file.path) === "draft_content.json")) throw new Error("Le brouillon CapCut n’a pas de draft_content.json exploitable.");
  const timelineCanonical = stableStringify(timelineFiles[0].data);
  if (timelineFiles.some((file) => stableStringify(file.data) !== timelineCanonical)) throw new Error("Les miroirs de timeline CapCut divergent; aucune écriture n’a commencé.");

  const draftMetaPath = path.join(resolvedProjectPath, "draft_meta_info.json");
  const rootMetaPath = path.join(resolvedDraftRoot, "root_meta_info.json");
  const [draftMetaBytes, rootMetaBytes] = await Promise.all([readFile(draftMetaPath), readFile(rootMetaPath)]);
  let draftMeta; let rootMeta;
  try { draftMeta = JSON.parse(draftMetaBytes.toString("utf8")); rootMeta = JSON.parse(rootMetaBytes.toString("utf8")); }
  catch { throw new Error("Les métadonnées draft/root de CapCut ne sont pas lisibles."); }
  if (!draftMeta || !Array.isArray(draftMeta.draft_materials) || !Array.isArray(rootMeta?.all_draft_store)) throw new Error("Les métadonnées CapCut ne possèdent pas le schéma attendu.");
  const projectKey = normalizePath(resolvedProjectPath);
  if (!rootMeta.all_draft_store.some((entry) => normalizePath(entry?.draft_fold_path) === projectKey)) throw new Error("L’index racine CapCut ne contient pas ce brouillon; aucune écriture n’a commencé.");
  const files = [
    ...timelineFiles,
    { path: await realpath(draftMetaPath), bytes: draftMetaBytes, data: draftMeta, sha256: sha256(draftMetaBytes) },
    { path: await realpath(rootMetaPath), bytes: rootMetaBytes, data: rootMeta, sha256: sha256(rootMetaBytes) },
  ];
  return { timelineFiles, draftMeta, rootMeta, files, fingerprint: sha256(Buffer.from(stableStringify(files.map((file) => [file.path, file.sha256])), "utf8")) };
}

function resolveFfmpeg(override = "") {
  const runtimeDirectory = String(process.env.TRACK_CONTENT_DESKTOP_RUNTIME_DIR || "").trim();
  const packaged = runtimeDirectory ? path.join(runtimeDirectory, "ffmpeg", "ffmpeg.exe") : "";
  const candidates = [override, process.env.FFMPEG_PATH, packaged, ffmpegStatic, "ffmpeg"].filter(Boolean);
  const resolved = candidates.find((candidate) => !path.isAbsolute(candidate) || existsSync(candidate));
  if (!resolved) throw new Error("FFmpeg est absent du runtime Desktop; aucune conversion audio n’a commencé.");
  return resolved;
}

function ffmpegVersion(ffmpegPath) {
  const result = spawnSync(ffmpegPath, ["-version"], { encoding: "utf8", windowsHide: true, timeout: 10_000, maxBuffer: 256 * 1024 });
  if (result.error || result.status !== 0) throw new Error("FFmpeg est indisponible; aucune écriture CapCut n’a commencé.");
  return String(result.stdout || result.stderr || "").trim().split(/\r?\n/, 1)[0];
}

function durationFromOutput(result) {
  const match = `${result.stderr || ""}\n${result.stdout || ""}`.match(/Duration:\s*(\d+):(\d+):(\d+(?:\.\d+)?)/);
  if (!match) return 0;
  return Number(match[1]) * 3600 + Number(match[2]) * 60 + Number(match[3]);
}

export async function buildDesktopVoiceSyncPlan(rawRequest, dependencies = {}) {
  const root = path.resolve(dependencies.dataRoot || dataRoot());
  const request = normalizeDesktopVoiceSyncRequest(rawRequest, dependencies.expectedProjectId || "");
  const capcutOpen = dependencies.capcutOpen || (() => capcutRunning().open);
  if (await capcutOpen()) throw new Error("CapCut est ouvert. Ferme-le avant d’écrire dans le brouillon courant.");
  const context = readDesktopContext(root, request);
  const files = await readVoiceTtsArtifacts(root, context, request);
  const roots = dependencies.capcutRoots || defaultCapcutRoots();
  const projects = await discoverCapcutProjects(roots);
  const matches = projects.filter((project) => project.draftId === request.draft_id);
  if (matches.length !== 1) throw new Error(matches.length > 1
    ? "Plusieurs brouillons CapCut portent ce draftId; l’écriture refuse une sélection ambiguë."
    : "Le brouillon CapCut lié est introuvable dans les racines locales reconnues.");
  const project = matches[0];
  if (project.name !== request.project_title) throw new Error("Le titre CapCut ne correspond pas exactement au titre Desktop/Studio lié.");
  const draftRoot = resolveDraftRoot(project.projectPath, roots);
  const snapshot = await readProjectSnapshot(project.projectPath, draftRoot);
  const timeline = snapshot.timelineFiles.find((file) => path.basename(file.path) === "draft_content.json")?.data;
  const timelineDurationUs = Math.max(0, Number(timeline?.duration) || 0);
  if (timelineDurationUs > 0 && request.offsetUs + files.durationUs > timelineDurationUs + 100_000) throw new Error("La narration et son décalage dépassent la durée de la timeline CapCut.");
  const ffmpeg = resolveFfmpeg(dependencies.ffmpegPath || "");
  const ffmpegVersionText = dependencies.ffmpegVersion || ffmpegVersion(ffmpeg);
  const wavEstimateBytes = Math.ceil((files.durationUs / 1_000_000) * 48_000 * 2 * 2) + 44;
  const projectDisk = await statfs(project.projectPath);
  const projectFreeBytes = Number(projectDisk.bavail) * Number(projectDisk.bsize);
  const requiredProjectBytes = wavEstimateBytes + 64 * 1024 * 1024;
  if (projectFreeBytes < requiredProjectBytes) throw new Error(`Espace CapCut insuffisant : ${Math.floor(projectFreeBytes / 1_048_576)} Mio disponibles, ${Math.ceil(requiredProjectBytes / 1_048_576)} Mio estimés.`);
  await access(project.projectPath);
  const input = {
    request,
    revision: context.project.current_revision,
    audioArtifact: { id: context.audio.artifact_id, sha256: context.audio.sha256, path: files.audioFile.path },
    reportArtifact: { id: context.reportArtifact.artifact_id, sha256: context.reportArtifact.sha256, path: files.reportFile.path },
    requestId: files.requestId,
    cueCount: files.cues.length,
    durationUs: files.durationUs,
    offsetUs: request.offsetUs,
    timelineDurationUs,
    sourceDraftPath: path.resolve(project.projectPath),
    draftRoot,
    sourceFingerprint: snapshot.fingerprint,
    fileFingerprints: snapshot.files.map((file) => ({ path: file.path, sha256: file.sha256, sizeBytes: file.bytes.length })),
    ffmpeg: ffmpegVersionText,
    disk: { projectFreeBytes, requiredProjectBytes, wavEstimateBytes },
  };
  // The admission check is rerun during apply, but free-byte counters are
  // volatile between preflight and confirmation; keep them out of the stable
  // plan identity while retaining the measured values in the visible plan.
  const fingerprintInput = { ...input };
  delete fingerprintInput.disk;
  const fingerprint = sha256(Buffer.from(stableStringify(fingerprintInput), "utf8"));
  const requestFingerprint = sha256(Buffer.from(stableStringify({
    request,
    revision: context.project.current_revision,
    audioSha256: context.audio.sha256,
    reportSha256: context.reportArtifact.sha256,
    durationUs: files.durationUs,
  }), "utf8"));
  const plan = {
    format: "track-content-capcut-voice-sync-preflight-v1",
    schemaVersion: 1,
    ready: true,
    projectId: request.project_id,
    draftId: request.draft_id,
    projectTitle: request.project_title,
    expectedRevision: request.expected_revision,
    operationId: request.operation_id,
    fingerprint,
    requestFingerprint,
    cueCount: files.cues.length,
    offsetSeconds: Number((request.offsetUs / 1_000_000).toFixed(3)),
    durationSeconds: Number((files.durationUs / 1_000_000).toFixed(3)),
    timelineDurationSeconds: Number((timelineDurationUs / 1_000_000).toFixed(3)),
    sourceDraftPath: project.projectPath,
    resourceRequest: WRITE_RESOURCES,
    disk: input.disk,
    ffmpeg: ffmpegVersionText,
    note: "L’action modifiera ce brouillon lié après sauvegarde vérifiée; les pistes et médias déjà présents seront conservés.",
  };
  Object.defineProperty(plan, "internal", { value: { request, requestFingerprint, root, project, snapshot, context, files, ffmpeg }, enumerable: false });
  return plan;
}

function requireCapcutWriteLease() {
  let lease;
  try { lease = JSON.parse(process.env.TRACK_CONTENT_RESOURCE_LEASE || ""); }
  catch { throw new Error("L’écriture CapCut doit passer par l’ordonnanceur partagé."); }
  const resources = lease?.resources;
  if (typeof lease?.id !== "string" || (Number(resources?.memoryMiB) || 0) < 512 || (Number(resources?.cpuThreads) || 0) < 1
    || !(resources?.locks || []).includes("capcut-write")) throw new Error("Le bail doit réserver au moins 512 Mio, un thread CPU et capcut-write.");
  return lease;
}

function monitorScriptCancellation() {
  const marker = String(process.env.TRACK_AGENT_CANCEL_FILE || "").trim();
  if (!marker) return { signal: undefined, check: async () => undefined, stop: () => undefined };
  const controller = new AbortController();
  let checking = false;
  const poll = async () => {
    if (checking || controller.signal.aborted) return;
    checking = true;
    try { await access(marker); controller.abort(); }
    catch { /* The parent has not requested cancellation. */ }
    finally { checking = false; }
  };
  const timer = setInterval(() => { void poll(); }, 100);
  timer.unref?.();
  return {
    signal: controller.signal,
    check: async () => {
      await poll();
      if (controller.signal.aborted) {
        const error = new Error("Annulation demandée depuis Track Content Desktop.");
        error.code = "ABORT_ERR";
        throw error;
      }
    },
    stop: () => clearInterval(timer),
  };
}

async function safeDirectory(root, segments, { create = false } = {}) {
  const canonicalRoot = await realpath(root);
  let current = canonicalRoot;
  for (const segment of segments) {
    if (!segment || segment === "." || segment === ".." || path.basename(segment) !== segment) throw new Error("Le chemin de stockage contient un segment invalide.");
    current = path.join(current, segment);
    if (create) await mkdir(current).catch((error) => { if (error.code !== "EEXIST") throw error; });
    const info = await lstat(current);
    if (!info.isDirectory() || info.isSymbolicLink()) throw new Error(`Le dossier de stockage est un lien ou un élément inattendu : ${current}`);
    const canonical = await realpath(current);
    const relative = path.relative(canonicalRoot, canonical);
    if (!relative || relative === ".." || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)) throw new Error("Le dossier de stockage sort de sa racine autorisée.");
    current = canonical;
  }
  return current;
}

async function atomicWrite(filePath, bytes) {
  const temporary = `${filePath}.track-content-${process.pid}-${randomUUID()}.tmp`;
  let handle;
  try {
    handle = await open(temporary, "wx");
    await handle.writeFile(bytes);
    await handle.sync();
    await handle.close();
    handle = null;
    await rename(temporary, filePath);
  } catch (error) {
    await handle?.close().catch(() => undefined);
    await rm(temporary, { force: true }).catch(() => undefined);
    throw error;
  }
}

async function createBackup(plan) {
  const parent = await safeDirectory(plan.internal.root, ["capcut", "voice-sync-backups", sha256(Buffer.from(plan.internal.request.project_id, "utf8")).slice(0, 24)], { create: true });
  const directory = path.join(parent, plan.internal.request.operation_id);
  await mkdir(directory).catch((error) => {
    if (error.code === "EEXIST") throw new Error("Une sauvegarde existe déjà pour cet operation_id.");
    throw error;
  });
  const entries = [];
  try {
    for (const [index, file] of plan.internal.snapshot.files.entries()) {
      const name = `source-${String(index + 1).padStart(2, "0")}.bin`;
      const backupFile = path.join(directory, name);
      await writeFile(backupFile, file.bytes, { flag: "wx" });
      entries.push({ sourcePath: file.path, backupName: name, sizeBytes: file.bytes.length, sha256: file.sha256 });
    }
    const manifest = {
      format: "track-content-capcut-voice-sync-backup-v1",
      schemaVersion: 1,
      operationId: plan.internal.request.operation_id,
      projectId: plan.internal.request.project_id,
      draftId: plan.internal.request.draft_id,
      sourceFingerprint: plan.internal.snapshot.fingerprint,
      files: entries,
    };
    const manifestBytes = Buffer.from(`${JSON.stringify(manifest, null, 2)}\n`, "utf8");
    await writeFile(path.join(directory, "backup-manifest.json"), manifestBytes, { flag: "wx" });
    return { path: directory, manifest, manifestSha256: sha256(manifestBytes) };
  } catch (error) {
    // Keep a partial backup visible for recovery; source files have not changed yet.
    throw new Error(`La sauvegarde CapCut est incomplète et conservée dans ${directory} : ${error.message}`);
  }
}

async function restoreSnapshot(backup) {
  const failures = [];
  for (const entry of backup.manifest.files) {
    try {
      const source = path.join(backup.path, entry.backupName);
      const bytes = await readFile(source);
      if (bytes.length !== entry.sizeBytes || sha256(bytes) !== entry.sha256) throw new Error("empreinte de sauvegarde invalide");
      await atomicWrite(entry.sourcePath, bytes);
      const restored = await readFile(entry.sourcePath);
      if (sha256(restored) !== entry.sha256) throw new Error("vérification après restauration invalide");
    } catch (error) { failures.push(`${entry.sourcePath}: ${error.message}`); }
  }
  if (failures.length) throw new Error(`Restauration incomplète depuis ${backup.path} : ${failures.join("; ")}`);
  return { restoredFiles: backup.manifest.files.length, verified: true };
}

async function outputDirectory(projectPath, operationId) {
  let current = await realpath(projectPath);
  for (const [index, segment] of ["Track Content", "Voice Sync", operationId].entries()) {
    const next = path.join(current, segment);
    if (index < 2) await mkdir(next).catch((error) => { if (error.code !== "EEXIST") throw error; });
    else await mkdir(next);
    const info = await lstat(next);
    if (!info.isDirectory() || info.isSymbolicLink()) throw new Error(`Le dossier média CapCut est un lien ou un élément inattendu : ${next}`);
    current = await realpath(next);
    if (!current.startsWith(await realpath(projectPath) + path.sep)) throw new Error("Le média audio sort du brouillon CapCut lié.");
  }
  return current;
}

function operationReceiptPath(root, request) {
  return path.join(root, "voice-sync", "receipts", sha256(Buffer.from(request.project_id, "utf8")).slice(0, 24), `${request.operation_id}.json`);
}

async function readPriorReceipt(plan) {
  const directory = path.dirname(operationReceiptPath(plan.internal.root, plan.internal.request));
  const relative = path.relative(plan.internal.root, directory).split(path.sep);
  let canonicalDirectory;
  try { canonicalDirectory = await safeDirectory(plan.internal.root, relative); }
  catch (error) { if (error.code === "ENOENT") return null; throw error; }
  const file = path.join(canonicalDirectory, path.basename(operationReceiptPath(plan.internal.root, plan.internal.request)));
  const info = await lstat(file).catch((error) => error.code === "ENOENT" ? null : Promise.reject(error));
  if (!info) return null;
  if (!info.isFile() || info.isSymbolicLink() || info.size <= 0 || info.size > MAX_REPORT_BYTES) throw new Error("Le reçu existant de synchronisation n’est pas un fichier Desktop ordinaire valide.");
  const canonicalFile = await realpath(file);
  if (!canonicalFile.startsWith(canonicalDirectory + path.sep)) throw new Error("Le reçu existant de synchronisation sort de la bibliothèque Desktop.");
  const bytes = await readFile(canonicalFile);
  if (!bytes) return null;
  if (bytes.length > MAX_REPORT_BYTES) throw new Error("Le reçu existant de synchronisation dépasse la limite autorisée.");
  let receipt;
  try { receipt = JSON.parse(bytes.toString("utf8")); } catch { throw new Error("Le reçu existant de synchronisation est illisible."); }
  if (receipt.format !== "track-content-capcut-voice-sync-result-v1" || receipt.status !== "completed"
    || receipt.operationId !== plan.internal.request.operation_id || receipt.projectId !== plan.internal.request.project_id || receipt.draftId !== plan.internal.request.draft_id
    || receipt.requestFingerprint !== plan.requestFingerprint) throw new Error("operation_id existe déjà avec une autre demande ou un reçu incomplet.");
  const reportDirectory = await safeDirectory(plan.internal.root, ["artifacts", "voice", sha256(Buffer.from(plan.internal.request.project_id, "utf8")).slice(0, 24), `capcut-sync-${plan.internal.request.operation_id}`]);
  const expectedReportPath = path.join(reportDirectory, "rapport.json");
  if (receipt.artifacts?.length !== 1 || receipt.artifacts[0]?.kind !== "report"
    || path.normalize(path.resolve(receipt.artifacts[0]?.storageRef || "")).toLowerCase() !== path.normalize(expectedReportPath).toLowerCase()) {
    throw new Error("Le reçu existant ne référence pas le rapport attendu de cette synchronisation.");
  }
  const reportInfo = await lstat(expectedReportPath).catch(() => null);
  if (!reportInfo?.isFile() || reportInfo.isSymbolicLink() || reportInfo.size !== receipt.artifacts[0].sizeBytes) throw new Error("Le rapport du reçu de synchronisation est absent ou a changé.");
  const canonicalReportPath = await realpath(expectedReportPath);
  if (!canonicalReportPath.startsWith(reportDirectory + path.sep)) throw new Error("Le rapport du reçu de synchronisation sort de sa racine Desktop.");
  const reportBytes = await readFile(canonicalReportPath);
  if (sha256(reportBytes).toLowerCase() !== String(receipt.artifacts[0].sha256).toLowerCase()) throw new Error("L’empreinte du rapport du reçu de synchronisation est invalide.");
  return receipt;
}

async function convertAudioToWav(ffmpeg, source, destination, plan, signal) {
  const resources = { ...WRITE_RESOURCES, profile: "audio-processing" };
  const converted = await runLocalCommand(ffmpeg, [
    "-hide_banner", "-loglevel", "error", "-nostdin", "-y", "-i", source,
    "-map", "0:a:0", "-vn", "-ac", "2", "-ar", "48000", "-c:a", "pcm_s16le", destination,
  ], { cwd: plan.internal.project.projectPath, timeoutMs: 10 * 60 * 1000, resources, signal, gracefulCancel: true });
  if (converted.code !== 0) throw new Error((converted.stderr || converted.stdout || "La conversion de la narration en WAV a échoué.").trim().slice(-1600));
  const info = await lstat(destination).catch(() => null);
  if (!info?.isFile() || info.isSymbolicLink() || info.size < 44) throw new Error("FFmpeg n’a pas produit un fichier WAV valide.");
  const header = await readFile(destination).then((bytes) => bytes.subarray(0, 12));
  if (header.toString("ascii", 0, 4) !== "RIFF" || header.toString("ascii", 8, 12) !== "WAVE") throw new Error("Le résultat FFmpeg n’a pas une signature RIFF/WAVE valide.");
  const decoded = await runLocalCommand(ffmpeg, ["-hide_banner", "-nostats", "-i", destination, "-f", "null", "-"], {
    cwd: plan.internal.project.projectPath, timeoutMs: 2 * 60 * 1000, resources, signal, gracefulCancel: true,
  });
  if (decoded.code !== 0) throw new Error("Le WAV converti ne passe pas le décodage FFmpeg.");
  const durationSeconds = durationFromOutput(decoded);
  if (!Number.isFinite(durationSeconds) || durationSeconds <= 0) throw new Error("FFmpeg n’a pas mesuré la durée du WAV converti.");
  if (Math.abs(durationSeconds * 1_000_000 - plan.internal.files.durationUs) > 250_000) throw new Error("La durée WAV diffère de plus de 250 ms du rapport Edge TTS.");
  return { durationUs: Math.round(durationSeconds * 1_000_000), sizeBytes: info.size, sha256: sha256(await readFile(destination)) };
}

export async function applyDesktopVoiceSync(rawRequest, expectedFingerprint, dependencies = {}) {
  if (!dependencies.lease) requireCapcutWriteLease();
  const plan = await buildDesktopVoiceSyncPlan(rawRequest, dependencies);
  const prior = await readPriorReceipt(plan);
  if (prior) {
    if (typeof expectedFingerprint !== "string" || expectedFingerprint.toLowerCase() !== String(prior.fingerprint).toLowerCase()) {
      throw new Error("operation_id a déjà été appliqué avec une autre empreinte de précontrôle.");
    }
    return prior;
  }
  if (typeof expectedFingerprint !== "string" || !/^[a-f0-9]{64}$/i.test(expectedFingerprint) || expectedFingerprint.toLowerCase() !== plan.fingerprint.toLowerCase()) {
    throw new Error("Le précontrôle Desktop a changé; relance-le avant de confirmer l’écriture.");
  }
  if (dependencies.capcutOpen ? await dependencies.capcutOpen() : capcutRunning().open) throw new Error("CapCut a été rouvert après le précontrôle; aucune écriture n’a commencé.");
  const backup = await createBackup(plan);
  const cancellation = monitorScriptCancellation();
  let mediaDirectory = "";
  let resultDirectory = "";
  let savedReceiptPath = "";
  let timelineWriteStarted = false;
  const startedAt = new Date().toISOString();
  try {
    await cancellation.check();
    mediaDirectory = await outputDirectory(plan.internal.project.projectPath, plan.internal.request.operation_id);
    const stagedAudio = path.join(mediaDirectory, "narration.wav");
    const ffmpeg = plan.internal.ffmpeg;
    const audio = await convertAudioToWav(ffmpeg, plan.internal.files.audioFile.path, stagedAudio, plan, cancellation.signal);
    await cancellation.check();
    const trackNames = {
      text: `${TEXT_PREFIX}${plan.internal.request.operation_id}`,
      audio: `${TRACK_PREFIX}${plan.internal.request.operation_id}`,
    };
    const sourceTimeline = plan.internal.snapshot.timelineFiles.find((file) => path.basename(file.path) === "draft_content.json").data;
    const built = buildVoiceSyncTimeline(sourceTimeline, {
      cues: plan.internal.files.cues,
      audioPath: stagedAudio,
      offsetUs: plan.internal.request.offsetUs,
      audioDurationUs: audio.durationUs,
      trackNames,
      replaceManagedTracks: false,
    });
    const beforeNames = new Set(sourceTimeline.tracks.map((track) => String(track?.name || "")));
    if (beforeNames.has(trackNames.text) || beforeNames.has(trackNames.audio)) throw new Error("Une piste utilise déjà le nom réservé à cette operation_id.");
    const preWriteAudit = auditVoiceSyncTimeline(built.data, {
      cues: plan.internal.files.cues, audioPath: stagedAudio, offsetUs: plan.internal.request.offsetUs, audioDurationUs: audio.durationUs, trackNames,
    });
    if (!preWriteAudit.ok) throw new Error(`Le plan de timeline ne passe pas son audit : ${JSON.stringify(preWriteAudit.checks)}.`);
    timelineWriteStarted = true;
    for (const file of plan.internal.snapshot.timelineFiles) {
      await cancellation.check();
      await atomicWrite(file.path, Buffer.from(`${JSON.stringify(built.data)}\n`, "utf8"));
    }
    await cancellation.check();
    if (dependencies.afterTimelineWrite) await dependencies.afterTimelineWrite({ projectPath: plan.internal.project.projectPath, mirrorCount: plan.internal.snapshot.timelineFiles.length });
    const metadataRegistration = await (dependencies.registerMedia || registerVoiceSyncMedia)(plan.internal.project.projectPath, stagedAudio, {
      durationUs: audio.durationUs,
      timelineDurationUs: built.data.duration,
      byteCount: audio.sizeBytes,
    });
    const metadataAudit = auditVoiceSyncMetadata(await JSON.parse(await readFile(path.join(plan.internal.project.projectPath, "draft_meta_info.json"), "utf8")), {
      audioPath: stagedAudio, durationUs: audio.durationUs, timelineDurationUs: built.data.duration,
    });
    if (!metadataRegistration.rootUpdated || !metadataAudit.ok) throw new Error(`L’audit des métadonnées CapCut a échoué : ${JSON.stringify({ ...metadataAudit.checks, rootUpdated: metadataRegistration.rootUpdated })}.`);
    await cancellation.check();
    const persisted = await Promise.all(plan.internal.snapshot.timelineFiles.map(async (file) => {
      const bytes = await readFile(file.path);
      const data = JSON.parse(bytes.toString("utf8"));
      const audit = auditVoiceSyncTimeline(data, {
        cues: plan.internal.files.cues, audioPath: stagedAudio, offsetUs: plan.internal.request.offsetUs, audioDurationUs: audio.durationUs, trackNames,
      });
      if (!audit.ok) throw new Error(`${path.basename(file.path)} ne passe pas l’audit de miroir : ${JSON.stringify(audit.checks)}.`);
      return { path: file.path, sha256: sha256(bytes), audit };
    }));
    const mirrorCanonical = stableStringify(JSON.parse(await readFile(persisted[0].path, "utf8")));
    for (const file of persisted.slice(1)) if (stableStringify(JSON.parse(await readFile(file.path, "utf8"))) !== mirrorCanonical) throw new Error("Les miroirs CapCut divergent après l’écriture.");
    await cancellation.check();
    const report = {
      format: "track-content-capcut-voice-sync-result-v1",
      schemaVersion: 1,
      status: "completed",
      projectId: plan.internal.request.project_id,
      draftId: plan.internal.request.draft_id,
      projectTitle: plan.internal.request.project_title,
      expectedRevision: plan.internal.request.expected_revision,
      operationId: plan.internal.request.operation_id,
      fingerprint: plan.fingerprint,
      requestFingerprint: plan.internal.requestFingerprint,
      safeCopy: false,
      changedCurrentDraft: true,
      preservedExistingTracks: true,
      cueCount: plan.internal.files.cues.length,
      textTrackName: trackNames.text,
      audioTrackName: trackNames.audio,
      audio: { path: stagedAudio, sha256: audio.sha256, sizeBytes: audio.sizeBytes, durationSeconds: Number((audio.durationUs / 1_000_000).toFixed(3)) },
      backup: { path: backup.path, manifestSha256: backup.manifestSha256, fileCount: backup.manifest.files.length },
      sourceFingerprint: plan.internal.snapshot.fingerprint,
      timelineMirrors: persisted.map(({ path: filePath, sha256: hash }) => ({ path: filePath, sha256: hash })),
      timelineAudit: { ok: true, count: persisted.length, checks: persisted[0].audit.checks },
      metadataAudit,
      startedAt,
      completedAt: new Date().toISOString(),
    };
    resultDirectory = await safeDirectory(plan.internal.root, ["artifacts", "voice", sha256(Buffer.from(plan.internal.request.project_id, "utf8")).slice(0, 24), `capcut-sync-${plan.internal.request.operation_id}`], { create: true });
    const reportFilePath = path.join(resultDirectory, "rapport.json");
    const reportBytes = Buffer.from(`${JSON.stringify(report, null, 2)}\n`, "utf8");
    const reportHandle = await open(reportFilePath, "wx");
    try { await reportHandle.writeFile(reportBytes); await reportHandle.sync(); }
    finally { await reportHandle.close(); }
    await cancellation.check();
    const receipt = {
      ...report,
      artifacts: [{ storageRef: reportFilePath, name: "Rapport de synchronisation voix CapCut", kind: "report", mimeType: "application/json", sizeBytes: reportBytes.length, sha256: sha256(reportBytes), metadata: { requestId: plan.internal.files.requestId, operationId: plan.internal.request.operation_id, draftId: plan.internal.request.draft_id } }],
    };
    const receiptDirectory = await safeDirectory(plan.internal.root, ["voice-sync", "receipts", sha256(Buffer.from(plan.internal.request.project_id, "utf8")).slice(0, 24)], { create: true });
    savedReceiptPath = path.join(receiptDirectory, `${plan.internal.request.operation_id}.json`);
    await cancellation.check();
    const receiptHandle = await open(savedReceiptPath, "wx");
    try { await receiptHandle.writeFile(Buffer.from(`${JSON.stringify(receipt, null, 2)}\n`, "utf8")); await receiptHandle.sync(); }
    finally { await receiptHandle.close(); }
    return receipt;
  } catch (error) {
    let rollback;
    try {
      if (savedReceiptPath) await rm(savedReceiptPath, { force: true });
      if (resultDirectory) await rm(resultDirectory, { recursive: true, force: true });
      if (timelineWriteStarted) rollback = await restoreSnapshot(backup);
      if (mediaDirectory) await rm(mediaDirectory, { recursive: true, force: true });
    } catch (restoreError) {
      throw new Error(`Synchronisation échouée : ${error.message} La restauration automatique a aussi échoué : ${restoreError.message}. Sauvegarde conservée : ${backup.path}`);
    }
    const suffix = rollback?.verified ? ` Les fichiers CapCut ont été restaurés depuis ${backup.path}.` : ` Sauvegarde conservée : ${backup.path}.`;
    throw new Error(`Synchronisation échouée : ${error.message}.${suffix}`);
  } finally {
    cancellation.stop();
  }
}

async function readRequest(requestPath, expectedSha256, expectedProjectId = "") {
  if (typeof expectedSha256 !== "string" || !/^[a-f0-9]{64}$/i.test(expectedSha256)) throw new Error("requestSha256 doit être une empreinte SHA-256 valide.");
  const root = dataRoot();
  const requestDirectory = await realpath(path.join(root, "agent-inputs"));
  const resolved = path.resolve(requestPath);
  const info = await lstat(resolved).catch(() => null);
  if (!info?.isFile() || info.isSymbolicLink() || info.size <= 0 || info.size > MAX_REQUEST_BYTES) throw new Error("La demande doit être un fichier JSON Desktop ordinaire de 256 Kio au plus.");
  const canonical = await realpath(resolved);
  if (!canonical.startsWith(requestDirectory + path.sep)) throw new Error("La demande doit rester sous Desktop/agent-inputs.");
  const bytes = await readFile(canonical);
  if (sha256(bytes).toLowerCase() !== expectedSha256.toLowerCase()) throw new Error("La demande de synchronisation a changé depuis sa confirmation.");
  return normalizeDesktopVoiceSyncRequest(JSON.parse(bytes.toString("utf8")), expectedProjectId);
}

export async function runCli(argv = process.argv.slice(2)) {
  const action = argv[0] === "--action" ? argv[1] : "";
  const expectedFingerprintIndex = argv.indexOf("--preflight-fingerprint");
  const requestIndex = argv.indexOf("--request");
  const hashIndex = argv.indexOf("--sha256");
  if (!new Set(["preflight", "apply"]).has(action) || requestIndex < 0 || hashIndex < 0 || requestIndex + 1 >= argv.length || hashIndex + 1 >= argv.length) {
    throw new Error("Usage : capcut-voice-sync-native-service.mjs --action <preflight|apply> --request <Desktop JSON> --sha256 <empreinte> [--preflight-fingerprint <empreinte>]");
  }
  if (action === "apply" && expectedFingerprintIndex < 0) throw new Error("L’écriture exige l’empreinte du précontrôle Desktop confirmé.");
  const projectId = process.env.TRACK_AGENT_ARTIFACT_PROJECT_ID || "";
  const request = await readRequest(argv[requestIndex + 1], argv[hashIndex + 1], projectId);
  const plan = await buildDesktopVoiceSyncPlan(request, { expectedProjectId: projectId });
  if (action === "preflight") { console.log(JSON.stringify(plan)); return; }
  const receipt = await applyDesktopVoiceSync(request, argv[expectedFingerprintIndex + 1]);
  console.log(JSON.stringify(receipt));
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  runCli().catch((error) => {
    console.error(error instanceof Error ? error.message : String(error));
    process.exitCode = 1;
  });
}
