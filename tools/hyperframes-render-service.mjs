import { access, copyFile, mkdir, readFile, readdir, rm, stat, writeFile } from "node:fs/promises";
import { randomUUID } from "node:crypto";
import os from "node:os";
import path from "node:path";
import { spawn, spawnSync } from "node:child_process";
import { registerResourceProcess, resourceLeaseEnvironment, withResourceLease } from "./resource-scheduler.mjs";
import { terminateProcessTree } from "./local-process.mjs";
import { demosDirectory } from "./desktop-root.mjs";

const ROOT = path.join(process.cwd(), "work", "hyperframes-renders");
const LAB = path.join(process.cwd(), "work", "hyperframes-lab");
const PUBLIC_ROOT = path.join(demosDirectory(process.cwd()), "hyperframes-renders");
const PUBLIC_MOTION_ROOT = path.join(demosDirectory(process.cwd()), "motion-hyperframes");
const HYPERFRAMES_VERSION = "0.8.41";
const HYPERFRAMES_WORKERS = Math.max(1, Math.min(3, Number.parseInt(process.env.HYPERFRAMES_RENDER_WORKERS || "2", 10) || 2));
const HYPERFRAMES_RESOURCES = Object.freeze({ profile: "render", memoryMiB: 2304, cpuThreads: HYPERFRAMES_WORKERS + 1, locks: ["heavy-render"] });
const HYPERFRAMES_BROWSER_PROBE_RESOURCES = Object.freeze({ profile: "light", memoryMiB: 512, cpuThreads: 1, locks: [] });
const jobs = new Map();
let activeJobId = "";
let persistChain = Promise.resolve();

function jobDirectory(jobId) { return path.join(ROOT, jobId); }
function jobFile(jobId) { return path.join(jobDirectory(jobId), "job.json"); }
function sourceWebm(jobId) { return path.join(LAB, "renders", `hyperframes-${jobId}.webm`); }
function sourceMp4(jobId) { return path.join(LAB, "renders", `hyperframes-${jobId}.mp4`); }
function publicMp4(jobId) { return path.join(PUBLIC_ROOT, `hyperframes-${jobId}.mp4`); }
function publicWebm(jobId) { return path.join(PUBLIC_ROOT, `hyperframes-${jobId}.webm`); }
function publicMov(jobId) { return path.join(PUBLIC_ROOT, `hyperframes-${jobId}.mov`); }
function publicRenderFile(jobId, format) { return format === "mov" ? publicMov(jobId) : format === "mp4" ? publicMp4(jobId) : publicWebm(jobId); }

function publicJob(job) {
  return {
    jobId: job.jobId,
    projectId: job.projectId,
    status: job.status,
    phase: job.phase,
    progress: job.progress,
    quality: job.quality,
    outputFormat: job.outputFormat || "webm",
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
    if (entry.isFile() && names.has(entry.name.toLowerCase())) {
      const usable = await usableExecutable(candidate, true);
      if (usable) return usable;
    }
    if (entry.isDirectory()) {
      const found = await findExecutable(candidate, names, depth + 1);
      if (found) return found;
    }
  }
  return "";
}

/**
 * Un navigateur n'est retenu que s'il peut réellement démarrer.
 * Les builds « Chrome for Testing » (ceux posés par `hyperframes browser` dans le cache)
 * chargent `icudtl.dat` à côté de l'exécutable : si ce fichier manque, le téléchargement a
 * été tronqué et le launch meurt sur « Invalid file descriptor to ICU data received ». Les
 * navigateurs installés dans Program Files intègrent leurs données ICU et ne sont pas testés.
 */
