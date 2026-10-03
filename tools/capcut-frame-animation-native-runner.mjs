import { mkdir, readFile, readdir, realpath, stat, lstat, statfs, writeFile, rename } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { createHash, randomUUID } from "node:crypto";
import { spawnSync } from "node:child_process";
import { DatabaseSync } from "node:sqlite";
import ffmpegStatic from "ffmpeg-static";
import { parseFfmpegFilterNames } from "./ffmpeg-capabilities.mjs";
import { getResourceSchedulerStatus } from "./resource-scheduler.mjs";
import { capcutRunning } from "./capcut-control-service.mjs";
import {
  createFrameAnimationRender,
  createFrameAnimationSession,
  getFrameAnimationRender,
  getFrameAnimationSession,
  hydrateFrameAnimationJobs,
  insertFrameAnimationRender,
  commitFrameAnimationInsert,
  inspectFrameAnimationProject,
  normalizeFrameAnimationTemplate,
  readFrameAnimationFrame,
  readFrameAnimationOutput,
  rollbackFrameAnimationInsert,
} from "./capcut-frame-animation-service.mjs";

const MAX_WAIT_MS = 30 * 60 * 1000;
const RENDER_MEMORY_MIB = 2048;
const RENDER_CPU_THREADS = 2;
const sleep = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds));
const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");

export function parseArgs(argv) {
  const allowed = new Set([
    "action", "project-id", "draft-id", "project-title", "media-ids", "mode", "capture-density",
    "capture-count", "duration", "audio", "template-json", "session-id", "render-id", "output-title",
    "insert-at", "insert-time", "target-action",
  ]);
  const values = {};
  for (let index = 0; index < argv.length; index += 2) {
    const flag = argv[index];
    const value = argv[index + 1];
    if (!flag?.startsWith("--") || !allowed.has(flag.slice(2)) || value === undefined || value.startsWith("--")) {
      throw new Error("Options refusées : utilisez uniquement les options déclarées pour frame-animation.");
    }
    const key = flag.slice(2);
    if (Object.hasOwn(values, key)) throw new Error(`Option répétée : ${flag}.`);
    values[key] = value;
  }
  if (!["inspect", "preflight", "capture", "render", "insert"].includes(values.action)) {
    throw new Error("action doit être inspect, preflight, capture, render ou insert.");
  }
  for (const key of ["project-id", "draft-id", "project-title"]) {
    if (!String(values[key] || "").trim()) throw new Error(`${key} est obligatoire.`);
  }
  if (values["project-id"].length > 150 || values["draft-id"].length > 200 || values["project-title"].length > 160) {
    throw new Error("Le contexte du projet dépasse une limite autorisée.");
  }
  values["media-ids"] ||= "[]";
  values.mode ||= "single";
  values["capture-density"] ||= "auto";
  values["capture-count"] ||= "30";
  values.duration ||= "5";
  values.audio ||= "false";
  values["template-json"] ||= "{}";
  values["insert-at"] ||= "end";
  values["insert-time"] ||= "0";
  values["target-action"] ||= "capture";
  if (!new Set(["single", "multi", "batch"]).has(values.mode)) throw new Error("mode doit être single, multi ou batch.");
  if (!new Set(["auto", "manual"]).has(values["capture-density"])) throw new Error("capture-density doit être auto ou manual.");
  if (!Number.isInteger(Number(values["capture-count"])) || Number(values["capture-count"]) < 30 || Number(values["capture-count"]) > 150) throw new Error("capture-count doit être un entier de 30 à 150.");
  if (!Number.isInteger(Number(values.duration)) || Number(values.duration) < 1 || Number(values.duration) > 5) throw new Error("duration doit être un entier de 1 à 5 secondes.");
  if (!new Set(["true", "false"]).has(values.audio)) throw new Error("audio doit être true ou false.");
  if (!new Set(["end", "manual"]).has(values["insert-at"])) throw new Error("insert-at doit être end ou manual.");
  if (!new Set(["capture", "render", "insert"]).has(values["target-action"])) throw new Error("target-action doit être capture, render ou insert.");
  if (!Number.isFinite(Number(values["insert-time"])) || Number(values["insert-time"]) < 0) throw new Error("insert-time doit être un nombre positif ou nul.");
  let template;
  try { template = JSON.parse(values["template-json"]); } catch { throw new Error("template-json doit être un objet JSON valide."); }
  if (!template || Array.isArray(template) || typeof template !== "object") throw new Error("template-json doit être un objet JSON.");
  values.template = normalizeFrameAnimationTemplate(template);
  return values;
}

