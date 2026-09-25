#!/usr/bin/env node

import { spawn } from "node:child_process";
import { readFile } from "node:fs/promises";
import { createConnection } from "node:net";
import path from "node:path";
import { terminateProcessTree } from "./local-process.mjs";

const appPort = process.env.TRACK_APP_PORT || "3100";
const appPortNumber = Number.parseInt(appPort, 10);
const videoPort = Number.parseInt(process.env.TRACK_VIDEO_PORT || "8788", 10);
const speechPort = Number.parseInt(process.env.TRACK_SPEECH_PORT || "8789", 10);
const projectDossierPort = 8790;
const serviceStartupTimeoutMs = Math.max(
  30000,
  Number.parseInt(process.env.TRACK_SERVICE_STARTUP_TIMEOUT_MS || "90000", 10),
);
const appLockPath = path.join(process.cwd(), ".vinext", "dev", "lock.json");

function isPidAlive(pid) {
  if (!Number.isInteger(pid) || pid <= 0) return false;
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    return error?.code === "EPERM";
  }
}

function pathsEqual(left, right) {
  if (!left || !right) return false;
  const normalizedLeft = path.resolve(left);
  const normalizedRight = path.resolve(right);
  return process.platform === "win32"
    ? normalizedLeft.toLowerCase() === normalizedRight.toLowerCase()
    : normalizedLeft === normalizedRight;
}

async function readAppLock() {
  try {
    const lock = JSON.parse(await readFile(appLockPath, "utf8"));
    if (!Number.isInteger(lock?.pid) || !Number.isInteger(lock?.port) || typeof lock?.cwd !== "string") return null;
    return lock;
  } catch {
    return null;
  }
}

async function waitForPidToExit(pid, timeoutMs = 10000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (!isPidAlive(pid)) return true;
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  return !isPidAlive(pid);
}

async function stopExistingAppServer() {
  const existing = await readAppLock();
  if (!existing || existing.pid === process.pid) return;
  if (existing.port !== appPortNumber || !pathsEqual(existing.cwd, process.cwd())) return;
  if (!isPidAlive(existing.pid)) return;

  console.log(`[app] arrêt du serveur Vinext existant (PID ${existing.pid})`);
  terminateProcessTree({ pid: existing.pid });
  if (!(await waitForPidToExit(existing.pid))) {
    throw new Error(`[app] impossible d’arrêter le serveur Vinext existant (PID ${existing.pid}).`);
  }
}

// Un serveur laissé par une session précédente peut dater d'avant le code actuel :
// il répond à /health mais ignore les routes ajoutées depuis (ex. Audacity).
// On exige donc une preuve que l'instance répond avec le code d'aujourd'hui.
async function localServiceIsCurrent(port, route, requiredString) {
  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(), 8000);
  try {
    const response = await fetch(`http://127.0.0.1:${port}${route}`, { signal: controller.signal, cache: "no-store" });
    if (!response.ok) return false;
    return (await response.text()).includes(requiredString);
  } catch {
    return false;
  } finally {
    clearTimeout(timeout);
  }
}

async function httpServiceIsAvailable(port, pathname, requireReady = false) {
  const controller = new AbortController();
  // Le endpoint /health vérifie plusieurs exécutables locaux (Whisper,
  // Python, FFmpeg et les outils optionnels). Sur cette machine, ce contrôle
  // peut dépasser cinq secondes même quand le service fonctionne.
  const timeout = setTimeout(() => controller.abort(), 15000);
  try {
    const response = await fetch(`http://127.0.0.1:${port}${pathname}`, { signal: controller.signal, cache: "no-store" });
    if (!response.ok) return false;
    if (!requireReady) return true;
    const payload = await response.json().catch(() => null);
    return payload?.ready === true;
  } catch {
    return false;
  } finally {
    clearTimeout(timeout);
  }
}

function localPortIsOccupied(port) {
  return new Promise((resolve) => {
    const socket = createConnection({ host: "127.0.0.1", port });
    let settled = false;
    const finish = (occupied) => {
      if (settled) return;
      settled = true;
      socket.destroy();
      resolve(occupied);
    };
    socket.once("connect", () => finish(true));
    socket.once("error", () => finish(false));
    socket.setTimeout(750, () => finish(false));
  });
}

async function waitForService(check, timeoutMs = 30000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (await check()) return true;
    await new Promise((resolve) => setTimeout(resolve, 250));
  }
  return false;
}

await stopExistingAppServer();

