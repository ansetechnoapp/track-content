import { createHash, randomUUID } from "node:crypto";
import { mkdir, readFile, readdir, rename, stat, statfs, unlink, writeFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { DatabaseSync } from "node:sqlite";
import { capcutRunning } from "./capcut-control-service.mjs";
import { defaultCapcutRoots, normalizePath } from "./capcut-project-service.mjs";
import { inspectFrameAnimationProject } from "./capcut-frame-animation-service.mjs";
import { getResourceSchedulerStatus } from "./resource-scheduler.mjs";
import {
  cancelCompilationJob,
  commitCompilationAppend,
  createCompilationJob,
  getCompilationJob,
  hydrateCompilationJobs,
  previewCompilation,
  rollbackCompilationAppend,
} from "./capcut-compilation-service.mjs";

const REQUIRED_RESOURCES = Object.freeze({ memoryMiB: 1024, cpuThreads: 1, locks: ["capcut-write"] });
const FINAL_STATUSES = new Set(["completed", "failed", "cancelled"]);
const sleep = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds));
const sha256 = (value) => createHash("sha256").update(value).digest("hex");

function safeProjectId(value) {
  return String(value || "desktop-global").replace(/[^a-zA-Z0-9._-]/gu, "_").slice(0, 150) || "desktop-global";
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

export function parseMediaIds(raw) {
  let values;
  try { values = JSON.parse(raw); } catch { throw new Error("media-ids doit être un tableau JSON d’identifiants CapCut."); }
  if (!Array.isArray(values) || values.length > 100 || values.some((value) => typeof value !== "string" || !value.trim() || value.length > 200)) {
    throw new Error("media-ids doit contenir au plus 100 identifiants texte valides.");
  }
  const result = [...new Set(values.map((value) => value.trim()))];
  if (result.length !== values.length) throw new Error("media-ids contient des identifiants en double.");
  return result;
}

export function parseArgs(argv) {
  const allowed = new Set(["action", "project-id", "draft-id", "project-title", "media-ids", "duration", "output-title", "template-json"]);
  const values = {};
  for (let index = 0; index < argv.length; index += 2) {
    const flag = argv[index];
    const value = argv[index + 1];
    if (!flag?.startsWith("--") || !allowed.has(flag.slice(2)) || value === undefined || value.startsWith("--")) {
      throw new Error("Options refusées : utilisez uniquement les options déclarées pour compilation.");
    }
    const key = flag.slice(2);
    if (Object.hasOwn(values, key)) throw new Error(`Option répétée : ${flag}.`);
    values[key] = value;
  }
  if (!new Set(["inspect", "preflight", "run"]).has(values.action)) throw new Error("action doit être inspect, preflight ou run.");
  for (const key of ["project-id", "draft-id", "project-title"]) {
    if (!String(values[key] || "").trim()) throw new Error(`${key} est obligatoire.`);
  }
  if (values["project-id"].length > 150 || values["draft-id"].length > 200 || values["project-title"].length > 160) throw new Error("Le contexte du projet dépasse une limite autorisée.");
  values["media-ids"] ||= "[]";
  values.duration ||= "30";
  values["output-title"] ||= values["project-title"];
  values["template-json"] ||= "{}";
  if (![15, 30, 45, 60].includes(Number(values.duration))) throw new Error("duration doit être 15, 30, 45 ou 60 secondes.");
  if (!values["output-title"].trim() || values["output-title"] !== values["output-title"].trim() || values["output-title"].length > 120) {
    throw new Error("output-title doit contenir de 1 à 120 caractères, sans espace au début ou à la fin.");
  }
  try {
    values.template = JSON.parse(values["template-json"]);
  } catch { throw new Error("template-json doit être un objet JSON valide."); }
  if (!values.template || Array.isArray(values.template) || typeof values.template !== "object") throw new Error("template-json doit être un objet JSON.");
  return values;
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
      throw new Error("La compilation exige le titre Studio et le titre CapCut strictement identiques au contexte natif.");
    }
    return { projectId: row.project_id, draftId: row.draft_id, title: row.title };
  } finally { database.close(); }
}

