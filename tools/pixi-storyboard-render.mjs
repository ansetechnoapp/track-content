#!/usr/bin/env node
import { createHash, randomBytes, randomUUID } from "node:crypto";
import { createReadStream } from "node:fs";
import { access, mkdir, readFile, realpath, rm, stat, statfs, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import { spawn } from "node:child_process";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { findExecutable, native } from "../native/track-content-desktop/agent-control/core.mjs";
import { registerResourceProcess, resourceLeaseEnvironment, verifyResourceLease } from "./resource-scheduler.mjs";
import { renderOutputDimensions, validateRenderSourceDimensions, validateRenderedDimensions } from "./render-dimensions.mjs";
import { validateRenderedDuration } from "./render-duration.mjs";
import { resolveRuntime } from "./desktop-runtime-paths.mjs";
import { desktopRoot } from "./desktop-root.mjs";

const ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const REQUIRED_RESOURCES = { profile: "render", memoryMiB: 2048, cpuThreads: 2, locks: ["heavy-render"] };
const MAX_MANIFEST_BYTES = 2 * 1024 * 1024;
const MAX_UPLOAD_BYTES = 512 * 1024 * 1024;
const MAX_DURATION_SECONDS = 90;
const MAX_SIDE = 1920;

function emit(type, fields = {}) {
  process.stdout.write(JSON.stringify({ type, ...fields }) + "\n");
}

function fail(message) { throw new Error(message); }

function parseArgs(argv) {
  const values = new Map();
  for (let index = 0; index < argv.length; index += 1) {
    const flag = argv[index];
    if (!["--project-id", "--manifest"].includes(flag) || values.has(flag)) fail("Option absente, répétée ou inconnue : " + flag);
    const value = argv[index + 1];
    if (!value || value.startsWith("--")) fail("Valeur absente pour " + flag + ".");
    values.set(flag, value);
    index += 1;
  }
  const projectId = values.get("--project-id");
  const manifestPath = values.get("--manifest");
  if (!projectId || !manifestPath) fail("--project-id et --manifest sont obligatoires.");
  if (!/^[A-Za-z0-9][A-Za-z0-9._-]{2,100}$/u.test(projectId)) fail("L’identifiant projectId est invalide.");
  return { projectId, manifestPath };
}

function isInside(root, candidate) {
  const relative = path.relative(root, candidate);
  return Boolean(relative) && relative !== ".." && !relative.startsWith(".." + path.sep) && !path.isAbsolute(relative);
}

function sha256(bytes) { return createHash("sha256").update(bytes).digest("hex"); }

async function hashFile(filePath) {
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(filePath)) hash.update(chunk);
  return hash.digest("hex");
}

async function readBody(request, maximumBytes) {
  const chunks = [];
  let bytes = 0;
  for await (const chunk of request) {
    bytes += chunk.length;
    if (bytes > maximumBytes) fail("La requête du navigateur dépasse la limite autorisée.");
    chunks.push(chunk);
  }
  return Buffer.concat(chunks);
}

async function runTool(executable, args, { timeoutMs = 60_000, maxOutput = 1_000_000 } = {}) {
  return new Promise((resolve, reject) => {
    const child = spawn(executable, args, {
      cwd: ROOT,
      env: resourceLeaseEnvironment(),
      stdio: ["ignore", "pipe", "pipe"],
      windowsHide: true,
    });
    let stdout = "";
    let stderr = "";
    let timedOut = false;
    let unregister = () => undefined;
    let registrationError = null;
    let closed = false;
    const registerPromise = child.pid
      ? registerResourceProcess(child.pid).then((release) => {
        unregister = release;
        if (closed) unregister();
      }).catch((error) => { registrationError = error; child.kill(); })
      : Promise.resolve();
    const timer = setTimeout(() => { timedOut = true; child.kill(); }, timeoutMs);
    child.stdout.on("data", (chunk) => {
      stdout += chunk.toString("utf8");
      if (stdout.length > maxOutput) child.kill();
    });
    child.stderr.on("data", (chunk) => {
      stderr += chunk.toString("utf8");
      if (stderr.length > maxOutput) child.kill();
    });
    child.on("error", (error) => {
      clearTimeout(timer);
      reject(error);
    });
    child.on("close", async (code) => {
      closed = true;
      clearTimeout(timer);
      await registerPromise;
      unregister();
      if (registrationError) return reject(registrationError);
      if (timedOut) return reject(new Error("La commande locale a dépassé son délai."));
      if (code !== 0) return reject(new Error(stderr.trim() || stdout.trim() || `Commande locale arrêtée (${code}).`));
      resolve({ stdout, stderr });
    });
  });
}