async function usableExecutable(candidate, requireIcuData = false) {
  if (!candidate) return "";
  try { if (!(await stat(candidate)).isFile()) return ""; } catch { return ""; }
  if (requireIcuData) {
    try { await stat(path.join(path.dirname(candidate), "icudtl.dat")); } catch { return ""; }
  }
  const probeDirectory = path.join(os.tmpdir(), `track-content-hyperframes-probe-${randomUUID()}`);
  try {
    await mkdir(probeDirectory);
    const usable = await withResourceLease(HYPERFRAMES_BROWSER_PROBE_RESOURCES, () => {
      const version = spawnSync(candidate, ["--version"], { encoding: "utf8", windowsHide: true, timeout: 15_000, maxBuffer: 1024 * 1024 });
      if (version.error || version.status !== 0 || !/(?:Chrome|Chromium|Edge)/iu.test(`${version.stdout || ""}${version.stderr || ""}`)) return false;
      const page = spawnSync(candidate, [
        "--headless",
        "--disable-gpu",
        "--disable-extensions",
        "--disable-background-networking",
        "--no-first-run",
        "--no-default-browser-check",
        "--no-sandbox",
        "--dump-dom",
        "about:blank",
        `--user-data-dir=${probeDirectory}`,
      ], { encoding: "utf8", windowsHide: true, timeout: 15_000, maxBuffer: 1024 * 1024 });
      return !page.error && page.status === 0 && /<html\b/iu.test(page.stdout || "");
    });
    if (!usable) return "";
    return candidate;
  } catch {
    return "";
  } finally {
    const tempRoot = path.resolve(os.tmpdir());
    const target = path.resolve(probeDirectory);
    const relative = path.relative(tempRoot, target);
    if (relative && relative !== ".." && !relative.startsWith(`..${path.sep}`) && !path.isAbsolute(relative)) {
      await rm(target, { recursive: true, force: true }).catch(() => undefined);
    }
  }
}

function systemBrowserCandidates() {
  const roots = [process.env.PROGRAMFILES, process.env["ProgramFiles(x86)"], process.env.LOCALAPPDATA]
    .filter((value) => typeof value === "string" && value.length > 0);
  const layouts = [
    path.join("Google", "Chrome", "Application", "chrome.exe"),
    path.join("Microsoft", "Edge", "Application", "msedge.exe"),
  ];
  return roots.flatMap((root) => layouts.map((layout) => path.join(root, layout)));
}

async function resolveBrowserPath() {
  const configured = process.env.HYPERFRAMES_BROWSER_PATH || "";
  if (configured) {
    const usable = await usableExecutable(configured, /(?:^|[\\/])\.cache[\\/]hyperframes[\\/]/iu.test(configured));
    if (usable) return usable;
  }
  const cached = await findExecutable(
    path.join(os.homedir(), ".cache", "hyperframes", "chrome"),
    new Set(["chrome-headless-shell.exe", "chrome-headless-shell", "chrome.exe", "chrome"]),
  );
  if (cached) return cached;
  const puppeteerCache = process.env.PUPPETEER_CACHE_DIR || path.join(os.homedir(), ".cache", "puppeteer");
  const puppeteerCached = await findExecutable(
    path.join(puppeteerCache, "chrome-headless-shell"),
    new Set(["chrome-headless-shell.exe", "chrome-headless-shell"]),
  );
  if (puppeteerCached) return puppeteerCached;
  for (const candidate of systemBrowserCandidates()) {
    // Le CLI HyperFrames vérifie lui-même `--version`; un navigateur ne doit pas être
    // sélectionné si ce même contrôle de compatibilité expire avant le rendu.
    const usable = await usableExecutable(candidate);
    if (usable) return usable;
  }
  return "";
}

/** Signature d'erreur qui signifie « le navigateur n'a pas démarré » plutôt que « la composition est fausse ». */
const BROWSER_FAILURE = /ICU data|Failed to launch the browser|cannot start|Browser process|No browser found|signal SIGKILL|ETIMEDOUT/iu;

function isBrowserFailure(error) {
  return BROWSER_FAILURE.test(String(error?.message || "")) || BROWSER_FAILURE.test(String(error?.output || ""));
}

