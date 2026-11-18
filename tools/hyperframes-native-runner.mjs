#!/usr/bin/env node

import { createHash, randomUUID } from "node:crypto";
import { constants as fsConstants, existsSync } from "node:fs";
import { access, lstat, mkdir, readFile, readdir, realpath, rm, stat, statfs, unlink, writeFile } from "node:fs/promises";
import { createReadStream } from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawn, spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { registerResourceProcess, resourceLeaseEnvironment, verifyResourceLease } from "./resource-scheduler.mjs";
import { resolveCanonicalHyperFramesProject } from "./hyperframes-project.mjs";
import { desktopDataRoot } from "./desktop-data-root.mjs";
import { terminateProcessTree } from "./local-process.mjs";
import { HYPERFRAMES_RENDER_RESOURCES } from "./hyperframes-render-resources.mjs";
import { relativePathOnDisk, samePathOnDisk } from "./canonical-paths.mjs";

const SOURCE_ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const DATA_ROOT = path.resolve(process.env.TRACK_CONTENT_DESKTOP_DATA_DIR || "");
const RESOURCE_ROOT = path.resolve(process.env.TRACK_CONTENT_DESKTOP_RESOURCES_DIR || path.join(SOURCE_ROOT, "native", "track-content-desktop", "resources"));
const PACKAGED_RUNTIME_ROOT = path.join(SOURCE_ROOT, "native", "track-content-desktop", "runtime");
const EXPECTED_HYPERFRAMES_VERSION = "0.8.41";
const MAX_PROJECT_ID = 120;
const MAX_RENDER_WORKERS = 4;

export function parseArgs(argv) {
  const allowed = new Set(["action", "project-id", "quality"]);
  const values = {};
  for (let index = 0; index < argv.length; index += 2) {
    const flag = argv[index];
    const value = argv[index + 1];
    if (!flag?.startsWith("--") || !allowed.has(flag.slice(2)) || value === undefined || value.startsWith("--")) {
      throw new Error("Options refusées : seules --action, --project-id et --quality sont autorisées.");
    }
    const key = flag.slice(2);
    if (Object.hasOwn(values, key)) throw new Error(`Option répétée : ${flag}.`);
    values[key] = value;
  }
  if (!new Set(["preflight", "render"]).has(values.action)) throw new Error("action doit être preflight ou render.");
  if (!values["project-id"] || values["project-id"].length > MAX_PROJECT_ID || /[\r\n\0]/u.test(values["project-id"])) throw new Error("project-id est absent ou invalide.");
  if (!new Set(["preview", "final"]).has(values.quality)) throw new Error("quality doit être preview ou final.");
  return { action: values.action, projectId: values["project-id"], quality: values.quality };
}

async function hashFile(filePath) {
  const digest = createHash("sha256");
  for await (const chunk of createReadStream(filePath)) digest.update(chunk);
  return digest.digest("hex");
}

export function resolveRuntime({
  resourcesRoot = RESOURCE_ROOT,
  runtimeRoot = process.env.TRACK_CONTENT_DESKTOP_RUNTIME_DIR,
  env = process.env,
  platform = process.platform,
  packagedRuntimeRoot = PACKAGED_RUNTIME_ROOT,
} = {}) {
  const configuredRuntimeRoot = String(runtimeRoot || "");
  const hasEnginePackage = (root) => Boolean(root) && existsSync(path.join(root, "hyperframes", "node_modules", "hyperframes", "package.json"));
  const resolvedRuntimeRoot = hasEnginePackage(configuredRuntimeRoot)
    ? configuredRuntimeRoot
    : hasEnginePackage(packagedRuntimeRoot)
      ? String(packagedRuntimeRoot)
      : configuredRuntimeRoot;
  const packagedHyperFramesRoot = path.join(resolvedRuntimeRoot, "hyperframes");
  const resourcesHyperFramesRoot = path.join(resourcesRoot, "hyperframes");
  const hasPackagedEngine = hasEnginePackage(resolvedRuntimeRoot);
  const hyperFramesRoot = hasPackagedEngine ? packagedHyperFramesRoot : resourcesHyperFramesRoot;
  const engineRoot = path.join(hyperFramesRoot, "node_modules", "hyperframes");
  const enginePackage = path.join(engineRoot, "package.json");
  const engineEntry = path.join(engineRoot, "bin", "hyperframes.mjs");
  const browserName = platform === "win32" ? "chrome-headless-shell.exe" : "chrome-headless-shell";
  const browser = String(env.HYPERFRAMES_BROWSER_PATH || path.join(hyperFramesRoot, "chrome", browserName));
  const node = String(env.TRACK_CONTENT_DESKTOP_NODE || process.execPath);
  const runtimeFfmpeg = path.join(resolvedRuntimeRoot, platform === "win32" ? "ffmpeg.exe" : "ffmpeg");
  const resourcesFfmpeg = path.join(resourcesRoot, "runtime", platform === "win32" ? "ffmpeg.exe" : "ffmpeg");
  const bundledFfmpeg = existsSync(runtimeFfmpeg) ? runtimeFfmpeg : resourcesFfmpeg;
  const ffmpeg = String(env.TRACK_CONTENT_DESKTOP_FFMPEG_PATH || (existsSync(bundledFfmpeg) ? bundledFfmpeg : (platform === "win32" ? "ffmpeg.exe" : "ffmpeg")));
  const runtimeFfprobe = path.join(resolvedRuntimeRoot, platform === "win32" ? "ffprobe.exe" : "ffprobe");
  const resourcesFfprobe = path.join(resourcesRoot, "runtime", platform === "win32" ? "ffprobe.exe" : "ffprobe");
  const bundledFfprobe = existsSync(runtimeFfprobe) ? runtimeFfprobe : resourcesFfprobe;
  const ffprobe = String(env.TRACK_CONTENT_DESKTOP_FFPROBE_PATH || (existsSync(bundledFfprobe) ? bundledFfprobe : (platform === "win32" ? "ffprobe.exe" : "ffprobe")));
  return { engineRoot, enginePackage, engineEntry, browser, node, ffmpeg, ffprobe };
}

