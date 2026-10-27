import { createReadStream } from "node:fs";
import { appendFile, open, readFile, stat, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import path from "node:path";
import { randomBytes } from "node:crypto";
import { desktopCanvasContext, openDesktopCanvasPage } from "./canvas-desktop-browser.mjs";

const MAX_CHUNK_BYTES = 8 * 1024 * 1024;
const MAX_RENDER_BYTES = 1024 ** 3;
const delay = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds));

export function createStateSignal() {
  let resolve;
  const promise = new Promise((done) => { resolve = done; });
  return { promise, resolve };
}

function json(response, status, value) {
  response.writeHead(status, {
    "Content-Type": "application/json; charset=utf-8",
    "Cache-Control": "no-store",
    "X-Content-Type-Options": "nosniff",
  });
  response.end(JSON.stringify(value));
}

async function readBody(request, limit) {
  const chunks = [];
  let bytes = 0;
  for await (const chunk of request) {
    bytes += chunk.length;
    if (bytes > limit) throw new Error("La requête locale dépasse sa limite autorisée.");
    chunks.push(chunk);
  }
  return Buffer.concat(chunks, bytes);
}

export async function appendIvfChunk(rawPath, chunk) {
  await appendFile(rawPath, chunk);
}

function mimeType(file) {
  const extension = path.extname(file).toLowerCase();
  return ({
    ".avif": "image/avif", ".jpg": "image/jpeg", ".jpeg": "image/jpeg", ".png": "image/png", ".webp": "image/webp",
    ".avi": "video/x-msvideo", ".m4v": "video/x-m4v", ".mov": "video/quicktime", ".mp4": "video/mp4",
    ".ogv": "video/ogg", ".webm": "video/webm",
  })[extension] || "application/octet-stream";
}

function rangeBounds(value, size) {
  if (!value) return null;
  const match = String(value).match(/^bytes=(\d*)-(\d*)$/u);
  if (!match || (!match[1] && !match[2])) return false;
  const start = match[1] ? Number(match[1]) : Math.max(0, size - Number(match[2]));
  const end = match[1] && match[2] ? Math.min(Number(match[2]), size - 1) : size - 1;
  if (!Number.isSafeInteger(start) || !Number.isSafeInteger(end) || start < 0 || start > end || start >= size) return false;
  return { start, end };
}

export function rendererManifest(composition, assets, origin, token, durationUs = null) {
  const assetUrl = (assetId) => `${origin}/asset/${encodeURIComponent(String(assetId))}?token=${encodeURIComponent(token)}`;
  const trackIndices = new Map((composition.tracks || []).map((track, index) => [track.track_id, index]));
  const clips = [
    ...(composition.video_clips || []),
    ...(composition.image_clips || []),
    ...(composition.text_clips || []),
    ...(composition.audio_clips || []),
  ];
  const inferredDurationUs = clips.reduce((duration, clip) => Math.max(
    duration,
    Number(clip.start_us ?? clip.startUs ?? 0) + Number(clip.duration_us ?? clip.durationUs ?? 0),
  ), 0);
  const effectiveDurationUs = Math.max(
    inferredDurationUs,
    Number.isSafeInteger(Number(durationUs)) ? Number(durationUs) : 0,
    Number.isSafeInteger(Number(composition.duration_us ?? composition.durationUs))
      ? Number(composition.duration_us ?? composition.durationUs)
      : 0,
  );
  const withAssets = (clips) => (clips || []).map((clip) => ({
    ...clip,
    track_index: trackIndices.get(clip.track_id) ?? 0,
    url: assetUrl(clip.asset_id),
  }));
  for (const clip of [...(composition.video_clips || []), ...(composition.image_clips || []), ...(composition.audio_clips || [])]) {
    if (!assets.has(clip.asset_id)) throw new Error(`Le média référencé par ${clip.clip_id} n’est pas disponible dans le manifeste validé.`);
  }
  return {
    ...composition,
    duration_us: effectiveDurationUs,
    video_clips: withAssets(composition.video_clips),
    text_clips: (composition.text_clips || []).map((clip) => ({
      ...clip,
      track_index: trackIndices.get(clip.track_id) ?? 0,
    })),
    image_clips: withAssets(composition.image_clips),
    audio_clips: withAssets(composition.audio_clips),
  };
}

export function validateRendererReceipt(receipt, prepared) {
  if (!receipt || receipt.surface !== "tools_cef" || receipt.backend !== "webgl2"
    || receipt.pixiVersion !== "8.19.0" || receipt.frameCount !== prepared.frameCount
    || receipt.width !== prepared.width || receipt.height !== prepared.height
    || receipt.fpsNum !== prepared.fpsNum || receipt.fpsDen !== prepared.fpsDen
    || receipt.startUs !== prepared.range.startUs || receipt.endUs !== prepared.range.endUs
    || receipt.codec !== "vp8"
    || receipt.encoder?.codec !== receipt.codec) {
    throw new Error("La preuve du rendu CEF/WebGL 2/WebCodecs VP8 ne correspond pas à la composition.");
  }
  return receipt;
}