function contentType(filePath) {
  const extension = path.extname(filePath).toLowerCase();
  if (extension === ".png") return "image/png";
  if (extension === ".jpg" || extension === ".jpeg") return "image/jpeg";
  if (extension === ".webp") return "image/webp";
  if (extension === ".svg") return "image/svg+xml";
  if (extension === ".js") return "text/javascript; charset=utf-8";
  if (extension === ".html") return "text/html; charset=utf-8";
  if (extension === ".mp4") return "video/mp4";
  return "application/octet-stream";
}

async function serveFile(response, filePath) {
  await access(filePath);
  response.writeHead(200, {
    "Content-Type": contentType(filePath),
    "Cache-Control": "no-store",
    "Access-Control-Allow-Origin": "*",
    "X-Content-Type-Options": "nosniff",
  });
  createReadStream(filePath).pipe(response);
}

async function prepareManifest(args) {
  const manifestCandidate = path.resolve(ROOT, args.manifestPath);
  if (!isInside(path.join(ROOT, "project"), manifestCandidate)) fail("Le manifeste doit se trouver sous le dossier canonique project/.");
  const manifestPath = await realpath(manifestCandidate);
  const bytes = await readFile(manifestPath);
  if (bytes.length > MAX_MANIFEST_BYTES) fail("Le manifeste dépasse 2 Mio.");
  const manifest = JSON.parse(bytes.toString("utf8"));
  if (manifest.format !== "track-content-pixi-storyboard-v1" || manifest.schemaVersion !== 1) fail("Format ou version de manifeste Pixi inconnus.");
  if (manifest.projectId !== args.projectId) fail("Le projectId du manifeste ne correspond pas au projet demandé.");
  if (!/^[0-9]{8}$/u.test(manifest.projectFolder || "")) fail("Le projectFolder du manifeste est invalide.");
  const projectRoot = await realpath(path.join(ROOT, "project", manifest.projectFolder));
  if (!isInside(path.join(ROOT, "project"), projectRoot) || !isInside(projectRoot, manifestPath)) fail("Le manifeste n’appartient pas au dossier projet déclaré.");
  const info = await readFile(path.join(projectRoot, "Info.md"), "utf8");
  if (!info.includes(`Identifiant Studio (\`projectId\`) : \`${args.projectId}\``)) fail("Info.md ne confirme pas le projectId du manifeste.");

  const output = manifest.output;
  if (!output || output.audio !== false) fail("Cette sortie doit être muette.");
  const width = Number(output.width), height = Number(output.height), fps = Number(output.fps);
  try { validateRenderSourceDimensions(width, height); }
  catch (error) { fail(error instanceof Error ? error.message : "Les dimensions source sont invalides."); }
  if (width > MAX_SIDE || height > MAX_SIDE) fail("Les dimensions source dépassent 1920 px par côté.");
  const render = renderOutputDimensions(width, height, true);
  const durationSeconds = Number(output.durationSeconds);
  if (!Number.isInteger(fps) || fps < 1 || fps > 60) fail("La cadence doit être comprise entre 1 et 60 i/s.");
  if (!Number.isFinite(durationSeconds) || durationSeconds < 1 || durationSeconds > MAX_DURATION_SECONDS) fail("La durée doit être comprise entre 1 et 90 secondes.");
  if (!Array.isArray(manifest.scenes) || manifest.scenes.length < 1 || manifest.scenes.length > 60) fail("Le nombre de scènes est invalide.");
  if (!Number.isInteger(Number(manifest.boardRevision)) || Number(manifest.boardRevision) < 1) fail("La révision de planche du manifeste est invalide.");

  let expectedStart = 0;
  const assets = new Map();
  const sourceRecords = [];
  for (let index = 0; index < manifest.scenes.length; index += 1) {
    const scene = manifest.scenes[index];
    if (scene.order !== index + 1 || Number(scene.startSeconds) !== expectedStart || Number(scene.durationSeconds) <= 0) fail(`La scène ${index + 1} n’est pas dans l’ordre ou contient un trou temporel.`);
    expectedStart += Number(scene.durationSeconds);
    if (!scene.image || !scene.motion || typeof scene.motion !== "object") fail(`La scène ${index + 1} doit avoir une image et une courbe de mouvement.`);
    const zoomStart = Number(scene.motion.zoomStart ?? 1), zoomEnd = Number(scene.motion.zoomEnd ?? 1);
    if (![zoomStart, zoomEnd].every((zoom) => Number.isFinite(zoom) && zoom >= 1 && zoom <= 1.08)) fail(`Le zoom de la scène ${index + 1} sort de la limite douce de 8 %.`);
    for (const key of ["panXStart", "panXEnd", "panYStart", "panYEnd", "shakePixels", "shakeSeconds"]) {
      if (scene.motion[key] !== undefined && (!Number.isFinite(Number(scene.motion[key])) || Math.abs(Number(scene.motion[key])) > 16)) fail(`Le mouvement ${key} de la scène ${index + 1} est invalide.`);
    }
    if (scene.particles && !["pumice", "lapilli", "dust"].includes(scene.particles)) fail(`Le type de particules de la scène ${index + 1} n’est pas pris en charge.`);
    for (const [kind, relative] of [["image", scene.image], ["overlay", scene.overlay]]) {
      if (!relative) continue;
      const candidate = path.resolve(projectRoot, relative);
      if (!isInside(projectRoot, candidate)) fail(`Le chemin ${kind} de la scène ${index + 1} sort du projet.`);
      const filePath = await realpath(candidate);
      if (!isInside(projectRoot, filePath)) fail(`Le chemin réel ${kind} de la scène ${index + 1} sort du projet.`);
      const details = await stat(filePath);
      if (!details.isFile() || details.size < 1 || details.size > 48 * 1024 * 1024) fail(`Le fichier ${kind} de la scène ${index + 1} est vide ou dépasse 48 Mio.`);
      const extension = path.extname(filePath).toLowerCase();
      if (![".png", ".jpg", ".jpeg", ".webp", ".svg"].includes(extension)) fail(`L’extension du fichier ${kind} de la scène ${index + 1} n’est pas prise en charge.`);
      const hash = await hashFile(filePath);
      const key = `${index + 1}-${kind}`;
      assets.set(key, { filePath, hash, kind });
      sourceRecords.push({ scene: index + 1, kind, path: path.relative(ROOT, filePath).replaceAll("\\", "/"), sha256: hash, sizeBytes: details.size });
      scene[`${kind}Url`] = `/asset/${key}${extension}`;
    }
  }
  if (expectedStart !== durationSeconds) fail("La somme des durées de scènes ne correspond pas à la durée annoncée.");
  if (!sourceRecords.filter((record) => record.kind === "image").length) fail("Aucune image n’est déclarée.");
  return {
    manifest, manifestPath, manifestSha256: sha256(bytes), projectRoot, assets, sourceRecords,
    sourceWidth: width, sourceHeight: height,
    width: render.width, height: render.height, renderScale: render.scale,
    fps, durationSeconds, frameCount: Math.round(durationSeconds * fps), isPreview: true,
  };
}

