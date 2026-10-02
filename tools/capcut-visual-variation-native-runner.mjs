import { mkdir, readFile, realpath, rename, stat, statfs, writeFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { createHash, randomUUID } from "node:crypto";
import { spawnSync } from "node:child_process";
import { DatabaseSync } from "node:sqlite";
import ffmpegStatic from "ffmpeg-static";
import { parseFfmpegFilterNames } from "./ffmpeg-capabilities.mjs";
import { capcutRunning } from "./capcut-control-service.mjs";
import {
  applyHorizontalMirror,
  commitVisualVariationAppend,
  createVisualVariationRender,
  getVisualVariationRender,
  inspectVisualVariationProject,
  readVisualVariationOutput,
  rollbackVisualVariationAppend,
  selectVisualMedia,
  timelineFiles,
} from "./capcut-visual-variation-service.mjs";
import { getResourceSchedulerStatus, withResourceLease } from "./resource-scheduler.mjs";

const MAX_MEDIA_IDS = 500;
const MAX_WAIT_MS = 30 * 60 * 1000;
const RENDER_MEMORY_MIB = 3072;
const RENDER_CPU_THREADS = 2;
const RECIPES = new Set(["reframe-soft", "warm", "cool", "soft-contrast"]);
const FILTERS_BY_RECIPE = Object.freeze({
  "reframe-soft": ["scale", "crop"],
  warm: ["scale", "crop", "hue", "colorbalance"],
  cool: ["scale", "crop", "hue", "colorbalance"],
  "soft-contrast": ["scale", "crop", "eq"],
});

const sleep = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds));
const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");

export function parseArgs(argv) {
  const allowed = new Set(["action", "project-id", "draft-id", "project-title", "media-ids", "recipe-id", "desired-horizontal", "target-action"]);
  const values = {};
  for (let index = 0; index < argv.length; index += 2) {
    const flag = argv[index];
    const value = argv[index + 1];
    if (!flag?.startsWith("--") || !allowed.has(flag.slice(2)) || value === undefined || value.startsWith("--")) {
      throw new Error("Options refusées : utilisez uniquement les options déclarées pour visual-variation.");
    }
    const key = flag.slice(2);
    if (Object.hasOwn(values, key)) throw new Error(`Option répétée : ${flag}.`);
    values[key] = value;
  }
  if (!["inspect", "preflight", "mirror", "render"].includes(values.action)) throw new Error("action doit être inspect, preflight, mirror ou render.");
  for (const key of ["project-id", "draft-id", "project-title"]) {
    if (!String(values[key] || "").trim()) throw new Error(`${key} est obligatoire.`);
  }
  if (values["project-id"].length > 150 || values["draft-id"].length > 200 || values["project-title"].length > 120) {
    throw new Error("Le contexte du projet dépasse une limite autorisée.");
  }
  values["recipe-id"] ||= "reframe-soft";
  if (!RECIPES.has(values["recipe-id"])) throw new Error("Recette de variation inconnue.");
  values["desired-horizontal"] ||= "true";
  if (!["true", "false"].includes(values["desired-horizontal"])) throw new Error("desired-horizontal doit être true ou false.");
  values["target-action"] ||= "render";
  if (!["render", "mirror"].includes(values["target-action"])) throw new Error("target-action doit être render ou mirror.");
  values["media-ids"] ||= "[]";
  return values;
}