export function resolveDesktopDataRoot(env = process.env) {
  let expected;
  try {
    const userProfile = env.USERPROFILE || env.HOME || (env === process.env ? os.homedir() : "");
    const primary = path.resolve(desktopDataRoot({ USERPROFILE: userProfile }));
    const configured = String(env.TRACK_CONTENT_DESKTOP_DATA_DIR || "").trim();
    expected = primary;
    // Rust canonicalize() may pass a Win32 \\?\ path. Compare both paths in the same namespace.
    const configuredIsPrimary = configured && samePathOnDisk(configured, primary);
    if (env.TRACK_WORKTREE_IS_PRIMARY === "0" && configuredIsPrimary) {
      throw new Error("Un worktree secondaire doit utiliser son profil Desktop isolé.");
    }
    if (env.TRACK_WORKTREE_IS_PRIMARY === "1" && configured && !configuredIsPrimary) {
      throw new Error("Le worktree principal doit utiliser son profil Desktop configuré.");
    }
    if (configured && !configuredIsPrimary) {
      const worktreeRoot = path.join(userProfile, ".track-content", "worktrees");
      const relative = relativePathOnDisk(worktreeRoot, configured);
      const parts = relative.split(path.sep);
      const validSecondary = parts.length === 3
        && /^[0-9a-f]{16}$/iu.test(parts[0])
        && parts[1] === "TrackContent"
        && parts[2] === "Desktop"
        && (!env.TRACK_WORKTREE_ID || parts[0].toLowerCase() === String(env.TRACK_WORKTREE_ID).toLowerCase());
      if (!validSecondary) throw new Error(`Le dossier de données partagé doit être le profil primaire ${primary} ou un profil isolé de worktree.`);
      expected = path.resolve(configured);
    }
  } catch (error) {
    return { path: "", ready: false, reason: error instanceof Error ? error.message : String(error) };
  }
  const configured = String(env.TRACK_CONTENT_DESKTOP_DATA_DIR || expected).trim();
  if (!path.isAbsolute(configured) || !samePathOnDisk(configured, expected)) {
    return { path: expected, ready: false, reason: `Le dossier de données partagé doit être ${expected}.` };
  }
  return { path: expected, ready: true, reason: expected };
}

async function readProject(projectId, dataRoot) {
  const { DatabaseSync } = await import("node:sqlite");
  const file = path.join(dataRoot, "track-content.db");
  const database = new DatabaseSync(file, { readOnly: true });
  try {
    const project = database.prepare(`
      SELECT folder_id, project_id, title, draft_id, archived, link_status,
             observed_capcut_title, link_issue
      FROM project_registry
      WHERE project_id = ?
    `).get(projectId);
    return project ? {
      folderId: project.folder_id,
      projectId: project.project_id,
      title: project.title,
      draftId: project.draft_id || "",
      archived: project.archived === 1,
      linkStatus: project.link_status,
      observedCapcutTitle: project.observed_capcut_title || "",
      linkIssue: project.link_issue || "",
    } : null;
  } finally { database.close(); }
}