export async function renderCompositionFramesInDesktopCef({
  prepared,
  rawPath,
  pixiBundlePath,
  compositionRendererPath,
  clientPath,
  pagePath,
  signal,
  runId,
  onProgress = () => {},
}) {
  const desktopContext = await desktopCanvasContext(prepared.composition.project_id);
  if (!desktopContext.toolsTargetId) throw new Error("La cible CEF exacte de la surface Outils web n’est pas confirmée pour ce projet.");
  const token = randomBytes(24).toString("hex");
  const assets = prepared.assets;
  const mediaRequestAttempts = [];
  let manifestValue;
  let server;
  let browser;
  let uploadSequence = 0;
  let uploadedBytes = 0;
  let uploadStarted = false;
  let uploaded = false;
  let failure = null;
  let preflight = null;
  let rendererReceipt = null;
  const assetDiagnostics = [];
  const mediaProbeDiagnostics = [];
  let state = createStateSignal();
  const resolveState = () => state.resolve();
  const pageTemplate = await readFile(pagePath, "utf8");
  const client = await readFile(clientPath);
  const pixiBundle = await readFile(pixiBundlePath);
  const compositionRenderer = await readFile(compositionRendererPath);

  const serverInstance = createServer(async (request, response) => {
    try {
      const url = new URL(request.url || "/", "http://127.0.0.1");
      const uploadToken = url.pathname.match(/^\/render-upload\/([a-f0-9]{48})(?:\/(?:start|chunk|complete))?$/u)?.[1];
      const queryTokenMatches = url.searchParams.get("token") === token;
      if (url.pathname.startsWith("/asset/") && mediaRequestAttempts.length < 50) {
        mediaRequestAttempts.push({ method: request.method, path: url.pathname, origin: String(request.headers.origin || ""), range: String(request.headers.range || ""), hasToken: url.searchParams.has("token"), tokenMatches: queryTokenMatches });
      }
      if ((uploadToken || url.searchParams.get("token")) !== token) return json(response, 403, { error: "Jeton local invalide." });
      if (request.method === "GET" && url.pathname === "/") {
        response.writeHead(200, {
          "Content-Type": "text/html; charset=utf-8",
          "Cache-Control": "no-store",
          "Content-Security-Policy": "default-src 'none'; script-src 'self' 'unsafe-eval'; connect-src 'self'; img-src 'self' data: blob:; media-src 'self' blob: data:; style-src 'self' 'unsafe-inline'; worker-src blob:; object-src 'none'; base-uri 'none'",
          "X-Content-Type-Options": "nosniff",
        });
        return response.end(pageTemplate.replaceAll("__TOKEN__", encodeURIComponent(token)));
      }
      if (request.method === "GET" && url.pathname === "/pixi.js") {
        response.writeHead(200, { "Content-Type": "text/javascript; charset=utf-8", "Cache-Control": "no-store", "X-Content-Type-Options": "nosniff" });
        return response.end(pixiBundle);
      }
      if (request.method === "GET" && url.pathname === "/composition-renderer.js") {
        response.writeHead(200, { "Content-Type": "text/javascript; charset=utf-8", "Cache-Control": "no-store", "X-Content-Type-Options": "nosniff" });
        return response.end(compositionRenderer);
      }
      if (request.method === "GET" && url.pathname === "/studio-composition-render-client.js") {
        response.writeHead(200, { "Content-Type": "text/javascript; charset=utf-8", "Cache-Control": "no-store", "X-Content-Type-Options": "nosniff" });
        return response.end(client);
      }
      if (request.method === "GET" && url.pathname === "/bootstrap") {
        return json(response, 200, { manifest: manifestValue, startUs: prepared.range.requestedStartUs, endUs: prepared.range.requestedEndUs });
      }
      if (request.method === "OPTIONS" && url.pathname.startsWith("/asset/")) {
        const requestedHeaders = String(request.headers["access-control-request-headers"] || "")
          .split(",").map((header) => header.trim().toLowerCase()).filter(Boolean);
        if (requestedHeaders.some((header) => header !== "range")) {
          return json(response, 400, { error: "En-tête CORS non autorisé pour le média." });
        }
        response.writeHead(204, {
          "Access-Control-Allow-Origin": origin,
          "Access-Control-Allow-Methods": "GET, HEAD, OPTIONS",
          "Access-Control-Allow-Headers": "Range",
          "Access-Control-Max-Age": "60",
          ...(request.headers["access-control-request-private-network"] === "true"
            ? { "Access-Control-Allow-Private-Network": "true" }
            : {}),
          "Cache-Control": "no-store",
        });
        return response.end();
      }
      if (request.method === "GET" && url.pathname.startsWith("/asset/")) {
        const assetId = decodeURIComponent(url.pathname.slice("/asset/".length));
        const asset = assets.get(assetId);
        const diagnostic = { assetId, origin: String(request.headers.origin || ""), range: String(request.headers.range || ""), status: 0 };
        if (assetDiagnostics.length < 50) assetDiagnostics.push(diagnostic);
        if (!asset) {
          diagnostic.status = 404;
          return json(response, 404, { error: "Média absent du manifeste validé." });
        }
        const info = await stat(asset.path);
        const bounds = rangeBounds(request.headers.range, info.size);
        if (bounds === false) {
          diagnostic.status = 416;
          response.writeHead(416, { "Content-Range": `bytes */${info.size}`, "Accept-Ranges": "bytes" });
          return response.end();
        }
        const start = bounds?.start ?? 0;
        const end = bounds?.end ?? info.size - 1;
        diagnostic.status = bounds ? 206 : 200;
        diagnostic.sizeBytes = end - start + 1;
        response.writeHead(bounds ? 206 : 200, {
          "Content-Type": mimeType(asset.path),
          "Access-Control-Allow-Origin": origin,
          "Access-Control-Expose-Headers": "Accept-Ranges, Content-Range",
          "Accept-Ranges": "bytes",
          "Content-Length": end - start + 1,
          ...(bounds ? { "Content-Range": `bytes ${start}-${end}/${info.size}` } : {}),
          "Cache-Control": "no-store",
          "X-Content-Type-Options": "nosniff",
        });
        const stream = createReadStream(asset.path, { start, end });
        stream.on("error", (error) => {
          diagnostic.streamError = String(error?.message || error).slice(0, 200);
          if (!response.headersSent) json(response, 500, { error: error.message }); else response.destroy(error);
        });
        return stream.pipe(response);
      }
      if (request.method === "GET" && url.pathname === "/cancel") return json(response, 200, { cancelled: signal?.aborted === true });
      if (request.method === "POST" && url.pathname === "/preflight") {
        if (preflight) return json(response, 409, { error: "Le précontrôle CEF a déjà été reçu." });
        preflight = JSON.parse((await readBody(request, 32_000)).toString("utf8"));
        if (preflight.ok !== true || preflight.surface !== "tools_cef" || preflight.backend !== "webgl2"
          || preflight.pixiVersion !== "8.19.0" || preflight.webglVersion !== 2
          || preflight.width !== prepared.width || preflight.height !== prepared.height
          || preflight.fpsNum !== prepared.fpsNum || preflight.fpsDen !== prepared.fpsDen) {
          throw new Error("Le précontrôle CEF ne correspond pas au moteur ou au manifeste.");
        }
        return json(response, 200, { accepted: true });
      }
      if (request.method === "POST" && url.pathname === "/progress") {
        const progress = JSON.parse((await readBody(request, 8_000)).toString("utf8"));
        const frame = Number(progress.frame), frames = Number(progress.frames);
        if (!Number.isSafeInteger(frame) || !Number.isSafeInteger(frames) || frame < 0 || frames !== prepared.frameCount || frame > frames) {
          throw new Error("Progression du rendu CEF invalide.");
        }
        onProgress(frame, frames);
        response.writeHead(204); return response.end();
      }
      if (request.method === "POST" && url.pathname === "/media-probe") {
        const value = JSON.parse((await readBody(request, 8_000)).toString("utf8"));
        if (mediaProbeDiagnostics.length < 20) mediaProbeDiagnostics.push(value);
        response.writeHead(204); return response.end();
      }
      if (request.method === "POST" && url.pathname === `/render-upload/${token}/start`) {
        if (!preflight || uploadStarted || uploaded || failure) return json(response, 409, { error: "Le précontrôle n’est pas prêt ou le flux est déjà démarré." });
        const header = await readBody(request, 4_000);
        if (header.length !== 32 || header.toString("ascii", 0, 4) !== "DKIF"
          || header.toString("ascii", 8, 12) !== "VP80"
          || header.readUInt16LE(12) !== prepared.width || header.readUInt16LE(14) !== prepared.height) {
          throw new Error("L’en-tête vidéo VP8/IVF ne correspond pas à la composition.");
        }
        await writeFile(rawPath, header, { flag: "wx" });
        uploadedBytes = header.length;
        uploadStarted = true;
        response.writeHead(204); return response.end();
      }
      if (request.method === "POST" && url.pathname === `/render-upload/${token}/chunk`) {
        if (!preflight || !uploadStarted || uploaded || failure) return json(response, 409, { error: "Le précontrôle ou l’initialisation IVF n’est pas prêt." });
        const sequence = Number(request.headers["x-sequence"]);
        if (!Number.isSafeInteger(sequence) || sequence !== uploadSequence) return json(response, 409, { error: "Séquence VP8 inattendue." });
        const body = await readBody(request, MAX_CHUNK_BYTES);
        if (!body.length || uploadedBytes + body.length > MAX_RENDER_BYTES) return json(response, 413, { error: "Le flux VP8 dépasse la limite autorisée." });
        await appendIvfChunk(rawPath, body);
        uploadedBytes += body.length;
        uploadSequence += 1;
        response.writeHead(204); return response.end();
      }
      if (request.method === "POST" && url.pathname === `/render-upload/${token}/complete`) {
        const complete = JSON.parse((await readBody(request, 4_000)).toString("utf8"));
        const rawInfo = await stat(rawPath);
        if (uploaded || !preflight || !uploadStarted || uploadSequence < 1 || complete.sequence !== uploadSequence
          || complete.bytes !== uploadedBytes || rawInfo.size !== uploadedBytes) {
          throw new Error("Le flux VP8/IVF reçu est vide ou incomplet.");
        }
        const handle = await open(rawPath, "r+");
        try { await handle.sync(); } finally { await handle.close(); }
        uploaded = true;
        resolveState();
        response.writeHead(204); return response.end();
      }
      if (request.method === "POST" && url.pathname === "/renderer-result") {
        rendererReceipt = validateRendererReceipt(JSON.parse((await readBody(request, 32_000)).toString("utf8")), prepared);
        resolveState();
        return json(response, 200, { accepted: true });
      }
      if (request.method === "POST" && url.pathname === "/error") {
        const value = JSON.parse((await readBody(request, 20_000)).toString("utf8"));
        failure = String(value.message || "Le rendu CEF s’est interrompu.").slice(0, 1000);
        failure += ` Diagnostics médias CEF : ${JSON.stringify({ attempts: mediaRequestAttempts, requests: assetDiagnostics.map(({ assetId, origin, range, status, sizeBytes, streamError }) => ({ assetId, origin, range, status, sizeBytes, streamError })), probes: mediaProbeDiagnostics })}.`;
        resolveState();
        response.writeHead(204); return response.end();
      }
      return json(response, 404, { error: "Route de rendu absente." });
    } catch (error) {
      failure ||= error instanceof Error ? error.message : String(error);
      resolveState();
      if (!response.headersSent) json(response, 500, { error: failure });
      else response.destroy();
    }
  });
  serverInstance.requestTimeout = 1_800_000;
  serverInstance.headersTimeout = 30_000;
  serverInstance.keepAliveTimeout = 5_000;
  await new Promise((resolve, reject) => {
    serverInstance.once("error", reject);
    serverInstance.listen(0, "127.0.0.1", resolve);
  });
  server = serverInstance;
  const origin = `http://127.0.0.1:${server.address().port}`;
  manifestValue = rendererManifest(prepared.composition, assets, origin, token, prepared.durationUs);
  const pageUrl = `${origin}/?token=${encodeURIComponent(token)}`;
  try {
    browser = await openDesktopCanvasPage(desktopContext, pageUrl, { allowNavigate: false });
    const startedAt = Date.now();
    while (!uploaded || !rendererReceipt) {
      if (signal?.aborted) throw new Error("Rendu annulé.");
      browser.assertAlive();
      if (failure) {
        const networkDiagnostics = browser.diagnostics?.() || [];
        throw new Error(`${failure} Diagnostic réseau Chromium : ${JSON.stringify(networkDiagnostics)}.`);
      }
      if (!preflight && Date.now() - startedAt > 30_000) throw new Error("La page de rendu CEF n’a pas terminé son précontrôle en 30 secondes.");
      if (Date.now() - startedAt > 30 * 60 * 1000) throw new Error("Le rendu PixiJS dans la surface CEF a dépassé 30 minutes.");
      const observedState = state;
      await Promise.race([observedState.promise, delay(250)]);
      if (state === observedState) state = createStateSignal();
    }
    const verifiedReceipt = {
      ...rendererReceipt,
      targetId: browser.targetId,
      description: browser.description,
      bytes: uploadedBytes,
      runId,
    };
    if (verifiedReceipt.targetId !== desktopContext.toolsTargetId) {
      throw new Error("Le reçu ne correspond pas à la cible CEF Outils web vérifiée.");
    }
    return verifiedReceipt;
  } finally {
    try { await browser?.close(); } finally {
      if (server) await new Promise((resolve) => server.close(resolve));
    }
  }
}
