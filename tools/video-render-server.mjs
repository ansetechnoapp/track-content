#!/usr/bin/env node

import { handleProductionMedia } from "./production-media-service.mjs";
import { createReadStream } from "node:fs";
import { mkdtemp, rm, stat, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { Readable } from "node:stream";
import { pipeline } from "node:stream/promises";
import ffmpegStatic from "ffmpeg-static";
import { createContactSheets } from "./contact-sheet-service.mjs";
import { handleToolArtifacts } from "./tool-artifact-service.mjs";
import { handleAgentScripts } from "./agent-script-runner.mjs";
import { runLocalCommand } from "./local-process.mjs";
import { applyLocalCors, isAllowedOrigin, localCorsHeaders } from "./local-security.mjs";
import { handleMotionRender, logMotionRenderRejection, motionRequestId } from "./remotion-render-service.mjs";
import { withResourceLease } from "./resource-scheduler.mjs";
import { readVideoMultipart } from "./stream-multipart-video.mjs";

const PORT = Number.parseInt(process.env.TRACK_VIDEO_PORT || "8788", 10);
const ALLOWED_DURATIONS = new Set([15, 30, 45, 60]);
const MAX_INPUT_BYTES = 250 * 1024 * 1024;
const MAX_REQUEST_BYTES = MAX_INPUT_BYTES + 16 * 1024 * 1024;
const MAX_OUTPUT_BYTES = 400 * 1024 * 1024;
const VIDEO_RENDER_RESOURCES = Object.freeze({ profile: "render", memoryMiB: 4096, cpuThreads: 3, locks: ["heavy-render"] });
const COMMAND_TIMEOUT_MS = Number.parseInt(process.env.TRACK_VIDEO_TIMEOUT_MS || String(10 * 60 * 1000), 10);
const OUTPUT_WIDTH = 1080;
const OUTPUT_HEIGHT = 1920;
const FOREGROUND_HEIGHT = 608;
const FOREGROUND_TOP = Math.round((OUTPUT_HEIGHT - FOREGROUND_HEIGHT) / 2);
const PROJECT_ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const LOCAL_COMPARISON_SOURCES = Object.freeze({
  a: "media/Download_tiktok/Watch this incredible transformation as an abandoned concrete structure in the middle of the woods is turned into a cozy, fully-functional off-grid shelter! From framing and insulating the walls to building out a beauti.mp4",
  b: "media/Download_tiktok/I built Cozy House inside Square Shaped Pipe.mp4",
});
let activeJobs = 0;
let healthCache = { expiresAt: 0, status: 503, body: "" };

function canRun(command) {
  const result = spawnSync(command, ["-version"], { stdio: "ignore", windowsHide: true, timeout: 5000 });
  return !result.error && result.status === 0;
}

function resolveFfmpegCommand() {
  if (ffmpegStatic && canRun(ffmpegStatic)) return ffmpegStatic;
  if (canRun("ffmpeg")) return "ffmpeg";
  throw new Error("FFmpeg est introuvable. Consultez OUTILS_VIDEO_OPEN_SOURCE.md pour l’installation gratuite et locale.");
}

function chooseVideoCodec(command) {
  const result = spawnSync(command, ["-hide_banner", "-encoders"], { encoding: "utf8", windowsHide: true, timeout: 10000 });
  const encoders = `${result.stdout || ""}\n${result.stderr || ""}`;
  if (/\blibx264\b/.test(encoders)) return "libx264";
  if (/\bh264_mf\b/.test(encoders)) return "h264_mf";
  return "mpeg4";
}

function buildFilter() {
  return [
    "[0:v]split=2[bgsrc][fgsrc]",
    `[bgsrc]scale=${OUTPUT_WIDTH}:${OUTPUT_HEIGHT}:force_original_aspect_ratio=increase,crop=${OUTPUT_WIDTH}:${OUTPUT_HEIGHT},gblur=sigma=30[bg]`,
    `[fgsrc]scale=${OUTPUT_WIDTH}:${FOREGROUND_HEIGHT}:force_original_aspect_ratio=decrease,pad=${OUTPUT_WIDTH}:${FOREGROUND_HEIGHT}:(ow-iw)/2:(oh-ih)/2:color=black,setsar=1[fg]`,
    `[bg][fg]overlay=0:${FOREGROUND_TOP},drawtext=textfile=hook.txt:fontcolor=white:fontsize=48:borderw=4:bordercolor=black:x=(w-text_w)/2:y=84:enable='between(t,0,3)'[v]`,
  ].join(";");
}

async function runFfmpeg(command, args, cwd) {
  const result = await runLocalCommand(command, args, { cwd, timeoutMs: COMMAND_TIMEOUT_MS, maxStderrBytes: 6000 });
  if (result.code !== 0) throw new Error(`FFmpeg a échoué (${result.code ?? "code inconnu"}). ${result.stderr.trim()}`);
}

function operationErrorStatus(error, fallback) {
  if (Number.isInteger(error?.status) && error.status >= 400 && error.status <= 599) return error.status;
  if (error?.code === "ETIMEDOUT") return 504;
  if (error?.code === "ABORT_ERR") return 499;
  return fallback;
}

async function validateRenderedVideo(command, outputPath) {
  const probe = spawnSync(command, ["-hide_banner", "-i", outputPath], { encoding: "utf8", windowsHide: true, timeout: 30_000 });
  if (probe.error) throw new Error(`Le rendu ne peut pas être inspecté : ${probe.error.message}`);
  const output = `${probe.stdout || ""}\n${probe.stderr || ""}`;
  const dimensions = output.match(/Video:[^\r\n]*?(\d{3,5})x(\d{3,5})/i);
  if (!dimensions || Number(dimensions[1]) !== OUTPUT_WIDTH || Number(dimensions[2]) !== OUTPUT_HEIGHT) {
    throw new Error(`Le rendu produit une résolution inattendue (attendu ${OUTPUT_WIDTH}×${OUTPUT_HEIGHT}).`);
  }
  const decoded = await runLocalCommand(command, ["-hide_banner", "-loglevel", "error", "-i", outputPath, "-map", "0:v:0", "-frames:v", "1", "-f", "null", "-"], {
    timeoutMs: 30_000,
    maxStderrBytes: 4000,
  });
  if (decoded.code !== 0) throw new Error(`Le rendu produit une image illisible : ${decoded.stderr.trim()}`);
}

async function render(request) {
  let tempDir = null;
  try {
    tempDir = await mkdtemp(path.join(os.tmpdir(), "track-content-video-"));
    const { fields, upload } = await readVideoMultipart(request, tempDir, { maxFileBytes: MAX_INPUT_BYTES, maxRequestBytes: MAX_REQUEST_BYTES });

    const duration = Number.parseInt(String(fields.duration || "45"), 10);
    if (!ALLOWED_DURATIONS.has(duration)) return Response.json({ error: "Durée invalide. Choisissez 15, 30, 45 ou 60 secondes." }, { status: 400 });
    const hookValue = String(fields.hook || "L'intérieur est incroyable !").trim();
    const hook = (hookValue || "L'intérieur est incroyable !").slice(0, 120);
    const command = resolveFfmpegCommand();
    const codec = chooseVideoCodec(command);

    const inputPath = upload.path;
    const outputPath = path.join(tempDir, "vertical.mp4");
    await writeFile(path.join(tempDir, "hook.txt"), hook, "utf8");
    await runFfmpeg(command, [
      "-hide_banner", "-loglevel", "error", "-y", "-i", inputPath,
      "-filter_complex_threads", "2", "-filter_complex", buildFilter(),
      "-map", "[v]", "-map", "0:a:0?", "-t", String(duration), "-r", "30", "-fps_mode", "cfr",
      "-threads:v", "2", "-c:v", codec,
      ...(codec === "libx264"
        ? ["-preset", "medium", "-crf", "18", "-maxrate", "16M", "-bufsize", "32M"]
        : ["-b:v", codec === "mpeg4" ? "8M" : "12M"]),
      "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "128k", "-ar", "48000", "-ac", "2", "-movflags", "+faststart", outputPath,
    ], tempDir);
    const outputStats = await stat(outputPath);
    if (!outputStats.size || outputStats.size > MAX_OUTPUT_BYTES) throw new Error("Le fichier vidéo produit dépasse la limite autorisée.");
    await validateRenderedVideo(command, outputPath);
    const outputStream = createReadStream(outputPath);
    const ownedTempDir = tempDir;
    tempDir = null;
    outputStream.once("close", () => { void rm(ownedTempDir, { recursive: true, force: true }).catch(() => undefined); });
    return new Response(Readable.toWeb(outputStream), {
      headers: {
        "Content-Type": "video/mp4",
        "Content-Length": String(outputStats.size),
        "Content-Disposition": `attachment; filename="video-vertical-${duration}s.mp4"`,
        "Cache-Control": "no-store",
      },
    });
  } catch (error) {
    return Response.json({ error: error instanceof Error ? error.message.slice(0, 1200) : "Le rendu vidéo a échoué." }, { status: operationErrorStatus(error, 500) });
  } finally {
    if (tempDir) await rm(tempDir, { recursive: true, force: true }).catch(() => undefined);
  }
}

async function renderContactSheets(request) {
  let uploadDirectory = null;
  try {
    uploadDirectory = await mkdtemp(path.join(os.tmpdir(), "track-content-contact-upload-"));
    const { fields, upload } = await readVideoMultipart(request, uploadDirectory, { maxFileBytes: MAX_INPUT_BYTES, maxRequestBytes: MAX_REQUEST_BYTES });
    const result = await createContactSheets({
      inputPath: upload.path,
      mode: String(fields.mode || "interval"),
      intervalSeconds: Number(fields.intervalSeconds || "2"),
      capturesPerSheet: Number(fields.capturesPerSheet || "6"),
      sourceName: String(fields.sourceName || upload.name || "rush vidéo"),
    });
    return Response.json(result, { headers: { "Cache-Control": "no-store" } });
  } catch (error) {
    return Response.json({ error: error instanceof Error ? error.message.slice(0, 1600) : "La création des captures a échoué." }, { status: operationErrorStatus(error, 422) });
  } finally {
    if (uploadDirectory) await rm(uploadDirectory, { recursive: true, force: true }).catch(() => undefined);
  }
}

function toWebRequest(request) {
  const body = request.method === "GET" || request.method === "HEAD" ? undefined : Readable.toWeb(request);
  return new Request(`http://127.0.0.1:${PORT}${request.url || "/"}`, { method: request.method, headers: request.headers, body, duplex: "half" });
}

function addCorsHeaders(response, origin) {
  return applyLocalCors(response, { get: (name) => name === "origin" ? origin : null }, "POST, OPTIONS", "Content-Disposition, Content-Length");
}

function createRequestSignal(request, response) {
  const controller = new AbortController();
  const abort = () => controller.abort();
  request.once("aborted", abort);
  response.once("close", () => { if (!response.writableEnded) abort(); });
  return controller.signal;
}

async function withVideoRenderLease(request, response, callback) {
  try {
    return await withResourceLease(VIDEO_RENDER_RESOURCES, callback, { signal: createRequestSignal(request, response) });
  } catch (error) {
    if (response.headersSent) {
      response.destroy();
      return true;
    }
    response.writeHead(error?.code === "ABORT_ERR" ? 499 : 503, { "Content-Type": "application/json; charset=utf-8", ...localCorsHeaders(request.headers, "POST, OPTIONS") });
    response.end(JSON.stringify({ error: error instanceof Error ? error.message : "Rendu vidéo en attente des ressources locales." }));
    return true;
  }
}

async function serveLocalComparisonSource(request, response) {
  const url = new URL(request.url || "/", "http://127.0.0.1");
  if (url.pathname !== "/api/video/local-source") return false;
  if (request.method !== "GET") {
    response.writeHead(405, { "Content-Type": "application/json" });
    response.end(JSON.stringify({ error: "Méthode non prise en charge." }));
    return true;
  }
  if (request.headers.origin || request.headers["sec-fetch-site"] || request.headers["x-track-internal"] !== "production-v1") {
    response.writeHead(403, { "Content-Type": "application/json" });
    response.end(JSON.stringify({ error: "Accès réservé à l’interface locale du projet." }));
    return true;
  }

  const relativePath = LOCAL_COMPARISON_SOURCES[url.searchParams.get("key")];
  if (!relativePath) {
    response.writeHead(400, { "Content-Type": "application/json" });
    response.end(JSON.stringify({ error: "Source locale inconnue." }));
    return true;
  }

  const filePath = path.resolve(PROJECT_ROOT, relativePath);
  try {
    const info = await stat(filePath);
    let start = 0;
    let end = info.size - 1;
    const range = request.headers.range;
    if (range) {
      const match = /^bytes=(\d+)-(\d*)$/.exec(range);
      if (!match) {
        response.writeHead(416, { "Content-Range": `bytes */${info.size}` });
        response.end();
        return true;
      }
      start = Number(match[1]);
      end = match[2] ? Math.min(Number(match[2]), end) : end;
      if (start > end || start >= info.size) {
        response.writeHead(416, { "Content-Range": `bytes */${info.size}` });
        response.end();
        return true;
      }
    }
    const fileName = path.basename(filePath);
    response.writeHead(range ? 206 : 200, {
      "Content-Type": "video/mp4",
      "Content-Length": String(end - start + 1),
      "Accept-Ranges": "bytes",
      "Cache-Control": "no-store",
      "X-Content-Type-Options": "nosniff",
      "Content-Disposition": `${url.searchParams.has("download") ? "attachment" : "inline"}; filename*=UTF-8''${encodeURIComponent(fileName)}`,
      ...(range ? { "Content-Range": `bytes ${start}-${end}/${info.size}` } : {}),
    });
    createReadStream(filePath, { start, end })
      .on("error", () => response.destroy())
      .pipe(response);
  } catch (error) {
    if (!response.headersSent) {
      response.writeHead(error?.code === "ENOENT" ? 404 : 500, { "Content-Type": "application/json" });
      response.end(JSON.stringify({ error: "Le fichier local est introuvable." }));
    } else {
      response.destroy();
    }
  }
  return true;
}

const server = createServer(async (request, response) => {
  if (await serveLocalComparisonSource(request, response)) return;
  if (await handleAgentScripts(request, response)) return;
  if (await handleToolArtifacts(request, response)) return;
  if (await handleProductionMedia(request,response)) return;
  if (!isAllowedOrigin(request.headers)) {
    response.writeHead(403, { "Content-Type": "application/json; charset=utf-8", ...localCorsHeaders(request.headers, "POST, OPTIONS") });
    response.end(JSON.stringify({ error: "Origine locale non autorisée." }));
    return;
  }
  if (request.method === "OPTIONS") {
    response.writeHead(204, localCorsHeaders(request.headers, "GET, POST, DELETE, OPTIONS"));
    response.end();
    return;
  }
  const pathname = new URL(request.url || "/", "http://127.0.0.1").pathname;
  if (request.method === "GET" && pathname === "/health") {
    if (Date.now() >= healthCache.expiresAt) {
      let ffmpegReady = false;
      try { ffmpegReady = Boolean(resolveFfmpegCommand()); } catch { ffmpegReady = false; }
      healthCache = {
        expiresAt: Date.now() + 5000,
        status: ffmpegReady ? 200 : 503,
        body: JSON.stringify({ service: "video-render", ready: ffmpegReady, output: { width: OUTPUT_WIDTH, height: OUTPUT_HEIGHT, fps: 30 }, activeJobs }),
      };
    }
    const result = addCorsHeaders(new Response(healthCache.body, { status: healthCache.status, headers: { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store" } }), request.headers.origin);
    response.statusCode = result.status;
    result.headers.forEach((value, key) => response.setHeader(key, value));
    response.end(Buffer.from(await result.arrayBuffer()));
    return;
  }
  // Motion has its own hardened renderer and media/file routes. Keep its
  // render work inside the same one-job guard as the legacy video endpoint.
      if (pathname === "/api/motion/render") {
        if (activeJobs >= 1) {
          const requestId = motionRequestId(request);
          await logMotionRenderRejection({ requestId, reason: "video-render-job-active" });
      response.writeHead(429, { "Content-Type": "application/json; charset=utf-8", "X-Track-Request-Id": requestId, ...localCorsHeaders(request.headers, "POST, OPTIONS") });
      response.end(JSON.stringify({ error: "Un autre rendu vidéo est déjà en cours. Réessayez après sa fin.", requestId }));
      return;
    }
    activeJobs += 1;
    try {
      if (await withVideoRenderLease(request, response, () => handleMotionRender(request, response))) return;
    } finally {
          activeJobs -= 1;
        }
      }
      if (pathname === "/api/dynamic-text/render") {
        if (activeJobs >= 1) {
          const requestId = motionRequestId(request);
          await logMotionRenderRejection({ requestId, reason: "video-render-job-active" });
          response.writeHead(429, { "Content-Type": "application/json; charset=utf-8", "X-Track-Request-Id": requestId, ...localCorsHeaders(request.headers, "POST, OPTIONS") });
          response.end(JSON.stringify({ error: "Un autre rendu vidéo est déjà en cours. Réessayez après sa fin.", requestId }));
          return;
        }
        activeJobs += 1;
        try {
          if (await withVideoRenderLease(request, response, () => handleMotionRender(request, response))) return;
        } finally {
          activeJobs -= 1;
        }
      }
      if (pathname === "/api/quiz-video/render") {
        if (activeJobs >= 1) {
          const requestId = motionRequestId(request);
          await logMotionRenderRejection({ requestId, reason: "video-render-job-active" });
          response.writeHead(429, { "Content-Type": "application/json; charset=utf-8", "X-Track-Request-Id": requestId, ...localCorsHeaders(request.headers, "POST, OPTIONS") });
          response.end(JSON.stringify({ error: "Un autre rendu vidéo est déjà en cours. Réessayez après sa fin.", requestId }));
          return;
        }
        activeJobs += 1;
        try {
          if (await withVideoRenderLease(request, response, () => handleMotionRender(request, response))) return;
        } finally {
          activeJobs -= 1;
        }
      }
  if (pathname.startsWith("/api/motion/") && await withVideoRenderLease(request, response, () => handleMotionRender(request, response))) return;
  if (request.method !== "POST" || !["/api/video/render", "/api/video/contact-sheet"].includes(pathname)) {
    response.writeHead(404, { "Content-Type": "application/json" });
    response.end(JSON.stringify({ error: "Route vidéo introuvable." }));
    return;
  }
  if (activeJobs >= 1) {
    const headers = { "Content-Type": "application/json; charset=utf-8", ...localCorsHeaders(request.headers, "POST, OPTIONS") };
    response.writeHead(429, headers);
    response.end(JSON.stringify({ error: "Un autre rendu vidéo est déjà en cours. Réessayez après sa fin." }));
    return;
  }
  const contentLength = Number(request.headers["content-length"] || 0);
  if (Number.isFinite(contentLength) && contentLength > MAX_REQUEST_BYTES) {
    const headers = { "Content-Type": "application/json; charset=utf-8", ...localCorsHeaders(request.headers, "POST, OPTIONS") };
    response.writeHead(413, headers);
    response.end(JSON.stringify({ error: "La requête vidéo dépasse la limite de 250 Mo." }));
    return;
  }
  activeJobs += 1;
  try {
    await withResourceLease(VIDEO_RENDER_RESOURCES, async () => {
      const result = addCorsHeaders(
        pathname === "/api/video/contact-sheet"
          ? await renderContactSheets(toWebRequest(request))
          : await render(toWebRequest(request)),
        request.headers.origin,
      );
      response.statusCode = result.status;
      result.headers.forEach((value, key) => response.setHeader(key, value));
      if (!result.body) {
        response.end();
        return;
      }
      await pipeline(Readable.fromWeb(result.body), response);
    }, { signal: createRequestSignal(request, response) });
  } catch (error) {
    if (response.headersSent) {
      response.destroy();
      return;
    }
    response.writeHead(error?.code === "ETIMEDOUT" ? 504 : 500, { "Content-Type": "application/json; charset=utf-8", ...localCorsHeaders(request.headers, "POST, OPTIONS") });
    response.end(JSON.stringify({ error: error instanceof Error ? error.message : "Le rendu vidéo a échoué." }));
  } finally {
    activeJobs -= 1;
  }
});

server.listen(PORT, "127.0.0.1", () => console.log(`[video-render] moteur local prêt sur http://127.0.0.1:${PORT}`));

export function closeVideoRenderServer() {
  return new Promise((resolve, reject) => server.close((error) => error ? reject(error) : resolve()));
}