async function safeDirectory(root, target, create = false) {
  const rootReal = await realpath(root);
  const relative = path.relative(path.resolve(root), path.resolve(target));
  if (!relative || relative === ".." || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)) throw new Error("Le chemin de résultat sort des données Desktop.");
  let current = rootReal;
  for (const segment of relative.split(path.sep)) {
    current = path.join(current, segment);
    if (create) await mkdir(current).catch((error) => { if (error.code !== "EEXIST") throw error; });
    const info = await lstat(current);
    if (!info.isDirectory() || info.isSymbolicLink()) throw new Error(`Le résultat contient un lien symbolique ou un élément non dossier : ${current}`);
    current = await realpath(current);
    const contained = path.relative(rootReal, current);
    if (!contained || contained === ".." || contained.startsWith(`..${path.sep}`) || path.isAbsolute(contained)) throw new Error("Le résultat sort des données Desktop après résolution des liens.");
  }
  return current;
}

async function createProgressWriter(projectId, quality, dataRoot = DATA_ROOT) {
  const runId = String(process.env.TRACK_AGENT_SCRIPT_RUN_ID || "");
  if (!/^agent-run-[0-9a-f-]{36}$/iu.test(runId)) return async () => undefined;
  const directory = path.join(dataRoot, "agent-progress", "hyperframes");
  await safeDirectory(dataRoot, directory, true);
  const file = path.join(directory, `${createHash("sha256").update(projectId).digest("hex").slice(0, 24)}-${runId}.json`);
  let lastKey = "";
  let chain = Promise.resolve();
  return (phase, progress, status = "running", error = "") => {
    const normalized = Math.max(0, Math.min(1, Number(progress) || 0));
    const key = `${status}\0${phase}\0${Math.floor(normalized * 20)}\0${error}`;
    if (key === lastKey) return chain;
    lastKey = key;
    chain = chain.then(() => writeFile(file, `${JSON.stringify({ schemaVersion: 1, toolId: "hyperframes", projectId, runId, quality, status, phase, progress: normalized, updatedAt: new Date().toISOString(), error })}\n`, "utf8"));
    return chain;
  };
}

function checkExecutable(filePath, label) {
  const result = spawnSync(filePath, ["-version"], { encoding: "utf8", windowsHide: true, timeout: 10_000 });
  return !result.error && result.status === 0
    ? { ready: true, detail: `${label} exécutable.` }
    : { ready: false, detail: result.error?.message || `${label} absent ou non exécutable.` };
}

function checkH264(ffmpeg) {
  const result = spawnSync(ffmpeg, ["-hide_banner", "-encoders"], { encoding: "utf8", windowsHide: true, timeout: 15_000 });
  if (result.error || result.status !== 0) return { ready: false, encoder: "", supportsLibX264: false, detail: result.error?.message || "Impossible de lire les encodeurs FFmpeg." };
  const encoders = `${result.stdout || ""}\n${result.stderr || ""}`;
  const encoder = ["libopenh264", "libx264"].find((candidate) => new RegExp(`\\b${candidate}\\b`, "u").test(encoders));
  const supportsLibX264 = /\blibx264\b/u.test(encoders);
  return encoder
    ? { ready: true, encoder, supportsLibX264, detail: `Encodeur logiciel ${encoder} disponible${supportsLibX264 ? "; libx264 est aussi compilé" : ""}.` }
    : { ready: false, encoder: "", supportsLibX264, detail: "Aucun encodeur H.264 logiciel libopenh264/libx264 n’est disponible." };
}

function probeAudioTrack(ffmpeg, filePath) {
  const result = spawnSync(ffmpeg, ["-hide_banner", "-i", filePath], { encoding: "utf8", windowsHide: true, timeout: 10_000 });
  return !result.error && /\bAudio:/iu.test(`${result.stdout || ""}\n${result.stderr || ""}`);
}

