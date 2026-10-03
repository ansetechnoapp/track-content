import { bundle } from "@remotion/bundler";
import { createHash, randomBytes } from "node:crypto";
import { createReadStream } from "node:fs";
import { createServer } from "node:http";
import { constants as fsConstants } from "node:fs";
import { access, lstat, mkdir, readFile, realpath, rm, stat, statfs } from "node:fs/promises";
import { spawnSync } from "node:child_process";
import { createRequire, syncBuiltinESMExports } from "node:module";
import ffmpegStatic from "ffmpeg-static";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { registerResourceProcess, resourceLeaseEnvironment, withResourceLease, verifyResourceLease } from "./resource-scheduler.mjs";
import { resolveRemotionBrowserOptions } from "./remotion-runtime.mjs";
import { assertMotionRequestFingerprint, buildMotionSequenceCompositionProps, motionSnapshotSha256, normalizeMotionSequenceRequest, validateMotionSequenceSnapshot } from "./motion-sequence-render-core.mjs";

const PROJECT_ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const ENTRY_POINT = path.join(PROJECT_ROOT, "remotion", "index.ts");
const CATALOG_PATH = path.join(PROJECT_ROOT, "native", "track-content-desktop", "resources", "motion-catalog.v1.json");
const RENDER_RESOURCES = Object.freeze({ profile: "render", memoryMiB: 4096, cpuThreads: 3, locks: ["heavy-render"] });
const FPS = 30;
const VIDEO_BITRATE = 10_000_000;
const AUDIO_BITRATE = 192_000;
const MAX_REQUEST_BYTES = 4 * 1024 * 1024;
const ASSET_MIME_BY_EXTENSION = new Map([
  [".mp4", "video/mp4"], [".m4v", "video/mp4"], [".webm", "video/webm"],
  [".mp3", "audio/mpeg"], [".wav", "audio/wav"], [".wave", "audio/wav"],
  [".m4a", "audio/mp4"], [".aac", "audio/aac"], [".ogg", "audio/ogg"], [".oga", "audio/ogg"],
  [".png", "image/png"], [".jpg", "image/jpeg"], [".jpeg", "image/jpeg"], [".webp", "image/webp"],
]);

function createCancellationController() {
  const marker = String(process.env.TRACK_AGENT_CANCEL_FILE || "").trim();
  const controller = new AbortController();
  let cancelled = false;
  let cancelRender = null;
  let polling = false;
  const abort = () => {
    if (cancelled) return;
    cancelled = true;
    controller.abort();
    cancelRender?.();
  };
  const poll = marker ? setInterval(async () => {
    if (polling || cancelled) return;
    polling = true;
    try { await access(marker); abort(); }
    catch (error) { if (error.code !== "ENOENT") abort(); }
    finally { polling = false; }
  }, 200) : null;
  poll?.unref?.();
  return {
    signal: controller.signal,
    registerRenderCancellation(cancel) { cancelRender = cancel; if (cancelled) cancel(); },
    assertNotCancelled() {
      if (cancelled) throw Object.assign(new Error("Le rendu WebM Motion a été annulé; les fichiers partiels vont être nettoyés."), { code: "ABORT_ERR" });
    },
    close() { if (poll) clearInterval(poll); },
  };
}

function normalizedExecutable(value) {
  if (typeof value !== "string" || !value.trim()) return "";
  try { return path.resolve(value).toLowerCase(); }
  catch { return ""; }
}

function trackRemotionChildProcesses(executables) {
  const childProcess = createRequire(import.meta.url)("node:child_process");
  const originalSpawn = childProcess.spawn;
  const tracked = new Set(executables.map(normalizedExecutable).filter(Boolean));
  const registrations = new Set();
  let registrationError = null;
  const wrappedSpawn = function (command, ...args) {
    const processArgs = [...args];
    const optionsIndex = Array.isArray(processArgs[0]) ? 1 : 0;
    const options = processArgs[optionsIndex] || {};
    processArgs[optionsIndex] = { ...options, env: resourceLeaseEnvironment(options.env || process.env) };
    const child = originalSpawn.call(this, command, ...processArgs);
    if (Number.isInteger(child?.pid) && tracked.has(normalizedExecutable(String(command)))) {
      let closed = false;
      let unregister = () => undefined;
      const release = () => { closed = true; unregister(); };
      child.once("close", release);
      child.once("error", release);
      const registration = registerResourceProcess(child.pid).then((drop) => {
        unregister = drop;
        if (closed) unregister();
      }).catch((error) => {
        registrationError ||= error;
        try { child.kill(); } catch { /* close handler removes the process entry */ }
      });
      registrations.add(registration);
      void registration.finally(() => registrations.delete(registration));
    }
    return child;
  };
  childProcess.spawn = wrappedSpawn;
  syncBuiltinESMExports();
  return {
    registrationError: () => registrationError,
    async waitForRegistrations() { await Promise.all([...registrations]); },
    restore() {
      if (childProcess.spawn === wrappedSpawn) {
        childProcess.spawn = originalSpawn;
        syncBuiltinESMExports();
      }
    },
  };
}

