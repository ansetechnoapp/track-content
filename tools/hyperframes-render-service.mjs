import { copyFile, mkdir, readFile, readdir, stat, writeFile } from "node:fs/promises";
import { randomUUID } from "node:crypto";
import os from "node:os";
import path from "node:path";
import { spawn } from "node:child_process";
import { registerResourceProcess, resourceLeaseEnvironment, withResourceLease } from "./resource-scheduler.mjs";

const ROOT = path.join(process.cwd(), "work", "hyperframes-renders");
const LAB = path.join(process.cwd(), "work", "hyperframes-lab");
const PUBLIC_ROOT = path.join(process.cwd(), "public", "demos", "hyperframes-renders");
const HYPERFRAMES_VERSION = "0.8.41";
const HYPERFRAMES_WORKERS = Math.max(1, Math.min(3, Number.parseInt(process.env.HYPERFRAMES_RENDER_WORKERS || "2", 10) || 2));
const HYPERFRAMES_RESOURCES = Object.freeze({ profile: "render", memoryMiB: 4096, cpuThreads: HYPERFRAMES_WORKERS + 1, locks: ["heavy-render"] });
const jobs = new Map();
let activeJobId = "";
let persistChain = Promise.resolve();

function jobDirectory(jobId) { return path.join(ROOT, jobId); }
function jobFile(jobId) { return path.join(jobDirectory(jobId), "job.json"); }
function sourceWebm(jobId) { return path.join(LAB, "renders", `hyperframes-${jobId}.webm`); }
function sourceMp4(jobId) { return path.join(LAB, "renders", `hyperframes-${jobId}.mp4`); }
function publicMp4(jobId) { return path.join(PUBLIC_ROOT, `hyperframes-${jobId}.mp4`); }
function publicWebm(jobId) { return path.join(PUBLIC_ROOT, `hyperframes-${jobId}.webm`); }