export async function preflightHyperFrames({
  projectId,
  quality,
  env = process.env,
  projectsRoot = path.resolve(env.TRACK_CONTENT_PROJECT_ROOT || path.join(SOURCE_ROOT, "project")),
  packagedRuntimeRoot = PACKAGED_RUNTIME_ROOT,
} = {}) {
  const checks = [];
  const blockers = [];
  const add = (id, label, ready, detail) => {
    checks.push({ id, label, ready, detail });
    if (!ready) blockers.push(`${label} — ${detail}`);
  };
  const data = resolveDesktopDataRoot(env);
  add("data-root", "Bibliothèque Desktop", data.ready, data.reason);
  if (!data.ready) return { format: "track-content-hyperframes-preflight", schemaVersion: 1, projectId, quality, ready: false, checks, blockers };

  let project = null;
  try { project = await readProject(projectId, data.path); }
  catch (error) { add("project-database", "Base du projet", false, error instanceof Error ? error.message : String(error)); }
  const projectReady = Boolean(project)
    && !project.archived
    && project.linkStatus === "verified"
    && project.draftId
    && project.observedCapcutTitle === project.title
    && !project.linkIssue;
  if (!checks.some((check) => check.id === "project-database")) add(
    "project",
    "Identité Desktop synchronisée",
    projectReady,
    projectReady
      ? `${project.folderId} · ${project.title} · liaison CapCut vérifiée`
      : project
        ? `${project.folderId} · ${project.title} · liaison ${project.linkStatus}${project.linkIssue ? ` : ${project.linkIssue}` : ""}`
        : `Le projectId ${projectId} n’existe pas dans le registre Desktop synchronisé.`,
  );

  let canonicalProject = null;
  try {
    canonicalProject = await resolveCanonicalHyperFramesProject(projectId, { projectsRoot });
    const exactCanonicalIdentity = Boolean(project)
      && project.folderId === canonicalProject.folderId
      && project.projectId === canonicalProject.projectId
      && project.title === canonicalProject.title
      && project.draftId === canonicalProject.draftId;
    add("canonical-project", "Identité canonique", exactCanonicalIdentity,
      exactCanonicalIdentity
        ? `${canonicalProject.folderId} · ${canonicalProject.title} · ${canonicalProject.projectId}`
        : project ? `L’identité project/${canonicalProject.folderId}/Info.md ne correspond pas exactement au registre Desktop.` : "Le projet du registre Desktop est indisponible.");
  } catch (error) {
    add("canonical-project", "Identité canonique", false, error instanceof Error ? error.message : String(error));
  }
  const compositionRoot = canonicalProject?.compositionRoot || "";
  let compositionReady = false;
  try {
    const root = await realpath(compositionRoot);
    const info = await lstat(path.join(root, "index.html"));
    const config = await lstat(path.join(root, "hyperframes.json"));
    const gsap = await lstat(path.join(root, "vendor", "gsap.min.js"));
    compositionReady = info.isFile() && !info.isSymbolicLink() && config.isFile() && !config.isSymbolicLink() && gsap.isFile() && !gsap.isSymbolicLink();
  } catch { /* shown as one preflight blocker below */ }
  add("composition", "Composition du projet actif", compositionReady,
    compositionReady ? compositionRoot : `Composition du projet introuvable. Prépare index.html, hyperframes.json et vendor/gsap.min.js dans ${compositionRoot || "le dossier canonique production/hyperframes"}.`);
  let audioTrackPresent = false;
  try {
    const html = await readFile(path.join(compositionRoot, "index.html"), "utf8");
    audioTrackPresent = /<audio\b[^>]*\bsrc\s*=/iu.test(html);
  } catch { /* the composition check above reports a missing file */ }

  const resourcesRoot = String(env.TRACK_CONTENT_DESKTOP_RESOURCES_DIR || path.join(SOURCE_ROOT, "native", "track-content-desktop", "resources"));
  const runtime = resolveRuntime({ resourcesRoot, runtimeRoot: env.TRACK_CONTENT_DESKTOP_RUNTIME_DIR, env, packagedRuntimeRoot });
  let engineInfo = null;
  try { engineInfo = JSON.parse(await readFile(runtime.enginePackage, "utf8")); } catch { /* blocked below */ }
  const engineReady = engineInfo?.version === EXPECTED_HYPERFRAMES_VERSION && await access(runtime.engineEntry).then(() => true, () => false);
  add("hyperframes", "Moteur HyperFrames", engineReady,
    engineReady ? `HyperFrames ${engineInfo.version} livré avec l’application.` : `HyperFrames ${EXPECTED_HYPERFRAMES_VERSION} absent ou incompatible : ${runtime.engineRoot}; aucun téléchargement ne sera lancé.`);

  const packagedCli = await readFile(path.join(runtime.engineRoot, "dist", "cli.js"), "utf8").catch(() => "");
  const offlineFontPatchReady = packagedCli.includes("TRACK_CONTENT_DESKTOP_OFFLINE_FONTS_PATCH_V1");
  add("offline-fonts", "Polices hors ligne", offlineFontPatchReady,
    offlineFontPatchReady ? "La version distribuée ne télécharge aucune police à l’exécution." : "Le paquet HyperFrames distribué doit désactiver les téléchargements de polices; reconstruisez le runtime Desktop.");
  const gpuProbePatchReady = packagedCli.includes("GPU_PROBE_TIMEOUT_MS = 15e3; // TRACK_CONTENT_DESKTOP_GPU_PROBE_TIMEOUT_PATCH_V1");
  add("gpu-encoder-probe", "Détection de l’encodeur matériel", gpuProbePatchReady,
    gpuProbePatchReady ? "Le test QSV laisse le temps au pilote Windows de démarrer avant le repli logiciel." : "Le runtime HyperFrames doit inclure le délai de détection GPU de 15 secondes; préparez le runtime Desktop.");

  const browserReady = await access(runtime.browser).then(async () => (await lstat(runtime.browser)).isFile(), () => false);
  add("browser", "Chromium headless local", browserReady,
    browserReady ? runtime.browser : `Chrome Headless Shell absent : ${runtime.browser}; aucun téléchargement ne sera lancé.`);

  const ffmpegResult = checkExecutable(runtime.ffmpeg, "FFmpeg");
  add("ffmpeg", "FFmpeg local", ffmpegResult.ready, ffmpegResult.detail);
  const encoderResult = ffmpegResult.ready ? checkH264(runtime.ffmpeg) : { ready: false, detail: "FFmpeg doit d’abord être disponible." };
  add("h264", "Encodage MP4", encoderResult.ready, encoderResult.detail);

  let outputDirectory = "";
  let diskReady = false;
  let freeBytes = 0;
  try {
    const stats = await stat(data.path);
    if (!stats.isDirectory()) throw new Error("La bibliothèque Desktop n’est pas un dossier.");
    await access(data.path, fsConstants.W_OK);
    outputDirectory = path.join(data.path, "artifacts", "hyperframes", createHash("sha256").update(projectId).digest("hex").slice(0, 24));
    await safeDirectory(data.path, outputDirectory, false).catch((error) => {
      if (error.code === "ENOENT") return;
      throw error;
    });
    const capacity = await statfs(data.path);
    freeBytes = Number(capacity.bavail) * Number(capacity.bsize);
    diskReady = freeBytes >= (quality === "final" ? 1024 ** 3 : 512 * 1024 ** 2);
  } catch (error) { add("destination", "Destination", false, error instanceof Error ? error.message : String(error)); }
  if (!checks.some((check) => check.id === "destination")) {
    add("destination", "Destination et espace disque", diskReady,
      `${outputDirectory || data.path}; ${Math.floor(freeBytes / 1024 ** 2)} Mio disponibles; ${quality === "final" ? 1024 : 512} Mio requis selon le profil.`);
  }

  if (process.env.TRACK_AGENT_SCRIPT_ACTION === "render") {
    try {
      await verifyResourceLease(HYPERFRAMES_RENDER_RESOURCES);
      add("resource-lease", "Bail partagé", true, "Bail heavy-render transmis au moteur et vérifié dans l’ordonnanceur partagé.");
    } catch (error) {
      add("resource-lease", "Bail partagé", false, `Le rendu exige le bail heavy-render du registre agent (${HYPERFRAMES_RENDER_RESOURCES.memoryMiB} Mio minimum, ${HYPERFRAMES_RENDER_RESOURCES.cpuThreads} threads) : ${error.message || error}`);
    }
  }

  return {
    format: "track-content-hyperframes-preflight", schemaVersion: 1, toolId: "hyperframes", projectId, quality,
    project: project || null, projectFolderId: canonicalProject?.folderId || null, compositionRoot, audioTrackPresent,
    resourcesRoot, dataRoot: data.path, outputDirectory,
    ready: blockers.length === 0, checks, blockers,
  };
}