async function canonicalTimeline(projectPath) {
  const files = [];
  async function visit(directory, depth = 0) {
    if (depth > 4) return;
    let entries = [];
    try { entries = await readdir(directory, { withFileTypes: true }); } catch { return; }
    for (const entry of entries) {
      const candidate = path.join(directory, entry.name);
      if (entry.isDirectory()) await visit(candidate, depth + 1);
      else if (["draft_content.json", "template-2.tmp", "draft_info.json"].includes(entry.name)) {
        try {
          const data = JSON.parse(await readFile(candidate, "utf8"));
          if (Array.isArray(data.tracks) && data.materials && typeof data.materials === "object") files.push({ path: candidate, data });
        } catch { /* Les miroirs partiels seront signalés par le contrôle de synchronisation. */ }
      }
    }
  }
  await visit(projectPath);
  const canonical = files.find((file) => path.basename(file.path) === "draft_content.json") || files[0];
  if (!canonical) throw new Error("Aucune timeline CapCut exploitable n’a été trouvée dans la copie.");
  return { data: canonical.data, files };
}

async function hashFiles(files) {
  const pairs = await Promise.all(files.map(async ({ path: file }) => [file, sha256(await readFile(file))]));
  return Object.fromEntries(pairs);
}

async function estimateAppendBackupBytes(directory) {
  const timeline = await canonicalTimeline(directory);
  let bytes = 0;
  for (const file of timeline.files) bytes += (await stat(file.path)).size;
  const metadataPath = path.join(directory, "draft_meta_info.json");
  try { bytes += (await stat(metadataPath)).size; } catch (error) { if (error?.code !== "ENOENT") throw error; }
  return bytes;
}

async function freeBytes(directory) {
  const info = await statfs(directory);
  return Number(info.bavail) * Number(info.bsize);
}

function publicReport(report) {
  return { ...report, media: (report.media || []).map((media) => {
    const output = { ...media };
    delete output.path;
    return output;
  }) };
}

async function saveJsonArtifact(dataRoot, projectId, name, value, metadata = {}) {
  const projectFolder = safeProjectId(projectId);
  const directory = path.join(dataRoot, "artifacts", "compilation", projectFolder);
  await mkdir(directory, { recursive: true });
  const destination = path.join(directory, `compilation-${randomUUID()}.json`);
  const bytes = Buffer.from(`${JSON.stringify(value, null, 2)}\n`, "utf8");
  const temporary = `${destination}.${randomUUID()}.pending`;
  await writeFile(temporary, bytes, { flag: "wx" });
  await rename(temporary, destination);
  return { kind: "report", name, mimeType: "application/json", storageRef: destination, sha256: sha256(bytes), sizeBytes: bytes.length, metadata };
}

async function saveReceipt(dataRoot, result) {
  const directory = path.join(dataRoot, "artifacts", "compilation", safeProjectId(result.projectId), "receipts");
  await mkdir(directory, { recursive: true });
  const receiptPath = path.join(directory, `compilation-${randomUUID()}.json`);
  const bytes = Buffer.from(`${JSON.stringify(result, null, 2)}\n`, "utf8");
  const temporary = `${receiptPath}.${randomUUID()}.pending`;
  await writeFile(temporary, bytes, { flag: "wx" });
  await rename(temporary, receiptPath);
  return { format: "track-content-compilation-cli-receipt", schemaVersion: 1, action: result.format, status: result.status || "completed", projectId: result.projectId, draftId: result.draftId, receiptPath, sha256: sha256(bytes), sizeBytes: bytes.length };
}