const speechCurrent = await localServiceIsCurrent(speechPort, "/api/audio-pipeline/status", "\"concurrencyLimit\"");
const projectDossierCurrent = await localServiceIsCurrent(projectDossierPort, "/health", "project-dossier-v1");
const rendererAlreadyAvailable = await httpServiceIsAvailable(videoPort, "/health", true);
const speechAlreadyAvailable = await httpServiceIsAvailable(speechPort, "/health", true) && speechCurrent;
const projectDossierAlreadyAvailable = projectDossierCurrent;
const rendererPortOccupied = !rendererAlreadyAvailable && await localPortIsOccupied(videoPort);
const speechPortOccupied = !speechAlreadyAvailable && await localPortIsOccupied(speechPort);
const projectDossierPortOccupied = !projectDossierAlreadyAvailable && await localPortIsOccupied(projectDossierPort);
if (speechPortOccupied && !speechCurrent) {
  console.error(`[speech-remove] le port ${speechPort} est occupé par une instance obsolète du serveur local (elle ne répond pas avec le code actuel). Arrête ce processus puis relance : « netstat -ano | findstr :${speechPort} » puis « taskkill /PID <pid> ».`);
  process.exit(1);
}
if (projectDossierPortOccupied) {
  console.error(`[project-dossiers] le port ${projectDossierPort} est occupé par un service non reconnu; aucun processus n’a été arrêté.`);
  process.exit(1);
}
const serviceEnv = {
  ...process.env,
  TRACK_ALLOWED_ORIGINS: process.env.TRACK_ALLOWED_ORIGINS || `http://localhost:${appPort},http://127.0.0.1:${appPort}`,
};
const renderer = rendererAlreadyAvailable
  ? null
  : rendererPortOccupied
    ? null
    : spawn(process.execPath, ["tools/video-render-server.mjs"], { stdio: "inherit", windowsHide: true, env: serviceEnv });
const speech = speechAlreadyAvailable
  ? null
  : speechPortOccupied
    ? null
    : spawn(process.execPath, ["tools/speech-removal-server.mjs"], { stdio: "inherit", windowsHide: true, env: serviceEnv });
const projectDossiers = projectDossierAlreadyAvailable
  ? null
  : spawn(process.execPath, ["tools/project-dossier-server.mjs"], { stdio: "inherit", windowsHide: true, env: serviceEnv });

if (!renderer) console.log(`[video-render] serveur déjà disponible sur http://127.0.0.1:${videoPort}`);
if (!speech) console.log(`[speech-remove] serveur déjà disponible sur http://127.0.0.1:${speechPort}`);
if (!projectDossiers) console.log(`[project-dossiers] serveur déjà disponible sur http://127.0.0.1:${projectDossierPort}`);
if ((renderer || rendererPortOccupied) && !(await waitForService(() => httpServiceIsAvailable(videoPort, "/health", true), serviceStartupTimeoutMs))) {
  console.error(`[video-render] impossible de démarrer le moteur local sur http://127.0.0.1:${videoPort}`);
  terminateProcessTree(renderer);
  process.exit(1);
}
if ((speech || speechPortOccupied) && !(await waitForService(() => httpServiceIsAvailable(speechPort, "/health", true), serviceStartupTimeoutMs))) {
  console.error(`[speech-remove] impossible de démarrer le moteur local sur http://127.0.0.1:${speechPort}`);
  terminateProcessTree(speech);
  terminateProcessTree(renderer);
  process.exit(1);
}
if (projectDossiers && !(await waitForService(() => localServiceIsCurrent(projectDossierPort, "/health", "project-dossier-v1"), serviceStartupTimeoutMs))) {
  console.error(`[project-dossiers] impossible de démarrer le service local sur http://127.0.0.1:${projectDossierPort}`);
  terminateProcessTree(projectDossiers);
  terminateProcessTree(speech);
  terminateProcessTree(renderer);
  process.exit(1);
}
const app = process.platform === "win32"
  ? spawn("cmd.exe", ["/d", "/s", "/c", `bun run dev:app -- --port ${appPort}`], { stdio: "inherit", windowsHide: true, env: serviceEnv })
  : spawn("bun", ["run", "dev:app", "--", "--port", appPort], { stdio: "inherit", env: serviceEnv });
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
  terminateProcessTree(renderer);
  terminateProcessTree(speech);
  terminateProcessTree(projectDossiers);
  terminateProcessTree(app);
  process.exit(code);
}

process.once("SIGINT", () => shutdown(0));
process.once("SIGTERM", () => shutdown(0));
app.once("exit", (code) => shutdown(code || 0));
watchRequiredProcess(renderer, "video-render");
watchRequiredProcess(speech, "speech-remove");
watchRequiredProcess(projectDossiers, "project-dossiers");