export function parseMediaIds(raw) {
  let values;
  try { values = JSON.parse(raw); } catch { throw new Error("media-ids doit être un tableau JSON d’identifiants CapCut."); }
  if (!Array.isArray(values) || values.length > 500 || values.some((value) => typeof value !== "string" || !value.trim() || value.length > 200)) {
    throw new Error("media-ids doit contenir au plus 500 identifiants texte valides.");
  }
  const result = [...new Set(values.map((value) => value.trim()))];
  if (result.length !== values.length) throw new Error("media-ids contient des identifiants en double.");
  return result;
}

export async function estimateCapcutProjectBytes(projectPath) {
  const root = path.resolve(String(projectPath || ""));
  const rootInfo = await stat(root);
  if (!rootInfo.isDirectory()) throw new Error("Le dossier du brouillon CapCut n’est pas accessible.");
  let bytes = 0;
  async function visit(directory) {
    const entries = await readdir(directory, { withFileTypes: true });
    for (const entry of entries) {
      if (entry.name.toLocaleLowerCase("en-US") === ".locked") continue;
      const entryPath = path.join(directory, entry.name);
      if (entry.isDirectory()) await visit(entryPath);
      else if (entry.isFile()) bytes += (await lstat(entryPath)).size;
      else if (entry.isSymbolicLink()) bytes += (await lstat(entryPath)).size;
    }
  }
  await visit(root);
  return bytes;
}

export function desktopDataRoot(env = process.env) {
  const localAppData = String(env.LOCALAPPDATA || "").trim();
  const expected = localAppData ? path.resolve(localAppData, "TrackContent", "Desktop") : "";
  const configured = String(env.TRACK_CONTENT_DESKTOP_DATA_DIR || "").trim();
  if (!configured || !path.isAbsolute(configured)) throw new Error("TRACK_CONTENT_DESKTOP_DATA_DIR doit désigner les données locales Desktop.");
  const resolved = path.resolve(configured);
  if (expected && path.normalize(resolved).toLowerCase() !== path.normalize(expected).toLowerCase()) {
    throw new Error(`Le stockage Desktop configuré doit correspondre à ${expected}.`);
  }
  return resolved;
}

export function verifyNativeProjectLink({ dataRoot, projectId, draftId, projectTitle, ownerProjectId = "" }) {
  if (ownerProjectId && ownerProjectId !== projectId) throw new Error("projectId reçu du registre et projectId de la demande ne correspondent pas.");
  const database = new DatabaseSync(path.join(dataRoot, "track-content.db"), { readOnly: true });
  try {
    const row = database.prepare(`
      SELECT p.project_id, p.title, l.draft_id, l.studio_title, l.capcut_title
      FROM projects p JOIN capcut_links l ON l.project_id=p.project_id
      WHERE p.project_id=? AND p.archived_at_ms IS NULL
    `).get(projectId);
    if (!row) throw new Error(`Le projet natif ${projectId} n’existe pas, est archivé ou ne possède pas de liaison CapCut.`);
    if (row.draft_id !== draftId) throw new Error("draftId refusé : il ne correspond pas à la liaison unique du projet actif.");
    if (row.title !== projectTitle || row.studio_title !== projectTitle || row.capcut_title !== projectTitle) {
      throw new Error("L’animation exige le titre Studio et le titre CapCut strictement identiques au contexte natif.");
    }
    return { projectId: row.project_id, draftId: row.draft_id, title: row.title };
  } finally { database.close(); }
}

function ffmpegPath(env) {
  return String(env.TRACK_CONTENT_DESKTOP_FFMPEG_PATH || env.FFMPEG_BIN || "").trim() || ffmpegStatic || "ffmpeg";
}