function desktopRoot() {
  const appData = process.env.LOCALAPPDATA;
  if (!appData) throw new Error("LOCALAPPDATA est absent; le runner ne peut pas localiser les médias Desktop.");
  return path.join(appData, "TrackContent", "Desktop");
}

function projectHash(projectId, length = 24) {
  return createHash("sha256").update(projectId).digest("hex").slice(0, length);
}

async function sha256File(filePath) {
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(filePath)) hash.update(chunk);
  return hash.digest("hex");
}

async function safeDirectory(dataRoot, segments, create) {
  const root = await realpath(dataRoot);
  let current = root;
  for (const segment of segments) {
    current = path.join(current, segment);
    if (create) await mkdir(current).catch((error) => { if (error.code !== "EEXIST") throw error; });
    let info;
    try { info = await lstat(current); }
    catch (error) { if (!create && error.code === "ENOENT") return path.join(current, ...segments.slice(segments.indexOf(segment) + 1)); throw error; }
    if (info.isSymbolicLink() || !info.isDirectory()) throw new Error(`Le chemin Desktop contient un lien symbolique ou un élément qui n’est pas un dossier : ${current}`);
    const canonical = await realpath(current);
    if (!canonical.startsWith(root + path.sep)) throw new Error(`Le chemin de rendu sort de Desktop : ${current}`);
    current = canonical;
  }
  return current;
}

async function readRequest(requestPath, dataRoot, expectedProjectId) {
  const inputRoot = path.join(dataRoot, "agent-inputs");
  const [rootCanonical, inputInfo] = await Promise.all([realpath(dataRoot), lstat(inputRoot)]);
  if (inputInfo.isSymbolicLink() || !inputInfo.isDirectory()) throw new Error("Desktop/agent-inputs doit être un dossier local ordinaire.");
  const inputCanonical = await realpath(inputRoot);
  if (!inputCanonical.startsWith(rootCanonical + path.sep)) throw new Error("agent-inputs sort du stockage Desktop.");
  const unresolved = path.resolve(requestPath);
  const initialInfo = await lstat(unresolved);
  if (initialInfo.isSymbolicLink() || !initialInfo.isFile() || initialInfo.size > MAX_REQUEST_BYTES) throw new Error("La demande doit être un fichier JSON ordinaire de 4 Mio au plus.");
  const canonicalFile = await realpath(unresolved);
  if (!canonicalFile.startsWith(inputCanonical + path.sep)) throw new Error("La demande doit venir de Desktop/agent-inputs.");
  const checked = await lstat(canonicalFile);
  if (checked.isSymbolicLink() || !checked.isFile() || checked.size > MAX_REQUEST_BYTES) throw new Error("Le fichier de demande a changé pendant son contrôle.");
  const rawRequest = await readFile(canonicalFile);
  const request = normalizeMotionSequenceRequest(JSON.parse(rawRequest.toString("utf8")), expectedProjectId);
  return {
    request,
    requestPath: canonicalFile,
    requestSha256: createHash("sha256").update(rawRequest).digest("hex"),
  };
}

async function loadCatalog() {
  const catalog = JSON.parse(await readFile(CATALOG_PATH, "utf8"));
  if (catalog.schema_version !== 1 || !Array.isArray(catalog.sequences) || catalog.sequences.length !== 53
    || !Array.isArray(catalog.palettes) || !Array.isArray(catalog.fonts)) {
    throw new Error("Le catalogue Motion livré doit contenir ses 53 séquences, palettes et polices.");
  }
  return catalog;
}

function mediaMime(asset, label) {
  const mime = ASSET_MIME_BY_EXTENSION.get(path.extname(asset.name).toLowerCase());
  if (!mime) throw new Error(`${label} doit avoir une extension vidéo, audio ou image prise en charge.`);
  return mime;
}

