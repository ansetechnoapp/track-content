#!/usr/bin/env node

import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import os from "node:os";
import path from "node:path";
import { spawn, spawnSync } from "node:child_process";
import { Readable } from "node:stream";
import { createContactSheets } from "./contact-sheet-service.mjs";

const PORT = Number.parseInt(process.env.TRACK_VIDEO_PORT || "8788", 10);
const ALLOWED_DURATIONS = new Set([15, 30, 45, 60]);
const MAX_INPUT_BYTES = 250 * 1024 * 1024;

function canRun(command) {
  const result = spawnSync(command, ["-version"], { stdio: "ignore", windowsHide: true });
  return !result.error && result.status === 0;
}

function resolveFfmpegCommand() {
  if (canRun("ffmpeg")) return "ffmpeg";
  throw new Error("FFmpeg est introuvable dans le PATH Windows.");
}

function chooseVideoCodec(command) {
  const result = spawnSync(command, ["-hide_banner", "-encoders"], { encoding: "utf8", windowsHide: true });
  const encoders = `${result.stdout || ""}\n${result.stderr || ""}`;
  if (/\blibx264\b/.test(encoders)) return "libx264";
  if (/\bh264_mf\b/.test(encoders)) return "h264_mf";
  return "mpeg4";
}

function buildFilter() {
  return [
    "[0:v]split=2[bgsrc][fgsrc]",
    "[bgsrc]scale=720:1280:force_original_aspect_ratio=increase,crop=720:1280,gblur=sigma=24[bg]",
    "[fgsrc]scale=720:404:force_original_aspect_ratio=decrease,pad=720:405:(ow-iw)/2:(oh-ih)/2:color=black,setsar=1[fg]",
    "[bg][fg]overlay=0:437,drawtext=textfile=hook.txt:fontcolor=white:fontsize=34:borderw=3:bordercolor=black:x=(w-text_w)/2:y=56:enable='between(t,0,3)'[v]",
  ].join(";");
}

function runFfmpeg(command, args, cwd) {
  return new Promise((resolve, reject) => {
    const child = spawn(command, args, { cwd, stdio: ["ignore", "ignore", "pipe"], windowsHide: true });
    let stderr = "";
    child.stderr.on("data", (chunk) => { stderr = `${stderr}${chunk.toString()}`.slice(-6000); });
    child.on("error", reject);
    child.on("exit", (code) => code === 0 ? resolve() : reject(new Error(`FFmpeg a échoué (${code ?? "code inconnu"}). ${stderr.trim()}`)));
  });
}

async function render(request) {
  let tempDir = null;
  try {
    const formData = await request.formData();
    const uploaded = formData.get("video");
    if (!(uploaded instanceof File)) return Response.json({ error: "Sélectionnez une vidéo locale." }, { status: 400 });
    if (uploaded.size > MAX_INPUT_BYTES) return Response.json({ error: "La vidéo doit faire moins de 250 Mo." }, { status: 413 });
    if (!uploaded.type.startsWith("video/")) return Response.json({ error: "Le fichier sélectionné n’est pas une vidéo." }, { status: 400 });

    const duration = Number.parseInt(String(formData.get("duration") || "45"), 10);
    if (!ALLOWED_DURATIONS.has(duration)) return Response.json({ error: "Durée invalide. Choisissez 15, 30, 45 ou 60 secondes." }, { status: 400 });
    const hookValue = String(formData.get("hook") || "L'intérieur est incroyable !").trim();
    const hook = (hookValue || "L'intérieur est incroyable !").slice(0, 120);
    const command = resolveFfmpegCommand();
    const codec = chooseVideoCodec(command);

    tempDir = await mkdtemp(path.join(os.tmpdir(), "track-content-video-"));
    const inputPath = path.join(tempDir, "source.mp4");
    const outputPath = path.join(tempDir, "vertical.mp4");
    await writeFile(inputPath, Buffer.from(await uploaded.arrayBuffer()));
    await writeFile(path.join(tempDir, "hook.txt"), hook, "utf8");
    await runFfmpeg(command, [
      "-hide_banner", "-loglevel", "error", "-y", "-i", inputPath,
      "-filter_complex", buildFilter(),
      "-map", "[v]", "-map", "0:a?", "-t", String(duration), "-r", "30",
      "-c:v", codec, "-b:v", codec === "mpeg4" ? "5M" : "8M",
      ...(codec === "libx264" ? ["-preset", "veryfast"] : []),
      "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "128k", "-movflags", "+faststart", outputPath,
    ], tempDir);
    const output = await readFile(outputPath);
    return new Response(new Uint8Array(output), {
      headers: {
        "Content-Type": "video/mp4",
        "Content-Length": String(output.byteLength),
        "Content-Disposition": `attachment; filename="video-vertical-${duration}s.mp4"`,
        "Cache-Control": "no-store",
      },
    });
  } catch (error) {
    return Response.json({ error: error instanceof Error ? error.message.slice(0, 1200) : "Le rendu vidéo a échoué." }, { status: 500 });
  } finally {
    if (tempDir) await rm(tempDir, { recursive: true, force: true }).catch(() => undefined);
  }
}

