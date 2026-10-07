// Service de l'outil /tools?tool=vectorize.
// Encapsule la chaîne validée le 2026-09-16 : VTracer (positionnel) → regroupement
// en couches préservant l'ordre de peinture → SVGO (ids conservés) → animation
// HyperFrames 5 s → MP4 1080×1920 + 9 poses. Jobs asynchrones persistés sur disque,
// isolation par propriétaire, idempotence, reprise après redémarrage.
import { copyFile, mkdir, readFile, readdir, stat, writeFile } from "node:fs/promises";
import { spawn, spawnSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { registerResourceProcess, resourceLeaseEnvironment, withResourceLease } from "./resource-scheduler.mjs";
import { terminateProcessTree } from "./local-process.mjs";

// Le runtime web et le service local CapCut peuvent avoir des cwd différents.
// Ancrer les artefacts sur le dossier de ce module garantit un stockage partagé.
const PROJECT_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const ROOT = path.resolve(process.env.TRACK_VECTORIZE_ROOT || path.join(PROJECT_ROOT, "work", "vectorize-jobs"));
const VENV_PYTHON = path.resolve(process.env.TRACK_VECTORIZE_PYTHON || path.join(PROJECT_ROOT, ".venv-video-tools", "Scripts", "python.exe"));
const VENV_PIP = path.resolve(process.env.TRACK_VECTORIZE_PIP || path.join(PROJECT_ROOT, ".venv-video-tools", "Scripts", "pip.exe"));
const PIPELINE = path.join(PROJECT_ROOT, "tools", "vectorize_pipeline.py");
const JOB_ID_PATTERN = /^[0-9a-f-]{36}$/i;
const SOURCE_ID_PATTERN = /^src-[0-9a-f-]{20,80}$/i;

const PROFILES = ["illustration-couleur", "logo", "noir-et-blanc", "personnage-plat"];

const jobs = new Map();
const jobControllers = new Map();
let activeJobId = "";
let persistChain = Promise.resolve();

const jobDirectory = (jobId) => path.join(ROOT, jobId);
const jobFile = (jobId) => path.join(jobDirectory(jobId), "job.json");
const sourceFile = (jobId) => path.join(jobDirectory(jobId), "source.png");
const tracedFile = (jobId) => path.join(jobDirectory(jobId), "traced.svg");
const cleanedFile = (jobId) => path.join(jobDirectory(jobId), "cleaned.svg");
const optimizedFile = (jobId) => path.join(jobDirectory(jobId), "optimized.svg");
const mp4File = (jobId) => path.join(jobDirectory(jobId), "output.mp4");
const posesDirectory = (jobId) => path.join(jobDirectory(jobId), "poses");

function publicJob(job) {
  return {
    jobId: job.jobId,
    projectId: job.projectId,
    ownerId: job.ownerId,
    status: job.status,
    phase: job.phase,
    progress: job.progress,
    profile: job.profile,
    colors: job.colors ?? null,
    traced: job.traced ?? null,
    cleaned: job.cleaned ?? null,
    optimized: job.optimized ?? null,
    mp4: job.mp4 ?? null,
    prompt: job.prompt || "",
    warning: job.warning || "",
    error: job.error || "",
    createdAt: job.createdAt,
    updatedAt: job.updatedAt,
    completedAt: job.completedAt ?? null,
    downloadUrls: job.downloadUrls ?? null,
  };
}

function persist(job) {
  const snapshot = JSON.stringify({ ...job, directory: undefined });
  persistChain = persistChain.then(async () => {
    await mkdir(jobDirectory(job.jobId), { recursive: true });
    await writeFile(jobFile(job.jobId), `${snapshot}\n`, "utf8");
  });
  return persistChain;
}

async function readPersisted(jobId) {
  if (!JOB_ID_PATTERN.test(jobId)) return null;
  try {
    return JSON.parse(await readFile(jobFile(jobId), "utf8"));
  } catch {
    return null;
  }
}

function update(job, patch) {
  Object.assign(job, patch, { updatedAt: new Date().toISOString() });
  jobs.set(job.jobId, job);
  persistedScanCache = null; // invalide le cache : le prochain get voit la nouvelle version
  return persist(job);
}

function run(command, args, { signal, env = process.env } = {}) {
  return new Promise((resolve, reject) => {
    const child = spawn(command, args, { windowsHide: true, env: resourceLeaseEnvironment(env) });
    let stdout = "";
    let stderr = "";
    let unregister = () => undefined;
    let cancellationError = null;
    const cleanup = () => signal?.removeEventListener("abort", onAbort);
    const onAbort = () => {
      if (cancellationError) return;
      cancellationError = Object.assign(new Error("Le job Vectorize a été annulé."), { code: "ABORT_ERR" });
      terminateProcessTree(child);
    };
    child.stdout.on("data", (chunk) => { stdout += String(chunk); });
    child.stderr.on("data", (chunk) => { stderr += String(chunk); });
    child.on("error", (error) => { cleanup(); void unregister(); reject(cancellationError || error); });
    child.on("close", (code) => {
      cleanup();
      void unregister();
      if (cancellationError) { reject(cancellationError); return; }
      if (code === 0) resolve({ stdout, stderr });
      else reject(new Error(`${path.basename(command)} a échoué (${code}). ${(stderr || stdout).slice(-1500)}`));
    });
    if (child.pid) void registerResourceProcess(child.pid).then((release) => { unregister = release; }).catch((error) => {
      child.kill();
      reject(error);
    });
    if (signal?.aborted) onAbort();
    else signal?.addEventListener("abort", onAbort, { once: true });
  });
}

function throwIfCancelled(signal) {
  if (signal?.aborted) throw Object.assign(new Error("Le job Vectorize a été annulé."), { code: "ABORT_ERR" });
}

function runSync(command, args) {
  const result = spawnSync(command, args, { encoding: "utf8", windowsHide: true });
  if (result.error) throw result.error;
  if (result.status !== 0) {
    throw new Error(`${path.basename(command)} a échoué (${result.status}). ${(result.stderr || result.stdout || "").slice(-1500)}`);
  }
  return result;
}

// ------------------------------------------------------------------ sources

export async function createVectorizeSource({ projectId, ownerId, dataUrl, fileName }) {
  if (!projectId || !ownerId) throw new Error("Projet Studio et utilisateur requis.");
  if (typeof dataUrl !== "string" || !dataUrl.startsWith("data:image/")) {
    throw new Error("Import d'image invalide (data URL attendue).");
  }
  if (dataUrl.length > 15_000_000) throw new Error("Image trop volumineuse (10 Mo maximum).");
  const match = /^data:(image\/(?:png|jpeg|webp));base64,([A-Za-z0-9+/=]+)$/.exec(dataUrl);
  if (!match) throw new Error("Format d'image non supporté (PNG, JPEG ou WebP attendu).");
  const mimeType = match[1];
  const bytes = Buffer.from(match[2], "base64");
  if (bytes.length < 64) throw new Error("Fichier image vide.");
  if (bytes.length > 10 * 1024 * 1024) throw new Error("Image trop volumineuse (10 Mo maximum).");

  const extension = mimeType === "image/png" ? "png" : mimeType === "image/jpeg" ? "jpg" : "webp";
  const sourceId = `src-${randomUUID()}`;
  const sourceDirectory = path.join(ROOT, "_sources", sourceId);
  await mkdir(sourceDirectory, { recursive: true });
  await writeFile(path.join(sourceDirectory, "meta.json"), JSON.stringify({
    sourceId, projectId, ownerId, mimeType, fileName: String(fileName || "illustration").slice(0, 120),
    bytes: bytes.length, createdAt: new Date().toISOString(),
  }), "utf8");
  await writeFile(path.join(sourceDirectory, `source.${extension}`), bytes);
  return { sourceId, projectId, fileName: String(fileName || "illustration").slice(0, 120), bytes: bytes.length, mimeType };
}

async function readSourceMeta(sourceId) {
  if (!SOURCE_ID_PATTERN.test(sourceId)) throw new Error("Identifiant de source invalide.");
  const metaPath = path.join(ROOT, "_sources", sourceId, "meta.json");
  try {
    const meta = JSON.parse(await readFile(metaPath, "utf8"));
    if (meta.ownerId !== ownerIdOf(meta)) return meta; // meta.porteur vérifié par l'appelant
    return meta;
  } catch {
    throw new Error("Source introuvable ou expirée. Réimporte l'image.");
  }
}

function ownerIdOf(meta) {
  return meta.ownerId || "";
}

// ------------------------------------------------------------------ jobs

export async function createVectorizeJob({ projectId, ownerId, sourceId, profile, animate = true, prompt = "" }) {
  if (!projectId || !ownerId) throw new Error("Projet Studio et utilisateur requis.");
  if (!PROFILES.includes(profile)) throw new Error(`Profil de vectorisation inconnu : ${profile}`);
  const meta = await readSourceMeta(sourceId);
  if (meta.projectId !== projectId || meta.ownerId !== ownerId) {
    throw new Error("Cette image n'appartient pas au projet actif.");
  }
  // idempotence : un job actif ou récent existe déjà pour cette source + profil
  for (const job of jobs.values()) {
    if (job.sourceId === sourceId && job.profile === profile && job.status !== "failed") {
      return publicJob(job);
    }
  }
  const persistedScan = await scanPersistedJobs();
  const persistedMatch = persistedScan.find(
    (job) => job.sourceId === sourceId && job.profile === profile && job.status !== "failed",
  );
  if (persistedMatch) return publicJob(persistedMatch);

  const jobId = randomUUID();
  const job = {
    jobId, projectId, ownerId, sourceId, profile, animate: animate !== false,
    prompt: String(prompt || "").slice(0, 600),
    status: "queued", phase: "En file d'attente", progress: 0.02,
    colors: null, traced: null, cleaned: null, optimized: null, mp4: null,
    warning: "", error: "", createdAt: new Date().toISOString(), updatedAt: "",
    completedAt: null, downloadUrls: null,
  };
  jobs.set(jobId, job);
  await persist(job);
  await mkdir(jobDirectory(jobId), { recursive: true });
  const sourceExtension = meta.mimeType === "image/jpeg" ? "jpg" : meta.mimeType === "image/webp" ? "webp" : "png";
  await copyFile(path.join(ROOT, "_sources", sourceId, `source.${sourceExtension}`), sourceFile(jobId));
  void executeJob(jobId);
  return publicJob(job);
}

let persistedScanCache = null;
let persistedScanAt = 0;

async function scanPersistedJobs() {
  // reprise après redémarrage : reconstruit la carte des jobs depuis le disque
  if (persistedScanCache && Date.now() - persistedScanAt < 5_000) return persistedScanCache;
  let entries;
  try {
    entries = await readdir(ROOT, { withFileTypes: true });
  } catch {
    persistedScanCache = [];
    persistedScanAt = Date.now();
    return persistedScanCache;
  }
  const restored = [];
  for (const entry of entries) {
    if (!entry.isDirectory() || !JOB_ID_PATTERN.test(entry.name)) continue;
    const job = await readPersisted(entry.name);
    if (job && !jobs.has(job.jobId)) {
      jobs.set(job.jobId, job);
      // un job interrompu par un redémarrage est marqué échec avec reprise possible :
      // le MVP préfère l'échec explicite à un état fantôme « en cours ».
      if (job.status === "running" || job.status === "queued") {
        await update(job, { status: "failed", phase: "Interrompu", error: "Traitement interrompu par un redémarrage. Relance la vectorisation." });
      }
    }
    if (job) restored.push(job);
  }
  restored.sort((a, b) => (a.createdAt < b.createdAt ? 1 : -1));
  persistedScanCache = restored;
  persistedScanAt = Date.now();
  return restored;
}

export async function listVectorizeJobs({ ownerId, projectId }) {
  const scan = await scanPersistedJobs();
  return scan
    .filter((job) => job.ownerId === ownerId && (!projectId || job.projectId === projectId))
    .slice(0, 20)
    .map(publicJob);
}

export async function getVectorizeJob(jobId, ownerId) {
  const scan = await scanPersistedJobs();
  const job = scan.find((candidate) => candidate.jobId === jobId);
  if (!job || job.ownerId !== ownerId) return null;
  return publicJob(job);
}

export async function cancelVectorizeJob(jobId, ownerId) {
  const scan = jobs.has(jobId) ? [jobs.get(jobId)] : await scanPersistedJobs();
  const job = scan.find((candidate) => candidate?.jobId === jobId);
  if (!job || job.ownerId !== ownerId) throw new Error("Le job Vectorize n’appartient pas au projet Desktop actif.");
  if (!["queued", "running", "cleaning", "optimizing", "rendering"].includes(job.status)) {
    return { cancelled: false, status: job.status, jobId };
  }
  const controller = jobControllers.get(jobId);
  if (!controller) throw new Error("Le processus Vectorize ne contrôle plus ce job; relance un préflight avant de continuer.");
  controller.abort();
  return { cancelled: true, status: job.status, jobId };
}

export async function getVectorizeJobFile(jobId, fileName, ownerId) {
  const scan = await scanPersistedJobs();
  const job = scan.find((candidate) => candidate.jobId === jobId);
  if (!job || job.ownerId !== ownerId) return null;
  const allowed = new Map([
    ["source.png", sourceFile(jobId)],
    ["traced.svg", tracedFile(jobId)],
    ["cleaned.svg", cleanedFile(jobId)],
    ["optimized.svg", optimizedFile(jobId)],
    ["output.mp4", mp4File(jobId)],
    ["report.json", path.join(jobDirectory(jobId), "report.json")],
  ]);
  const poseMatch = /^pose-(\d)-1080x1920\.png$/.exec(fileName);
  const filePath = poseMatch
    ? path.join(posesDirectory(jobId), `pose-${poseMatch[1]}.png`)
    : allowed.get(fileName);
  if (!filePath) return null;
  try {
    const info = await stat(filePath);
    const contentType = fileName.endsWith(".svg") ? "image/svg+xml"
      : fileName.endsWith(".mp4") ? "video/mp4"
      : fileName.endsWith(".json") ? "application/json"
      : "image/png";
    return { filePath, size: info.size, contentType, fileName };
  } catch {
    return null;
  }
}

// ------------------------------------------------------------------ exécution

async function executeJob(jobId) {
  const controller = new AbortController();
  jobControllers.set(jobId, controller);
  if (activeJobId) {
    const previous = jobs.get(activeJobId);
    if (previous && (previous.status === "running" || previous.status === "queued")) {
      await update(jobs.get(jobId), { status: "queued", phase: "En file d'attente (un traitement est en cours)", progress: 0.02 });
      // attente simple : la boucle de polling côté interface suit l'état persistant
      while (activeJobId) {
        if (controller.signal.aborted) {
          await update(jobs.get(jobId), { status: "failed", phase: "Annulé", error: "Le traitement a été annulé depuis Track Content Desktop." });
          jobControllers.delete(jobId);
          return;
        }
        const current = jobs.get(activeJobId);
        if (!current || (current.status !== "running" && current.status !== "queued")) break;
        await new Promise((resolve) => setTimeout(resolve, 1_000));
      }
    }
  }
  activeJobId = jobId;
  const job = jobs.get(jobId);
  if (!job) return;
  try {
    await withResourceLease(
      { profile: "render", memoryMiB: 4096, cpuThreads: 2, locks: ["heavy-render"] },
      async () => {
    throwIfCancelled(controller.signal);
    await update(job, { status: "running", phase: "Vectorisation VTracer", progress: 0.08 });
    await ensureDependencies(controller.signal);
    throwIfCancelled(controller.signal);
    const payload = JSON.stringify({
      directory: jobDirectory(jobId),
      imagePath: sourceFile(jobId),
      profile: job.profile,
    });
    const result = await run(VENV_PYTHON, [PIPELINE, payload], { signal: controller.signal });
    throwIfCancelled(controller.signal);
    const pipelineReport = JSON.parse(result.stdout.trim().split("\n").pop());
    if (pipelineReport.status === "rejected") {
      throw new Error(pipelineReport.error || "Image refusée par le filtre illustration plate.");
    }
    await update(job, {
      status: "cleaning", phase: "Nettoyage des groupes", progress: 0.4,
      colors: pipelineReport.colors, traced: pipelineReport.traced, cleaned: pipelineReport.cleaned,
      warning: pipelineReport.colors?.warning || "",
    });

    await update(job, { status: "optimizing", phase: "Optimisation SVGO", progress: 0.5 });
    await optimizeWithSvgo(cleanedFile(jobId), optimizedFile(jobId));
    const optimized = await svgStats(optimizedFile(jobId));
    await update(job, { optimized, optimizedIds: optimized.groups });

    // original jamais modifié : la source reste en place, le rapport contient son empreinte
    const { createHash } = await import("node:crypto");
    const sourceHash = createHash("sha256").update(await readFile(sourceFile(jobId))).digest("hex");
    await update(job, { sourceSha256: sourceHash });

    if (job.animate) {
      await update(job, { status: "rendering", phase: "Animation 5 s (rendu 540×960)", progress: 0.6 });
      await runRenderJob(jobId, controller.signal);
      throwIfCancelled(controller.signal);
      await update(job, { status: "rendering", phase: "Export 1080×1920 et 9 poses", progress: 0.9 });
    }

    await update(job, {
      status: "completed", phase: "Terminé", progress: 1,
      completedAt: new Date().toISOString(),
      downloadUrls: {
        sourceUrl: `/api/vectorize/jobs/${jobId}/file?name=source.png`,
        svgUrl: `/api/vectorize/jobs/${jobId}/file?name=optimized.svg`,
        cleanedSvgUrl: `/api/vectorize/jobs/${jobId}/file?name=cleaned.svg`,
        tracedSvgUrl: `/api/vectorize/jobs/${jobId}/file?name=traced.svg`,
        mp4Url: job.animate ? `/api/vectorize/jobs/${jobId}/file?name=output.mp4` : "",
        reportUrl: `/api/vectorize/jobs/${jobId}/file?name=report.json`,
        poseUrlTemplate: job.animate ? `/api/vectorize/jobs/${jobId}/file?name=pose-{n}-1080x1920.png` : "",
      },
      mp4: job.animate ? await mp4Stats(jobId) : null,
    });
    await writeReport(job);
      },
      { onWaiting: () => update(job, { status: "queued", phase: "En attente du budget partagé", progress: Math.max(0.02, job.progress) }) },
    );
  } catch (cause) {
    const cancelled = controller.signal.aborted || cause?.code === "ABORT_ERR";
    await update(job, { status: "failed", phase: cancelled ? "Annulé" : "Échec", error: cancelled ? "Le traitement a été annulé depuis Track Content Desktop." : String(cause.message || cause).slice(0, 500) });
  } finally {
    jobControllers.delete(jobId);
    if (activeJobId === jobId) activeJobId = "";
  }
}

async function ensureDependencies(signal) {
  try {
    await stat(VENV_PYTHON);
  } catch {
    throw new Error("L'environnement Python .venv-video-tools est introuvable sur cette machine.");
  }
  try {
    await run(VENV_PYTHON, ["-c", "import vtracer, PIL"], { signal });
  } catch {
    throwIfCancelled(signal);
    if (process.env.TRACK_CONTENT_DESKTOP_NATIVE === "1") {
      throw new Error("VTracer/Pillow manquent dans le runtime livré. Le mode Desktop n’installe aucune dépendance au lancement.");
    }
    await run(VENV_PIP, ["install", "--quiet", "pillow", "vtracer"], { signal });
    await run(VENV_PYTHON, ["-c", "import vtracer, PIL"], { signal });
  }
}

async function optimizeWithSvgo(input, output) {
  const svgo = await import("svgo");
  const { readFile: read, writeFile: write } = await import("node:fs/promises");
  const svg = await read(input, "utf8");
  const result = svgo.optimize(svg, {
    path: input,
    multipass: true,
    plugins: [{ name: "preset-default", params: { overrides: {
      cleanupIds: false, collapseGroups: false, mergePaths: false, moveGroupAttrsToElems: false,
    } } }],
  });
  await write(output, result.data, "utf8");
}

async function svgStats(svgPath) {
  const svg = await readFile(svgPath, "utf8");
  const paths = (svg.match(/<path\b/g) || []).length;
  const groups = [...svg.matchAll(/\bid="([^"]+)"/g)].map((match) => match[1]).filter((id) => !id.startsWith("src-"));
  const points = [...svg.matchAll(/\sd="([^"]+)"/g)].reduce(
    (total, match) => total + Math.floor((match[1].match(/-?\d+\.?\d*(?:e-?\d+)?/g) || []).length / 2), 0,
  );
  return { paths, points, bytes: Buffer.byteLength(svg), groups: [...new Set(groups)] };
}