async function verifyAsset(asset, projectId, dataRoot, cache) {
  if (!asset) return null;
  const key = asset.storage_ref;
  if (cache.has(key)) {
    const prior = cache.get(key);
    if (prior.sha256 !== asset.sha256 || prior.sizeBytes !== asset.size_bytes || prior.mimeType !== mediaMime(asset, asset.name)) throw new Error(`Les références au média ${asset.name} ne concordent pas.`);
    return prior;
  }
  const relative = asset.storage_ref.replaceAll("\\", "/");
  const expectedPrefix = `motion-media/${projectHash(projectId, 16)}/`;
  if (!relative.startsWith(expectedPrefix) || relative.split("/").some((part) => !part || part === "." || part === "..")) throw new Error(`Le média ${asset.name} sort du dossier Motion de ce projet.`);
  const root = await realpath(dataRoot);
  const candidate = path.resolve(root, ...relative.split("/"));
  if (!candidate.startsWith(root + path.sep)) throw new Error(`Le média ${asset.name} sort du stockage Desktop.`);
  const metadata = await lstat(candidate);
  if (metadata.isSymbolicLink() || !metadata.isFile() || metadata.size !== asset.size_bytes || metadata.size < 1) throw new Error(`Le média ${asset.name} est absent, remplacé ou de taille différente.`);
  const canonical = await realpath(candidate);
  if (!canonical.startsWith(root + path.sep)) throw new Error(`Le média ${asset.name} pointe hors de Desktop.`);
  const digest = await sha256File(canonical);
  if (digest.toLowerCase() !== asset.sha256.toLowerCase()) throw new Error(`L’empreinte SHA-256 du média ${asset.name} ne correspond plus.`);
  const verified = { path: canonical, sha256: digest, sizeBytes: metadata.size, mimeType: mediaMime(asset, asset.name) };
  cache.set(key, verified);
  return verified;
}

async function verifySnapshotAssets(snapshot, projectId, dataRoot) {
  const assets = new Map();
  for (const draft of Object.values(snapshot.drafts)) {
    for (const [kind, asset] of [["image", draft.image], ["video", draft.video], ["audio", draft.audio]]) {
      const verified = await verifyAsset(asset, projectId, dataRoot, assets);
      if (verified && !verified.mimeType.startsWith(`${kind}/`)) throw new Error(`Le média ${asset.name} n’est pas du type ${kind} attendu.`);
    }
  }
  return assets;
}

function checkFfmpeg(ffmpeg) {
  const result = spawnSync(ffmpeg, ["-version"], { encoding: "utf8", windowsHide: true, timeout: 20_000, maxBuffer: 1024 * 1024 });
  if (result.error || result.status !== 0) throw new Error(`FFmpeg est absent ou incompatible : ${result.error?.message || (result.stderr || "").slice(0, 400)}`);
  return String(result.stdout || result.stderr || "").split(/\r?\n/, 1)[0].trim();
}

function checkFfprobe(dataRoot, ffmpeg) {
  const runtimeDirectory = process.env.TRACK_CONTENT_DESKTOP_RUNTIME_DIR || path.join(dataRoot, "runtime");
  const candidates = [
    process.env.TRACK_CONTENT_DESKTOP_FFPROBE_PATH,
    path.join(runtimeDirectory, "ffprobe.exe"),
    path.join(path.dirname(ffmpeg), "ffprobe.exe"),
    "ffprobe.exe",
    "ffprobe",
  ].filter(Boolean);
  for (const candidate of candidates) {
    const result = spawnSync(candidate, ["-version"], { encoding: "utf8", windowsHide: true, timeout: 20_000, maxBuffer: 1024 * 1024 });
    if (!result.error && result.status === 0) return { path: candidate, version: String(result.stdout || result.stderr || "").split(/\r?\n/, 1)[0].trim() };
  }
  throw new Error("FFprobe est absent; le rendu WebM exige le runtime FFprobe local et ne le télécharge pas.");
}

function decodeSample(ffmpeg, media) {
  const inputKind = media.mimeType.startsWith("video/") ? "v" : "a";
  const result = spawnSync(ffmpeg, ["-hide_banner", "-loglevel", "error", "-i", media.path, "-map", `0:${inputKind}:0`, "-t", "0.25", "-f", "null", "-"], {
    encoding: "utf8", windowsHide: true, timeout: 30_000, maxBuffer: 1024 * 1024,
  });
  if (result.error || result.status !== 0) throw new Error(`FFmpeg ne peut pas lire l’extrait du média ${path.basename(media.path)} : ${result.error?.message || (result.stderr || "piste absente ou encodage illisible").slice(0, 500)}`);
}

