#!/usr/bin/env node

import { spawn } from "node:child_process";
import net from "node:net";

const appPort = process.env.TRACK_APP_PORT || "3100";
const videoPort = Number.parseInt(process.env.TRACK_VIDEO_PORT || "8788", 10);
const speechPort = Number.parseInt(process.env.TRACK_SPEECH_PORT || "8789", 10);

function portIsOpen(port, timeoutMs = 750) {
  return new Promise((resolve) => {
    const socket = net.createConnection({ host: "127.0.0.1", port });
    const timeout = setTimeout(() => {
      socket.destroy();
      resolve(false);
    }, timeoutMs);
    socket.once("connect", () => {
      clearTimeout(timeout);
      socket.destroy();
      resolve(true);
    });
    socket.once("error", () => {
      clearTimeout(timeout);
      resolve(false);
    });
  });
}

async function httpServiceIsAvailable(port, pathname) {
  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(), 5000);
  try {
    const response = await fetch(`http://127.0.0.1:${port}${pathname}`, { signal: controller.signal, cache: "no-store" });
    return response.ok;
  } catch {
    return false;
  } finally {
    clearTimeout(timeout);
  }
}

async function waitForService(check, timeoutMs = 15000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (await check()) return true;
    await new Promise((resolve) => setTimeout(resolve, 250));
  }
  return false;
}

const rendererAlreadyAvailable = await portIsOpen(videoPort);
const speechAlreadyAvailable = await httpServiceIsAvailable(speechPort, "/health");
const renderer = rendererAlreadyAvailable
  ? null
  : spawn(process.execPath, ["tools/video-render-server.mjs"], { stdio: "inherit", windowsHide: true });
const speech = speechAlreadyAvailable
  ? null
  : spawn(process.execPath, ["tools/speech-removal-server.mjs"], { stdio: "inherit", windowsHide: true });

if (!renderer) console.log(`[video-render] serveur déjà disponible sur http://127.0.0.1:${videoPort}`);
if (!speech) console.log(`[speech-remove] serveur déjà disponible sur http://127.0.0.1:${speechPort}`);
if (renderer && !(await waitForService(() => portIsOpen(videoPort)))) {
  console.error(`[video-render] impossible de démarrer le moteur local sur http://127.0.0.1:${videoPort}`);
  renderer.kill();
  process.exit(1);
}
if (speech && !(await waitForService(() => httpServiceIsAvailable(speechPort, "/health")))) {
  console.error(`[speech-remove] impossible de démarrer le moteur local sur http://127.0.0.1:${speechPort}`);
  speech.kill();
  renderer?.kill();
  process.exit(1);
}
const app = process.platform === "win32"
  ? spawn("cmd.exe", ["/d", "/s", "/c", `npm run dev:app -- --port ${appPort}`], { stdio: "inherit", windowsHide: true })
  : spawn("npm", ["run", "dev:app", "--", "--port", appPort], { stdio: "inherit" });
let shuttingDown = false;

function watchRequiredProcess(child, label) {
  if (!child) return;
  child.once("error", (error) => {
    console.error(`[${label}] ${error.message}`);
    shutdown(1);
  });
  child.once("exit", (code, signal) => {
    if (shuttingDown) return;
    console.error(`[${label}] processus arrêté (${signal || code || "inconnu"})`);
    shutdown(code || 1);
  });
}

function shutdown(code = 0) {
  if (shuttingDown) return;
  shuttingDown = true;
  renderer?.kill();
  speech?.kill();
  app.kill();
  process.exit(code);
}

process.once("SIGINT", () => shutdown(0));
process.once("SIGTERM", () => shutdown(0));
app.once("exit", (code) => shutdown(code || 0));
watchRequiredProcess(renderer, "video-render");
watchRequiredProcess(speech, "speech-remove");