async function resourceCheck(action, dataRoot, sourcePath, backupBytes) {
  const blockers = [];
  const scheduler = await getResourceSchedulerStatus();
  const inherited = (() => { try { return JSON.parse(process.env.TRACK_CONTENT_RESOURCE_LEASE || "null"); } catch { return null; } })();
  if (action === "run") {
    const locks = new Set(inherited?.resources?.locks || []);
    if (!inherited?.id || Number(inherited.resources?.memoryMiB || 0) < REQUIRED_RESOURCES.memoryMiB
      || Number(inherited.resources?.cpuThreads || 0) < REQUIRED_RESOURCES.cpuThreads
      || !REQUIRED_RESOURCES.locks.every((lock) => locks.has(lock))) {
      blockers.push("Le bail partagé ne couvre pas l’écriture CapCut, le budget minimal ou le verrou capcut-write.");
    }
  } else {
    const locks = new Set(scheduler.active.flatMap((lease) => lease.resources?.locks || []));
    const reservedMemory = scheduler.active.reduce((sum, lease) => sum + Number(lease.resources?.memoryMiB || 0), 0);
    const reservedCpu = scheduler.active.reduce((sum, lease) => sum + Number(lease.resources?.cpuThreads || 0), 0);
    const admittedMemory = scheduler.limits.totalMemoryMiB - scheduler.limits.minimumFreeMemoryMiB;
    if (reservedMemory + REQUIRED_RESOURCES.memoryMiB > admittedMemory
      || scheduler.availableMemoryMiB < scheduler.limits.minimumFreeMemoryMiB + REQUIRED_RESOURCES.memoryMiB) blockers.push("La réserve mémoire système ne permet pas d’admettre l’écriture CapCut.");
    if (reservedCpu + REQUIRED_RESOURCES.cpuThreads > scheduler.limits.cpuThreads) blockers.push("Le plafond CPU partagé ne permet pas d’admettre la copie.");
    if (REQUIRED_RESOURCES.locks.some((lock) => locks.has(lock))) blockers.push("Une autre opération détient le verrou capcut-write.");
  }
  let desktopFreeBytes = null;
  let capcutFreeBytes = null;
  try { desktopFreeBytes = await freeBytes(dataRoot); } catch (error) { blockers.push(`Espace disque Desktop non vérifiable : ${error.message}`); }
  try { capcutFreeBytes = await freeBytes(sourcePath); } catch (error) { blockers.push(`Volume CapCut non vérifiable : ${error.message}`); }
  const estimatedBackupBytes = backupBytes + Math.max(1024 * 1024, Math.ceil(backupBytes * 0.02));
  const minimumCapcutFreeBytes = 16 * 1024 * 1024;
  if (capcutFreeBytes !== null && capcutFreeBytes < minimumCapcutFreeBytes) blockers.push(`Espace insuffisant sur le volume CapCut : ${Math.ceil(minimumCapcutFreeBytes / 1048576)} Mio minimum, ${Math.floor(capcutFreeBytes / 1048576)} Mio disponibles.`);
  if (desktopFreeBytes !== null && desktopFreeBytes < estimatedBackupBytes + 16 * 1024 * 1024) blockers.push(`Espace Desktop insuffisant pour la sauvegarde d’annulation : ${Math.ceil((estimatedBackupBytes + 16 * 1024 * 1024) / 1048576)} Mio requis, ${Math.floor(desktopFreeBytes / 1048576)} Mio disponibles.`);
  return { status: blockers.length ? "blocked" : "ready", required: REQUIRED_RESOURCES, scheduler, backupBytes, estimatedBackupBytes, desktopFreeBytes, capcutFreeBytes, blockers };
}

async function makePreflight(context, report, args, action, dataRoot) {
  const blockers = [];
  if (report.draftId !== context.draftId || report.name !== context.title) blockers.push("Le brouillon CapCut ne correspond plus au draftId et au titre exact liés.");
  const selection = previewCompilation(report, { mediaIds: parseMediaIds(args["media-ids"]), duration: Number(args.duration), template: args.template });
  if (action !== "inspect" && capcutRunning().open) blockers.push("Ferme CapCut avant de créer et d’écrire une copie.");
  const roots = defaultCapcutRoots();
  const sourcePath = String(report.projectPath || "");
  if (!sourcePath) blockers.push("Le chemin du brouillon CapCut est absent du rapport d’inspection.");
  const sourceRoot = roots.find((root) => {
    const source = normalizePath(sourcePath);
    const normalizedRoot = normalizePath(root);
    return source === normalizedRoot || source.startsWith(`${normalizedRoot}\\`);
  });
  if (!sourceRoot) blockers.push("Le brouillon ne se trouve pas dans un dossier CapCut reconnu.");
  const backupBytes = sourcePath ? await estimateAppendBackupBytes(sourcePath).catch((error) => { blockers.push(`Taille de la sauvegarde transactionnelle non vérifiable : ${error.message}`); return 0; }) : 0;
  const resources = await resourceCheck(action, dataRoot, sourcePath || dataRoot, backupBytes);
  blockers.push(...resources.blockers);
  return { selection, sourceRoot, sourcePath, resources, blockers };
}