function inspectFfmpeg(env, template, audio) {
  const executable = ffmpegPath(env);
  const version = spawnSync(executable, ["-hide_banner", "-version"], { encoding: "utf8", windowsHide: true, timeout: 10000 });
  if (version.error || version.status !== 0) return { ready: false, executable, reason: `FFmpeg (${executable}) ne répond pas à -version : ${version.error?.message || version.stderr || "échec de commande"}` };
  const filterResult = spawnSync(executable, ["-hide_banner", "-filters"], { encoding: "utf8", windowsHide: true, timeout: 10000 });
  if (filterResult.error || filterResult.status !== 0) return { ready: false, executable, reason: `FFmpeg (${executable}) ne répond pas à -filters : ${filterResult.error?.message || filterResult.stderr || "échec de commande"}` };
  const encoderResult = spawnSync(executable, ["-hide_banner", "-encoders"], { encoding: "utf8", windowsHide: true, timeout: 10000 });
  if (encoderResult.error || encoderResult.status !== 0) return { ready: false, executable, reason: `FFmpeg (${executable}) ne répond pas à -encoders : ${encoderResult.error?.message || encoderResult.stderr || "échec de commande"}` };
  const filtersText = `${filterResult.stdout || ""}\n${filterResult.stderr || ""}`;
  const encodersText = `${encoderResult.stdout || ""}\n${encoderResult.stderr || ""}`;
  const filters = parseFfmpegFilterNames(filtersText);
  const required = new Set(["fps"]);
  if (["filmstrip", "cards", "photo-montage"].includes(template.layout)) required.add("drawbox");
  if (["filmstrip", "photo-montage"].includes(template.layout)) required.add("hue");
  if (template.layout === "collage") { required.add("colorlevels"); required.add("drawgrid"); }
  if (template.layout === "grid") required.add("drawgrid");
  if (template.transition === "flash") required.add("fade");
  if (template.transition === "crossfade") required.add("tmix");
  if (template.transition === "slide") required.add("tblend");
  if (template.motion === "zoom-in" || template.motion === "zoom-out" || template.motion === "pan") required.add("zoompan");
  else { required.add("scale"); required.add("pad"); }
  const missingFilters = [...required].filter((filter) => !filters.has(filter));
  const videoEncoder = /\blibx264\b/.test(encodersText) ? "libx264" : /\blibopenh264\b/.test(encodersText) ? "libopenh264" : /\bmpeg4\b/.test(encodersText) ? "mpeg4" : /\bh264_mf\b/.test(encodersText) ? "h264_mf" : "";
  const audioEncoder = !audio || /\baac\b/.test(encodersText);
  return {
    ready: !missingFilters.length && Boolean(videoEncoder) && audioEncoder,
    executable,
    version: `${version.stdout || version.stderr}`.split(/\r?\n/u)[0].trim(),
    videoEncoder,
    audioEncoder,
    filters: [...required],
    missingFilters,
    reason: missingFilters.length ? `Filtres FFmpeg manquants (${executable}) : ${missingFilters.join(", ")}.`
      : !videoEncoder ? `Aucun encodeur vidéo compatible dans ${executable} (libx264, libopenh264, mpeg4, h264_mf).`
        : !audioEncoder ? `Encodeur AAC absent dans ${executable} alors que l’audio est activé.` : "",
  };
}

async function stableArtifact(dataRoot, filePath, kind, name, mimeType, metadata = {}) {
  const root = await realpath(dataRoot);
  const resolved = await realpath(filePath);
  const relative = path.relative(root, resolved);
  if (!relative || relative.startsWith("..") || path.isAbsolute(relative)) throw new Error("Une sortie n’est pas située dans les données Desktop autorisées.");
  const info = await stat(resolved);
  if (!info.isFile() || info.size <= 0) throw new Error(`La sortie ${name} est vide ou inaccessible.`);
  const bytes = await readFile(resolved);
  if (kind === "video" && (bytes.length < 12 || bytes.subarray(4, 8).toString("ascii") !== "ftyp")) throw new Error(`La sortie ${name} ne possède pas de signature MP4 valide.`);
  if (kind === "image" && (bytes.length < 4 || bytes[0] !== 0xff || bytes[1] !== 0xd8 || bytes.at(-2) !== 0xff || bytes.at(-1) !== 0xd9)) throw new Error(`La capture ${name} n’est pas un JPEG complet.`);
  return { kind, name, mimeType, storageRef: resolved, sha256: sha256(bytes), sizeBytes: bytes.length, metadata };
}

async function saveJsonArtifact(dataRoot, projectId, directoryName, name, value, metadata = {}) {
  const safeProject = projectId.replace(/[^a-zA-Z0-9._-]/gu, "_");
  const directory = path.join(dataRoot, "artifacts", directoryName, safeProject);
  await mkdir(directory, { recursive: true });
  const destination = path.join(directory, `${directoryName}-${randomUUID()}.json`);
  const temporary = `${destination}.${randomUUID()}.pending`;
  await writeFile(temporary, `${JSON.stringify(value, null, 2)}\n`, { flag: "wx" });
  await rename(temporary, destination);
  return stableArtifact(dataRoot, destination, "report", name, "application/json", metadata);
}