async function requireApprovedBoard(projectId, expectedRevision, expectedFrameCount) {
  const executable = await findExecutable();
  const [approval, boardResult] = await Promise.all([
    native(executable, ["editing-studio", "design", "require-approved", projectId], { timeoutMs: 20_000 }),
    native(executable, ["editing-studio", "design", "board", projectId], { timeoutMs: 20_000 }),
  ]);
  const approvalRecord = approval.approval;
  const board = boardResult.board;
  if (!approvalRecord?.current || !board?.approval_current) fail("Le Studio ne confirme pas l’approbation de la planche courante.");
  if (Number(approvalRecord.board_revision) !== expectedRevision || Number(board.revision) !== expectedRevision) fail("La planche a changé depuis le manifeste; relis la nouvelle révision avant le rendu.");
  const frames = (board.scenes || []).flatMap((scene) => scene.frames || []);
  if (frames.length !== expectedFrameCount || frames.some((frame) => frame.current?.decision_status !== "accepted" || frame.pending_corrections || frame.corrections_to_verify)) {
    fail(`La planche doit conserver ses ${expectedFrameCount} frames acceptées sans correction en attente.`);
  }
  return { boardRevision: Number(board.revision), approvedAtMs: Number(approvalRecord.approved_at_ms), acceptedFrames: frames.length };
}