export function parseMediaIds(raw) {
  let values;
  try { values = JSON.parse(raw); } catch { throw new Error("media-ids doit être un tableau JSON d’identifiants CapCut."); }
  if (!Array.isArray(values) || values.length > MAX_MEDIA_IDS || values.some((value) => typeof value !== "string" || !value.trim() || value.length > 200)) {
    throw new Error(`media-ids doit contenir au plus ${MAX_MEDIA_IDS} identifiants texte valides.`);
  }
  return [...new Set(values.map((value) => value.trim()))];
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
  const databasePath = path.join(dataRoot, "track-content.db");
  const database = new DatabaseSync(databasePath, { readOnly: true });
  try {
    const row = database.prepare(`
      SELECT p.project_id, p.title, l.draft_id, l.studio_title, l.capcut_title
      FROM projects p
      JOIN capcut_links l ON l.project_id = p.project_id
      WHERE p.project_id = ?
    `).get(projectId);
    if (!row) throw new Error(`Le projet natif ${projectId} n’existe pas ou ne possède pas de liaison CapCut.`);
    if (row.draft_id !== draftId) throw new Error("draftId refusé : il ne correspond pas à la liaison unique du projet actif.");
    if (row.title !== projectTitle || row.studio_title !== projectTitle || row.capcut_title !== projectTitle) {
      throw new Error("La variation exige le titre Studio et le titre CapCut strictement identiques au contexte natif.");
    }
    return { projectId: row.project_id, draftId: row.draft_id, title: row.title };
  } finally {
    database.close();
  }
}

function publicProjectReport(report) {
  return {
    draftId: report.draftId,
    name: report.name,
    duration: report.duration,
    fps: report.fps,
    width: report.width,
    height: report.height,
    sourceFingerprint: report.sourceFingerprint,
    filters: report.filters,
    checkedAt: report.checkedAt,
    media: report.media.map(({ mediaId, name, fileName, available, duration, width, height, occurrenceCount, mirrored, occurrences }) => ({
      mediaId, name, fileName, available, duration, width, height, occurrenceCount, mirrored,
      occurrences: occurrences.map(({ trackIndex, segmentIndex, segmentId, materialId, targetStart, targetDuration, visible, horizontal }) => ({
        trackIndex, segmentIndex, segmentId, materialId, targetStart, targetDuration, visible, horizontal,
      })),
    })),
    catalog: report.catalog.map(({ mediaId, kind, name, fileName, available, duration, width, height, occurrenceCount, mirrored }) => ({
      mediaId, kind, name, fileName, available, duration, width, height, occurrenceCount, mirrored,
    })),
  };
}

function ffmpegPath(env = process.env) {
  const configured = String(env.TRACK_CONTENT_DESKTOP_FFMPEG_PATH || env.FFMPEG_BIN || "").trim();
  return configured || ffmpegStatic || "ffmpeg";
}

export function probeFfmpeg(executable) {
  const version = spawnSync(executable, ["-hide_banner", "-version"], { encoding: "utf8", windowsHide: true, timeout: 10_000 });
  if (version.error || version.status !== 0) return { ready: false, reason: version.error?.message || "FFmpeg ne répond pas à -version." };
  const filters = spawnSync(executable, ["-hide_banner", "-filters"], { encoding: "utf8", windowsHide: true, timeout: 10_000 });
  if (filters.error || filters.status !== 0) return { ready: false, reason: filters.error?.message || "FFmpeg ne répond pas à -filters." };
  const available = parseFfmpegFilterNames(`${filters.stdout || ""}\n${filters.stderr || ""}`);
  const encoders = spawnSync(executable, ["-hide_banner", "-encoders"], { encoding: "utf8", windowsHide: true, timeout: 10_000 });
  if (encoders.error || encoders.status !== 0) return { ready: false, reason: encoders.error?.message || "FFmpeg ne répond pas à -encoders." };
  const encoderOutput = `${encoders.stdout || ""}\n${encoders.stderr || ""}`;
  const encoder = /\blibx264\b/.test(encoderOutput) ? "libx264" : /\blibopenh264\b/.test(encoderOutput) ? "libopenh264" : /\bmpeg4\b/.test(encoderOutput) ? "mpeg4" : /\bh264_mf\b/.test(encoderOutput) ? "h264_mf" : "";
  if (!encoder) return { ready: false, reason: "Aucun encodeur compatible n’est présent (libx264, libopenh264, mpeg4 ou h264_mf)." };
  return {
    ready: true,
    version: `${version.stdout || version.stderr}`.split(/\r?\n/u)[0].trim(),
    filters: [...available],
    encoder,
  };
}