async function mp4Stats(jobId) {
  const ffprobe = "ffprobe";
  const payload = runSync(ffprobe, [
    "-v", "error", "-show_entries", "format=duration,size",
    "-show_entries", "stream=codec_name,width,height,r_frame_rate",
    "-of", "json", mp4File(jobId),
  ]);
  const parsed = JSON.parse(payload.stdout);
  const video = parsed.streams.find((stream) => stream.width && stream.height);
  if (!video || video.width !== 1080 || video.height !== 1920) {
    throw new Error("La vidéo produite n'est pas en 1080×1920.");
  }
  const duration = Number(parsed.format.duration);
  if (Math.abs(duration - 5) > 0.1) throw new Error(`Durée produite ${duration.toFixed(2)} s au lieu de 5 s.`);
  // décodage complet : détection d'erreurs
  runSync("ffmpeg", ["-v", "error", "-i", mp4File(jobId), "-map", "0:v:0", "-f", "null", "-"]);
  return {
    codec: video.codec_name, width: video.width, height: video.height,
    fps: video.r_frame_rate, durationSeconds: duration, bytes: Number(parsed.format.size),
  };
}

async function runRenderJob(jobId, signal) {
  // Le sous-runner HyperFrames hérite du bail CPU/RAM du job vectoriseur.
  const script = path.join(PROJECT_ROOT, "tools", "vectorize-render-job.mjs");
  await run(process.execPath, [script, jobId], {
    signal,
    // Le sous-runner réserve 1 worker + le contrôleur, soit les 2 threads du bail parent.
    env: { ...process.env, HYPERFRAMES_RENDER_WORKERS: "1" },
  });
}

async function writeReport(job) {
  const report = {
    jobId: job.jobId, projectId: job.projectId, profile: job.profile,
    profileLabel: job.profileLabel || job.profile,
    prompt: job.prompt || "",
    status: job.status, createdAt: job.createdAt, completedAt: job.completedAt,
    colors: job.colors, traced: job.traced, cleaned: job.cleaned, optimized: job.optimized,
    mp4: job.mp4, warning: job.warning, error: job.error,
    groups: job.optimized?.groups || [],
    sourceSha256: job.sourceSha256,
    downloadUrls: job.downloadUrls,
  };
  await writeFile(path.join(jobDirectory(job.jobId), "report.json"), JSON.stringify(report, null, 2), "utf8");
}