export function runHyperFramesProcess(command, args, cwd, env, { onLine = () => undefined, timeoutMs = 30 * 60 * 1000 } = {}) {
  return new Promise((resolve, reject) => {
    const child = spawn(command, args, { cwd, env: resourceLeaseEnvironment(env), stdio: ["ignore", "pipe", "pipe"], windowsHide: true });
    let release = () => undefined;
    let output = "";
    let terminationError;
    let timer = setTimeout(() => {
      terminationError = Object.assign(new Error(`${path.basename(command)} a dépassé ${Math.round(timeoutMs / 1000)} secondes.`), { code: "ETIMEDOUT" });
      terminateProcessTree(child);
    }, timeoutMs);
    timer.unref?.();
    const cancelFile = String(process.env.TRACK_AGENT_CANCEL_FILE || "").trim();
    const cancelPoll = cancelFile ? setInterval(async () => {
      if (terminationError) return;
      try {
        await access(cancelFile);
        terminationError = Object.assign(new Error("Rendu HyperFrames annulé; les sorties partielles vont être nettoyées."), { code: "ABORT_ERR" });
        terminateProcessTree(child);
      } catch (error) {
        if (error?.code !== "ENOENT") process.stderr.write(`Lecture du signal d’annulation impossible : ${error.message || error}\n`);
      }
    }, 200) : null;
    cancelPoll?.unref?.();
    const consume = (chunk) => {
      output += String(chunk);
      if (output.length > 100_000) output = output.slice(-100_000);
      for (const line of String(chunk).split(/\r?\n/u)) if (line.trim()) onLine(line);
    };
    child.stdout.on("data", consume);
    child.stderr.on("data", consume);
    child.once("error", (error) => { clearTimeout(timer); if (cancelPoll) clearInterval(cancelPoll); void release(); reject(error); });
    child.once("close", (code) => {
      clearTimeout(timer);
      if (cancelPoll) clearInterval(cancelPoll);
      void release();
      if (terminationError) reject(terminationError);
      else if (code === 0) resolve(output);
      else reject(new Error(`${path.basename(command)} a terminé avec le code ${code ?? "inconnu"}.${output.trim() ? `\n${output.trim().slice(-4096)}` : ""}`));
    });
    if (child.pid) void registerResourceProcess(child.pid).then((drop) => { release = drop; }).catch((error) => {
      terminationError = error;
      terminateProcessTree(child);
    });
  });
}