function formatBytes(bytes) {
  const mib = bytes / (1024 * 1024);
  return `${mib.toFixed(1)} Mio`;
}

export async function buildPreflight({ args, env = process.env, report, mediaIds }) {
  const action = args["target-action"];
  const selected = selectVisualMedia({ media: report.media }, "mixed", mediaIds);
  const blockers = [];
  if (!selected.length) blockers.push("Choisis au moins une vidéo visible et classée comme réutilisée pour cette action.");
  if (selected.length !== mediaIds.length) blockers.push("Un ou plusieurs identifiants sélectionnés ne figurent pas dans le brouillon actif.");
  for (const media of selected) {
    if (!media.path || !media.available) blockers.push(`Le média « ${media.name} » est absent ou inaccessible.`);
  }

  const capcut = action === "mirror" ? capcutRunning() : null;
  if (capcut?.open) blockers.push("Ferme CapCut avant d’ajouter une piste miroir au brouillon lié.");

  const ffmpeg = action === "render" ? probeFfmpeg(ffmpegPath(env)) : { ready: true, version: "non requis pour une modification de timeline" };
  if (!ffmpeg.ready) blockers.push(ffmpeg.reason);
  if (action === "render") {
    const required = FILTERS_BY_RECIPE[args["recipe-id"]] || [];
    const available = new Set(ffmpeg.filters || []);
    const missing = required.filter((filter) => !available.has(filter));
    if (missing.length) blockers.push(`Filtres FFmpeg manquants : ${missing.join(", ")}.`);
  }

  const outputDirectory = path.join(desktopDataRoot(env), "capcut-visual-variation", "jobs");
  const volumeTargets = action === "mirror"
    ? [{ id: "desktop", label: "sauvegarde Desktop", path: desktopDataRoot(env) }, { id: "capcut", label: "écritures CapCut", path: report.projectPath }]
    : [{ id: "desktop", label: "sorties Desktop", path: desktopDataRoot(env) }];
  const availableByVolume = {};
  for (const target of volumeTargets) {
    try {
      const disk = await statfs(target.path);
      availableByVolume[target.id] = Number(disk.bavail) * Number(disk.bsize);
    } catch (error) {
      blockers.push(`Espace pour ${target.label} non vérifiable : ${error.message}`);
    }
  }
  let estimatedOutputBytes = 0;
  if (action === "mirror") {
    for (const timelinePath of await timelineFiles(report.projectPath)) {
      const backup = await stat(timelinePath).catch(() => null);
      if (backup?.isFile()) estimatedOutputBytes += backup.size;
    }
    if (!estimatedOutputBytes) blockers.push("Aucune timeline CapCut exploitable n’est disponible pour la sauvegarde.");
  } else {
    for (const media of selected) {
      const source = await stat(media.path).catch(() => null);
      const sourceEstimate = source ? source.size * 1.5 : 0;
      const durationEstimate = Math.max(0, Number(media.duration) || 0) * 2 * 1024 * 1024;
      estimatedOutputBytes += Math.max(32 * 1024 * 1024, sourceEstimate, durationEstimate + 8 * 1024 * 1024);
    }
  }
  for (const target of volumeTargets) {
    const freeBytes = availableByVolume[target.id];
    if (freeBytes !== undefined && freeBytes < estimatedOutputBytes) {
      blockers.push(`Espace insuffisant pour ${target.label} : environ ${formatBytes(estimatedOutputBytes)} requis, ${formatBytes(freeBytes)} disponibles.`);
    }
  }

  let scheduler = null;
  const requiredResources = action === "render"
    ? { memoryMiB: RENDER_MEMORY_MIB, cpuThreads: RENDER_CPU_THREADS, locks: ["heavy-render"] }
    : action === "mirror" ? { memoryMiB: 768, cpuThreads: 1, locks: ["capcut-write"] } : null;
  if (requiredResources) {
    scheduler = await getResourceSchedulerStatus();
    const inherited = (() => { try { return JSON.parse(env.TRACK_CONTENT_RESOURCE_LEASE || "null"); } catch { return null; } })();
    if (inherited?.id && inherited?.resources) {
      const inheritedLocks = new Set(inherited.resources.locks || []);
      if (Number(inherited.resources.memoryMiB || 0) < requiredResources.memoryMiB
        || Number(inherited.resources.cpuThreads || 0) < requiredResources.cpuThreads
        || !requiredResources.locks.every((lock) => inheritedLocks.has(lock))) {
        blockers.push(`Le bail partagé du lanceur ne couvre pas ${action === "mirror" ? "l’écriture CapCut" : "le rendu FFmpeg"}.`);
      }
    } else {
      const active = scheduler.active;
      const reservedMemory = active.reduce((sum, item) => sum + Number(item.resources?.memoryMiB || 0), 0);
      const reservedCpu = active.reduce((sum, item) => sum + Number(item.resources?.cpuThreads || 0), 0);
      const admittedMemory = scheduler.limits.totalMemoryMiB - scheduler.limits.minimumFreeMemoryMiB;
      if (reservedMemory + requiredResources.memoryMiB > admittedMemory
        || scheduler.availableMemoryMiB < scheduler.limits.minimumFreeMemoryMiB + requiredResources.memoryMiB) {
        blockers.push(`La réserve mémoire système ne permet pas d’admettre ${action === "mirror" ? "l’écriture CapCut" : "le rendu FFmpeg"}.`);
      }
      if (reservedCpu + requiredResources.cpuThreads > scheduler.limits.cpuThreads) {
        blockers.push(`Le plafond CPU partagé ne permet pas d’admettre ${action === "mirror" ? "l’écriture CapCut" : "le rendu FFmpeg"}.`);
      }
      if (active.some((item) => (item.resources?.locks || []).some((lock) => requiredResources.locks.includes(lock)))) {
        blockers.push(action === "mirror" ? "Une autre opération détient déjà le verrou capcut-write." : "Un autre rendu détient déjà le verrou heavy-render.");
      }
    }
  }

  return {
    format: "track-content-visual-variation-preflight",
    schemaVersion: 1,
    status: blockers.length ? "blocked" : "ready",
    action,
    projectId: args["project-id"],
    draftId: report.draftId,
    projectTitle: report.name,
    sourceFingerprint: report.sourceFingerprint,
    mediaIds: selected.map((media) => media.mediaId),
    selectedMedia: selected.map((media) => ({ mediaId: media.mediaId, name: media.name, duration: media.duration, occurrences: media.occurrences.filter((occurrence) => occurrence.visible).length })),
    recipeId: args["recipe-id"],
    desiredHorizontal: args["desired-horizontal"] === "true",
    ffmpeg,
    outputDirectory,
    estimatedOutputBytes,
    freeBytes: availableByVolume.desktop ?? null,
    capcutFreeBytes: availableByVolume.capcut ?? null,
    freeBytesByVolume: availableByVolume,
    resources: action === "render" ? { memoryMiB: RENDER_MEMORY_MIB, cpuThreads: RENDER_CPU_THREADS, locks: ["heavy-render"] } : { memoryMiB: 768, cpuThreads: 1, locks: ["capcut-write"] },
    scheduler,
    capcut,
    blockers,
  };
}