async function renderContactSheets(request) {
  const formData = await request.formData();
  const uploaded = formData.get("video");
  if (!(uploaded instanceof File)) return Response.json({ error: "Sélectionnez une vidéo locale." }, { status: 400 });
  if (uploaded.size > MAX_INPUT_BYTES) return Response.json({ error: "La vidéo doit faire moins de 250 Mo." }, { status: 413 });
  if (!uploaded.type.startsWith("video/") && !/\.(mp4|mov|m4v|avi|mkv|webm|mpeg|mpg|wmv|ts)$/i.test(String(uploaded.name || ""))) {
    return Response.json({ error: "Le fichier sélectionné n’est pas une vidéo." }, { status: 400 });
  }
  const mode = String(formData.get("mode") || "interval");
  const intervalSeconds = Number(formData.get("intervalSeconds") || "2");
  try {
    const result = await createContactSheets({ input: Buffer.from(await uploaded.arrayBuffer()), mode, intervalSeconds });
    return Response.json(result, { headers: { "Cache-Control": "no-store" } });
  } catch (error) {
    return Response.json({ error: error instanceof Error ? error.message.slice(0, 1600) : "La création des captures a échoué." }, { status: 422 });
  }
}

function toWebRequest(request) {
  const body = request.method === "GET" || request.method === "HEAD" ? undefined : Readable.toWeb(request);
  return new Request(`http://127.0.0.1:${PORT}${request.url || "/"}`, { method: request.method, headers: request.headers, body, duplex: "half" });
}

function addCorsHeaders(response, origin) {
  response.headers.set("Access-Control-Allow-Origin", origin || "*");
  response.headers.set("Access-Control-Allow-Methods", "POST, OPTIONS");
  response.headers.set("Access-Control-Allow-Headers", "Content-Type");
  response.headers.set("Access-Control-Expose-Headers", "Content-Disposition, Content-Length");
  return response;
}

const server = createServer(async (request, response) => {
  if (request.method === "OPTIONS") {
    response.writeHead(204, { "Access-Control-Allow-Origin": request.headers.origin || "*", "Access-Control-Allow-Methods": "POST, OPTIONS", "Access-Control-Allow-Headers": "Content-Type" });
    response.end();
    return;
  }
  if (request.method !== "POST" || !["/api/video/render", "/api/video/contact-sheet"].includes(request.url || "")) {
    response.writeHead(404, { "Content-Type": "application/json" });
    response.end(JSON.stringify({ error: "Route vidéo introuvable." }));
    return;
  }
  try {
    const result = addCorsHeaders(
      request.url === "/api/video/contact-sheet"
        ? await renderContactSheets(toWebRequest(request))
        : await render(toWebRequest(request)),
      request.headers.origin,
    );
    response.statusCode = result.status;
    result.headers.forEach((value, key) => response.setHeader(key, value));
    response.end(Buffer.from(await result.arrayBuffer()));
  } catch (error) {
    response.writeHead(500, { "Content-Type": "application/json; charset=utf-8", "Access-Control-Allow-Origin": request.headers.origin || "*" });
    response.end(JSON.stringify({ error: error instanceof Error ? error.message : "Le rendu vidéo a échoué." }));
  }
});

server.listen(PORT, "127.0.0.1", () => console.log(`[video-render] moteur local prêt sur http://127.0.0.1:${PORT}`));
