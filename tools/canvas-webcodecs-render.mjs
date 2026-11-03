#!/usr/bin/env node
import { createHash, randomBytes, randomUUID } from "node:crypto";
import { access, appendFile, mkdir, mkdtemp, readFile, realpath, rm, stat, statfs, writeFile } from "node:fs/promises";
import { createReadStream } from "node:fs";
import { createServer } from "node:http";
import { spawnSync } from "node:child_process";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { verifyResourceLease } from "./resource-scheduler.mjs";
import { resolveDesktopDataRoot, resolveRuntime } from "./hyperframes-native-runner.mjs";
import { CANVAS_RENDER_CONTENT_SECURITY_POLICY, canvasRenderRequestAuthorized, canvasRenderSessionCookie, desktopCanvasContext, openDesktopCanvasPage } from "./canvas-desktop-browser.mjs";
import { validateRenderedDuration } from "./render-duration.mjs";

const ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const TOOL_ID = "video.canvas-webcodecs-manifest-render";
const STYLEFRAME_TOOL_ID = "video.canvas-webcodecs-styleframe";
const RESOURCES = { profile: "render", memoryMiB: 2048, cpuThreads: 2, locks: ["heavy-render"] };
const MAX_DURATION_SECONDS = 600;
const MAX_ASSETS = 8;
const MAX_ASSET_BYTES = 20 * 1024 * 1024;
const MAX_VIDEO_BYTES = 150 * 1024 * 1024;
const RENDER_TIMEOUT_SECONDS = 5400;
const RENDER_PROCESS_STARTED_AT_MS = Date.now();
// Le lanceur tue l'arbre à 90 min. Le budget commence dès le démarrage du script
// et conserve une minute de marge après les pires étapes post-encodage.
const POST_ENCODE_RESERVE_MS = (15 * 60 + 120 + 15 * 60 + 30) * 1_000;
const ENCODE_STARTUP_CLEANUP_MARGIN_MS = 60 * 1_000;
const ENCODE_DEADLINE_AT_MS = RENDER_PROCESS_STARTED_AT_MS
  + RENDER_TIMEOUT_SECONDS * 1_000
  - POST_ENCODE_RESERVE_MS
  - ENCODE_STARTUP_CLEANUP_MARGIN_MS;
const POLL_INTERVAL_MS = 1_000;
const DESIGN_APPROVAL_POLL_MS = 60_000;
const RUN_ID_PATTERN = /^agent-run-[0-9a-f-]{36}$/u;

function parseArgs(argv) {
  const allowed = new Set(["action", "project-id", "manifest", "quality", "frame-index"]);
  const values = {};
  for (let index = 0; index < argv.length; index += 2) {
    const flag = argv[index], value = argv[index + 1];
    if (!flag?.startsWith("--") || !allowed.has(flag.slice(2)) || value === undefined || value.startsWith("--")) {
      throw new Error("Options refusées : --action, --project-id, --manifest, --quality ou --frame-index selon l’action.");
    }
    const key = flag.slice(2);
    if (Object.hasOwn(values, key)) throw new Error(`Option répétée : ${flag}.`);
    values[key] = value;
  }
  if (!values["project-id"] || !values.manifest || !["render", "export-frame"].includes(values.action)) throw new Error("Une action render ou export-frame, un projectId et un manifeste sont requis.");
  if (values.action === "render" && !["preview", "final"].includes(values.quality)) throw new Error("Le rendu exige quality=preview|final.");
  if (values.action === "export-frame" && (!/^\d+$/u.test(values["frame-index"] || "") || values.quality !== undefined)) throw new Error("L’export statique exige un frame-index entier et n’accepte pas quality.");
  if (!/^[\w-]{1,120}$/u.test(values["project-id"])) throw new Error("projectId invalide.");
  return { action: values.action, projectId: values["project-id"], manifestArg: values.manifest, quality: values.quality, frameIndex: Number(values["frame-index"]) };
}