function run(command, args, env, onLine, onWaiting = () => undefined, onAcquired = () => undefined, cwd = LAB) {
  return withResourceLease(HYPERFRAMES_RESOURCES, () => new Promise((resolve, reject) => {
    const child = spawn(command, args, { cwd, env: resourceLeaseEnvironment(env), shell: process.platform === "win32" && command.toLowerCase().endsWith(".cmd"), windowsHide: true });
    let unregisterChild = () => undefined;
    let cancellationError = null;
    const cancellationFile = String(env.TRACK_AGENT_CANCEL_FILE || "").trim();
    const cancellationPoll = cancellationFile ? setInterval(async () => {
      if (cancellationError) return;
      try {
        await access(cancellationFile);
        cancellationError = Object.assign(new Error("Rendu HyperFrames annulé; les sorties partielles vont être nettoyées."), { code: "ABORT_ERR" });
        terminateProcessTree(child);
      } catch (error) {
        if (error?.code !== "ENOENT") process.stderr.write(`Lecture du signal d’annulation impossible : ${error.message || error}\n`);
      }
    }, 200) : null;
    cancellationPoll?.unref?.();
    if (child.pid) void registerResourceProcess(child.pid).then((release) => { unregisterChild = release; }).catch(() => undefined);
    let buffer = "";
    // Le CLI HyperFrames écrit son diagnostic sur stderr : sans ces dernières lignes,
    // un échec remontait comme « pnpm.cmd a terminé avec le code 1 », inutilisable.
    const tail = [];
    const remember = (line) => { tail.push(line); if (tail.length > 24) tail.shift(); };
    const consume = (chunk) => {
      buffer += String(chunk);
      const lines = buffer.split(/\r\n|\n|\r/);
      buffer = lines.pop() || "";
      for (const line of lines) { remember(line); onLine(line); }
    };
    child.stdout.on("data", consume);
    child.stderr.on("data", consume);
    child.on("error", (error) => { if (cancellationPoll) clearInterval(cancellationPoll); reject(error); });
    child.on("close", (code) => {
      if (cancellationPoll) clearInterval(cancellationPoll);
      void unregisterChild();
      if (buffer) { remember(buffer); onLine(buffer); }
      if (cancellationError) reject(cancellationError);
      else if (code === 0) resolve();
      else {
        const detail = tail.filter((line) => line.trim()).slice(-24).join(" | ").replace(/\s+/gu, " ").slice(-2400);
        reject(new Error(`${path.basename(command)} a terminé avec le code ${code ?? "inconnu"}${detail ? ` · ${detail}` : ""}.`));
      }
    });
  }), { onWaiting, onAcquired });
}

async function resolvePackagedRuntime() {
  const desktopRuntime = Boolean(process.env.TRACK_CONTENT_DESKTOP_RUNTIME_DIR
    || process.env.TRACK_CONTENT_DESKTOP_RESOURCES_DIR
    || process.env.TRACK_CONTENT_DESKTOP_DATA_DIR);
  if (!desktopRuntime) return null;
  const { resolveRuntime } = await import("./desktop-runtime-paths.mjs");
  const runtime = resolveRuntime();
  const manifest = JSON.parse(await readFile(runtime.enginePackage, "utf8"));
  if (manifest.version !== HYPERFRAMES_VERSION) {
    throw new Error(`HyperFrames Desktop ${HYPERFRAMES_VERSION} requis; version détectée : ${manifest.version || "inconnue"}.`);
  }
  await Promise.all([runtime.engineEntry, runtime.browser, runtime.ffmpeg].map((file) => access(file)));
  return runtime;
}

function update(job, patch) {
  Object.assign(job, patch, { updatedAt: new Date().toISOString() });
  jobs.set(job.jobId, job);
  return persist(job);
}