function publicReport(report) {
  return {
    ...report,
    media: (report.media || []).map((media) => {
      const publicMedia = { ...media };
      delete publicMedia.path;
      return publicMedia;
    }),
  };
}

function parseTemplateInput(args) {
  return args.template;
}

async function resourcePreflight(action, dataRoot, env) {
  const required = action === "insert"
    ? { memoryMiB: 768, cpuThreads: 1, locks: ["capcut-write"] }
    : { memoryMiB: RENDER_MEMORY_MIB, cpuThreads: RENDER_CPU_THREADS, locks: ["heavy-render"] };
  const inherited = (() => { try { return JSON.parse(env.TRACK_CONTENT_RESOURCE_LEASE || "null"); } catch { return null; } })();
  let scheduler = null;
  const blockers = [];
  if (["capture", "render", "insert"].includes(action)) {
    if (inherited?.id && inherited?.resources) {
      const locks = new Set(inherited.resources.locks || []);
      if (inherited.resources.memoryMiB < required.memoryMiB || inherited.resources.cpuThreads < required.cpuThreads || !required.locks.every((lock) => locks.has(lock))) {
        blockers.push("Le bail partagé du lanceur est inférieur aux ressources requises par FFmpeg.");
      }
    } else {
      scheduler = await getResourceSchedulerStatus();
      const totalMemory = scheduler.limits.totalMemoryMiB - scheduler.limits.minimumFreeMemoryMiB;
      const reservedMemory = scheduler.active.reduce((sum, item) => sum + Number(item.resources?.memoryMiB || 0), 0);
      const reservedCpu = scheduler.active.reduce((sum, item) => sum + Number(item.resources?.cpuThreads || 0), 0);
      const locks = new Set(scheduler.active.flatMap((item) => item.resources?.locks || []));
      if (reservedMemory + required.memoryMiB > totalMemory || scheduler.availableMemoryMiB < scheduler.limits.minimumFreeMemoryMiB + required.memoryMiB) blockers.push("La réserve RAM système empêche d’admettre ce job FFmpeg.");
      if (reservedCpu + required.cpuThreads > scheduler.limits.cpuThreads) blockers.push("Le plafond CPU partagé empêche d’admettre ce job FFmpeg.");
      if (required.locks.some((lock) => locks.has(lock))) blockers.push("Un autre rendu détient le verrou heavy-render.");
    }
  }
  let freeBytes = null;
  try { const disk = await statfs(dataRoot); freeBytes = Number(disk.bavail) * Number(disk.bsize); }
  catch (error) { blockers.push(`Espace disque Desktop non vérifiable : ${error.message}`); }
  const returnValue = { status: blockers.length ? "blocked" : "ready", action, requiredResources: required, scheduler, freeBytes, blockers };
  return returnValue;
}