function sha256(data) { return createHash("sha256").update(data).digest("hex"); }
function createCanvasRendererIdentity(projectId, runId, action) {
  return {
    token: randomBytes(24).toString("hex"),
    projectId,
    runId,
    renderer: "canvas-webcodecs",
    action,
  };
}
async function hashFile(file) { return sha256(await readFile(file)); }
function safeJson(value, label) { try { return JSON.parse(value); } catch (error) { throw new Error(`${label} n’est pas un JSON valide : ${error.message}`); } }
function parseRate(value) { const [numerator, denominator] = String(value || "").split("/").map(Number); return denominator ? numerator / denominator : numerator; }
function delay(ms) { return new Promise((resolve) => setTimeout(resolve, ms)); }
export function isSameOriginMutation(request, expectedOrigin) {
  return typeof request.headers.origin === "string"
    && request.headers.origin === expectedOrigin
    && request.headers["sec-fetch-site"] === "same-origin";
}
export function validateVideoColorRange(video) {
  if (video?.color_range !== "tv") {
    throw new Error(`La vidéo doit déclarer la plage couleur limitée tv; FFprobe a renvoyé ${video?.color_range || "absente"}.`);
  }
  return video.color_range;
}
export function canvasStyleFrameRenderProof(browser, expectedMode) {
  if (!["cef_osr", "tools_iframe"].includes(expectedMode) || browser?.renderMode !== expectedMode) {
    throw new Error("Le mode de rendu de la preuve de frame Canvas ne correspond pas à la surface sélectionnée.");
  }
  const { targetId, rendererHostTargetId } = browser;
  if (typeof targetId !== "string" || !targetId.trim()
    || typeof rendererHostTargetId !== "string" || !rendererHostTargetId.trim()) {
    throw new Error("La preuve de frame Canvas exige les identifiants CDP du moteur et de sa surface hôte.");
  }
  if (expectedMode === "cef_osr" && (targetId === rendererHostTargetId || browser.visibilityState !== "visible")) {
    throw new Error("La preuve de frame Canvas exige une cible windowless visible distincte de son hôte.");
  }
  if (expectedMode === "tools_iframe" && targetId !== rendererHostTargetId) {
    throw new Error("La preuve de frame Canvas doit pointer vers la cible CEF Outils web qui héberge son iframe.");
  }
  return {
    renderMode: expectedMode,
    renderSurface: expectedMode === "cef_osr" ? "CanvasRenderer CEF windowless" : "Outils web CEF iframe",
    renderTargetId: targetId,
    rendererHostTargetId,
    rendererVisibilityState: browser.visibilityState ?? null,
  };
}
function rejectMutation(request, response) {
  request.resume();
  response.writeHead(403, { "Cache-Control": "no-store", Connection: "close" });
  response.end("Mutation locale refusée : origine non vérifiée");
}
function assertEncodeDeadline() {
  if (Date.now() >= ENCODE_DEADLINE_AT_MS) {
    throw new Error(`Le budget de précontrôle et d’encodage est écoulé; ${Math.round((POST_ENCODE_RESERVE_MS + ENCODE_STARTUP_CLEANUP_MARGIN_MS) / 1_000)} s restent réservées au mux, aux sondes, à la validation finale et au nettoyage avant le plafond de ${RENDER_TIMEOUT_SECONDS} s du lanceur.`);
  }
}
function evenAtMost(value) { return Math.max(2, Math.floor(value / 2) * 2); }
export function renderDimensions(project, quality) {
  if (quality === "final") return { width: project.width, height: project.height };
  const shortSide = Math.min(project.width, project.height);
  const scale = Math.min(1, 360 / shortSide);
  return {
    width: evenAtMost(project.width * scale),
    height: evenAtMost(project.height * scale),
  };
}
export function validateProjectDimensions(width, height, quality) {
  const minimum = quality === "preview" ? 2 : 360;
  if (!Number.isInteger(width) || !Number.isInteger(height) || width < minimum || height < minimum
    || width > 3840 || height > 3840 || width % 2 || height % 2) {
    if (quality === "preview") throw new Error("La résolution source du manifeste doit être paire et comprise entre 2 et 3840 px pour permettre un aperçu sans agrandissement.");
    throw new Error("La résolution finale du manifeste doit être paire et comprise entre 360 et 3840 px.");
  }
  return { width, height };
}
export function validateRenderDimensions(project, quality) {
  const dimensions = renderDimensions(project, quality);
  const minimum = quality === "preview" ? 2 : 360;
  const { width, height } = dimensions;
  if (!Number.isInteger(width) || !Number.isInteger(height) || width % 2 || height % 2
    || width < minimum || height < minimum || width > 3840 || height > 3840) {
    if (quality === "preview") throw new Error("La résolution d’aperçu doit rester paire, comprise entre 2 et 3840 px et ne pas être agrandie.");
    throw new Error("La résolution finale doit rester paire et comprise entre 360 et 3840 px.");
  }
  if (width > project.width || height > project.height) throw new Error("La résolution de sortie ne doit pas agrandir les dimensions sources.");
  return dimensions;
}
function assertInside(root, candidate, label) {
  const relative = path.relative(root, candidate);
  if (!relative || relative.startsWith(`..${path.sep}`) || relative === ".." || path.isAbsolute(relative)) throw new Error(`${label} doit rester dans le dossier canonique du projet.`);
}
function resolveProjectPath(projectRoot, relativePath, label) {
  if (typeof relativePath !== "string" || !relativePath || path.isAbsolute(relativePath) || /[\0]/u.test(relativePath)) throw new Error(`${label} doit être un chemin relatif au projet.`);
  const resolved = path.resolve(projectRoot, relativePath);
  assertInside(projectRoot, resolved, label);
  return resolved;
}
function cleanProjectFolder(folder) {
  if (!/^\d{8,}$/u.test(folder)) throw new Error("Le manifeste doit se trouver dans un dossier projet numérique canonique.");
  return folder;
}
function parseInfoValue(info, label) {
  const line = info.split(/\r?\n/u).find((entry) => entry.startsWith(`- ${label} : `));
  return line?.match(/ : `([^`]+)`$/u)?.[1] || "";
}
function run(executable, args, { timeout = 120_000, encoding = "utf8", maxBuffer = 16 * 1024 * 1024 } = {}) {
  const result = spawnSync(executable, args, { encoding, windowsHide: true, timeout, maxBuffer });
  if (result.error || result.status !== 0) throw new Error(`${path.basename(executable)} a échoué : ${result.error?.message || String(result.stderr || result.stdout || `code ${result.status}`).slice(-2_000)}`);
  return result.stdout;
}
function requireCurrentDesignApproval(projectId, executable) {
  if (!executable || !path.isAbsolute(executable)) throw new Error("Le moteur natif Desktop doit vérifier la validation de la planche avant le rendu.");
  const result = spawnSync(executable, ["editing-studio", "design", "require-approved", projectId], {
    encoding: "utf8", windowsHide: true, timeout: 30_000, maxBuffer: 2 * 1024 * 1024,
  });
  if (result.error) throw new Error(`Vérification de la validation de planche impossible : ${result.error.message}`);
  if (result.status !== 0) throw new Error((result.stderr || "La planche de conception n’autorise pas encore l’animation.").trim());
  const value = safeJson(result.stdout, "Le reçu de validation de planche");
  const approval = value.approval;
  if (value.schema_version !== 1 || approval?.project_id !== projectId || approval.current !== true
    || !Number.isInteger(approval.board_revision)) {
    throw new Error("Le moteur natif n’a pas confirmé la révision exacte de la planche validée.");
  }
  return approval;
}
async function loadProject({ projectId, manifestArg, requireAudio = true, quality }) {
  if (path.isAbsolute(manifestArg) || /(^|[\\/])\.\.([\\/]|$)|[\0]/u.test(manifestArg)) throw new Error("Le manifeste doit être indiqué par un chemin relatif au dépôt, sans remontée de dossier.");
  const manifestPath = path.resolve(ROOT, manifestArg);
  const relative = path.relative(path.join(ROOT, "project"), manifestPath);
  const parts = relative.split(path.sep);
  if (parts.length < 3 || parts[0] === ".." || parts[0] === ".") throw new Error("Le manifeste doit se trouver sous project/<id>/production/.");
  const projectFolder = cleanProjectFolder(parts[0]);
  if (!parts[1] || parts[1].toLocaleLowerCase("en-US") !== "production") throw new Error("Le manifeste doit se trouver sous le dossier production du projet.");
  const projectRoot = path.join(ROOT, "project", projectFolder);
  const projectReal = await realpath(projectRoot);
  const manifestReal = await realpath(manifestPath);
  assertInside(projectReal, manifestReal, "Le manifeste");
  const manifest = safeJson(await readFile(manifestReal, "utf8"), "Le manifeste Canvas/WebCodecs");
  if (manifest.format !== "track-content-canvas-webcodecs-manifest" || manifest.schemaVersion !== 1) throw new Error("Format ou version de manifeste Canvas/WebCodecs non pris en charge.");
  if (manifest.projectId !== projectId) throw new Error("Le projectId du manifeste ne correspond pas au projet demandé.");
  const infoPath = path.join(projectReal, "Info.md");
  const info = await readFile(infoPath, "utf8");
  if (parseInfoValue(info, "Identifiant local du dossier") !== projectFolder) throw new Error("Info.md ne confirme pas le dossier projet canonique.");
  if (parseInfoValue(info, "Identifiant Studio \(`projectId`\)") !== projectId) throw new Error("Info.md ne confirme pas le projectId canonique; rendu bloqué.");
  const title = parseInfoValue(info, "Titre exact du projet");
  if (!title) throw new Error("Info.md ne contient pas le titre exact du projet.");
  const draftId = parseInfoValue(info, "Identifiant CapCut \(`draftId`\)");
  if (!draftId) throw new Error("Info.md ne contient pas le draftId CapCut canonique.");
  const compositionPath = resolveProjectPath(projectReal, manifest.composition, "La composition");
  const audioPath = requireAudio ? resolveProjectPath(projectReal, manifest.audio, "La narration audio") : null;
  const compositionReal = await realpath(compositionPath);
  assertInside(projectReal, compositionReal, "La composition");
  if (!/\.(?:mjs|js)$/iu.test(compositionReal)) throw new Error("La composition doit être un module JavaScript .mjs ou .js.");
  const compositionStat = await stat(compositionReal);
  if (!compositionStat.isFile() || compositionStat.size < 32 || compositionStat.size > 2 * 1024 * 1024) throw new Error("Composition absente, vide ou supérieure à 2 Mio.");
  let audioReal = null;
  if (audioPath) {
    audioReal = await realpath(audioPath);
    assertInside(projectReal, audioReal, "La narration audio");
    if (!/\.(?:mp3|wav|m4a|aac)$/iu.test(audioReal)) throw new Error("La narration doit être un fichier MP3, WAV, M4A ou AAC.");
    const audioStat = await stat(audioReal);
    if (!audioStat.isFile() || audioStat.size < 1_024 || audioStat.size > 100 * 1024 * 1024) throw new Error("Narration absente, vide ou supérieure à 100 Mio.");
  }
  const assets = manifest.assets ?? [];
  if (!Array.isArray(assets) || assets.length > MAX_ASSETS) throw new Error(`Le manifeste accepte au plus ${MAX_ASSETS} images.`);
  const resolvedAssets = [];
  let totalAssetBytes = 0;
  for (const [index, asset] of assets.entries()) {
    if (!asset || !["image", "video"].includes(asset.type) || !/^[\w-]{1,64}$/u.test(asset.id || "")) throw new Error(`Asset ${index} doit avoir un id sûr et être une image ou une vidéo.`);
    if (!asset.sourceUrl || !/^https:\/\//iu.test(asset.sourceUrl) || !asset.license || !asset.author) throw new Error(`Asset ${asset.id} doit garder son URL source, sa licence et son auteur.`);
    const allowedPath = asset.type === "image" ? /\.(?:png|jpe?g|webp)$/iu : /\.(?:mp4|webm)$/iu;
    if (!allowedPath.test(String(asset.path || ""))) throw new Error(`Asset ${asset.id} a une extension incompatible avec son type.`);
    const assetPath = resolveProjectPath(projectReal, asset.path, `Asset ${asset.id}`);
    const assetReal = await realpath(assetPath);
    assertInside(projectReal, assetReal, `Asset ${asset.id}`);
    const assetStat = await stat(assetReal);
    const maxAssetBytes = asset.type === "video" ? MAX_VIDEO_BYTES : MAX_ASSET_BYTES;
    if (!assetStat.isFile() || assetStat.size < 128 || assetStat.size > maxAssetBytes) throw new Error(`Asset ${asset.id} dépasse la limite locale autorisée pour son type.`);
    totalAssetBytes += assetStat.size;
    if (totalAssetBytes > 300 * 1024 * 1024) throw new Error("Le poids cumulé des assets dépasse 300 Mio.");
    resolvedAssets.push({ ...asset, file: assetReal, sizeBytes: assetStat.size });
  }
  if (new Set(resolvedAssets.map((asset) => asset.id)).size !== resolvedAssets.length) throw new Error("Les ids d’image doivent être uniques.");
  const output = manifest.output;
  const width = Number(output?.width), height = Number(output?.height), fps = Number(output?.fps), durationSeconds = Number(output?.durationSeconds);
  validateProjectDimensions(width, height, quality);
  if (![24, 25, 30, 50, 60].includes(fps)) throw new Error("La cadence doit être 24, 25, 30, 50 ou 60 i/s.");
  if (!Number.isFinite(durationSeconds) || durationSeconds < 1 || durationSeconds > MAX_DURATION_SECONDS) throw new Error(`La durée doit être comprise entre 1 et ${MAX_DURATION_SECONDS} secondes.`);
  const frames = Math.round(durationSeconds * fps);
  if (Math.abs(frames / fps - durationSeconds) > 0.0001 || frames > 36_000) throw new Error("La durée doit correspondre exactement à un nombre entier d’images.");
  if (!Number.isSafeInteger(frames) || frames <= 0) throw new Error("Le nombre d’images du manifeste est invalide.");
  return {
    manifest, manifestReal, projectFolder, projectRoot: projectReal, projectId, title, draftId,
    compositionPath: compositionReal, audioPath: audioReal, assets: resolvedAssets,
    width, height, fps, frames, durationSeconds,
  };
}

function makePage({ width, height, fps, frames, bitrate, assets, styleFrameIndex }) {
  const config = JSON.stringify({ width, height, fps, frames, bitrate, assets: assets.map(({ id, type }) => ({ id, type })), ...(styleFrameIndex === undefined ? {} : { styleFrameIndex }) }).replaceAll("<", "\\u003c");
  return `<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=${width},height=${height}"><style>html,body{margin:0;width:${width}px;height:${height}px;overflow:hidden;background:#111}canvas{display:block}</style></head><body><canvas id="c" width="${width}" height="${height}"></canvas><script id="config" type="application/json">${config}</script><script type="module" src="/browser-runtime.js"></script></body></html>`;
}
async function collect(request, limit = 256 * 1024 * 1024) {
  const chunks = []; let size = 0;
  for await (const chunk of request) { size += chunk.length; if (size > limit) throw new Error("Flux H.264 brut supérieur à 256 Mio."); chunks.push(chunk); }
  return Buffer.concat(chunks, size);
}
function closeServer(server) { return new Promise((resolve) => server.close(resolve)); }
async function removeTempTree(folder) {
  for (let attempt = 0; attempt < 12; attempt++) {
    try { await rm(folder, { recursive: true, force: true }); return; }
    catch (error) { if (!["EBUSY", "EPERM", "ENOTEMPTY"].includes(error?.code) || attempt === 11) throw error; await delay(250 * (attempt + 1)); }
  }
}