export function gpuH264ProbeArgs(encoder, outputPath) {
  const args = [
    "-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i",
    "testsrc2=duration=1:size=640x360:rate=30", "-frames:v", "30", "-an", "-c:v", encoder,
  ];
  if (encoder === "h264_amf") args.push("-rc", "cqp", "-qp_i", "28", "-qp_p", "28");
  args.push("-pix_fmt", "nv12", "-movflags", "+faststart", outputPath);
  return args;
}

/** Check that the packaged FFmpeg can initialize a real hardware H.264 encoder. */
export async function probeGpuH264Encoder(ffmpeg, cwd, env, platform = process.platform) {
  const compiledResult = spawnSync(ffmpeg, ["-hide_banner", "-encoders"], {
    encoding: "utf8", windowsHide: true, timeout: 15_000, maxBuffer: 4 * 1024 * 1024,
  });
  if (compiledResult.error || compiledResult.status !== 0) {
    return { encoder: "", detail: compiledResult.error?.message || "Impossible de lire les encodeurs FFmpeg." };
  }
  const compiled = `${compiledResult.stdout || ""}\n${compiledResult.stderr || ""}`;
  const candidates = platform === "win32"
    ? ["h264_nvenc", "h264_qsv", "h264_amf"]
    : platform === "darwin"
      ? ["h264_videotoolbox"]
      : ["h264_nvenc", "h264_vaapi", "h264_qsv", "h264_amf"];
  const failures = [];
  for (const encoder of candidates) {
    if (!new RegExp(`\\b${encoder}\\b`, "u").test(compiled)) continue;
    const probePath = path.join(cwd, `.hyperframes-gpu-probe-${randomUUID()}.mp4`);
    try {
      await runHyperFramesProcess(ffmpeg, gpuH264ProbeArgs(encoder, probePath), cwd, env, { timeoutMs: 15_000 });
      return { encoder, detail: `Encodeur matériel ${encoder} initialisé et validé sur une séquence de test d’une seconde.` };
    } catch (error) {
      if (error?.code === "ABORT_ERR") throw error;
      failures.push(`${encoder}: ${String(error?.message || error).replace(/\s+/gu, " ").slice(0, 220)}`);
    } finally {
      await unlink(probePath).catch((error) => {
        if (error.code !== "ENOENT") failures.push(`${encoder}: nettoyage du test impossible (${error.message})`);
      });
    }
  }
  return {
    encoder: "",
    detail: failures.length
      ? `Aucun encodeur matériel H.264 n’a passé le test; repli logiciel disponible. ${failures.join("; ")}`
      : "Aucun encodeur matériel H.264 compatible n’est compilé dans FFmpeg; repli logiciel disponible.",
  };
}

export function buildHyperFramesRenderArgs({ quality, outputPath, hardwareEncoder = "", maxWorkers = MAX_RENDER_WORKERS }) {
  const directMp4 = Boolean(hardwareEncoder);
  return [
    "render",
    ...(directMp4 ? ["--gpu"] : []),
    "--quality", quality === "final" ? "standard" : "draft",
    "--workers", String(maxWorkers),
    "--format", directMp4 ? "mp4" : "webm",
    "--output", outputPath,
  ];
}

export async function cleanupHyperFramesOutputs(outputDirectory, jobId, dataRoot = DATA_ROOT) {
  if (!/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/iu.test(jobId)) {
    throw new Error("Identifiant de rendu invalide pour le nettoyage HyperFrames.");
  }
  const directory = await safeDirectory(dataRoot, outputDirectory);
  for (const extension of ["webm", "mp4", "json"]) {
    await unlink(path.join(directory, `${jobId}.${extension}`)).catch((error) => { if (error.code !== "ENOENT") throw error; });
  }
  const prefix = `.${jobId}.hf-transaction-`;
  for (const name of await readdir(directory)) {
    if (!name.startsWith(prefix) || !/^[A-Za-z0-9]{6}$/u.test(name.slice(prefix.length))) continue;
    const candidate = path.join(directory, name);
    const info = await lstat(candidate);
    if (!info.isDirectory() || info.isSymbolicLink()) throw new Error(`Transaction HyperFrames non sûre : ${name}`);
    const resolved = await realpath(candidate);
    if (path.dirname(resolved) !== directory) throw new Error(`Transaction HyperFrames hors du dossier de sortie : ${name}`);
    await rm(resolved, { recursive: true, force: false, maxRetries: 3, retryDelay: 200 });
  }
}