async function artifactReceipt(dataRoot, projectId, value, name) {
  const storageRef = await saveUniqueJson(dataRoot, projectId, value);
  const bytes = await readFile(storageRef);
  return {
    kind: "report",
    name,
    mimeType: "application/json",
    storageRef,
    sha256: sha256(bytes),
    sizeBytes: bytes.length,
  };
}

async function saveUniqueJson(dataRoot, projectId, value) {
  const projectFolder = String(projectId).replace(/[^a-zA-Z0-9._-]/gu, "_");
  const directory = path.join(dataRoot, "artifacts", "visual-variation", projectFolder);
  await mkdir(directory, { recursive: true });
  const destination = path.join(directory, `visual-variation-${randomUUID()}.json`);
  const temporary = `${destination}.${randomUUID()}.pending`;
  await writeFile(temporary, `${JSON.stringify(value, null, 2)}\n`, { flag: "wx" });
  await rename(temporary, destination);
  return destination;
}

async function verifyDesktopFile(dataRoot, candidatePath) {
  const root = await realpath(dataRoot);
  const resolved = await realpath(candidatePath);
  const relative = path.relative(root, resolved);
  if (!relative || relative.startsWith("..") || path.isAbsolute(relative)) throw new Error("Le rendu ne se trouve pas sous les données Desktop autorisées.");
  const info = await stat(resolved);
  if (!info.isFile() || info.size <= 0) throw new Error("Le MP4 de sortie est vide ou ne correspond pas à un fichier.");
  const bytes = await readFile(resolved);
  if (bytes.length < 12 || bytes.subarray(4, 8).toString("ascii") !== "ftyp") throw new Error("La sortie n’a pas une signature MP4 valide.");
  return { path: resolved, sizeBytes: info.size, sha256: sha256(bytes) };
}