async function createProgressLog({ desktopRoot, projectId, runId, fps }) {
  if (!RUN_ID_PATTERN.test(runId)) return { file: "", append: async () => {} };
  const directory = path.join(desktopRoot, "agent-progress", "canvas-webcodecs");
  await mkdir(directory, { recursive: true });
  const resolvedDirectory = await realpath(directory);
  assertInside(desktopRoot, resolvedDirectory, "Le journal de progression");
  const file = path.join(resolvedDirectory, `${sha256(projectId).slice(0, 24)}-${runId}.ndjson`);
  const started = Date.now();
  let chain = Promise.resolve();
  return {
    file,
    append(frame) {
      const done = Number(String(frame).split("/")[0]);
      const entry = { at: new Date().toISOString(), elapsedMs: Date.now() - started, frame, ...(Number.isFinite(done) && done > 0 ? { seconds: Number(((done - 1) / fps).toFixed(3)) } : {}) };
      chain = chain.then(() => appendFile(file, `${JSON.stringify(entry)}\n`, "utf8")).catch(() => {});
      return chain;
    },
  };
}

async function encodeInChrome({ desktopContext, project, width, height, bitrate, tempRoot, compositionSource, browserRuntime, approvalRevision, progressLog, renderIdentity }) {
  const rawPath = path.join(tempRoot, "video.h264");
  const page = makePage({ width, height, fps: project.fps, frames: project.frames, bitrate, assets: project.assets });
  let browser = null, failure = "", uploaded = false, progress = "", ticks = 0;
  let expectedOrigin = "";
  const server = createServer(async (request, response) => {
    try {
      const url = new URL(request.url || "/", "http://127.0.0.1");
      if (!canvasRenderRequestAuthorized(url, request.headers.cookie, renderIdentity, desktopContext.renderMode)) {
        request.resume(); response.writeHead(403, { "Cache-Control": "no-store", Connection: "close" }); response.end("Identité du moteur Canvas invalide"); return;
      }
      if (request.method === "POST" && !isSameOriginMutation(request, expectedOrigin)) { rejectMutation(request, response); return; }
      if (request.method === "GET" && url.pathname === "/") {
        response.writeHead(200, { "Content-Type": "text/html; charset=utf-8", "Cache-Control": "no-store", "Content-Security-Policy": CANVAS_RENDER_CONTENT_SECURITY_POLICY, "X-Content-Type-Options": "nosniff", "Referrer-Policy": "no-referrer", "Set-Cookie": canvasRenderSessionCookie(renderIdentity) }); response.end(page); return;
      }
      if (request.method === "GET" && url.pathname === "/composition.js") { response.writeHead(200, { "Content-Type": "text/javascript; charset=utf-8", "Cache-Control": "no-store" }); response.end(compositionSource); return; }
      if (request.method === "GET" && url.pathname === "/browser-runtime.js") { response.writeHead(200, { "Content-Type": "text/javascript; charset=utf-8", "Cache-Control": "no-store" }); response.end(browserRuntime); return; }
      const assetMatch = url.pathname.match(/^\/asset\/(\d+)$/u);
      if (request.method === "GET" && assetMatch) {
        const asset = project.assets[Number(assetMatch[1])];
        if (!asset) { response.writeHead(404); response.end("Asset absent"); return; }
        const ext = path.extname(asset.file).toLocaleLowerCase("en-US");
        const types = { ".png": "image/png", ".webp": "image/webp", ".jpg": "image/jpeg", ".jpeg": "image/jpeg", ".mp4": "video/mp4", ".webm": "video/webm" };
        if (asset.type !== "video") { response.writeHead(200, { "Content-Type": types[ext], "Content-Length": asset.sizeBytes, "Cache-Control": "no-store" }); response.end(await readFile(asset.file)); return; }
        const range = request.headers.range;
        const match = typeof range === "string" ? range.match(/^bytes=(\d*)-(\d*)$/u) : null;
        if (range && !match) { response.writeHead(416); response.end("Range non pris en charge"); return; }
        const start = match && !match[1] && match[2] ? Math.max(0, asset.sizeBytes - Number(match[2])) : match ? Number(match[1] || 0) : 0;
        const end = match && match[1] && match[2] ? Math.min(Number(match[2]), asset.sizeBytes - 1) : asset.sizeBytes - 1;
        if (start > end || start >= asset.sizeBytes) { response.writeHead(416, { "Content-Range": `bytes */${asset.sizeBytes}` }); response.end(); return; }
        response.writeHead(match ? 206 : 200, { "Content-Type": types[ext], "Accept-Ranges": "bytes", "Content-Length": end - start + 1, ...(match ? { "Content-Range": `bytes ${start}-${end}/${asset.sizeBytes}` } : {}), "Cache-Control": "no-store" });
        const stream = createReadStream(asset.file, { start, end });
        stream.on("error", (error) => { if (!response.headersSent) response.writeHead(500); response.destroy(error); });
        stream.pipe(response); return;
      }
      if (request.method === "POST" && url.pathname === "/progress") { progress = (await collect(request, 1_000)).toString(); await progressLog.append(progress); if (ticks++ % 5 === 0) console.log(`Canvas/WebCodecs images ${progress}`); response.writeHead(204); response.end(); return; }
      if (request.method === "POST" && url.pathname === "/error") { failure = (await collect(request, 20_000)).toString(); response.writeHead(204); response.end(); return; }
      if (request.method === "POST" && url.pathname === "/upload") { const bytes = await collect(request); await writeFile(rawPath, bytes, { flag: "wx" }); uploaded = true; response.writeHead(200); response.end("ok"); return; }
      response.writeHead(404); response.end("Not found");
    } catch (error) { response.writeHead(500); response.end(error instanceof Error ? error.message : String(error)); }
  });
  await new Promise((resolve, reject) => { server.once("error", reject); server.listen(0, "127.0.0.1", resolve); });
  const { port } = server.address();
  expectedOrigin = `http://127.0.0.1:${port}`;
  try {
    assertEncodeDeadline();
    browser = await openDesktopCanvasPage(desktopContext, `http://127.0.0.1:${port}/`, { offscreenIdentity: renderIdentity });
    assertEncodeDeadline();
    let lastApprovalCheckAt = 0;
    while (!uploaded && !failure) {
      browser.assertAlive();
      assertEncodeDeadline();
      if (Date.now() - lastApprovalCheckAt >= DESIGN_APPROVAL_POLL_MS) {
        lastApprovalCheckAt = Date.now();
        const approval = requireCurrentDesignApproval(project.projectId, desktopContext.executable);
        if (approval.board_revision !== approvalRevision) throw new Error("La planche a changé pendant le rendu. La tâche est interrompue; valide sa nouvelle révision avant de relancer l’animation.");
      }
      await delay(POLL_INTERVAL_MS);
    }
    if (failure) throw new Error(`Échec dans le Chromium intégré : ${failure}`);
    assertEncodeDeadline();
    return {
      rawPath,
      bytes: (await stat(rawPath)).size,
      encoderConfig: "avc1.640028 / annexb / prefer-hardware requested",
      progress,
      progressLog: progressLog.file,
      renderMode: browser.renderMode,
      renderTargetId: browser.targetId,
      rendererHostTargetId: browser.rendererHostTargetId,
      rendererVisibilityState: browser.visibilityState,
    };
  } finally {
    try { await browser?.close(); } finally {
      try { await closeServer(server); } finally { await desktopContext.releaseRendererLease(); }
    }
  }
}