export async function renderHyperFrames({ projectId, quality }) {
  process.env.TRACK_AGENT_SCRIPT_ACTION = "render";
  const preflight = await preflightHyperFrames({ projectId, quality });
  if (!preflight.ready) throw new Error(`Précontrôle HyperFrames bloqué : ${preflight.blockers.join(" ")}`);
  const runtime = resolveRuntime();
  const jobId = randomUUID();
  const outputDirectory = await safeDirectory(preflight.dataRoot, preflight.outputDirectory, true);
  const webmPath = path.join(outputDirectory, `${jobId}.webm`);
  const mp4Path = path.join(outputDirectory, `${jobId}.mp4`);
  const reportPath = path.join(outputDirectory, `${jobId}.json`);
  const lease = await verifyResourceLease(HYPERFRAMES_RENDER_RESOURCES);
  const startedAt = new Date().toISOString();
  const startedMs = Date.now();
  const updateProgress = await createProgressWriter(projectId, quality, preflight.dataRoot);
  const env = {
    ...process.env,
    HYPERFRAMES_NO_TELEMETRY: "1",
    HYPERFRAMES_BROWSER_PATH: runtime.browser,
    HYPERFRAMES_FFMPEG_PATH: runtime.ffmpeg,
    HYPERFRAMES_FFPROBE_PATH: runtime.ffprobe,
    PRODUCER_BROWSER_GPU_MODE: process.env.PRODUCER_BROWSER_GPU_MODE || "auto",
    PRODUCER_MAX_WORKERS: String(Math.max(1, Math.min(MAX_RENDER_WORKERS, lease.resources.cpuThreads))),
    HF_DE_PARALLEL_ROUTER: process.env.HF_DE_PARALLEL_ROUTER || "false",
  };
  const cli = [runtime.engineEntry];
  try {
  await updateProgress("Contrôle de la composition", 0.05);
  await runHyperFramesProcess(runtime.node, [...cli, "check"], preflight.compositionRoot, env);
  await updateProgress("Préparation du rendu", 0.1);
  const hardwareProbe = await probeGpuH264Encoder(runtime.ffmpeg, outputDirectory, env);
  const h264Capabilities = checkH264(runtime.ffmpeg);
  // This machine's QSV driver needs more than HyperFrames' upstream 2-second
  // GPU probe budget. The packaged runtime extends it to 15 seconds; our own
  // full MP4 probe validates the selected encoder before enabling direct MP4.
  const directMp4 = Boolean(hardwareProbe.encoder);
  const directMp4Decision = directMp4
    ? `MP4 direct avec ${hardwareProbe.encoder}; le test interne HyperFrames dispose d’un délai de 15 secondes.`
    : `Aucun encodeur matériel H.264 validé; repli WebM puis ${h264Capabilities.encoder}.`;
  const renderOutputPath = directMp4 ? mp4Path : webmPath;
  const renderFormat = directMp4 ? "mp4" : "webm";
  const renderArgs = buildHyperFramesRenderArgs({
    quality,
    outputPath: renderOutputPath,
    hardwareEncoder: directMp4 ? hardwareProbe.encoder : "",
    maxWorkers: Number(env.PRODUCER_MAX_WORKERS),
  });
  const renderDiagnostics = [];
  let resolvedBrowserGpuMode = "";
  const rememberRenderDiagnostic = (line) => {
    const gpuModeMatch = line.match(/browserGpuMode probe\s+(?:→|->)\s+(hardware|software)\b/iu);
    if (gpuModeMatch) resolvedBrowserGpuMode = gpuModeMatch[1].toLowerCase();
    if (!/browserGpuMode probe|Fast capture:|GPU:|h264_(?:qsv|nvenc|amf)|Capturing frame|Encoding video/iu.test(line)) return;
    renderDiagnostics.push(line.trim().slice(0, 500));
    if (renderDiagnostics.length > 24) renderDiagnostics.shift();
  };
  await runHyperFramesProcess(runtime.node, [...cli, ...renderArgs], preflight.compositionRoot, env, {
    onLine: (line) => {
      rememberRenderDiagnostic(line);
      const match = line.match(/Capturing frame (\d+)\/(\d+)/u);
      if (match) {
        const fraction = Number(match[1]) / Math.max(1, Number(match[2]));
        void updateProgress(`Rendu des images · ${match[1]}/${match[2]}`, 0.1 + fraction * 0.75);
        process.stderr.write(`HyperFrames · ${match[1]}/${match[2]} images\n`);
      } else if (/Encoding video/iu.test(line)) void updateProgress(`Encodage ${renderFormat.toUpperCase()}`, 0.87);
    },
  });
  let encoder = hardwareProbe.encoder;
  if (directMp4) {
    await updateProgress("MP4 direct accéléré par matériel", 0.9);
  } else {
    await updateProgress("Conversion MP4 locale · repli logiciel", 0.9);
    encoder = checkH264(runtime.ffmpeg).encoder;
    if (!encoder) throw new Error("Aucun encodeur H.264 n’est disponible pour le repli MP4.");
    const webmHasAudio = probeAudioTrack(runtime.ffmpeg, webmPath);
    if (preflight.audioTrackPresent && !webmHasAudio) throw new Error("La composition déclare une narration, mais le rendu HyperFrames ne contient aucune piste audio.");
    await runHyperFramesProcess(runtime.ffmpeg, ["-y", "-i", webmPath, "-threads", "2", "-map", "0:v:0", "-map", "0:a?", "-c:v", encoder, "-pix_fmt", "yuv420p", "-r", "30", "-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart", mp4Path], outputDirectory, env);
    await unlink(webmPath);
  }
  const mp4HasAudio = probeAudioTrack(runtime.ffmpeg, mp4Path);
  if (preflight.audioTrackPresent && !mp4HasAudio) throw new Error("La composition déclare une narration, mais le MP4 ne contient aucune piste audio.");
  await updateProgress("Vérification des fichiers", 0.97);
  const mp4Stat = await stat(mp4Path);
  if (!mp4Stat.isFile() || mp4Stat.size < 1024) throw new Error("HyperFrames n’a pas produit un MP4 valide de taille suffisante.");
  const mp4Sha = await hashFile(mp4Path);
  const completedAt = new Date().toISOString();
  const report = {
    format: "track-content-hyperframes-render", schemaVersion: 1, toolId: "hyperframes", projectId,
    projectTitle: preflight.project.title, projectFolderId: preflight.projectFolderId, quality,
    composition: path.relative(SOURCE_ROOT, preflight.compositionRoot).replaceAll(path.sep, "/"), compositionRoot: preflight.compositionRoot,
    renderEngine: `HyperFrames ${EXPECTED_HYPERFRAMES_VERSION}`, browser: path.basename(runtime.browser),
    renderPipeline: directMp4 ? "direct-mp4-hardware" : "webm-to-mp4-software-fallback",
    browserGpuModeRequested: env.PRODUCER_BROWSER_GPU_MODE,
    browserGpuModeResolved: resolvedBrowserGpuMode || "unreported",
    hardwareEncoderProbe: hardwareProbe.detail,
    directMp4Decision,
    ffmpegEncoder: encoder, maxWorkers: Number(env.PRODUCER_MAX_WORKERS), renderDiagnostics,
    audioTrackPresent: mp4HasAudio,
    startedAt, completedAt, durationMs: Date.now() - startedMs,
    outputs: [
      { kind: "video", name: path.basename(mp4Path), mimeType: "video/mp4", storageRef: mp4Path, sizeBytes: mp4Stat.size, sha256: mp4Sha },
    ],
  };
  await writeFile(reportPath, `${JSON.stringify(report, null, 2)}\n`, { encoding: "utf8", flag: "wx" });
  const reportStat = await stat(reportPath);
  const summary = {
    format: "track-content-hyperframes-cli-receipt", schemaVersion: 1, projectId, quality, status: "completed",
    reportPath, sha256: await hashFile(reportPath), sizeBytes: reportStat.size,
    artifacts: [...report.outputs, { kind: "report", name: path.basename(reportPath), mimeType: "application/json", storageRef: reportPath, sizeBytes: reportStat.size, sha256: await hashFile(reportPath) }],
  };
  await updateProgress("Rendu terminé", 1, "completed");
  process.stdout.write(`${JSON.stringify(summary)}\n`);
  return summary;
  } catch (error) {
    let cleanupError;
    try { await cleanupHyperFramesOutputs(outputDirectory, jobId, preflight.dataRoot); }
    catch (failure) { cleanupError = failure; }
    const cancelled = error?.code === "ABORT_ERR" && !cleanupError;
    const message = `${error instanceof Error ? error.message : String(error)}${cleanupError ? ` Nettoyage des sorties incomplet : ${cleanupError.message || cleanupError}` : ""}`;
    const phase = cleanupError ? "Rendu en échec · nettoyage incomplet" : cancelled ? "Rendu annulé · sorties partielles supprimées" : "Rendu en échec · sorties partielles supprimées";
    await updateProgress(phase, 0, cancelled ? "cancelled" : "failed", message);
    if (cleanupError) throw new Error(message, { cause: error });
    throw error;
  }
}

export async function runHyperFrames(options) {
  if (options.action === "preflight") {
    const result = await preflightHyperFrames(options);
    process.stdout.write(`${JSON.stringify(result)}\n`);
    return result;
  }
  return renderHyperFrames(options);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    await runHyperFrames(parseArgs(process.argv.slice(2)));
  } catch (error) {
    process.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`);
    process.exitCode = 1;
  }
}