async function writeHttpJson(response, status, payload) {
  response.writeHead(status, { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store", "Access-Control-Allow-Origin": "*" });
  response.end(JSON.stringify(payload));
}

async function muxAndVerify(prepared, runtime, rawPath, outputPath, reportPath, runId, boardApproval, browserPreflight, startedAt) {
  const raw = await stat(rawPath);
  if (raw.size < 1 || raw.size > MAX_UPLOAD_BYTES) fail("Le flux H.264 reçu est vide ou trop volumineux.");
  const muxArgs = [
    "-hide_banner", "-loglevel", "error", "-nostdin", "-y", "-fflags", "+genpts",
    "-framerate", String(prepared.fps), "-f", "h264", "-i", rawPath,
    "-map", "0:v:0", "-c:v", "copy", "-an",
    "-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709", "-color_range", "tv",
    "-t", prepared.durationSeconds.toFixed(6), "-movflags", "+faststart", "-threads", "2", outputPath,
  ];
  emit("progress", { stage: "mux", message: "Assemblage MP4 muet…" });
  await runTool(runtime.ffmpeg, muxArgs, { timeoutMs: 300_000, maxOutput: 1_000_000 });
  const probeResult = await runTool(runtime.ffprobe, [
    "-v", "error", "-count_frames", "-show_streams", "-show_format", "-of", "json", outputPath,
  ], { timeoutMs: 60_000, maxOutput: 500_000 });
  const probe = JSON.parse(probeResult.stdout);
  const video = probe.streams?.find((stream) => stream.codec_type === "video");
  const audio = probe.streams?.find((stream) => stream.codec_type === "audio");
  const rate = String(video?.avg_frame_rate || video?.r_frame_rate || "").split("/").map(Number);
  const actualFps = rate.length === 2 && rate[1] ? rate[0] / rate[1] : 0;
  const nominalRate = String(video?.r_frame_rate || "").split("/").map(Number);
  const nominalFps = nominalRate.length === 2 && nominalRate[1] ? nominalRate[0] / nominalRate[1] : 0;
  if (!video || video.codec_name !== "h264") fail("Le MP4 ne correspond pas au H.264 attendu.");
  try {
    validateRenderedDimensions(Number(video.width), Number(video.height), prepared.width, prepared.height, prepared.isPreview);
  } catch (error) {
    fail(error instanceof Error ? error.message : "Le MP4 ne correspond pas aux dimensions préparées.");
  }
  if (video.pix_fmt !== "yuv420p") fail(`Le format de pixels H.264 (${video.pix_fmt || "inconnu"}) n’est pas validé.`);
  if (Math.abs(nominalFps - prepared.fps) > 0.0001 || Math.abs(actualFps - prepared.fps) > 0.005) fail("La cadence MP4 ne correspond pas à la cadence du manifeste.");
  if (Number(video.nb_read_frames || video.nb_frames || 0) !== prepared.frameCount) fail("Le MP4 ne contient pas toutes les images attendues.");
  let actualDuration;
  try {
    actualDuration = validateRenderedDuration(video.duration, probe.format?.duration, prepared.durationSeconds, prepared.fps);
  } catch (error) {
    fail(error instanceof Error ? error.message : "La durée MP4 ne correspond pas au manifeste.");
  }
  if (audio) fail("Une piste audio inattendue est présente dans le rendu muet.");
  if (video.color_primaries !== "bt709" || video.color_transfer !== "bt709" || video.color_space !== "bt709" || video.color_range !== "tv") {
    fail("Le MP4 ne porte pas les tags vidéo BT.709 limités attendus.");
  }
  emit("progress", { stage: "decode", message: "Vérification complète du décodage…" });
  await runTool(runtime.ffmpeg, ["-hide_banner", "-loglevel", "error", "-nostdin", "-xerror", "-i", outputPath, "-f", "null", "-"], { timeoutMs: 300_000, maxOutput: 500_000 });
  const outputStat = await stat(outputPath);
  const ffprobeVersion = (await runTool(runtime.ffprobe, ["-version"], { timeoutMs: 10_000 })).stdout.split(/\r?\n/u)[0];
  const report = {
    format: "track-content-pixi-storyboard-render-v1",
    schemaVersion: 1,
    runId,
    projectId: prepared.manifest.projectId,
    projectFolder: prepared.manifest.projectFolder,
    name: prepared.manifest.name,
    manifest: path.relative(ROOT, prepared.manifestPath).replaceAll("\\", "/"),
    manifestSha256: prepared.manifestSha256,
    boardApproval: boardApproval,
    sourceAssets: prepared.sourceRecords,
    renderEngine: `PixiJS ${browserPreflight.pixiVersion} / WebGL 2 / WebCodecs`,
    webglRenderer: browserPreflight.renderer,
    encoder: {
      codec: browserPreflight.encoder,
      hardwareAccelerationRequested: browserPreflight.hardwareAccelerationRequested,
      hardwareAccelerationSelected: "non exposé par ce navigateur; non revendiqué",
    },
    resolution: { width: prepared.width, height: prepared.height },
    sourceResolution: { width: prepared.sourceWidth, height: prepared.sourceHeight },
    renderScale: prepared.renderScale,
    fps: prepared.fps,
    frameCount: prepared.frameCount,
    durationSeconds: actualDuration,
    audio: { present: false, tracks: [] },
    video: {
      path: path.relative(ROOT, outputPath).replaceAll("\\", "/"),
      sizeBytes: outputStat.size,
      sha256: await hashFile(outputPath),
      codec: video.codec_name,
      profile: video.profile,
      pixelFormat: video.pix_fmt,
      frameRate: video.r_frame_rate || video.avg_frame_rate,
      averageFrameRate: video.avg_frame_rate,
      colorPrimaries: video.color_primaries,
      colorTransfer: video.color_transfer,
      colorSpace: video.color_space,
      colorRange: video.color_range,
    },
    rawH264: { sizeBytes: raw.size, sha256: await hashFile(rawPath) },
    ffprobeVersion,
    startedAt,
    completedAt: new Date().toISOString(),
    status: "completed",
  };
  await writeFile(reportPath, JSON.stringify(report, null, 2) + "\n", { flag: "wx" });
  await rm(rawPath, { force: true });
  return report;
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  await verifyResourceLease(REQUIRED_RESOURCES);
  const prepared = await prepareManifest(args);
  const boardApproval = await requireApprovedBoard(args.projectId, Number(prepared.manifest.boardRevision), prepared.manifest.scenes.length);
  const runtime = resolveRuntime();
  await Promise.all([access(runtime.ffmpeg), access(runtime.ffprobe)]);
  const outputDirectory = path.join(prepared.projectRoot, "production", "pixi-preview", "renders");
  await mkdir(outputDirectory, { recursive: true });
  const disk = await statfs(outputDirectory);
  const freeBytes = Number(disk.bavail) * Number(disk.bsize);
  if (!Number.isFinite(freeBytes) || freeBytes < 512 * 1024 * 1024) fail("Il reste moins de 512 Mio sur le volume de sortie; le rendu est arrêté avant l’encodage.");
  const runId = randomUUID();
  const stem = `pompei-preview-${runId.slice(0, 8)}`;
  const outputPath = path.join(outputDirectory, `${stem}.mp4`);
  const reportPath = path.join(outputDirectory, `${stem}.render.json`);
  const rawRoot = path.join(ROOT, "work", "pixi-storyboard-render");
  await mkdir(rawRoot, { recursive: true });
  const rawPath = path.join(rawRoot, `${runId}.h264`);
  const readyPath = path.join(rawRoot, `${runId}.ready.json`);
  const token = randomBytes(24).toString("hex");
  const manifest = {
    ...prepared.manifest,
    runId,
    scenes: prepared.manifest.scenes.map((scene) => ({
      ...scene,
      imageUrl: `${scene.imageUrl}?token=${token}`,
      overlayUrl: scene.overlayUrl ? `${scene.overlayUrl}?token=${token}` : undefined,
    })),
  };
  const htmlTemplate = await readFile(new URL("./pixi-storyboard-render-page.html", import.meta.url), "utf8");
  const html = htmlTemplate.replaceAll("__TOKEN__", token);
  const client = await readFile(new URL("./pixi-storyboard-render-client.js", import.meta.url));
  const pixiBundle = path.join(desktopRoot(ROOT), "src", "editing_studio", "pixi-studio.bundle.js");
  await access(pixiBundle);
  const createdAt = new Date().toISOString();
  let browserPreflight = null;
  let preflightResolve;
  const preflightPromise = new Promise((resolve) => { preflightResolve = resolve; });
  let uploadStarted = false;
  let renderFinished = false;
  let renderError = null;
  let previewLoaded = false;
  let previewResolve;
  const previewPromise = new Promise((resolve) => { previewResolve = resolve; });
  const server = createServer(async (request, response) => {
    try {
      const url = new URL(request.url || "/", "http://127.0.0.1");
      if (url.searchParams.get("token") !== token) return writeHttpJson(response, 403, { error: "Jeton local invalide." });
      if (request.method === "OPTIONS") {
        response.writeHead(204, { "Access-Control-Allow-Origin": "*", "Access-Control-Allow-Methods": "GET,POST,OPTIONS", "Access-Control-Allow-Headers": "Content-Type" });
        return response.end();
      }
      if (request.method === "GET" && url.pathname === "/") {
        response.writeHead(200, { "Content-Type": "text/html; charset=utf-8", "Cache-Control": "no-store", "Content-Security-Policy": "default-src 'self' data: blob:; img-src 'self' data: blob:; media-src 'self' blob:; connect-src 'self'; script-src 'self' 'unsafe-eval'; style-src 'self' 'unsafe-inline'; object-src 'none'; base-uri 'none'" });
        return response.end(html);
      }
      if (request.method === "GET" && url.pathname === "/client.js") {
        response.writeHead(200, { "Content-Type": "text/javascript; charset=utf-8", "Cache-Control": "no-store", "X-Content-Type-Options": "nosniff" });
        return response.end(client);
      }
      if (request.method === "GET" && url.pathname === "/pixi.js") return await serveFile(response, pixiBundle);
      if (request.method === "GET" && url.pathname === "/bootstrap") {
        response.writeHead(200, { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store" });
        return response.end(JSON.stringify({
          manifest,
          renderWidth: prepared.width,
          renderHeight: prepared.height,
          renderScale: prepared.renderScale,
        }));
      }
      if (request.method === "GET" && url.pathname.startsWith("/asset/")) {
        const assetName = url.pathname.slice("/asset/".length);
        const extension = path.extname(assetName).toLowerCase();
        const asset = prepared.assets.get(assetName.slice(0, -extension.length));
        if (asset && path.extname(asset.filePath).toLowerCase() !== extension) return writeHttpJson(response, 404, { error: "Extension d’asset invalide." });
        if (!asset) return writeHttpJson(response, 404, { error: "Ressource absente." });
        return await serveFile(response, asset.filePath);
      }
      if (request.method === "POST" && url.pathname === "/preflight") {
        const payload = JSON.parse((await readBody(request, 100_000)).toString("utf8"));
        if (browserPreflight) return writeHttpJson(response, 409, { error: "Le précontrôle navigateur a déjà été reçu." });
        browserPreflight = payload;
        preflightResolve(payload);
        emit("browser-preflight", { ok: payload.ok === true, pixiVersion: payload.pixiVersion, webglVersion: payload.webglVersion, encoder: payload.encoder, error: payload.error || null });
        return await writeHttpJson(response, 200, { accepted: true });
      }
      if (request.method === "POST" && url.pathname === "/progress") {
        const payload = JSON.parse((await readBody(request, 100_000)).toString("utf8"));
        const current = Math.max(0, Math.min(prepared.frameCount, Number(payload.frameIndex) || 0));
        emit("render-progress", { frame: current, totalFrames: prepared.frameCount, progress: Number(payload.progress) || 0 });
        return await writeHttpJson(response, 200, { accepted: true });
      }
      if (request.method === "POST" && url.pathname === "/upload") {
        if (!browserPreflight?.ok || uploadStarted) return writeHttpJson(response, 409, { error: "Le précontrôle n’est pas prêt ou un flux a déjà été envoyé." });
        uploadStarted = true;
        const raw = await readBody(request, MAX_UPLOAD_BYTES);
        if (raw.length < 1) fail("Le flux H.264 du navigateur est vide.");
        await writeFile(rawPath, raw, { flag: "wx" });
        const startedAt = createdAt;
        const report = await muxAndVerify(prepared, runtime, rawPath, outputPath, reportPath, runId, boardApproval, browserPreflight, startedAt);
        renderFinished = true;
        emit("completed", { output: report.video.path, sha256: report.video.sha256, durationSeconds: report.durationSeconds, resolution: `${prepared.width}x${prepared.height}`, fps: prepared.fps, frames: prepared.frameCount });
        return await writeHttpJson(response, 200, { status: "completed", durationSeconds: report.durationSeconds, resolution: `${prepared.width}x${prepared.height}`, output: report.video.path });
      }
      if (request.method === "GET" && url.pathname === "/preview.mp4") {
        if (!renderFinished) return writeHttpJson(response, 409, { error: "Le MP4 est encore en cours de vérification." });
        return await serveFile(response, outputPath);
      }
      if (request.method === "POST" && url.pathname === "/preview-loaded") {
        if (!renderFinished) return writeHttpJson(response, 409, { error: "Le MP4 n’est pas encore prêt." });
        previewLoaded = true;
        previewResolve();
        return await writeHttpJson(response, 200, { accepted: true });
      }
      return await writeHttpJson(response, 404, { error: "Route absente." });
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      emit("request-error", { path: new URL(request.url || "/", "http://127.0.0.1").pathname, error: message });
      const requestPath = new URL(request.url || "/", "http://127.0.0.1").pathname;
      if (request.method === "POST" && requestPath === "/upload" && !renderFinished) renderError = message;
      if (request.method === "POST" && requestPath === "/preflight" && !browserPreflight) {
        browserPreflight = { ok: false, error: message };
        preflightResolve(browserPreflight);
      }
      if (!response.headersSent) await writeHttpJson(response, 500, { error: message });
      else response.destroy();
    }
  });
  server.requestTimeout = 1_800_000;
  server.headersTimeout = 30_000;
  server.keepAliveTimeout = 5_000;
  server.maxRequestsPerSocket = 10;
  await new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(0, "127.0.0.1", resolve);
  });
  const address = server.address();
  const url = `http://127.0.0.1:${address.port}/?token=${token}`;
  const startedAt = createdAt;
  const withTimeout = (promise, milliseconds, label) => {
    let timer;
    return Promise.race([
      promise,
      new Promise((_, reject) => { timer = setTimeout(() => reject(new Error(`${label} : délai dépassé.`)), milliseconds); }),
    ]).finally(() => clearTimeout(timer));
  };
  try {
    await writeFile(readyPath, JSON.stringify({ url, projectId: args.projectId, boardRevision: boardApproval.boardRevision }, null, 2) + "\n", { flag: "wx" });
    emit("ready", { readyFile: path.relative(ROOT, readyPath).replaceAll("\\", "/"), projectId: args.projectId, boardRevision: boardApproval.boardRevision, scenes: prepared.manifest.scenes.length, durationSeconds: prepared.durationSeconds, resolution: `${prepared.width}x${prepared.height}`, sourceResolution: `${prepared.sourceWidth}x${prepared.sourceHeight}`, fps: prepared.fps, audio: false });
    const browser = await withTimeout(preflightPromise, 180_000, "Le précontrôle navigateur n’a pas été reçu");
    if (!browser?.ok || Number(browser.webglVersion) !== 2 || !String(browser.encoder || "").startsWith("avc1.")
      || Number(browser.width) !== prepared.width || Number(browser.height) !== prepared.height
      || Number(browser.fps) !== prepared.fps || Number(browser.totalFrames) !== prepared.frameCount) {
      fail(browser?.error || "WebGL 2 ou H.264 n’est pas disponible dans le navigateur intégré.");
    }
    const uploadWait = new Promise((resolve, reject) => {
      const check = setInterval(() => {
        if (renderError) { clearInterval(check); clearTimeout(renderTimer); reject(new Error(renderError)); }
        else if (renderFinished) { clearInterval(check); clearTimeout(renderTimer); resolve(); }
      }, 250);
      const renderTimer = setTimeout(() => { clearInterval(check); reject(new Error("Le rendu navigateur n’a pas terminé dans le délai prévu.")); }, 1_650_000);
    });
    await uploadWait;
    if (!previewLoaded) await withTimeout(previewPromise, 120_000, "Le navigateur n’a pas chargé l’aperçu final");
    const finalReport = JSON.parse(await readFile(reportPath, "utf8"));
    emit("result", { status: "completed", output: finalReport.video.path, report: path.relative(ROOT, reportPath).replaceAll("\\", "/"), sha256: finalReport.video.sha256 });
  } finally {
    await new Promise((resolve) => server.close(resolve));
    await rm(rawPath, { force: true });
    if (!renderFinished) await rm(outputPath, { force: true });
    await rm(readyPath, { force: true });
  }
}

main().catch((error) => {
  const message = error instanceof Error ? error.message : String(error);
  process.stderr.write(JSON.stringify({ status: "failed", error: message }) + "\n");
  process.exitCode = 1;
});