async function exportFrameInChrome({ desktopContext, project, frameIndex, tempRoot, compositionSource, browserRuntime, renderIdentity }) {
  const pngPath = path.join(tempRoot, "design-frame.png");
  const page = makePage({ ...project, bitrate: 0, styleFrameIndex: frameIndex });
  let browser = null, failure = "", uploaded = false;
  let expectedOrigin = "";
  const server = createServer(async (request, response) => {
    try {
      const url = new URL(request.url || "/", "http://127.0.0.1");
      if (!canvasRenderRequestAuthorized(url, request.headers.cookie, renderIdentity, desktopContext.renderMode)) {
        request.resume(); response.writeHead(403, { "Cache-Control": "no-store", Connection: "close" }); response.end("Identité du moteur Canvas invalide"); return;
      }
      if (request.method === "POST" && !isSameOriginMutation(request, expectedOrigin)) { rejectMutation(request, response); return; }
      if (request.method === "GET" && url.pathname === "/") {
        response.writeHead(200, { "Content-Type": "text/html; charset=utf-8", "Cache-Control": "no-store", "Content-Security-Policy": CANVAS_RENDER_CONTENT_SECURITY_POLICY, "X-Content-Type-Options": "nosniff", "Referrer-Policy": "no-referrer", "Set-Cookie": canvasRenderSessionCookie(renderIdentity) }); response.end(page); return;
      }
      if (request.method === "GET" && url.pathname === "/composition.js") { response.writeHead(200, { "Content-Type": "text/javascript", "Cache-Control": "no-store" }); response.end(compositionSource); return; }
      if (request.method === "GET" && url.pathname === "/browser-runtime.js") { response.writeHead(200, { "Content-Type": "text/javascript", "Cache-Control": "no-store" }); response.end(browserRuntime); return; }
      const assetMatch = url.pathname.match(/^\/asset\/(\d+)$/u);
      if (request.method === "GET" && assetMatch) {
        const asset = project.assets[Number(assetMatch[1])];
        if (!asset) { response.writeHead(404); response.end("Asset absent"); return; }
        const ext = path.extname(asset.file).toLocaleLowerCase("en-US");
        const types = { ".png": "image/png", ".webp": "image/webp", ".jpg": "image/jpeg", ".jpeg": "image/jpeg", ".mp4": "video/mp4", ".webm": "video/webm" };
        if (asset.type !== "video") { response.writeHead(200, { "Content-Type": types[ext], "Content-Length": asset.sizeBytes, "Cache-Control": "no-store" }); response.end(await readFile(asset.file)); return; }
        const range = request.headers.range;
        const match = typeof range === "string" ? range.match(/^bytes=(\d*)-(\d*)$/u) : null;
        if (range && !match) { response.writeHead(416); response.end("Range non pris en charge"); return; }
        const start = match && !match[1] && match[2] ? Math.max(0, asset.sizeBytes - Number(match[2])) : match ? Number(match[1] || 0) : 0;
        const end = match && match[1] && match[2] ? Math.min(Number(match[2]), asset.sizeBytes - 1) : asset.sizeBytes - 1;
        if (start > end || start >= asset.sizeBytes) { response.writeHead(416, { "Content-Range": `bytes */${asset.sizeBytes}` }); response.end(); return; }
        response.writeHead(match ? 206 : 200, { "Content-Type": types[ext], "Accept-Ranges": "bytes", "Content-Length": end - start + 1, ...(match ? { "Content-Range": `bytes ${start}-${end}/${asset.sizeBytes}` } : {}), "Cache-Control": "no-store" });
        const stream = createReadStream(asset.file, { start, end });
        stream.on("error", (error) => { if (!response.headersSent) response.writeHead(500); response.destroy(error); });
        stream.pipe(response); return;
      }
      if (request.method === "POST" && url.pathname === "/error") { failure = (await collect(request, 20_000)).toString(); response.writeHead(204); response.end(); return; }
      if (request.method === "POST" && url.pathname === "/styleframe") {
        const png = await collect(request, 48 * 1024 * 1024);
        if (png.length < 64 || png.subarray(0, 8).toString("hex") !== "89504e470d0a1a0a") throw new Error("Le moteur Canvas n’a pas envoyé un PNG valide.");
        await writeFile(pngPath, png, { flag: "wx" }); uploaded = true; response.writeHead(204); response.end(); return;
      }
      response.writeHead(404); response.end("Not found");
    } catch (error) { response.writeHead(500); response.end(error instanceof Error ? error.message : String(error)); }
  });
  await new Promise((resolve, reject) => { server.once("error", reject); server.listen(0, "127.0.0.1", resolve); });
  const { port } = server.address();
  expectedOrigin = `http://127.0.0.1:${port}`;
  try {
    browser = await openDesktopCanvasPage(desktopContext, `http://127.0.0.1:${port}/`, { offscreenIdentity: renderIdentity });
    const started = Date.now();
    while (!uploaded && !failure) {
      browser.assertAlive();
      if (Date.now() - started > 120_000) throw new Error("L’export de frame Canvas a dépassé 2 minutes.");
      await delay(200);
    }
    if (failure) throw new Error(`Échec de l’export Canvas : ${failure}`);
    return {
      pngPath,
      bytes: (await stat(pngPath)).size,
      renderProof: canvasStyleFrameRenderProof(browser, desktopContext.renderMode),
    };
  } finally {
    try { await browser?.close(); } finally {
      try { await closeServer(server); } finally { await desktopContext.releaseRendererLease(); }
    }
  }
}