async function insertDestinationPreflight(dataRoot, report, render) {
  const blockers = [];
  const outputArtifacts = [];
  let backupBytes = 0;
  let outputBytes = 0;
  let freeBytes = null;
  let desktopFreeBytes = null;
  const destinationPath = String(report.projectPath || "");
  if (!destinationPath) blockers.push("Le dossier du brouillon CapCut n’est pas fourni par l’inspection.");
  else {
    try {
      const timelinePaths = [];
      for (const name of ["draft_content.json", "template-2.tmp", "draft_info.json", "draft_meta_info.json"]) {
        const candidate = path.join(destinationPath, name);
        try { backupBytes += (await stat(candidate)).size; timelinePaths.push(candidate); } catch (error) { if (error?.code !== "ENOENT") throw error; }
      }
      const nested = path.join(destinationPath, "Timelines");
      for (const entry of await readdir(nested, { withFileTypes: true }).catch((error) => error?.code === "ENOENT" ? [] : Promise.reject(error))) {
        if (!entry.isDirectory()) continue;
        for (const name of ["draft_content.json", "template-2.tmp", "draft_info.json"]) {
          const candidate = path.join(nested, entry.name, name);
          try { backupBytes += (await stat(candidate)).size; timelinePaths.push(candidate); } catch (error) { if (error?.code !== "ENOENT") throw error; }
        }
      }
      if (!timelinePaths.some((file) => path.basename(file) !== "draft_meta_info.json")) blockers.push("Les timelines CapCut à sauvegarder sont introuvables.");
      const disk = await statfs(destinationPath);
      freeBytes = Number(disk.bavail) * Number(disk.bsize);
    } catch (error) { blockers.push(`Destination CapCut non vérifiable : ${error.message}`); }
  }
  try { const disk = await statfs(dataRoot); desktopFreeBytes = Number(disk.bavail) * Number(disk.bsize); }
  catch (error) { blockers.push(`Espace Desktop pour la sauvegarde non vérifiable : ${error.message}`); }
  for (const output of render?.outputs || []) {
    try {
      const stored = await readFrameAnimationOutput(render.renderId, output.fileName);
      if (!stored) throw new Error(`MP4 absent : ${output.fileName}`);
      const artifact = await stableArtifact(dataRoot, stored.filePath, "video", output.fileName, "video/mp4", {
        renderId: render.renderId, mediaId: output.mediaId, duration: output.duration,
      });
      outputBytes += artifact.sizeBytes;
      outputArtifacts.push(artifact);
    } catch (error) { blockers.push(`Sortie à copier invalide : ${error.message}`); }
  }
  if (!outputArtifacts.length) blockers.push("Aucun MP4 vérifié n’est disponible pour la copie CapCut.");
  const requiredCapcutBytes = outputBytes + 16 * 1024 * 1024;
  const requiredDesktopBytes = backupBytes + 16 * 1024 * 1024;
  if (freeBytes !== null && freeBytes < requiredCapcutBytes) {
    blockers.push(`Espace insuffisant sur le volume CapCut : ${Math.ceil(requiredCapcutBytes / 1048576)} Mio requis pour les nouveaux médias, ${Math.floor(freeBytes / 1048576)} Mio disponibles.`);
  }
  if (desktopFreeBytes !== null && desktopFreeBytes < requiredDesktopBytes) blockers.push(`Espace Desktop insuffisant pour la sauvegarde transactionnelle : ${Math.ceil(requiredDesktopBytes / 1048576)} Mio requis, ${Math.floor(desktopFreeBytes / 1048576)} Mio disponibles.`);
  return { status: blockers.length ? "blocked" : "ready", destinationPath, backupBytes, renderOutputBytes: outputBytes, requiredCapcutBytes, requiredDesktopBytes, freeBytes, desktopFreeBytes, outputArtifacts, blockers };
}

function validateSelection(report, args, mediaIds, targetAction) {
  const blockers = [];
  if (["capture", "preflight"].includes(targetAction) && !mediaIds.length) blockers.push("Sélectionne explicitement au moins une vidéo visible.");
  const selected = report.media.filter((item) => mediaIds.includes(item.mediaId));
  if (selected.length !== mediaIds.length) blockers.push("Un ou plusieurs mediaIds ne figurent pas dans le brouillon CapCut actif.");
  if (args.mode === "single" && selected.length > 1) blockers.push("Le mode Une vidéo exige exactement une source.");
  for (const media of selected) {
    if (media.blockers?.length) blockers.push(`${media.name} : ${media.blockers.join(" ")}`);
    if (!media.available || !media.readable) blockers.push(`${media.name} est absent ou non décodable.`);
  }
  const totalDuration = selected.reduce((sum, media) => sum + (media.occurrences || []).filter((occurrence) => occurrence.visible && occurrence.targetDuration > 0).reduce((subtotal, occurrence) => subtotal + Number(occurrence.targetDuration || 0), 0), 0);
  const captures = args["capture-density"] === "manual" ? Number(args["capture-count"]) : Math.min(150, Math.max(30, Math.ceil(totalDuration * 2)));
  const groupCount = args.mode === "batch" ? selected.length : 1;
  return { selected, totalDuration, capturesPerGroup: captures, totalCaptures: captures * groupCount, blockers };
}

async function waitForJob(getJob, id, label) {
  const startedAt = Date.now();
  let current = getJob(id);
  while (current && ["capturing", "rendering"].includes(current.status)) {
    if (Date.now() - startedAt > MAX_WAIT_MS) throw new Error(`${label} a dépassé 30 minutes; le reçu de reprise reste dans le dossier Jobs Desktop.`);
    await sleep(500);
    current = getJob(id);
  }
  if (!current) throw new Error(`${label} introuvable après création; relance l’inspection des sessions enregistrées.`);
  return current;
}