function publicJob(job) {
  return {
    jobId: job.jobId,
    projectId: job.projectId,
    status: job.status,
    phase: job.phase,
    progress: job.progress,
    quality: job.quality,
    output: job.output,
    error: job.error,
    createdAt: job.createdAt,
    completedAt: job.completedAt,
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
  if (!/^[0-9a-f-]{36}$/i.test(jobId)) return null;
  try {
    return JSON.parse(await readFile(jobFile(jobId), "utf8"));
  } catch {
    return null;
  }
}

async function findExecutable(root, names, depth = 0) {
  if (depth > 5) return "";
  let entries;
  try { entries = await readdir(root, { withFileTypes: true }); } catch { return ""; }
  for (const entry of entries) {
    const candidate = path.join(root, entry.name);
    if (entry.isFile() && names.has(entry.name.toLowerCase())) return candidate;
    if (entry.isDirectory()) {
      const found = await findExecutable(candidate, names, depth + 1);
      if (found) return found;
    }
  }
  return "";
}

async function resolveBrowserPath() {
  const configured = process.env.HYPERFRAMES_BROWSER_PATH || "";
  if (configured) {
    try { if ((await stat(configured)).isFile()) return configured; } catch { /* ensure below */ }
  }
  return findExecutable(
    path.join(os.homedir(), ".cache", "hyperframes", "chrome"),
    new Set(["chrome-headless-shell.exe", "chrome-headless-shell", "chrome.exe", "chrome"]),
  );
}

function run(command, args, env, onLine, onWaiting = () => undefined, onAcquired = () => undefined) {
  return withResourceLease(HYPERFRAMES_RESOURCES, () => new Promise((resolve, reject) => {
    const child = spawn(command, args, { cwd: LAB, env: resourceLeaseEnvironment(env), shell: process.platform === "win32" && command.toLowerCase().endsWith(".cmd"), windowsHide: true });
    let unregisterChild = () => undefined;
    if (child.pid) void registerResourceProcess(child.pid).then((release) => { unregisterChild = release; }).catch(() => undefined);
    let buffer = "";
    const consume = (chunk) => {
      buffer += String(chunk);
      const lines = buffer.split(/\r?\n/);
      buffer = lines.pop() || "";
      for (const line of lines) onLine(line);
    };
    child.stdout.on("data", consume);
    child.stderr.on("data", consume);
    child.on("error", reject);
    child.on("close", (code) => {
      void unregisterChild();
      if (buffer) onLine(buffer);
      if (code === 0) resolve();
      else reject(new Error(`${path.basename(command)} a terminé avec le code ${code ?? "inconnu"}.`));
    });
  }), { onWaiting, onAcquired });
}

function update(job, patch) {
  Object.assign(job, patch, { updatedAt: new Date().toISOString() });
  jobs.set(job.jobId, job);
  return persist(job);
}

async function execute(job) {
  const env = { ...process.env, HYPERFRAMES_NO_TELEMETRY: "1" };
  const pnpm = process.platform === "win32" ? "pnpm.cmd" : "pnpm";
  const onResourceWaiting = () => { void update(job, { status: "queued", phase: "En attente du budget RAM/CPU partagé" }); };
  const onResourceAcquired = () => { void update(job, { status: "running" }); };
  try {
    await update(job, { status: "running", phase: "Préparation du moteur local", progress: 0.04 });
    let browser = await resolveBrowserPath();
    if (!browser) {
      await run(pnpm, ["dlx", `hyperframes@${HYPERFRAMES_VERSION}`, "browser", "ensure"], env, () => undefined, onResourceWaiting, onResourceAcquired);
      browser = await resolveBrowserPath();
    }
    if (browser) env.HYPERFRAMES_BROWSER_PATH = browser;

    await update(job, { phase: "Validation de la composition", progress: 0.08 });
    await run(pnpm, ["dlx", `hyperframes@${HYPERFRAMES_VERSION}`, "check", "--no-browser-gpu"], env, () => undefined, onResourceWaiting, onResourceAcquired);

    await update(job, { phase: "Rendu des images", progress: 0.12 });
    await run(
      pnpm,
      ["dlx", `hyperframes@${HYPERFRAMES_VERSION}`, "render", "--no-browser-gpu", "--quality", job.quality === "final" ? "standard" : "draft", "--format", "webm", "--workers", String(HYPERFRAMES_WORKERS), "--output", `renders/hyperframes-${job.jobId}.webm`],
      env,
      (line) => {
        const match = line.match(/Capturing frame (\d+)\/(\d+)/);
        if (match) {
          const progress = 0.12 + Math.min(0.7, (Number(match[1]) / Math.max(1, Number(match[2]))) * 0.7);
          void update(job, { phase: `Rendu des images · ${match[1]}/${match[2]}`, progress });
        } else if (/Encoding video/i.test(line)) void update(job, { phase: "Encodage WebM", progress: 0.84 });
      },
      onResourceWaiting,
      onResourceAcquired,
    );

    await update(job, { phase: "Conversion MP4 locale", progress: 0.9 });
    const ffmpeg = process.platform === "win32" ? "ffmpeg.exe" : "ffmpeg";
    await run(ffmpeg, ["-y", "-i", sourceWebm(job.jobId), "-threads", "2", "-c:v", "libopenh264", "-pix_fmt", "yuv420p", "-r", "30", "-an", sourceMp4(job.jobId)], env, () => undefined, onResourceWaiting, onResourceAcquired);
    await mkdir(PUBLIC_ROOT, { recursive: true });
    await copyFile(sourceWebm(job.jobId), publicWebm(job.jobId));
    await copyFile(sourceMp4(job.jobId), publicMp4(job.jobId));
    await update(job, {
      status: "completed",
      phase: "Rendu terminé",
      progress: 1,
      output: {
        mp4Url: `/api/hyperframes/renders/${job.jobId}/file?format=mp4`,
        webmUrl: `/api/hyperframes/renders/${job.jobId}/file?format=webm`,
        fileName: `hyperframes-${job.jobId}.mp4`,
      },
      completedAt: new Date().toISOString(),
      error: "",
    });
  } catch (error) {
    await update(job, { status: "failed", phase: "Échec du rendu", progress: 0, error: error instanceof Error ? error.message : "Le rendu HyperFrames a échoué.", completedAt: new Date().toISOString() });
  } finally {
    activeJobId = "";
  }
}

export async function createHyperFramesRender({ projectId, quality = "preview", ownerId = "" } = /** @type {{ projectId?: string; quality?: string; ownerId?: string }} */ ({})) {
  if (!String(projectId || "").trim()) throw new Error("Le projet Studio est obligatoire pour lancer un rendu HyperFrames.");
  if (!String(ownerId || "").trim()) throw new Error("Le propriétaire du rendu est obligatoire.");
  if (activeJobId) throw new Error("Un rendu HyperFrames est déjà en cours sur cette machine.");
  const jobId = randomUUID();
  const job = {
    jobId,
    ownerId: String(ownerId).slice(0, 160),
    projectId: String(projectId).slice(0, 160),
    status: "queued",
    phase: "En attente",
    progress: 0,
    quality: quality === "final" ? "final" : "preview",
    output: null,
    error: "",
    createdAt: new Date().toISOString(),
    updatedAt: new Date().toISOString(),
    completedAt: null,
  };
  activeJobId = jobId;
  jobs.set(jobId, job);
  await persist(job);
  void execute(job);
  return publicJob(job);
}

export async function getHyperFramesRender(jobId, ownerId = "") {
  const job = jobs.get(jobId) || await readPersisted(jobId);
  if (!job || job.ownerId !== ownerId) return null;
  if ((job.status === "queued" || job.status === "running") && job.jobId !== activeJobId) {
    job.status = "failed";
    job.phase = "Échec du service local";
    job.error = "Le serveur local a été redémarré pendant le rendu. Relancez l’opération.";
    job.completedAt = new Date().toISOString();
    await persist(job);
  }
  return publicJob(job);
}

export async function getHyperFramesRenderFile(jobId, format, ownerId = "") {
  const job = await getHyperFramesRender(jobId, ownerId);
  if (!job || job.status !== "completed") return null;
  const filePath = format === "webm" ? publicWebm(jobId) : publicMp4(jobId);
  let fileStats;
  try { fileStats = await stat(filePath); } catch { return null; }
  return { filePath, size: fileStats.size, contentType: format === "webm" ? "video/webm" : "video/mp4", fileName: `hyperframes-${jobId}.${format}` };
}