async function main() {
  const { action, projectId, manifestArg, quality, frameIndex } = parseArgs(process.argv.slice(2));
  const project = await loadProject({ projectId, manifestArg, requireAudio: action === "render", quality });
  const runId = randomUUID();
  const desktopContext = await desktopCanvasContext(project.projectId, undefined, runId);
  try {
  if (action === "export-frame") {
    if (!Number.isSafeInteger(frameIndex) || frameIndex < 0 || frameIndex >= project.frames) throw new Error(`frame-index doit être entre 0 et ${project.frames - 1}.`);
    if (process.env.TRACK_AGENT_SCRIPT_ID !== STYLEFRAME_TOOL_ID || !process.env.TRACK_AGENT_SCRIPT_RUN_ID) throw new Error("L’export PNG doit passer par le script Canvas de frame de conception autorisé.");
    const lease = await verifyResourceLease(RESOURCES);
    console.log(`Bail de frame Canvas vérifié : ${lease.id}`);
    const compositionText = await readFile(project.compositionPath, "utf8");
    if (/^\s*import\s/mu.test(compositionText)) throw new Error("La composition doit être autonome; ses images sont fournies par le manifeste.");
    if (!/\bexport\s+(?:async\s+)?function\s+renderFrame\b|\bexport\s+const\s+renderFrame\b|\bexport\s*\{[^}]*renderFrame/u.test(compositionText)) throw new Error("La composition doit exporter renderFrame(ctx, frameIndex, timeSeconds, assets, config).");
    const browserRuntime = await readFile(path.join(ROOT, "tools", "canvas-webcodecs-browser-runtime.js"), "utf8");
    const compositionSha256 = sha256(compositionText), manifestSha256 = await hashFile(project.manifestReal);
    const compositionSource = compositionText.replace(/^\s*import\s+.+?;\s*$/gmu, "");
    const tempRoot = await mkdtemp(path.join(os.tmpdir(), "track-canvas-styleframe-"));
    const outputDirectory = path.join(project.projectRoot, "production", "design-frames", "canvas-export");
    await mkdir(outputDirectory, { recursive: true });
    const resolvedProject = await realpath(project.projectRoot), resolvedOutputDirectory = await realpath(outputDirectory);
    assertInside(resolvedProject, resolvedOutputDirectory, "Les exports de frames");
    const renderIdentity = createCanvasRendererIdentity(project.projectId, runId, "export-frame");
    const stem = `frame-${String(frameIndex).padStart(6, "0")}-${runId}`;
    const outputPath = path.join(resolvedOutputDirectory, `${stem}.png`), reportPath = path.join(resolvedOutputDirectory, `${stem}.json`);
    try {
      const rendered = await exportFrameInChrome({ desktopContext, project, frameIndex, tempRoot, compositionSource, browserRuntime, renderIdentity });
      const png = await readFile(rendered.pngPath);
      const signature = "89504e470d0a1a0a";
      if (png.length < 24 || png.subarray(0, 8).toString("hex") !== signature || png.subarray(12, 16).toString("ascii") !== "IHDR") throw new Error("L’export de composition n’a pas produit un PNG valide.");
      const width = png.readUInt32BE(16), height = png.readUInt32BE(20);
      if (width !== project.width || height !== project.height) throw new Error("Le PNG Canvas ne respecte pas la résolution déclarée dans le manifeste.");
      await writeFile(outputPath, png, { flag: "wx" });
      const report = {
        format: "track-content-canvas-styleframe", schemaVersion: 1, toolId: STYLEFRAME_TOOL_ID, runId,
        projectId: project.projectId, projectFolder: project.projectFolder, projectTitle: project.title,
        manifest: path.relative(ROOT, project.manifestReal).replaceAll(path.sep, "/"), manifestSha256,
        composition: path.relative(ROOT, project.compositionPath).replaceAll(path.sep, "/"), compositionSha256,
        ...rendered.renderProof, browserRuntimeSha256: sha256(browserRuntime),
        frameIndex, timeSeconds: frameIndex / project.fps, width, height,
        assets: await Promise.all(project.assets.map(async (asset) => ({ id: asset.id, type: asset.type, projectPath: asset.path, sha256: await hashFile(asset.file) }))),
        output: path.relative(ROOT, outputPath).replaceAll(path.sep, "/"), outputSha256: sha256(png),
        renderedAt: new Date().toISOString(), status: "completed",
      };
      await writeFile(reportPath, `${JSON.stringify(report, null, 2)}\n`, { flag: "wx" });
      console.log(JSON.stringify({ status: "completed", output: outputPath, report: reportPath, frameIndex, timeSeconds: report.timeSeconds, width, height, sha256: report.outputSha256 }, null, 2));
    } catch (error) {
      await Promise.all([outputPath, reportPath].map((file) => rm(file, { force: true }).catch(() => {})));
      throw error;
    } finally { await removeTempTree(tempRoot); }
    return;
  }

  const designApproval = requireCurrentDesignApproval(project.projectId, desktopContext.executable);
  if (process.env.TRACK_AGENT_SCRIPT_ID !== TOOL_ID || !process.env.TRACK_AGENT_SCRIPT_RUN_ID) throw new Error("Ce rendu doit passer par agent:scripts -- approve-run; reçu protégé absent.");
  const lease = await verifyResourceLease(RESOURCES);
  console.log(`Bail heavy-render vérifié : ${lease.id}`);
  const desktop = resolveDesktopDataRoot();
  if (!desktop.ready) throw new Error(desktop.reason || "Stockage Desktop indisponible.");
  const capacity = await statfs(desktop.path), freeBytes = Number(capacity.bavail) * Number(capacity.bsize);
  const minimumFreeBytes = quality === "final" ? 1024 ** 3 : 512 * 1024 ** 2;
  if (freeBytes < minimumFreeBytes) throw new Error(`Espace Desktop insuffisant : ${Math.floor(freeBytes / 1024 ** 2)} Mio disponibles.`);
  const runtime = resolveRuntime();
  for (const executable of [runtime.ffmpeg, runtime.ffprobe]) await access(executable);
  const audioInfo = safeJson(run(runtime.ffprobe, ["-v", "error", "-show_streams", "-show_format", "-of", "json", project.audioPath]), "FFprobe narration");
  if (!audioInfo.streams?.some((stream) => stream.codec_type === "audio")) throw new Error("La narration ne contient aucune piste audio.");
  const compositionText = await readFile(project.compositionPath, "utf8");
  if (/^\s*import\s/mu.test(compositionText)) throw new Error("La composition doit être autonome; ses images sont fournies par le manifeste.");
  const browserRuntime = await readFile(path.join(ROOT, "tools", "canvas-webcodecs-browser-runtime.js"), "utf8");
  if (!/\bexport\s+(?:async\s+)?function\s+renderFrame\b|\bexport\s+const\s+renderFrame\b|\bexport\s*\{[^}]*renderFrame/u.test(compositionText)) throw new Error("La composition doit exporter renderFrame(ctx, frameIndex, timeSeconds, assets, config).");
  const inputSha = sha256(compositionText), audioSha = await hashFile(project.audioPath);
  const compositionSource = compositionText.replace(/^\s*import\s+.+?;\s*$/gmu, "");
  const { width, height } = validateRenderDimensions(project, quality);
  const bitrate = Math.round(width * height * project.fps * (quality === "final" ? 0.105 : 0.055));
  const renderIdentity = createCanvasRendererIdentity(project.projectId, runId, "render");
  const tempRoot = await mkdtemp(path.join(os.tmpdir(), "track-canvas-manifest-"));
  const desktopArtifactDir = path.join(desktop.path, "artifacts", "canvas-webcodecs", sha256(project.projectId).slice(0, 24));
  const projectRenderDir = path.join(project.projectRoot, "production", "canvas-webcodecs", "renders");
  await Promise.all([mkdir(desktopArtifactDir, { recursive: true }), mkdir(projectRenderDir, { recursive: true })]);
  const desktopRoot = await realpath(desktop.path), artifactRoot = await realpath(desktopArtifactDir), projectRoot = await realpath(project.projectRoot), renderRoot = await realpath(projectRenderDir);
  assertInside(desktopRoot, artifactRoot, "Le dossier d’artefacts"); assertInside(projectRoot, renderRoot, "Le dossier de rendu");
  const stem = `${runId}-${quality}`, outputPath = path.join(artifactRoot, `${stem}.mp4`), projectCopy = path.join(renderRoot, `${stem}.mp4`), reportPath = path.join(artifactRoot, `${stem}.json`);
  const progressLog = await createProgressLog({ desktopRoot, projectId: project.projectId, runId: process.env.TRACK_AGENT_SCRIPT_RUN_ID || "", fps: project.fps });
  if (progressLog.file) console.log(`Journal de progression : ${progressLog.file}`);
  const startedAt = new Date().toISOString();
  try {
    const encoded = await encodeInChrome({ desktopContext, project, width, height, bitrate, tempRoot, compositionSource, browserRuntime, approvalRevision: designApproval.board_revision, progressLog, renderIdentity });
    run(runtime.ffmpeg, ["-hide_banner", "-loglevel", "error", "-y", "-fflags", "+genpts", "-framerate", String(project.fps), "-i", encoded.rawPath, "-i", project.audioPath, "-map", "0:v:0", "-map", "1:a:0", "-c:v", "copy", "-video_track_timescale", String(project.fps), "-af", `aresample=48000:async=1:first_pts=0,apad=pad_dur=${project.durationSeconds}`, "-c:a", "aac", "-b:a", "192k", "-ar", "48000", "-ac", "2", "-t", String(project.durationSeconds), "-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709", "-color_range", "tv", "-movflags", "+faststart", "-metadata", "encoder=Track Content Canvas WebCodecs", "-metadata", "comment=Canvas 2D sRGB; video tagged BT.709 limited", outputPath], { timeout: 15 * 60 * 1_000 });
    const probe = safeJson(run(runtime.ffprobe, ["-v", "error", "-show_streams", "-show_format", "-count_frames", "-of", "json", outputPath]), "FFprobe sortie");
    const video = probe.streams?.find((stream) => stream.codec_type === "video"), audio = probe.streams?.find((stream) => stream.codec_type === "audio");
    if (!video || video.codec_name !== "h264" || video.width !== width || video.height !== height || parseRate(video.r_frame_rate) !== project.fps || Math.abs(parseRate(video.avg_frame_rate) - project.fps) > 0.001 || Number(video.nb_read_frames || video.nb_frames) !== project.frames) throw new Error("Le MP4 ne correspond pas à la résolution, H.264, cadence ou nombre d’images attendus.");
    const expectedDurationSeconds = project.frames / project.fps;
    const durationToleranceSeconds = Math.max(0.5 / project.fps, 1024 / 48_000);
    const videoDurationSeconds = validateRenderedDuration(
      video.duration, null, expectedDurationSeconds, project.fps, { toleranceSeconds: durationToleranceSeconds },
    );
    const containerDurationSeconds = validateRenderedDuration(
      null, probe.format?.duration, expectedDurationSeconds, project.fps, { toleranceSeconds: durationToleranceSeconds },
    );
    if (!audio || audio.codec_name !== "aac" || audio.sample_rate !== "48000" || Number(audio.channels) !== 2) throw new Error("La narration de sortie doit être AAC stéréo 48 kHz.");
    if (video.color_space !== "bt709" || video.color_primaries !== "bt709" || video.color_transfer !== "bt709") throw new Error("Les métadonnées vidéo doivent déclarer BT.709.");
    validateVideoColorRange(video);
    run(runtime.ffmpeg, ["-hide_banner", "-loglevel", "error", "-xerror", "-i", outputPath, "-f", "null", "-"], { timeout: 15 * 60 * 1_000, maxBuffer: 2 * 1024 * 1024 });
    const finalApproval = requireCurrentDesignApproval(project.projectId, desktopContext.executable);
    if (finalApproval.board_revision !== designApproval.board_revision) throw new Error("La planche a changé avant la publication du rendu; le résultat est périmé et doit être relancé après validation.");
    const outputBytes = (await stat(outputPath)).size;
    await writeFile(projectCopy, await readFile(outputPath), { flag: "wx" });
    const report = {
      format: "track-content-canvas-webcodecs-render", schemaVersion: 1, toolId: TOOL_ID, runId,
      projectId: project.projectId, projectFolder: project.projectFolder, projectTitle: project.title, draftId: project.draftId,
      designApproval: { boardRevision: designApproval.board_revision, approvedAtMs: designApproval.approved_at_ms },
      quality, manifest: path.relative(ROOT, project.manifestReal).replaceAll(path.sep, "/"),
      composition: path.relative(ROOT, project.compositionPath).replaceAll(path.sep, "/"), compositionSha256: inputSha,
      audio: { source: path.relative(ROOT, project.audioPath).replaceAll(path.sep, "/"), sourceSha256: audioSha, codec: audio.codec_name, sampleRate: Number(audio.sample_rate), channels: Number(audio.channels) },
      assets: project.assets.map(({ file, sizeBytes, ...asset }) => ({ ...asset, path: asset.path, sizeBytes })),
      renderEngine: "Canvas 2D + WebCodecs H.264",
      browser: "CEF intégré à Track Content Desktop",
      renderMode: encoded.renderMode,
      renderSurface: encoded.renderMode === "cef_osr" ? "CanvasRenderer CEF windowless" : "Outils web CEF iframe",
      renderTargetId: encoded.renderTargetId,
      rendererHostTargetId: encoded.rendererHostTargetId,
      rendererVisibilityState: encoded.rendererVisibilityState,
      browserRuntimeSha256: sha256(browserRuntime), requestedEncoder: encoded.encoderConfig,
      actualHardwareEncoder: "not exposed by this Chrome WebCodecs build; not claimed", resolution: `${width}x${height}`, fps: project.fps,
      frameCount: project.frames, durationSeconds: containerDurationSeconds, videoDurationSeconds, expectedDurationSeconds,
      color: { canvas: "sRGB, alpha disabled, device pixel ratio 1", encodedVideo: "BT.709 limited range; tagged in the MP4" },
      renderedVideo: { codec: video.codec_name, profile: video.profile, bitrate: Number(video.bit_rate), colorSpace: video.color_space, colorPrimaries: video.color_primaries, colorTransfer: video.color_transfer, colorRange: video.color_range, sizeBytes: outputBytes, sha256: await hashFile(outputPath) },
      projectCopy, startedAt, completedAt: new Date().toISOString(), renderDiagnostics: { encodedH264Bytes: encoded.bytes, encoderFrameProgress: encoded.progress, progressLog: encoded.progressLog }, status: "completed",
    };
    await writeFile(reportPath, `${JSON.stringify(report, null, 2)}\n`, { flag: "wx" });
    console.log(JSON.stringify({ status: "completed", output: outputPath, projectCopy, report: reportPath, frames: project.frames, resolution: report.resolution, fps: project.fps, durationSeconds: report.durationSeconds, sha256: report.renderedVideo.sha256 }, null, 2));
  } catch (error) {
    await Promise.all([outputPath, projectCopy, reportPath].map((file) => rm(file, { force: true }).catch(() => {})));
    throw error;
  } finally { await removeTempTree(tempRoot); }
  } finally {
    await desktopContext.releaseRendererLease();
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => { console.error(error instanceof Error ? error.stack : String(error)); process.exitCode = 1; });
}