async function collectSessionArtifacts(dataRoot, context, session) {
  const artifacts = [];
  for (const capture of session.captures || []) {
    const stored = await readFrameAnimationFrame(session.sessionId, capture.frameId);
    if (!stored) continue;
    artifacts.push(await stableArtifact(dataRoot, stored.filePath, "image", capture.fileName, "image/jpeg", {
      sessionId: session.sessionId, frameId: capture.frameId, index: capture.index, timestamp: capture.timestamp,
      sourceTimestamp: capture.sourceTimestamp, mediaId: capture.mediaId,
    }));
  }
  const sessionReport = {
    schemaVersion: 1, toolId: "frame-animation", projectId: context.projectId, draftId: context.draftId,
    status: session.status, error: session.error, session: {
      ...session,
      captures: (session.captures || []).map((capture) => {
        const publicCapture = { ...capture };
        delete publicCapture.url;
        return publicCapture;
      }),
    },
  };
  artifacts.push(await saveJsonArtifact(dataRoot, context.projectId, "frame-animation", `Session ${session.sessionId}`, sessionReport, { sessionId: session.sessionId, phase: "capture" }));
  return artifacts;
}

export async function runFrameAnimation(argv, env = process.env) {
  const args = parseArgs(argv);
  const dataRoot = desktopDataRoot(env);
  const mediaIds = parseMediaIds(args["media-ids"]);
  const context = verifyNativeProjectLink({
    dataRoot, projectId: args["project-id"], draftId: args["draft-id"], projectTitle: args["project-title"],
    ownerProjectId: env.TRACK_AGENT_ARTIFACT_PROJECT_ID || "",
  });
  const report = await inspectFrameAnimationProject(context.draftId);
  if (report.draftId !== context.draftId || report.name !== context.title) throw new Error("Le brouillon CapCut ne correspond plus à son draftId et à son titre Desktop liés.");

  if (args.action === "inspect") {
    const result = { format: "track-content-frame-animation-inspect", schemaVersion: 1, projectId: context.projectId, report: publicReport(report) };
    result.artifacts = [await saveJsonArtifact(dataRoot, context.projectId, "frame-animation", `Inspection · ${context.title}`, result, { phase: "inspect", draftId: context.draftId })];
    return result;
  }

  const targetAction = args.action === "preflight" ? args["target-action"] : args.action;
  if (["render", "insert"].includes(targetAction)) await hydrateFrameAnimationJobs();
  const requestedSession = ["render", "preflight"].includes(args.action) && targetAction === "render" && args["session-id"]
    ? getFrameAnimationSession(args["session-id"]) : null;
  const requestedRender = ["insert", "preflight"].includes(args.action) && targetAction === "insert" && args["render-id"]
    ? getFrameAnimationRender(args["render-id"]) : null;

  if (args.action === "preflight" || args.action === "capture" || args.action === "render" || args.action === "insert") {
    const selection = validateSelection(report, args, mediaIds, targetAction === "render" || targetAction === "insert" ? "render" : "capture");
    const audioRequired = requestedSession?.audio === true || args.audio === "true";
    const ffmpeg = ["capture", "render"].includes(targetAction)
      ? inspectFfmpeg(env, parseTemplateInput(args), audioRequired)
      : { ready: true, version: "non requis pour cette action", videoEncoder: "", audioEncoder: true, filters: [], missingFilters: [], reason: "" };
    const blockers = [...selection.blockers];
    if (["capture", "render"].includes(targetAction) && !ffmpeg.ready) blockers.push(ffmpeg.reason);
    if (targetAction === "render" && (!requestedSession || requestedSession.draftId !== context.draftId || requestedSession.status !== "ready")) {
      blockers.push("Choisis une session de captures prête et liée au brouillon actif.");
    }
    if (targetAction === "insert" && (!requestedRender || requestedRender.status !== "completed")) {
      blockers.push("Choisis un rendu terminé avant l’ajout au brouillon lié.");
    }
    if (targetAction === "insert" && capcutRunning().open) blockers.push("Ferme CapCut avant d’ajouter une piste au brouillon lié.");
    const resources = await resourcePreflight(targetAction, dataRoot, env);
    blockers.push(...resources.blockers);
    let destinationDisk = null;
    if (targetAction === "insert" && requestedRender?.status === "completed") {
      destinationDisk = await insertDestinationPreflight(dataRoot, report, requestedRender);
      blockers.push(...destinationDisk.blockers);
    }
    if (targetAction === "capture" || targetAction === "render") {
      const groups = targetAction === "render" && requestedSession?.mode === "batch"
        ? Math.max(1, new Set(requestedSession.mediaIds || []).size) : 1;
      const captureBytes = targetAction === "capture" ? selection.totalCaptures * 1024 * 1024 : 0;
      const renderBytes = targetAction === "render" && requestedSession
        ? groups * Number(requestedSession.duration || args.duration) * 2 * 1024 * 1024 : Number(args.duration) * 8 * 1024 * 1024;
      const estimatedBytes = Math.max(64 * 1024 * 1024, captureBytes + renderBytes);
      if (resources.freeBytes !== null && resources.freeBytes < estimatedBytes) blockers.push(`Espace insuffisant : environ ${Math.ceil(estimatedBytes / 1048576)} Mio requis, ${Math.floor(resources.freeBytes / 1048576)} Mio disponibles.`);
    }
    if (args["insert-at"] === "manual" && Number(args["insert-time"]) > Number(report.duration || 0)) blockers.push("La position d’insertion dépasse la durée du montage source.");
    if (args.action === "preflight") {
      const result = {
        format: "track-content-frame-animation-preflight", schemaVersion: 1, status: blockers.length ? "blocked" : "ready",
        action: targetAction, projectId: context.projectId, draftId: context.draftId, projectTitle: context.title,
        selectedMedia: selection.selected.map(({ mediaId, name, duration, occurrenceCount }) => ({ mediaId, name, duration, occurrenceCount })),
        totalDuration: selection.totalDuration, capturesPerGroup: selection.capturesPerGroup, totalCaptures: selection.totalCaptures,
        outputDuration: Number(args.duration), mode: args.mode, density: args["capture-density"], audio: args.audio === "true",
        template: args.template, ffmpeg, resources, destinationDisk, blockers,
      };
      result.artifacts = [await saveJsonArtifact(dataRoot, context.projectId, "frame-animation", `Précontrôle · ${context.title}`, result, { phase: "preflight", action: targetAction })];
      return result;
    }
    if (blockers.length) throw new Error(`Précontrôle bloqué : ${blockers.join("; ")}`);
  }

  if (args.action === "capture") {
    const session = await createFrameAnimationSession({
      draftId: context.draftId, mediaIds, mode: args.mode, captureDensity: args["capture-density"],
      captureCount: Number(args["capture-count"]), duration: Number(args.duration), audio: args.audio === "true", template: args.template,
    });
    const completed = await waitForJob(getFrameAnimationSession, session.sessionId, "La capture");
    const artifacts = await collectSessionArtifacts(dataRoot, context, completed);
    const result = {
      format: "track-content-frame-animation-session", schemaVersion: 1, projectId: context.projectId, draftId: context.draftId,
      status: completed.status, sessionId: completed.sessionId, progress: completed.progress, captureCount: completed.captureCount,
      captures: completed.captures, error: completed.error, artifacts,
    };
    if (completed.status !== "ready") result.error ||= "La session de captures est en échec.";
    return result;
  }

  if (args.action === "render") {
    const session = requestedSession;
    if (!session || session.draftId !== context.draftId) throw new Error("La session demandée n’existe pas ou concerne un autre brouillon CapCut.");
    if (session.status !== "ready") throw new Error("La session n’est pas prête. Relance la capture après avoir consulté son état.");
    const render = await createFrameAnimationRender(session.sessionId, { outputTitle: args["output-title"] || context.title, template: args.template });
    const completed = await waitForJob(getFrameAnimationRender, render.renderId, "Le rendu MP4");
    if (completed.status !== "completed") {
      return { format: "track-content-frame-animation-render", schemaVersion: 1, projectId: context.projectId, draftId: context.draftId, status: "failed", sessionId: session.sessionId, renderId: completed.renderId, progress: completed.progress, error: completed.error, outputs: [], artifacts: [] };
    }
    const artifacts = [];
    for (const output of completed.outputs || []) {
      const stored = await readFrameAnimationOutput(completed.renderId, output.fileName);
      if (!stored) throw new Error(`Le MP4 ${output.fileName} est déclaré terminé mais le fichier est absent.`);
      artifacts.push(await stableArtifact(dataRoot, stored.filePath, "video", output.fileName, "video/mp4", {
        sessionId: session.sessionId, renderId: completed.renderId, mediaId: output.mediaId, duration: output.duration,
      }));
    }
    if (!artifacts.length) throw new Error("Le rendu est terminé sans déclarer de MP4.");
    const result = {
      format: "track-content-frame-animation-render", schemaVersion: 1, projectId: context.projectId, draftId: context.draftId,
      status: "completed", sessionId: session.sessionId, renderId: completed.renderId, progress: completed.progress,
      outputTitle: completed.outputTitle, duration: completed.duration, outputs: completed.outputs, template: args.template, artifacts,
    };
    artifacts.push(await saveJsonArtifact(dataRoot, context.projectId, "frame-animation", `Rendu · ${completed.outputTitle}`, result, { phase: "render", renderId: completed.renderId }));
    return result;
  }

  if (args.action === "insert") {
    const render = requestedRender;
    if (!render || render.status !== "completed") throw new Error("Le rendu MP4 doit être terminé et vérifié avant l’insertion.");
    const session = getFrameAnimationSession(render.sessionId);
    if (!session || session.draftId !== context.draftId) throw new Error("Le rendu ne provient pas du brouillon CapCut lié au projet Desktop actif.");
    const outputTitle = String(args["output-title"] || "Animation des captures");
    if (!outputTitle.trim() || outputTitle !== outputTitle.trim()) throw new Error("Le nom de la piste CapCut doit être explicite sans espace ajouté.");
    let result = null;
    try {
      result = await insertFrameAnimationRender(render.renderId, {
        outputTitle,
        projectTitle: context.title,
        dataRoot,
        targetMode: "append-current",
        appendAuthorization: () => verifyNativeProjectLink({ dataRoot, projectId: context.projectId, draftId: context.draftId, projectTitle: context.title }),
        insertAt: args["insert-at"] === "manual" ? Number(args["insert-time"]) : undefined,
      });
      const audit = result.audit || {};
      if (result.safeAppend !== true || result.target?.draftId !== context.draftId || result.target?.name !== context.title
        || audit.sameDraft !== true || audit.existingTracksPreserved !== true || audit.appendedTrack !== outputTitle || audit.mirrorsInSync !== true) {
        throw new Error("L’ajout CapCut n’a pas passé la vérification du brouillon lié, des pistes et des miroirs.");
      }
      const { transaction, ...publicResult } = result;
      const receipt = { format: "track-content-frame-animation-insert", schemaVersion: 1, status: "completed", projectId: context.projectId, sourceDraftId: context.draftId, result: publicResult };
      receipt.artifacts = [await saveJsonArtifact(dataRoot, context.projectId, "frame-animation", `Insertion CapCut · ${outputTitle}`, receipt, { phase: "insert", draftId: context.draftId })];
      await commitFrameAnimationInsert(transaction);
      return receipt;
    } catch (error) {
      if (result?.transaction) await rollbackFrameAnimationInsert(result.transaction).catch((restoreError) => { error.message += ` La restauration reste requise : ${restoreError.message}`; });
      throw error;
    }
  }

  throw new Error("Action frame-animation non reconnue.");
}