async function execute(job) {
  const env = {
    ...process.env,
    HYPERFRAMES_NO_TELEMETRY: "1",
    // VP9 alpha encodes of long, full-resolution compositions exceed HyperFrames' 10-minute default.
    FFMPEG_ENCODE_TIMEOUT_MS: process.env.FFMPEG_ENCODE_TIMEOUT_MS || String(30 * 60 * 1000),
    PRODUCER_ENABLE_CHUNKED_ENCODE: process.env.PRODUCER_ENABLE_CHUNKED_ENCODE || "true",
  };
  const pnpm = process.platform === "win32" ? "pnpm.cmd" : "pnpm";
  const onResourceWaiting = () => { void update(job, { status: "queued", phase: "En attente du budget RAM/CPU partagé" }); };
  const onResourceAcquired = () => { void update(job, { status: "running" }); };
  try {
    await update(job, { status: "running", phase: "Préparation du moteur local", progress: 0.04 });
    const packagedRuntime = await resolvePackagedRuntime();
    let browser = packagedRuntime
      ? await usableExecutable(packagedRuntime.browser)
      : await resolveBrowserPath();
    if (!browser) {
      if (packagedRuntime) throw new Error("Chrome Headless Shell livré avec Desktop ne démarre pas; aucun téléchargement ne sera lancé.");
      await run(pnpm, ["dlx", `hyperframes@${HYPERFRAMES_VERSION}`, "browser", "ensure"], env, () => undefined, onResourceWaiting, onResourceAcquired);
      browser = await resolveBrowserPath();
    }
    if (browser) env.HYPERFRAMES_BROWSER_PATH = browser;
    const cli = packagedRuntime
      ? { command: packagedRuntime.node, prefix: [packagedRuntime.engineEntry] }
      : { command: pnpm, prefix: ["dlx", `hyperframes@${HYPERFRAMES_VERSION}`] };

    await update(job, { phase: "Validation de la composition", progress: 0.08 });
    const cwd = job.projectDirectory || LAB;
    const checkArgs = ["check", "--no-browser-gpu", ...(job.checkContrast === false ? ["--no-contrast"] : [])];
    await run(cli.command, [...cli.prefix, ...checkArgs], env, () => undefined, onResourceWaiting, onResourceAcquired, cwd);

    await update(job, { phase: "Rendu des images", progress: 0.12 });
    const renderArgs = [
      "render",
      "--no-browser-gpu",
      "--quality",
      job.quality === "final" ? "standard" : "draft",
      "--format",
      job.outputFormat || "webm",
      "--workers",
      String(HYPERFRAMES_WORKERS),
      "--output",
      job.outputRenderRelative || job.outputWebmRelative || `renders/hyperframes-${job.jobId}.webm`,
    ];
    const onRenderLine = (line) => {
      const match = line.match(/Capturing frame (\d+)\/(\d+)/);
      if (match) {
        const progress = 0.12 + Math.min(0.7, (Number(match[1]) / Math.max(1, Number(match[2]))) * 0.7);
        void update(job, { phase: `Rendu des images · ${match[1]}/${match[2]}`, progress });
      } else if (/Encoding video/i.test(line)) void update(job, { phase: `Encodage ${String(job.outputFormat || "webm").toUpperCase()}`, progress: 0.84 });
    };
    try {
      await run(cli.command, [...cli.prefix, ...renderArgs], env, onRenderLine, onResourceWaiting, onResourceAcquired, cwd);
    } catch (error) {
      // Un cache de navigateur tronqué passe `--version` mais meurt au launch : on le
      // re-sécurise une seule fois, et seulement si la signature est navigateur. Une
      // composition invalide doit échouer sans coût de re-téléchargement.
      if (!isBrowserFailure(error)) throw error;
      if (packagedRuntime) throw error;
      await update(job, { phase: "Réparation du navigateur local", progress: 0.1 });
      await run(pnpm, ["dlx", `hyperframes@${HYPERFRAMES_VERSION}`, "browser", "ensure", "--force"], env, () => undefined, onResourceWaiting, onResourceAcquired);
      const repaired = await resolveBrowserPath();
      if (repaired) env.HYPERFRAMES_BROWSER_PATH = repaired;
      await run(cli.command, [...cli.prefix, ...renderArgs], env, onRenderLine, onResourceWaiting, onResourceAcquired, cwd);
    }

    const outputFormat = job.outputFormat || "webm";
    const renderRelativePath = job.outputRenderRelative || job.outputWebmRelative;
    const inputRender = job.projectDirectory ? path.join(job.projectDirectory, renderRelativePath) : sourceWebm(job.jobId);
    const outputMp4 = job.projectDirectory ? path.join(job.projectDirectory, job.outputMp4Relative) : sourceMp4(job.jobId);
    if (job.includeMp4 !== false) {
      await update(job, { phase: "Conversion MP4 locale", progress: 0.9 });
      const ffmpeg = packagedRuntime?.ffmpeg || (process.platform === "win32" ? "ffmpeg.exe" : "ffmpeg");
      const audioArgs = job.includeAudio ? ["-c:a", "aac", "-b:a", "192k"] : ["-an"];
      const scaleArgs = job.outputWidth && job.outputHeight && (job.outputWidth !== job.width || job.outputHeight !== job.height)
        ? ["-vf", `scale=${job.outputWidth}:${job.outputHeight}:flags=lanczos`]
        : [];
      await run(ffmpeg, ["-y", "-i", inputRender, "-threads", "2", ...scaleArgs, "-c:v", "libopenh264", ...audioArgs, "-pix_fmt", "yuv420p", "-r", String(job.fps || 30), outputMp4], env, () => undefined, onResourceWaiting, onResourceAcquired, cwd);
    }
    await mkdir(PUBLIC_ROOT, { recursive: true });
    await copyFile(inputRender, publicRenderFile(job.jobId, outputFormat));
    if (job.includeMp4 !== false) await copyFile(outputMp4, publicMp4(job.jobId));
    await update(job, {
      status: "completed",
      phase: "Rendu terminé",
      progress: 1,
      output: {
        ...(job.includeMp4 !== false ? { mp4Url: `/api/hyperframes/render/${job.jobId}/file?format=mp4` } : {}),
        ...(outputFormat === "mov" ? { movUrl: `/api/hyperframes/render/${job.jobId}/file?format=mov` } : { webmUrl: `/api/hyperframes/render/${job.jobId}/file?format=webm` }),
        fileName: `${job.fileBaseName || `hyperframes-${job.jobId}`}.${job.includeMp4 !== false ? "mp4" : outputFormat}`,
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

/** @typedef {{ projectId?: string; quality?: string; ownerId?: string; compositionHtml?: string; compositionId?: string; outputName?: string; outputFormat?: "webm" | "mov"; durationSeconds?: number; width?: number; height?: number; outputWidth?: number; outputHeight?: number; fps?: number; includeAudio?: boolean; includeMp4?: boolean; checkContrast?: boolean }} HyperFramesCompositionRenderOptions */
/** Queue a generated, seekable HyperFrames composition without touching the shared lab. */
/** @param {HyperFramesCompositionRenderOptions} options */
export async function createHyperFramesCompositionRender(options = {}) {
  const { projectId, quality = "preview", ownerId = "", compositionHtml = "", compositionId = "motion-template", outputName = "hyperframes", outputFormat = "webm", durationSeconds = 0, width = 0, height = 0, outputWidth = 0, outputHeight = 0, fps = 30, includeAudio = false, includeMp4 = true, checkContrast = true } = options;
  if (!String(projectId || "").trim()) throw new Error("Le projet Studio est obligatoire pour lancer un rendu HyperFrames.");
  if (!String(ownerId || "").trim()) throw new Error("Le propriétaire du rendu est obligatoire.");
  if (activeJobId) throw new Error("Un rendu HyperFrames est déjà en cours sur cette machine.");
  const safeCompositionId = String(compositionId || "");
  if (!new Set(["webm", "mov"]).has(outputFormat)) throw new Error("Le format HyperFrames doit être WebM ou MOV alpha.");
  const safeOutputName = String(outputName || "hyperframes").replace(/[^a-z0-9-]+/giu, "-").replace(/^-+|-+$/gu, "").slice(0, 48) || "hyperframes";
  if (!/^[a-z][a-z0-9-]{0,63}$/u.test(safeCompositionId)
    || typeof compositionHtml !== "string"
    || !compositionHtml.includes(`data-composition-id="${safeCompositionId}"`)
    || !compositionHtml.includes("window.__timelines")) {
    throw new Error("La composition HyperFrames générée est invalide.");
  }
  const safeDuration = Math.max(1, Math.min(180, Number(durationSeconds) || 0));
  const safeWidth = [540, 960, 1080, 1920].includes(Number(width)) ? Number(width) : 540;
  const safeHeight = [540, 960, 1080, 1920].includes(Number(height)) ? Number(height) : 960;
      // La réduction d'aperçu est un post-traitement : elle ne
  // doit jamais changer le cadre compose, sinon la mise en page diverge du rendu final.
  const safeOutputWidth = [540, 960, 1080, 1920].includes(Number(outputWidth)) ? Number(outputWidth) : safeWidth;
  const safeOutputHeight = [540, 960, 1080, 1920].includes(Number(outputHeight)) ? Number(outputHeight) : safeHeight;
  const safeFps = Math.max(24, Math.min(60, Math.round(Number(fps) || 30)));
  const jobId = randomUUID();
  const projectDirectory = path.join(jobDirectory(jobId), "project");
  const vendorDirectory = path.join(projectDirectory, "vendor");
  const renderDirectory = path.join(projectDirectory, "renders");
  await mkdir(vendorDirectory, { recursive: true });
  await mkdir(renderDirectory, { recursive: true });
  await Promise.all([
    writeFile(path.join(projectDirectory, "index.html"), compositionHtml, "utf8"),
    copyFile(path.join(PUBLIC_MOTION_ROOT, "gsap.min.js"), path.join(vendorDirectory, "gsap.min.js")),
    copyFile(path.join(PUBLIC_MOTION_ROOT, "tailwind.css"), path.join(vendorDirectory, "tailwind.css")),
  ]);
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
    projectDirectory,
    outputFormat,
    outputRenderRelative: `renders/${safeOutputName}-${jobId}.${outputFormat}`,
    outputWebmRelative: `renders/${safeOutputName}-${jobId}.webm`,
    outputMp4Relative: `renders/${safeOutputName}-${jobId}.mp4`,
    durationSeconds: safeDuration,
    width: safeWidth,
    height: safeHeight,
    outputWidth: safeOutputWidth,
    outputHeight: safeOutputHeight,
    fps: safeFps,
    includeAudio: Boolean(includeAudio),
    includeMp4: Boolean(includeMp4),
    checkContrast: Boolean(checkContrast),
    compositionId: safeCompositionId,
    fileBaseName: `${safeOutputName}-${jobId}`,
  };
  activeJobId = jobId;
  jobs.set(jobId, job);
  await persist(job);
  void execute(job);
  return publicJob(job);
}

/** @param {HyperFramesCompositionRenderOptions} options */
export async function createHyperFramesMotionRender(options = {}) {
  return createHyperFramesCompositionRender({ ...options, compositionId: "motion-template", outputName: "motion-hyperframes" });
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
  if (!new Set(["mp4", "webm", "mov"]).has(format)) return null;
  if (format === "mov" && job.outputFormat !== "mov") return null;
  if (format === "webm" && (job.outputFormat || "webm") !== "webm") return null;
  const filePath = publicRenderFile(jobId, format);
  let fileStats;
  try { fileStats = await stat(filePath); } catch { return null; }
  return { filePath, size: fileStats.size, contentType: format === "webm" ? "video/webm" : format === "mov" ? "video/quicktime" : "video/mp4", fileName: `${job.fileBaseName || `hyperframes-${jobId}`}.${format}` };
}

export function shouldCleanupHyperFramesRender(job) {
  if (job?.status === "completed") return true;
  return job?.status === "failed" && /annul(?:é|e)/iu.test(String(job.error || ""));
}

export async function cleanupHyperFramesRender(jobId, ownerId = "") {
  const job = await getHyperFramesRender(jobId, ownerId);
  if (!job || job.status === "queued" || job.status === "running") return false;
  await Promise.all([
    rm(jobDirectory(jobId), { recursive: true, force: true }),
    rm(publicMp4(jobId), { force: true }),
    rm(publicWebm(jobId), { force: true }),
    rm(publicMov(jobId), { force: true }),
  ]);
  jobs.delete(jobId);
  return true;
}