async function waitForJob(jobId, onProgress, isCancelled) {
  for (;;) {
    if (isCancelled()) await cancelCompilationJob(jobId);
    const job = getCompilationJob(jobId);
    if (!job) throw new Error("Le job Compilation a disparu de son registre local.");
    onProgress(job);
    if (FINAL_STATUSES.has(job.status)) return job;
    await sleep(350);
  }
}

export async function runCompilation(argv, env = process.env, callbacks = {}) {
  const args = parseArgs(argv);
  const dataRoot = desktopDataRoot(env);
  const context = verifyNativeProjectLink({
    dataRoot,
    projectId: args["project-id"],
    draftId: args["draft-id"],
    projectTitle: args["project-title"],
    ownerProjectId: env.TRACK_AGENT_ARTIFACT_PROJECT_ID || "",
  });
  const report = await inspectFrameAnimationProject(context.draftId);
  if (report.draftId !== context.draftId || report.name !== context.title) throw new Error("Le brouillon CapCut ne correspond plus à la liaison exacte du projet Desktop.");

  if (args.action === "inspect") {
    const result = { format: "track-content-compilation-inspect", schemaVersion: 1, status: "completed", projectId: context.projectId, draftId: context.draftId, projectTitle: context.title, report: publicReport(report) };
    result.artifacts = [await saveJsonArtifact(dataRoot, context.projectId, `Inspection · ${context.title}`, result, { phase: "inspect", draftId: context.draftId })];
    return result;
  }

  const preflight = await makePreflight(context, report, args, args.action, dataRoot);
  const resultBase = {
    format: args.action === "preflight" ? "track-content-compilation-preflight" : "track-content-compilation-run",
    schemaVersion: 1, status: preflight.blockers.length ? "blocked" : "ready",
    projectId: context.projectId, draftId: context.draftId, projectTitle: context.title,
    duration: Number(args.duration), outputTitle: args["output-title"], template: preflight.selection.template,
    mediaIds: parseMediaIds(args["media-ids"]), selectedMedia: preflight.selection.selected.map(({ mediaId, name, duration, occurrenceCount }) => ({ mediaId, name, duration, occurrenceCount })),
    segments: preflight.selection.segments, timelineDuration: Number(report.duration || 0) + preflight.selection.duration,
    source: { path: preflight.sourcePath, videoTrackCount: (report.tracks || []).filter((track) => track.type === "video").length },
    resources: preflight.resources, blockers: preflight.blockers,
  };
  if (args.action === "preflight") {
    resultBase.artifacts = [await saveJsonArtifact(dataRoot, context.projectId, `Précontrôle compilation · ${context.title}`, resultBase, { phase: "preflight", draftId: context.draftId })];
    return resultBase;
  }
  if (preflight.blockers.length) throw new Error(`Précontrôle bloqué : ${preflight.blockers.join("; ")}`);

  const sourceTimeline = await canonicalTimeline(preflight.sourcePath);
  const sourceHashes = await hashFiles(sourceTimeline.files);
  await hydrateCompilationJobs();
  let cancellationRequested = false;
  let activeJobId = "";
  const cancelMarker = String(env.TRACK_AGENT_CANCEL_FILE || "").trim();
  let checkingCancelMarker = false;
  const cancellationPoll = cancelMarker ? setInterval(async () => {
    if (checkingCancelMarker || cancellationRequested) return;
    checkingCancelMarker = true;
    try {
      await readFile(cancelMarker);
      await unlink(cancelMarker).catch(() => undefined);
      cancellationRequested = true;
      if (activeJobId) await cancelCompilationJob(activeJobId);
    } catch (error) {
      if (error?.code !== "ENOENT") process.stderr.write(`Impossible de lire le signal d’annulation Compilation : ${error.message}\n`);
    } finally { checkingCancelMarker = false; }
  }, 100) : null;
  cancellationPoll?.unref?.();
  const onSignal = () => {
    cancellationRequested = true;
    if (activeJobId) void cancelCompilationJob(activeJobId).catch(() => undefined);
  };
  process.on("SIGTERM", onSignal);
  process.on("SIGINT", onSignal);
  try {
    const started = await createCompilationJob({
      projectId: context.projectId, draftId: context.draftId, mediaIds: resultBase.mediaIds,
      duration: Number(args.duration), outputTitle: args["output-title"], template: args.template,
      targetMode: "append-current",
      appendAuthorization: () => verifyNativeProjectLink({
        dataRoot, projectId: context.projectId, draftId: context.draftId, projectTitle: context.title,
      }),
    });
    activeJobId = started.jobId;
    if (cancellationRequested) await cancelCompilationJob(activeJobId);
    const job = await waitForJob(activeJobId, callbacks.onProgress || (() => undefined), () => cancellationRequested);
    try {
    if (job.status === "cancelled") throw Object.assign(new Error(job.error || "Compilation annulée; la sauvegarde du brouillon lié a été restaurée."), { code: "ABORT_ERR" });
    if (job.status !== "completed" || !job.target?.projectPath) throw new Error(job.error || "La piste de compilation n’a pas été ajoutée au brouillon lié.");

    const targetTimeline = await canonicalTimeline(job.target.projectPath);
    const targetHashes = await hashFiles(targetTimeline.files);
    const existingTracksPreserved = JSON.stringify(targetTimeline.data.tracks.slice(0, sourceTimeline.data.tracks.length)) === JSON.stringify(sourceTimeline.data.tracks);
    const appendedTrack = targetTimeline.data.tracks.at(-1);
    const mirrorsInSync = new Set(Object.values(targetHashes)).size === 1;
    const sameDraft = job.target.draftId === context.draftId && job.target.name === context.title
      && normalizePath(job.target.projectPath) === normalizePath(preflight.sourcePath);
    if (!existingTracksPreserved || appendedTrack?.name !== args["output-title"] || !mirrorsInSync || !sameDraft) {
      throw new Error("Le brouillon lié n’a pas passé l’audit des pistes existantes, de la piste ajoutée, des miroirs et de son identité.");
    }
    const result = {
      ...resultBase, format: "track-content-compilation-run", status: "completed", jobId: job.jobId,
      phase: job.phase, progress: job.progress, duration: job.duration, timelineDuration: job.timelineDuration,
      segments: job.segments, target: job.target,
      audit: { sameDraft, existingTracksPreserved, appendedTrack: appendedTrack.name, mirrorsInSync, sourceTimelineSha256: sha256(JSON.stringify(sourceHashes)), targetTimelineSha256: sha256(JSON.stringify(targetHashes)) },
      completedAt: job.completedAt,
    };
    result.artifacts = [await saveJsonArtifact(dataRoot, context.projectId, `Compilation · ${job.target.name}`, result, { phase: "run", draftId: context.draftId, jobId: job.jobId })];
    await commitCompilationAppend(job.jobId);
    return result;
    } catch (error) {
      await rollbackCompilationAppend(job.jobId, error instanceof Error ? error.message : String(error));
      throw error;
    }
  } finally {
    if (cancellationPoll) clearInterval(cancellationPoll);
    process.off("SIGTERM", onSignal);
    process.off("SIGINT", onSignal);
  }
}

export async function runCli(argv = process.argv.slice(2), env = process.env) {
  let lastProgress = "";
  const result = await runCompilation(argv, env, { onProgress: (job) => {
    const bucket = Math.floor(Number(job.progress || 0) * 10);
    const key = `${job.status}:${job.phase}:${bucket}`;
    if (key === lastProgress) return;
    lastProgress = key;
    process.stdout.write(`${JSON.stringify({ format: "track-content-compilation-progress", jobId: job.jobId, status: job.status, phase: job.phase, progress: job.progress })}\n`);
  } });
  const summary = await saveReceipt(desktopDataRoot(env), result);
  process.stdout.write(`${JSON.stringify(summary)}\n`);
  if (result.status === "blocked") process.exitCode = 2;
  return result;
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  runCli().catch((error) => {
    process.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`);
    process.exitCode = error?.code === "ABORT_ERR" ? 130 : 1;
  });
}
