import { createReadStream } from "node:fs";
import { appendFile, open, readFile, stat, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import path from "node:path";
import { randomBytes } from "node:crypto";
import { CANVAS_RENDER_MODE, desktopCanvasContext, desktopCanvasRenderMode, openDesktopCanvasPage, writeCanvasRendererDiagnostic } from "./canvas-desktop-browser.mjs";
import { validateRenderedDimensions } from "./render-dimensions.mjs";

const MAX_CHUNK_BYTES = 8 * 1024 * 1024;
const MAX_RENDER_BYTES = 24 * 1024 ** 3;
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

export async function appendH264Chunk(rawPath, chunk) {
  await appendFile(rawPath, chunk);
}

export function hasAnnexBStartCode(bytes) {
  return bytes.length >= 4 && bytes[0] === 0 && bytes[1] === 0
    && ((bytes[2] === 1) || (bytes[2] === 0 && bytes[3] === 1));
}

export function isBaselineH264Codec(value) {
  return /^avc1\.4200(?:1e|1f|20|28|29|2a|32|33|34)$/iu.test(String(value || ""));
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
    ...(composition.quiz_clips || []),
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
  for (const sequencer of composition.image_sequencers || []) {
    for (const slot of sequencer.slots || []) {
      if (slot.asset_id && !assets.has(slot.asset_id)) {
        throw new Error(`L’image du slot ${slot.slot_id} n’est pas disponible dans le manifeste validé.`);
      }
    }
  }
  return {
    ...composition,
    duration_us: effectiveDurationUs,
    video_clips: withAssets(composition.video_clips),
    text_clips: (composition.text_clips || []).map((clip) => ({
      ...clip,
      track_index: trackIndices.get(clip.track_id) ?? 0,
    })),
    quiz_clips: (composition.quiz_clips || []).map((clip) => {
      if (clip.clue_asset_id && !assets.has(clip.clue_asset_id)) {
        throw new Error(`Le média indice du QuizClip ${clip.clip_id} n’est pas disponible dans le manifeste validé.`);
      }
      return {
        ...clip,
        track_index: trackIndices.get(clip.track_id) ?? 0,
        clue_url: clip.clue_asset_id ? assetUrl(clip.clue_asset_id) : "",
      };
    }),
    image_clips: withAssets(composition.image_clips),
    image_sequencers: (composition.image_sequencers || []).map((sequencer) => ({
      ...sequencer,
      track_index: trackIndices.get(sequencer.track_id) ?? 0,
      slots: (sequencer.slots || []).map((slot) => ({
        ...slot,
        url: slot.asset_id ? assetUrl(slot.asset_id) : "",
      })),
    })),
    audio_clips: withAssets(composition.audio_clips),
  };
}

export function validateRendererReceipt(receipt, prepared, runId) {
  const expectedSurface = "canvas_renderer_cef";
  let dimensionsMatch = false;
  try {
    validateRenderedDimensions(receipt?.width, receipt?.height, prepared.width, prepared.height,
      prepared.isPreview, prepared.previewShortSidePx);
    dimensionsMatch = true;
  } catch { /* Le reçu est refusé avec l'erreur compositionnelle ci-dessous. */ }
  if (!receipt
    || receipt.surface !== expectedSurface || receipt.backend !== "webgl2"
    || receipt.renderMode !== CANVAS_RENDER_MODE || receipt.visibilityState !== "visible"
    || receipt.projectId !== prepared.composition.project_id
    || receipt.compositionId !== prepared.composition.composition_id
    || receipt.compositionRevision !== prepared.composition.revision
    || receipt.runId !== runId
    || receipt.pixiVersion !== "8.19.0" || receipt.frameCount !== prepared.frameCount
    || !dimensionsMatch
    || receipt.fpsNum !== prepared.fpsNum || receipt.fpsDen !== prepared.fpsDen
    || receipt.startUs !== prepared.range.startUs || receipt.endUs !== prepared.range.endUs
    || receipt.codec !== "h264" || receipt.bitstreamFormat !== "annexb"
    || !isBaselineH264Codec(receipt.encoder?.codec)
    || receipt.encoder?.avc?.format !== "annexb") {
    throw new Error("La preuve du rendu CEF/WebGL 2/WebCodecs H.264 Annex B ne correspond pas à la composition.");
  }
  return receipt;
}

export function rendererTargetIsDedicated(rendererTargetId, rendererHostTargetId) {
  if (!rendererTargetId || !rendererHostTargetId) return false;
  return rendererTargetId !== rendererHostTargetId;
}

export function buildStudioRenderAddress(origin, {
  token,
  projectId,
  compositionId,
  revision,
  runId,
  motionCache = false,
}) {
  const address = new URL(origin);
  address.search = "";
  address.hash = "";
  address.searchParams.set("token", token);
  address.searchParams.set("projectId", projectId);
  address.searchParams.set("runId", runId);
  address.searchParams.set("renderMode", CANVAS_RENDER_MODE);
  if (motionCache) {
    address.searchParams.set("renderer", "canvas-webcodecs");
    address.searchParams.set("action", "render");
  } else {
    address.searchParams.set("compositionId", compositionId);
    address.searchParams.set("revision", String(revision));
  }
  address.searchParams.set("tcRenderer", "1");
  return address.href;
}

export async function renderCompositionFramesInDesktopCef({
  prepared,
  rawPath,
  pixiBundlePath,
  creativeMotionRendererPath,
  compositionRendererPath,
  clientPath,
  pagePath,
  signal,
  runId,
  motionCache = false,
  onProgress = () => {},
}) {
  const renderMode = desktopCanvasRenderMode();
  await writeCanvasRendererDiagnostic("studio_render_context_acquire_started", { run_id: runId, render_mode: renderMode });
  const desktopContext = await desktopCanvasContext(prepared.composition.project_id, runId);
  await writeCanvasRendererDiagnostic("studio_render_context_acquired", { run_id: runId, render_mode: renderMode, host_target_id: desktopContext.rendererHostTargetId });
  try {
  if (!desktopContext.rendererHostTargetId) throw new Error("La cible CEF exacte du moteur de rendu n’est pas confirmée pour ce projet.");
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
  const creativeMotionRenderer = await readFile(creativeMotionRendererPath);
  const compositionRenderer = await readFile(compositionRendererPath);
  await writeCanvasRendererDiagnostic("studio_render_assets_loaded", { run_id: runId, assets: assets.size, pixi_bytes: pixiBundle.length, client_bytes: client.length });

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
        await writeCanvasRendererDiagnostic("studio_render_page_requested", { method: request.method, render_mode: renderMode });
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
      if (request.method === "GET" && url.pathname === "/creative-motion-renderer.js") {
        response.writeHead(200, { "Content-Type": "text/javascript; charset=utf-8", "Cache-Control": "no-store", "X-Content-Type-Options": "nosniff" });
        return response.end(creativeMotionRenderer);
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
        return json(response, 200, {
          manifest: manifestValue,
          startUs: prepared.range.requestedStartUs,
          endUs: prepared.range.requestedEndUs,
          renderWidth: prepared.width,
          renderHeight: prepared.height,
          renderScale: prepared.renderScale,
          runId,
          renderMode,
          motionCache,
        });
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
        const expectedSurface = "canvas_renderer_cef";
        if (preflight.ok !== true || preflight.surface !== expectedSurface || preflight.renderMode !== renderMode
          || preflight.visibilityState !== "visible" || preflight.backend !== "webgl2"
          || preflight.projectId !== prepared.composition.project_id
          || preflight.compositionId !== prepared.composition.composition_id
          || preflight.compositionRevision !== prepared.composition.revision
          || preflight.runId !== runId
          || preflight.pixiVersion !== "8.19.0" || preflight.webglVersion !== 2
          || preflight.width !== prepared.width || preflight.height !== prepared.height
          || preflight.fpsNum !== prepared.fpsNum || preflight.fpsDen !== prepared.fpsDen
          || preflight.codec !== "h264" || preflight.bitstreamFormat !== "annexb"
          || !isBaselineH264Codec(preflight.encoder?.codec)
          || preflight.encoder?.avc?.format !== "annexb") {
          throw new Error("Le précontrôle CEF ne correspond pas au mode de rendu, au projet, à la révision ou au manifeste.");
        }
        await writeCanvasRendererDiagnostic("studio_render_preflight_accepted", { render_mode: renderMode, surface: preflight.surface, backend: preflight.backend, width: preflight.width, height: preflight.height, frames: prepared.frameCount });
        return json(response, 200, { accepted: true });
      }
      if (request.method === "POST" && url.pathname === "/progress") {
        const progress = JSON.parse((await readBody(request, 8_000)).toString("utf8"));
        const frame = Number(progress.frame), frames = Number(progress.frames);
        if (!Number.isSafeInteger(frame) || !Number.isSafeInteger(frames) || frame < 0 || frames !== prepared.frameCount || frame > frames) {
          throw new Error("Progression du rendu CEF invalide.");
        }
        onProgress(frame, frames);
        if (frame === 1 || frame === frames || frame % 30 === 0) {
          await writeCanvasRendererDiagnostic("studio_render_frame_progress", { frame, frames, render_mode: renderMode });
        }
        response.writeHead(204); return response.end();
      }
      if (request.method === "POST" && url.pathname === "/frame-stage") {
        const detail = JSON.parse((await readBody(request, 2_000)).toString("utf8"));
        const frame = Number(detail.frame);
        const stage = String(detail.stage || "");
        if (!Number.isSafeInteger(frame) || frame < 1 || frame > prepared.frameCount
          || !["seek_started", "seek_completed", "encoded"].includes(stage)) {
          throw new Error("Étape de rendu CEF invalide.");
        }
        await writeCanvasRendererDiagnostic("studio_render_frame_stage", { frame, stage, render_mode: renderMode });
        response.writeHead(204); return response.end();
      }
      if (request.method === "POST" && url.pathname === "/media-probe") {
        const value = JSON.parse((await readBody(request, 8_000)).toString("utf8"));
        if (mediaProbeDiagnostics.length < 20) mediaProbeDiagnostics.push(value);
        response.writeHead(204); return response.end();
      }
      if (request.method === "POST" && url.pathname === `/render-upload/${token}/start`) {
        if (!preflight || uploadStarted || uploaded || failure) return json(response, 409, { error: "Le précontrôle n’est pas prêt ou le flux est déjà démarré." });
        const upload = JSON.parse((await readBody(request, 4_000)).toString("utf8"));
        if (upload.codec !== "h264_annexb" || upload.profile !== preflight.encoder?.codec
          || upload.width !== prepared.width || upload.height !== prepared.height
          || upload.fpsNum !== prepared.fpsNum || upload.fpsDen !== prepared.fpsDen
          || upload.frameCount !== prepared.frameCount) {
          throw new Error("Le manifeste vidéo H.264 Annex B ne correspond pas à la composition.");
        }
        await writeFile(rawPath, Buffer.alloc(0), { flag: "wx" });
        uploadedBytes = 0;
        uploadStarted = true;
        response.writeHead(204); return response.end();
      }
      if (request.method === "POST" && url.pathname === `/render-upload/${token}/chunk`) {
        if (!preflight || !uploadStarted || uploaded || failure) return json(response, 409, { error: "Le précontrôle ou l’initialisation H.264 n’est pas prêt." });
        const sequence = Number(request.headers["x-sequence"]);
        if (!Number.isSafeInteger(sequence) || sequence !== uploadSequence) return json(response, 409, { error: "Séquence H.264 inattendue." });
        const body = await readBody(request, MAX_CHUNK_BYTES);
        if (!body.length || uploadedBytes + body.length > MAX_RENDER_BYTES) return json(response, 413, { error: "Le flux H.264 dépasse la limite autorisée." });
        if (uploadSequence === 0 && !hasAnnexBStartCode(body)) throw new Error("Le flux H.264 ne commence pas par un code Annex B valide.");
        await appendH264Chunk(rawPath, body);
        uploadedBytes += body.length;
        uploadSequence += 1;
        response.writeHead(204); return response.end();
      }
      if (request.method === "POST" && url.pathname === `/render-upload/${token}/complete`) {
        const complete = JSON.parse((await readBody(request, 4_000)).toString("utf8"));
        const rawInfo = await stat(rawPath);
        if (uploaded || !preflight || !uploadStarted || uploadSequence < 1 || complete.sequence !== uploadSequence
          || complete.bytes !== uploadedBytes || complete.frames !== prepared.frameCount || rawInfo.size !== uploadedBytes) {
          throw new Error("Le flux H.264 Annex B reçu est vide ou incomplet.");
        }
        const handle = await open(rawPath, "r+");
        try { await handle.sync(); } finally { await handle.close(); }
        uploaded = true;
        resolveState();
        response.writeHead(204); return response.end();
      }
      if (request.method === "POST" && url.pathname === "/renderer-result") {
        rendererReceipt = validateRendererReceipt(JSON.parse((await readBody(request, 32_000)).toString("utf8")), prepared, runId);
        resolveState();
        return json(response, 200, { accepted: true });
      }
      if (request.method === "POST" && url.pathname === "/error") {
        const value = JSON.parse((await readBody(request, 20_000)).toString("utf8"));
        failure = String(value.message || "Le rendu CEF s’est interrompu.").slice(0, 1000);
        await writeCanvasRendererDiagnostic("studio_render_page_failed", { message: failure });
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
  await writeCanvasRendererDiagnostic("studio_render_server_listening", { run_id: runId, port: server.address().port });
  const origin = `http://127.0.0.1:${server.address().port}`;
  manifestValue = rendererManifest(prepared.composition, assets, origin, token, prepared.durationUs);
  const pageUrl = new URL(buildStudioRenderAddress(origin, {
    token,
    projectId: prepared.composition.project_id,
    compositionId: prepared.composition.composition_id,
    revision: prepared.composition.revision,
    runId,
    motionCache,
  }));
  try {
    await writeCanvasRendererDiagnostic("studio_render_open_page_started", { run_id: runId, render_mode: renderMode });
    browser = await openDesktopCanvasPage(desktopContext, pageUrl.href);
    await writeCanvasRendererDiagnostic("studio_render_open_page_completed", { run_id: runId, target_id: browser.targetId, host_target_id: browser.rendererHostTargetId, visibility: browser.visibilityState });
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
      rendererHostTargetId: browser.rendererHostTargetId,
      renderMode,
      description: browser.description,
      bytes: uploadedBytes,
      runId,
    };
    if (!rendererTargetIsDedicated(browser.targetId, verifiedReceipt.rendererHostTargetId)
      || verifiedReceipt.rendererHostTargetId !== desktopContext.rendererHostTargetId) {
      throw new Error("Le reçu ne correspond pas à la cible CEF dédiée CanvasRenderer.");
    }
    return verifiedReceipt;
  } finally {
    try { await browser?.close(); } finally {
      if (server) await new Promise((resolve) => server.close(resolve));
    }
  }
  } finally {
    await desktopContext.releaseRendererLease();
  }
}