function sanitizedMirrorResult(result) {
  return {
    operationId: result.operationId,
    safeAppend: result.safeAppend,
    alreadyApplied: result.alreadyApplied,
    status: result.status,
    source: { draftId: result.source.draftId, name: result.source.name, fingerprint: result.source.fingerprint },
    target: result.target ? { draftId: result.target.draftId, name: result.target.name } : null,
    mirror: result.mirror,
    audit: result.audit,
  };
}

export async function runVisualVariation(argv, env = process.env) {
  const args = parseArgs(argv);
  const dataRoot = desktopDataRoot(env);
  const mediaIds = parseMediaIds(args["media-ids"]);
  const context = verifyNativeProjectLink({
    dataRoot,
    projectId: args["project-id"],
    draftId: args["draft-id"],
    projectTitle: args["project-title"],
    ownerProjectId: env.TRACK_AGENT_ARTIFACT_PROJECT_ID || "",
  });
  const report = await inspectVisualVariationProject(context.draftId);
  if (report.draftId !== context.draftId || report.name !== context.title) {
    throw new Error("Le projet CapCut n’a pas le draftId et le titre exacts de la liaison Desktop.");
  }

  if (args.action === "inspect") {
    const result = {
      format: "track-content-visual-variation-inspect",
      schemaVersion: 1,
      projectId: context.projectId,
      report: publicProjectReport(report),
    };
    return { ...result, artifacts: [await artifactReceipt(dataRoot, context.projectId, result, `Inspection · ${context.title}`)] };
  }

  if (args.action === "preflight") {
    const preflight = await buildPreflight({ args, env, report, mediaIds });
    const result = { ...preflight, report: publicProjectReport(report) };
    return { ...result, artifacts: [await artifactReceipt(dataRoot, context.projectId, result, `Précontrôle · ${context.title}`)] };
  }

  if (!mediaIds.length) throw new Error("Sélectionne explicitement au moins un média vidéo classé réutilisé/hybride.");
  const preflight = await buildPreflight({ args: { ...args, "target-action": args.action }, env, report, mediaIds });
  if (preflight.status !== "ready") throw new Error(`Précontrôle bloqué : ${preflight.blockers.join("; ")}`);

  if (args.action === "mirror") {
    let result = null;
    try {
      return await withResourceLease(
        { profile: "write", memoryMiB: 768, cpuThreads: 1, locks: ["capcut-write"] },
        async () => {
          result = await applyHorizontalMirror({
            projectId: context.projectId,
            draftId: context.draftId,
            title: context.title,
            contentOrigin: "mixed",
            reusedMediaIds: mediaIds,
            desiredHorizontal: args["desired-horizontal"] === "true",
            targetMode: "append-current",
            dataRoot,
            appendAuthorization: () => verifyNativeProjectLink({
              dataRoot,
              projectId: context.projectId,
              draftId: context.draftId,
              projectTitle: context.title,
              ownerProjectId: env.TRACK_AGENT_ARTIFACT_PROJECT_ID || "",
            }),
          });
          const publicResult = sanitizedMirrorResult(result);
          const reportPath = await saveUniqueJson(dataRoot, context.projectId, publicResult);
          const response = {
            format: "track-content-visual-variation-result",
            schemaVersion: 1,
            action: "mirror",
            projectId: context.projectId,
            draftId: context.draftId,
            status: "completed",
            result: publicResult,
            artifacts: [{ kind: "report", name: `Miroir · ${result.target?.name || context.title}`, mimeType: "application/json", storageRef: reportPath, sha256: sha256(await readFile(reportPath)), sizeBytes: (await stat(reportPath)).size }],
          };
          if (result.transaction) await commitVisualVariationAppend(dataRoot, result.transaction);
          return response;
        },
      );
    } catch (error) {
      if (result?.transaction) {
        try { await rollbackVisualVariationAppend(dataRoot, result.transaction); }
        catch (restoreError) { error.message += ` La restauration de la transaction ${result.transaction.transactionId} reste requise : ${restoreError.message}`; }
      }
      throw error;
    }
  }

  const job = await createVisualVariationRender(context.draftId, {
    projectId: context.projectId,
    contentOrigin: "mixed",
    reusedMediaIds: mediaIds,
    mediaIds,
    recipeId: args["recipe-id"],
  });
  const startedAt = Date.now();
  let current = job;
  while (["queued", "running"].includes(current.status)) {
    if (Date.now() - startedAt > MAX_WAIT_MS) throw new Error("Le rendu de variation a dépassé 30 minutes.");
    await sleep(500);
    current = getVisualVariationRender(job.jobId) || current;
  }
  if (current.status !== "completed") throw new Error(current.error || "Le moteur de variations n’a pas terminé le rendu.");

  const artifacts = [];
  for (const output of current.outputs) {
    const stored = await readVisualVariationOutput(job.jobId, output.fileName);
    if (!stored) throw new Error(`Le MP4 ${output.fileName} ne figure pas parmi les sorties du rendu.`);
    const verified = await verifyDesktopFile(dataRoot, stored.path);
    artifacts.push({
      kind: "video",
      name: output.fileName,
      mimeType: "video/mp4",
      storageRef: verified.path,
      sha256: verified.sha256,
      sizeBytes: verified.sizeBytes,
      metadata: { jobId: job.jobId, recipeId: args["recipe-id"], sourceMediaId: output.mediaId, sourceName: output.sourceName, draftId: context.draftId },
    });
  }
  if (!artifacts.length) throw new Error("Le rendu est terminé, mais aucun MP4 n’a été déclaré.");
  return {
    format: "track-content-visual-variation-result",
    schemaVersion: 1,
    action: "render",
    projectId: context.projectId,
    draftId: context.draftId,
    status: "completed",
    jobId: job.jobId,
    recipeId: args["recipe-id"],
    sourceFingerprint: report.sourceFingerprint,
    artifacts,
  };
}

export async function runCli(argv = process.argv.slice(2), env = process.env) {
  const result = await runVisualVariation(argv, env);
  process.stdout.write(`${JSON.stringify(result)}\n`);
  return result;
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  runCli().catch((error) => {
    process.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`);
    process.exitCode = 1;
  });
}