async function checkRuntime(dataRoot, { transparent, audio }) {
  const [major, minor] = process.versions.node.split(".").map(Number);
  if (major < 22 || (major === 22 && minor < 13)) throw new Error(`Node 22.13 ou plus récent est requis; trouvé ${process.versions.node}.`);
  const packageJson = JSON.parse(await readFile(path.join(PROJECT_ROOT, "package.json"), "utf8"));
  const versions = {};
  for (const name of ["@remotion/bundler", "@remotion/renderer", "remotion"]) {
    const expected = packageJson.dependencies?.[name];
    const installed = JSON.parse(await readFile(path.join(PROJECT_ROOT, "node_modules", ...name.split("/"), "package.json"), "utf8"));
    if (!expected || installed.version !== expected) throw new Error(`${name} attendu en ${expected || "version déclarée"}, trouvé ${installed.version || "inconnu"}.`);
    versions[name] = installed.version;
  }
  const rootSource = await readFile(path.join(PROJECT_ROOT, "remotion", "Root.tsx"), "utf8");
  if (!/id=["']MotionSequences["']/.test(rootSource) || !/component=\{MotionSequenceComposition\}/.test(rootSource)) throw new Error("La composition MotionSequences n’est pas enregistrée dans Remotion Root.");
  const ffmpeg = process.env.TRACK_CONTENT_DESKTOP_FFMPEG_PATH || ffmpegStatic || "ffmpeg";
  const ffmpegVersion = checkFfmpeg(ffmpeg);
  const ffprobe = checkFfprobe(dataRoot, ffmpeg);
  const encoders = spawnSync(ffmpeg, ["-hide_banner", "-encoders"], { encoding: "utf8", windowsHide: true, timeout: 20_000, maxBuffer: 4 * 1024 * 1024 });
  if (encoders.error || encoders.status !== 0) throw new Error(`Impossible de vérifier les encodeurs FFmpeg : ${encoders.error?.message || (encoders.stderr || "").slice(0, 400)}`);
  const encoderList = `${encoders.stdout || ""}\n${encoders.stderr || ""}`;
  const requiredVideoEncoder = transparent ? "libvpx-vp9" : "libvpx";
  if (!new RegExp(`\\b${requiredVideoEncoder}\\b`).test(encoderList)) throw new Error(`FFmpeg ne fournit pas l’encodeur ${requiredVideoEncoder} requis pour ce rendu.`);
  if (audio && !/\blibopus\b/.test(encoderList)) throw new Error("FFmpeg ne fournit pas libopus pour intégrer l’audio au WebM.");
  if (transparent) {
    const alpha = spawnSync(ffmpeg, ["-hide_banner", "-h", "encoder=libvpx-vp9"], { encoding: "utf8", windowsHide: true, timeout: 20_000, maxBuffer: 1024 * 1024 });
    if (alpha.error || alpha.status !== 0 || !/Supported pixel formats:[^\r\n]*\byuva420p\b/i.test(`${alpha.stdout || ""}\n${alpha.stderr || ""}`)) throw new Error("L’encodeur VP9 disponible ne prend pas en charge le pixel format yuva420p requis par la transparence.");
  }
  const browserOptions = resolveRemotionBrowserOptions();
  if (!browserOptions.browserExecutable) throw new Error("Chromium Headless Shell n’est pas configuré. Le rendu s’arrête sans télécharger de navigateur.");
  await access(browserOptions.browserExecutable).catch(() => { throw new Error(`Chromium Headless Shell fourni par Desktop introuvable : ${browserOptions.browserExecutable}`); });
  const disk = await statfs(dataRoot);
  return {
    ffmpeg: String(ffmpeg), ffmpegVersion, ffprobe, encoders: encoderList, node: process.versions.node, packages: versions,
    browserExecutable: browserOptions.browserExecutable || null,
    availableBytes: Number(disk.bavail) * Number(disk.bsize), browserOptions,
  };
}

function selectedMedia(request, verifiedAssets) {
  const draft = request.snapshot.drafts[request.snapshot.selected_key];
  if (!draft) return { audio: null, video: null };
  const useVideo = request.snapshot.active_view === "editor" && request.snapshot.selected_key === "house-5s-pro";
  const video = useVideo && draft.video ? verifiedAssets.get(draft.video.storage_ref) || null : null;
  const audio = draft.audio ? verifiedAssets.get(draft.audio.storage_ref) || null : null;
  return { audio, video };
}

function requiredDiskMiB(durationSeconds) {
  const bits = (VIDEO_BITRATE + AUDIO_BITRATE) * durationSeconds;
  return 512 + Math.ceil((bits / 8 * 1.5) / (1024 * 1024));
}

async function makePreflight(request, dataRoot, requestSha256) {
  const catalog = await loadCatalog();
  validateMotionSequenceSnapshot(request.snapshot, request.project_id, catalog);
  const verifiedAssets = await verifySnapshotAssets(request.snapshot, request.project_id, dataRoot);
  const media = selectedMedia(request, verifiedAssets);
  const composition = buildMotionSequenceCompositionProps(request, catalog);
  const runtime = await checkRuntime(dataRoot, { transparent: composition.transparent, audio: Boolean(media.audio) });
  for (const asset of [media.video, media.audio]) if (asset) decodeSample(runtime.ffmpeg, asset);
  const outputSegments = ["artifacts", "motion-sequence-renders", projectHash(request.project_id), `render-${request.request_id}`];
  const outputParent = await safeDirectory(dataRoot, outputSegments.slice(0, -1), false);
  const outputDirectory = path.join(outputParent, outputSegments.at(-1));
  try { await lstat(outputDirectory); throw new Error("Le dossier de sortie existe déjà; créez une nouvelle demande de rendu."); }
  catch (error) { if (error.code !== "ENOENT") throw error; }
  await access(dataRoot, fsConstants.W_OK).catch(() => { throw new Error("Le stockage Desktop n’est pas accessible en écriture."); });
  const requiredFreeMiB = requiredDiskMiB(composition.durationSeconds);
  const availableMiB = Math.floor(runtime.availableBytes / (1024 * 1024));
  if (availableMiB < requiredFreeMiB) throw new Error(`Espace libre insuffisant : ${availableMiB} Mio; ${requiredFreeMiB} Mio requis par estimation.`);
  return {
    format: "track-content-motion-sequence-preflight-v1", schema_version: 1,
    ready: true, request_id: request.request_id, project_id: request.project_id,
    expected_revision: request.expected_revision,
    request_sha256: requestSha256,
    snapshot_sha256: motionSnapshotSha256(request.snapshot),
    scene_keys: composition.sceneKeys,
    duration_seconds: composition.durationSeconds, frame_count: composition.durationInFrames,
    width: composition.width, height: composition.height, fps: FPS, output_directory: outputDirectory,
    transparent: composition.transparent, audio_included: Boolean(media.audio), video_background: Boolean(media.video),
    resources: process.env.TRACK_CONTENT_RESOURCE_LEASE ? JSON.parse(process.env.TRACK_CONTENT_RESOURCE_LEASE).resources || null : RENDER_RESOURCES,
    disk: { available_mib: availableMiB, required_free_mib: requiredFreeMiB, estimate: true },
    capabilities: { node: runtime.node, packages: runtime.packages, ffmpeg: runtime.ffmpegVersion, ffmpeg_path: runtime.ffmpeg, ffprobe: runtime.ffprobe.version, ffprobe_path: runtime.ffprobe.path, browser_executable: runtime.browserExecutable },
  };
}

function rangeFor(request, size) {
  const raw = request.headers.range;
  if (!raw) return null;
  const match = /^bytes=(\d*)-(\d*)$/.exec(raw);
  if (!match) return false;
  let start = match[1] ? Number(match[1]) : null;
  let end = match[2] ? Number(match[2]) : null;
  if (start === null) {
    const suffix = end;
    if (!suffix || suffix <= 0) return false;
    start = Math.max(0, size - suffix); end = size - 1;
  } else if (end === null) end = size - 1;
  if (!Number.isSafeInteger(start) || !Number.isSafeInteger(end) || start < 0 || start > end || start >= size) return false;
  return { start, end: Math.min(end, size - 1) };
}

async function startMediaServer(media) {
  const files = new Map();
  const token = randomBytes(24).toString("hex");
  for (const kind of ["audio", "video"]) if (media[kind]) files.set(kind, media[kind]);
  const server = createServer((request, response) => {
    const headers = { "Access-Control-Allow-Origin": "*", "Access-Control-Allow-Methods": "GET, HEAD, OPTIONS", "Access-Control-Allow-Headers": "Range", "Cache-Control": "no-store" };
    if (request.method === "OPTIONS") { response.writeHead(204, headers); response.end(); return; }
    const match = new URL(request.url || "/", "http://127.0.0.1").pathname.match(/^\/([a-f0-9]{48})\/(audio|video)$/);
    const file = match?.[1] === token ? files.get(match[2]) : null;
    if (!file || !["GET", "HEAD"].includes(request.method || "")) { response.writeHead(404, headers); response.end(); return; }
    void stat(file.path).then((info) => {
      const range = rangeFor(request, info.size);
      if (range === false) { response.writeHead(416, { ...headers, "Content-Range": `bytes */${info.size}` }); response.end(); return; }
      const start = range?.start ?? 0; const end = range?.end ?? info.size - 1;
      response.writeHead(range ? 206 : 200, {
        ...headers, "Content-Type": file.mimeType, "Accept-Ranges": "bytes",
        "Content-Length": String(end - start + 1),
        ...(range ? { "Content-Range": `bytes ${start}-${end}/${info.size}` } : {}),
      });
      if (request.method === "HEAD") { response.end(); return; }
      const stream = createReadStream(file.path, { start, end });
      stream.on("error", () => { if (!response.headersSent) response.writeHead(500, headers); response.destroy(); });
      stream.pipe(response);
    }).catch(() => { response.writeHead(404, headers); response.end(); });
  });
  await new Promise((resolve, reject) => { server.once("error", reject); server.listen(0, "127.0.0.1", resolve); });
  const address = server.address();
  if (!address || typeof address === "string") throw new Error("Le serveur temporaire des médias n’a pas reçu de port loopback.");
  return {
    close: () => new Promise((resolve, reject) => server.close((error) => error ? reject(error) : resolve())),
    urls: { audio: files.has("audio") ? `http://127.0.0.1:${address.port}/${token}/audio` : "", video: files.has("video") ? `http://127.0.0.1:${address.port}/${token}/video` : "" },
  };
}

async function runRegisteredProcess(executable, args, { signal, maxBuffer = 4 * 1024 * 1024, timeoutMs = 30 * 60 * 1000 } = {}) {
  const childProcess = createRequire(import.meta.url)("node:child_process");
  const child = childProcess.spawn(executable, args, {
    env: resourceLeaseEnvironment(), windowsHide: true, stdio: ["ignore", "pipe", "pipe"],
  });
  let stdout = "";
  let stderr = "";
  let outputBytes = 0;
  let registrationError = null;
  let unregister = () => undefined;
  let closed = false;
  let settled = false;
  let timer;
  const append = (target, chunk) => {
    outputBytes += chunk.length;
    if (outputBytes > maxBuffer) {
      child.kill();
      return;
    }
    if (target === "stdout") stdout += chunk;
    else stderr += chunk;
  };
  child.stdout.setEncoding("utf8").on("data", (chunk) => append("stdout", chunk));
  child.stderr.setEncoding("utf8").on("data", (chunk) => append("stderr", chunk));
  const registration = Number.isInteger(child.pid)
    ? registerResourceProcess(child.pid).then((drop) => { unregister = drop; if (closed) unregister(); }).catch((error) => { registrationError = error; child.kill(); })
    : Promise.resolve();
  const onAbort = () => child.kill();
  signal?.addEventListener("abort", onAbort, { once: true });
  const timeout = new Promise((_, reject) => {
    timer = setTimeout(() => { child.kill(); reject(new Error(`Le processus ${path.basename(executable)} a dépassé le délai autorisé.`)); }, timeoutMs);
    timer.unref?.();
  });
  const completion = new Promise((resolve, reject) => {
    child.once("error", (error) => {
      if (settled) return;
      settled = true;
      reject(error);
    });
    child.once("close", (code, signalName) => {
      closed = true;
      unregister();
      if (settled) return;
      settled = true;
      if (registrationError) reject(registrationError);
      else resolve({ code, signal: signalName, stdout, stderr, overflow: outputBytes > maxBuffer });
    });
  });
  try {
    const result = await Promise.race([completion, timeout]);
    await registration;
    if (result.overflow) throw new Error(`La sortie du processus ${path.basename(executable)} dépasse la limite autorisée.`);
    return result;
  } finally {
    clearTimeout(timer);
    signal?.removeEventListener("abort", onAbort);
    if (!closed) child.kill();
  }
}

async function inspectAndDecode(ffmpeg, ffprobe, outputPath, preflight, transparent, cancellation) {
  const probe = await runRegisteredProcess(ffprobe, [
    "-v", "error", "-count_frames", "-show_entries",
    "stream=codec_type,codec_name,width,height,avg_frame_rate,nb_read_frames,pix_fmt:format=duration",
    "-of", "json", outputPath,
  ], { signal: cancellation.signal, maxBuffer: 2 * 1024 * 1024 });
  cancellation.assertNotCancelled();
  if (probe.code !== 0) throw new Error(`FFprobe n’a pas validé le WebM : ${(probe.stderr || "échec de lecture").slice(-1200)}`);
  let metadata;
  try { metadata = JSON.parse(probe.stdout); }
  catch { throw new Error("FFprobe a renvoyé des métadonnées WebM illisibles."); }
  const video = metadata.streams?.find((stream) => stream.codec_type === "video");
  const audio = metadata.streams?.find((stream) => stream.codec_type === "audio");
  const [numerator, denominator] = String(video?.avg_frame_rate || "").split("/").map(Number);
  const probedFrames = Number(video?.nb_read_frames);
  const probedDuration = Number(metadata.format?.duration);
  const expectedCodec = transparent ? "vp9" : "vp8";
  if (!video || video.codec_name !== expectedCodec || video.width !== preflight.width || video.height !== preflight.height) throw new Error("Le codec ou les dimensions WebM ne correspondent pas au rendu Motion demandé.");
  if (!Number.isFinite(numerator / denominator) || Math.abs(numerator / denominator - FPS) > 0.02) throw new Error("FFprobe n’a pas confirmé une cadence constante de 30 i/s.");
  if (probedFrames !== preflight.frame_count) throw new Error(`FFprobe a compté ${probedFrames} images vidéo au lieu de ${preflight.frame_count}.`);
  if (Number.isFinite(probedDuration) && Math.abs(probedDuration - preflight.duration_seconds) > 1 / FPS) throw new Error("La durée WebM vérifiée par FFprobe diffère de la durée calculée.");
  if (preflight.audio_included && (!audio || audio.codec_name !== "opus")) throw new Error("FFprobe ne détecte pas la piste audio Opus demandée.");
  if (transparent && !/^yuva/i.test(String(video.pix_fmt || ""))) throw new Error("FFprobe ne détecte pas le canal alpha attendu dans le WebM.");
  const decoded = await runRegisteredProcess(ffmpeg, ["-hide_banner", "-i", outputPath, "-f", "null", "-"], {
    signal: cancellation.signal, maxBuffer: 4 * 1024 * 1024,
  });
  cancellation.assertNotCancelled();
  if (decoded.code !== 0) throw new Error(`FFmpeg n’a pas pu décoder entièrement le WebM rendu : ${(decoded.stderr || "échec du décodage").slice(-1200)}`);
  const report = `${decoded.stdout || ""}\n${decoded.stderr || ""}`;
  const videoLine = report.split(/\r?\n/).find((line) => /Video:/i.test(line)) || "";
  const dimensions = videoLine.match(/(\d{3,5})x(\d{3,5})/);
  const rate = videoLine.match(/(\d+(?:\.\d+)?)\s+fps\b/i);
  const durationMatch = report.match(/Duration:\s*(\d+):(\d+):(\d+(?:\.\d+)?)/i);
  if (!dimensions || Number(dimensions[1]) !== preflight.width || Number(dimensions[2]) !== preflight.height) throw new Error("La résolution du WebM ne correspond pas au format Motion demandé.");
  if (!new RegExp(`Video:\\s+${expectedCodec}\\b`, "i").test(videoLine)) throw new Error(`Le WebM n’utilise pas l’encodeur ${expectedCodec} attendu.`);
  if (!rate || Math.abs(Number(rate[1]) - FPS) > 0.02) throw new Error("Le WebM n’est pas encodé à 30 images par seconde.");
  if (durationMatch) {
    const actualDuration = Number(durationMatch[1]) * 3600 + Number(durationMatch[2]) * 60 + Number(durationMatch[3]);
    if (Math.abs(actualDuration - preflight.duration_seconds) > 1 / FPS) throw new Error("La durée du WebM ne correspond pas au nombre de frames calculé.");
  }
  const frameMatches = [...report.matchAll(/frame=\s*(\d+)/g)];
  if (!frameMatches.length || Number(frameMatches.at(-1)[1]) !== preflight.frame_count) throw new Error("Le nombre d’images décodées ne correspond pas au plan Motion.");
  if (transparent && !/yuva/i.test(videoLine)) throw new Error("Le rendu avait demandé un canal alpha, mais FFmpeg ne détecte pas de format vidéo avec alpha.");
}

async function render(request, preflight, requestPath, dataRoot, expectedProjectId) {
  const cancellation = createCancellationController();
  try { return await withResourceLease(RENDER_RESOURCES, async () => {
    const lease = await verifyResourceLease(RENDER_RESOURCES);
      const current = await readRequest(requestPath, dataRoot, expectedProjectId);
      assertMotionRequestFingerprint(preflight.request_sha256, current.requestSha256);
      if (JSON.stringify(current.request) !== JSON.stringify(request)) throw new Error("La demande Motion a changé depuis son précontrôle; recommencez.");
      const freshPreflight = await makePreflight(request, dataRoot, current.requestSha256);
    if (freshPreflight.output_directory !== preflight.output_directory) throw new Error("La destination Motion a changé depuis le précontrôle.");
    const segments = ["artifacts", "motion-sequence-renders", projectHash(request.project_id), `render-${request.request_id}`];
    const parent = await safeDirectory(dataRoot, segments.slice(0, -1), true);
    const outputDirectory = path.join(parent, segments.at(-1));
    await mkdir(outputDirectory, { recursive: false });
    const filename = `motion-studio-${request.snapshot.active_view === "montage" ? "montage" : request.snapshot.selected_key}.webm`;
    const outputPath = path.join(outputDirectory, filename);
    const workDirectory = path.join(dataRoot, "work", "motion-sequence", request.request_id);
    let mediaServer;
    let childTracking;
    let outputCreated = false;
    const renderStartedAt = new Date().toISOString();
    try {
      await safeDirectory(dataRoot, ["work", "motion-sequence"], true);
      await mkdir(workDirectory, { recursive: false });
      cancellation.assertNotCancelled();
      const catalog = await loadCatalog();
      const assets = await verifySnapshotAssets(request.snapshot, request.project_id, dataRoot);
      const media = selectedMedia(request, assets);
      mediaServer = await startMediaServer(media);
      const compositionRequest = buildMotionSequenceCompositionProps(request, catalog, mediaServer.urls);
      const browserOptions = resolveRemotionBrowserOptions();
      childTracking = trackRemotionChildProcesses([browserOptions.browserExecutable, freshPreflight.capabilities.ffmpeg_path]);
      const { renderMedia, selectComposition } = await import("@remotion/renderer");
      const serveUrl = await bundle({ entryPoint: ENTRY_POINT, outDir: path.join(workDirectory, "bundle") });
      cancellation.assertNotCancelled();
      const inputProps = compositionRequest.props;
      const composition = await selectComposition({ serveUrl, id: "MotionSequences", inputProps, ...browserOptions });
      cancellation.assertNotCancelled();
      await renderMedia({
        composition, serveUrl, codec: compositionRequest.transparent ? "vp9" : "vp8",
        imageFormat: "png",
        ...(compositionRequest.transparent ? { pixelFormat: "yuva420p" } : {}),
        ...(media.audio ? { audioCodec: "opus", audioBitrate: "192K" } : {}),
        outputLocation: outputPath, inputProps, overwrite: false, concurrency: 2,
        chromiumOptions: { gl: "angle" }, videoBitrate: "10M",
        ffmpegOverride: freshPreflight.capabilities.ffmpeg_path,
        cancelSignal: cancellation.registerRenderCancellation,
        ...browserOptions,
      });
      cancellation.assertNotCancelled();
        await childTracking.waitForRegistrations();
      const registrationError = childTracking.registrationError();
      if (registrationError) throw new Error(`Impossible d’inscrire un processus Remotion au bail partagé : ${registrationError.message}`);
        childTracking.restore();
      outputCreated = true;
      const outputInfo = await lstat(outputPath);
      if (outputInfo.isSymbolicLink() || !outputInfo.isFile() || outputInfo.size < 128) throw new Error("Remotion n’a pas produit de fichier WebM ordinaire non vide.");
        await inspectAndDecode(freshPreflight.capabilities.ffmpeg_path, freshPreflight.capabilities.ffprobe_path, outputPath, freshPreflight, compositionRequest.transparent, cancellation);
      const digest = await sha256File(outputPath);
      const completedAt = new Date().toISOString();
        const snapshotHash = motionSnapshotSha256(request.snapshot);
      const info = await stat(outputPath);
      return {
        format: "track-content-motion-sequence-render-v1", schema_version: 1,
        request_id: request.request_id, project_id: request.project_id,
        expected_revision: request.expected_revision, scene_keys: compositionRequest.sceneKeys,
        file_name: filename, file_path: outputPath, mime_type: "video/webm", size_bytes: info.size,
          sha256: digest, request_sha256: preflight.request_sha256, snapshot_sha256: snapshotHash,
        width: compositionRequest.width, height: compositionRequest.height, fps: FPS,
        frame_count: compositionRequest.durationInFrames, duration_seconds: compositionRequest.durationSeconds,
        started_at: renderStartedAt, completed_at: completedAt,
        output_directory: outputDirectory, resources: lease.resources,
        estimated_disk: freshPreflight.disk,
      };
    } catch (error) {
      if (outputCreated || error?.code === "ABORT_ERR") await rm(outputPath, { force: true }).catch(() => undefined);
      await rm(outputDirectory, { recursive: true, force: true }).catch(() => undefined);
      throw error;
    } finally {
      childTracking?.restore();
      if (mediaServer) await mediaServer.close().catch(() => undefined);
      await rm(workDirectory, { recursive: true, force: true }).catch(() => undefined);
    }
  }, { signal: cancellation.signal }); }
  finally { cancellation.close(); }
}

export async function runCli(argv = process.argv.slice(2)) {
  let preflightOnly = false;
  let requestPath = "";
  let preflightRequestSha256 = "";
  for (let index = 0; index < argv.length; index += 1) {
    if (argv[index] === "--preflight-only" && !preflightOnly) preflightOnly = true;
    else if (argv[index] === "--request" && !requestPath && argv[index + 1]) { requestPath = argv[index + 1]; index += 1; }
    else if (argv[index] === "--preflight-request-sha256" && !preflightRequestSha256 && argv[index + 1]) { preflightRequestSha256 = argv[index + 1]; index += 1; }
    else throw new Error("Usage : motion-sequence-desktop-runner.mjs [--preflight-only] --request <fichier-json> [--preflight-request-sha256 <sha256>]");
  }
  if (!requestPath) throw new Error("Usage : motion-sequence-desktop-runner.mjs [--preflight-only] --request <fichier-json> [--preflight-request-sha256 <sha256>]");
  if (preflightOnly && preflightRequestSha256) throw new Error("Le précontrôle ne reçoit pas de fingerprint antérieur.");
  if (!preflightOnly && !/^[a-f0-9]{64}$/iu.test(preflightRequestSha256)) throw new Error("Le rendu exige le SHA-256 du fichier de demande renvoyé par le précontrôle Desktop.");
  const dataRoot = desktopRoot();
  const expectedProjectId = process.env.TRACK_AGENT_ARTIFACT_PROJECT_ID || "";
  const { request, requestPath: canonicalRequestPath, requestSha256 } = await readRequest(requestPath, dataRoot, expectedProjectId);
  const preflight = await makePreflight(request, dataRoot, requestSha256);
  if (preflightOnly) { console.log(JSON.stringify(preflight)); return; }
  assertMotionRequestFingerprint(preflightRequestSha256, preflight.request_sha256);
  console.log(JSON.stringify(await render(request, preflight, canonicalRequestPath, dataRoot, expectedProjectId)));
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  runCli().catch((error) => {
    console.error(error instanceof Error ? error.message : String(error));
    process.exitCode = 1;
  });
}