export async function runCli(argv = process.argv.slice(2), env = process.env) {
  const result = await runFrameAnimation(argv, env);
  const dataRoot = desktopDataRoot(env);
  const projectFolder = String(result.projectId || "desktop-global").replace(/[^a-zA-Z0-9._-]/gu, "_");
  const receiptDirectory = path.join(dataRoot, "artifacts", "frame-animation", projectFolder, "receipts");
  await mkdir(receiptDirectory, { recursive: true });
  const receiptPath = path.join(receiptDirectory, `frame-animation-${randomUUID()}.json`);
  const receiptBytes = Buffer.from(`${JSON.stringify(result, null, 2)}\n`, "utf8");
  const temporary = `${receiptPath}.${randomUUID()}.pending`;
  await writeFile(temporary, receiptBytes, { flag: "wx" });
  await rename(temporary, receiptPath);
  const summary = {
    format: "track-content-frame-animation-cli-receipt", schemaVersion: 1,
    action: result.format, status: result.status || "completed", projectId: result.projectId,
    draftId: result.draftId || result.sourceDraftId || "", receiptPath,
    sha256: sha256(receiptBytes), sizeBytes: receiptBytes.length,
  };
  process.stdout.write(`${JSON.stringify(summary)}\n`);
  if (result.status === "failed") process.exitCode = 1;
  return result;
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  runCli().catch((error) => {
    process.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`);
    process.exitCode = 1;
  });
}
