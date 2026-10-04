#!/usr/bin/env node

import { spawn } from "node:child_process";
import { createInterface } from "node:readline";
import { readFile } from "node:fs/promises";
import { createConnection } from "node:net";
import path from "node:path";
import { isCompatibleDesktopSession } from "./desktop-session-protocol.mjs";

const appPort = process.env.TRACK_APP_PORT || "3100";
const appPortNumber = Number.parseInt(appPort, 10);
const desktopManaged = process.argv.includes("--desktop-managed");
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

function sameAppLock(left, right) {
  return Boolean(
    left
      && right
      && left.pid === right.pid
      && left.port === right.port
      && pathsEqual(left.cwd, right.cwd)
      && left.hostname === right.hostname
      && left.appUrl === right.appUrl
      && left.startedAt === right.startedAt,
  );
}

async function appLockStillIdentifies(lock) {
  const current = await readAppLock();
  return sameAppLock(current, lock) && isPidAlive(lock.pid);
}

async function existingAppServerIsCompatible() {
  const existing = await readAppLock();
  if (
    !existing
      || existing.port !== appPortNumber
      || existing.hostname !== "127.0.0.1"
      || existing.appUrl !== `http://127.0.0.1:${appPortNumber}`
      || !pathsEqual(existing.cwd, process.cwd())
      || !isPidAlive(existing.pid)
  ) {
    return false;
  }
  console.log(`[app] verrou du dépôt courant détecté (PID ${existing.pid}); vérification de /tools et D1…`);
  let lockChanged = false;
  const compatible = await waitForService(
    async (remainingMs) => {
      if (!(await appLockStillIdentifies(existing))) {
        lockChanged = true;
        return false;
      }
      const sessionCompatible = await desktopSessionIsCompatible(appPortNumber, remainingMs);
      if (!sessionCompatible) return false;
      if (!(await appLockStillIdentifies(existing))) {
        lockChanged = true;
        return false;
      }
      return true;
    },
    20000,
    () => console.log("[app] l’instance répond, mais /tools ou D1 n’est pas encore prêt; nouvel essai pendant 20 secondes…"),
  );
  if (lockChanged || !(await appLockStillIdentifies(existing))) {
    throw new Error(`[app] le verrou ou le processus serveur a changé pendant la vérification du PID ${existing.pid}. Aucun processus n’a été arrêté; relance le contrôle pour examiner la nouvelle instance.`);
  }
  if (!compatible) {
    throw new Error(`[app] le serveur existant (PID ${existing.pid}) appartient au dépôt, mais sa session /tools ou sa base D1 n’est toujours pas compatible après 20 secondes. Aucun processus n’a été arrêté; consulte le journal de cette tâche.`);
  }
  console.log(`[app] session /tools compatible déjà active sur 127.0.0.1:${appPortNumber}; attachement sans redémarrage (PID ${existing.pid})`);
  return true;
}

async function desktopSessionIsCompatible(port, timeoutMs = 2500) {
  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(), Math.max(1, Math.min(2500, timeoutMs)));
  try {
    const response = await fetch(`http://127.0.0.1:${port}/api/desktop/session`, {
      signal: controller.signal,
      cache: "no-store",
    });
    if (!response.ok) return false;
    return isCompatibleDesktopSession(await response.json());
  } catch {
    return false;
  } finally {
    clearTimeout(timeout);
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

async function waitForService(check, timeoutMs = 30000, onWaiting) {
  const deadline = Date.now() + timeoutMs;
  let waitingLogged = false;
  while (true) {
    const remainingMs = deadline - Date.now();
    if (remainingMs <= 0) return false;
    if (await check(remainingMs)) return true;
    if (!waitingLogged) {
      waitingLogged = true;
      onWaiting?.();
    }
    const sleepMs = deadline - Date.now();
    if (sleepMs <= 0) return false;
    await new Promise((resolve) => setTimeout(resolve, Math.min(250, sleepMs)));
  }
}

function terminateOwnedProcessTree(child) {
  if (!child?.pid) return Promise.resolve(true);
  if (child.exitCode !== null || child.signalCode !== null) return Promise.resolve(true);
  if (process.platform !== "win32") {
    child.kill("SIGTERM");
    return new Promise((resolve) => {
      if (child.exitCode !== null || child.signalCode !== null) return resolve(true);
      const force = setTimeout(() => {
        if (child.exitCode === null && child.signalCode === null) child.kill("SIGKILL");
        resolve(false);
      }, 5000);
      child.once("close", () => {
        clearTimeout(force);
        resolve(true);
      });
    });
  }
  return new Promise((resolve) => {
    const killer = spawn("taskkill.exe", ["/PID", String(child.pid), "/T", "/F"], {
      stdio: "ignore",
      windowsHide: true,
    });
    let settled = false;
    const finish = (result) => {
      if (settled) return;
      settled = true;
      clearTimeout(timeout);
      resolve(result);
    };
    const timeout = setTimeout(() => {
      killer.kill();
      finish(false);
    }, 10000);
    killer.once("error", () => finish(false));
    killer.once("close", (code) => finish(code === 0));
  });
}

async function terminateOwnedChildren(children) {
  const results = await Promise.all(children.map(terminateOwnedProcessTree));
  if (results.some((result) => !result)) {
    console.error("[superviseur] l’arrêt d’au moins une chaîne enfant lancée par cette session n’a pas été confirmé.");
    return false;
  }
  return true;
}

console.log("[superviseur] contrôle de l’instance /tools et de son propriétaire…");
const appAlreadyAvailable = await existingAppServerIsCompatible();
const appPortOccupied = !appAlreadyAvailable && await localPortIsOccupied(appPortNumber);
if (appPortOccupied) {
  console.error(`[app] le port ${appPortNumber} est occupé par un processus qui n’est pas prouvé comme session /tools compatible de ce dépôt; aucun processus n’a été arrêté.`);
  process.exit(1);
}

console.log("[superviseur] vérification des services locaux facultatifs…");
const speechCurrent = await localServiceIsCurrent(speechPort, "/api/audio-pipeline/status", "\"concurrencyLimit\"");
const projectDossierCurrent = await localServiceIsCurrent(projectDossierPort, "/health", "project-dossier-v1");
const rendererAlreadyAvailable = await httpServiceIsAvailable(videoPort, "/health", true);
const speechAlreadyAvailable = await httpServiceIsAvailable(speechPort, "/health", true) && speechCurrent;
const projectDossierAlreadyAvailable = projectDossierCurrent;
const rendererPortOccupied = !rendererAlreadyAvailable && await localPortIsOccupied(videoPort);
const speechPortOccupied = !speechAlreadyAvailable && await localPortIsOccupied(speechPort);
const projectDossierPortOccupied = !projectDossierAlreadyAvailable && await localPortIsOccupied(projectDossierPort);
if (!desktopManaged && speechPortOccupied && !speechCurrent) {
  console.error(`[speech-remove] le port ${speechPort} est occupé par une instance obsolète du serveur local (elle ne répond pas avec le code actuel). Arrête ce processus puis relance : « netstat -ano | findstr :${speechPort} » puis « taskkill /PID <pid> ».`);
  process.exit(1);
}
if (!desktopManaged && projectDossierPortOccupied) {
  console.error(`[project-dossiers] le port ${projectDossierPort} est occupé par un service non reconnu; aucun processus n’a été arrêté.`);
  process.exit(1);
}
const serviceEnv = {
  ...process.env,
  TRACK_ALLOWED_ORIGINS: process.env.TRACK_ALLOWED_ORIGINS || `http://localhost:${appPort},http://127.0.0.1:${appPort}`,
};
let renderer = rendererAlreadyAvailable
  ? null
  : rendererPortOccupied
    ? null
    : spawn(process.execPath, ["tools/video-render-server.mjs"], { stdio: "inherit", windowsHide: true, env: serviceEnv });
let speech = speechAlreadyAvailable
  ? null
  : speechPortOccupied
    ? null
    : spawn(process.execPath, ["tools/speech-removal-server.mjs"], { stdio: "inherit", windowsHide: true, env: serviceEnv });
let projectDossiers = projectDossierAlreadyAvailable
  ? null
  : spawn(process.execPath, ["tools/project-dossier-server.mjs"], { stdio: "inherit", windowsHide: true, env: serviceEnv });

if (rendererAlreadyAvailable) console.log(`[video-render] serveur déjà disponible sur http://127.0.0.1:${videoPort}`);
if (speechAlreadyAvailable) console.log(`[speech-remove] serveur déjà disponible sur http://127.0.0.1:${speechPort}`);
if (projectDossierAlreadyAvailable) console.log(`[project-dossiers] serveur déjà disponible sur http://127.0.0.1:${projectDossierPort}`);
if (desktopManaged) {
  if (rendererPortOccupied) {
    console.error(`[video-render] service indisponible en mode dégradé : le port ${videoPort} est occupé par une instance non vérifiée; elle reste intacte.`);
  } else if (renderer) {
    console.log(`[video-render] démarrage supervisé sur ${videoPort}; /tools affichera sa disponibilité.`);
  }
  if (speechPortOccupied && !speechCurrent) {
    console.error(`[speech-remove] service indisponible en mode dégradé : le port ${speechPort} est occupé par une instance obsolète; elle reste intacte.`);
  } else if (speech) {
    console.log(`[speech-remove] démarrage supervisé sur ${speechPort}; /tools affichera sa disponibilité.`);
  }
  if (projectDossierPortOccupied) {
    console.error(`[project-dossiers] service indisponible en mode dégradé : le port ${projectDossierPort} est occupé par un service non reconnu; il reste intact.`);
  } else if (projectDossiers) {
    console.log(`[project-dossiers] démarrage supervisé sur ${projectDossierPort}; /tools affichera sa disponibilité.`);
  }
} else {
  if ((renderer || rendererPortOccupied) && !(await waitForService(() => httpServiceIsAvailable(videoPort, "/health", true), serviceStartupTimeoutMs))) {
    console.error(`[video-render] impossible de démarrer le moteur local sur http://127.0.0.1:${videoPort}`);
    await terminateOwnedChildren([renderer]);
    process.exit(1);
  }
  if ((speech || speechPortOccupied) && !(await waitForService(() => httpServiceIsAvailable(speechPort, "/health", true), serviceStartupTimeoutMs))) {
    console.error(`[speech-remove] impossible de démarrer le moteur local sur http://127.0.0.1:${speechPort}`);
    await terminateOwnedChildren([speech, renderer]);
    process.exit(1);
  }
  if (projectDossiers && !(await waitForService(() => localServiceIsCurrent(projectDossierPort, "/health", "project-dossier-v1"), serviceStartupTimeoutMs))) {
    console.error(`[project-dossiers] impossible de démarrer le service local sur http://127.0.0.1:${projectDossierPort}`);
    await terminateOwnedChildren([projectDossiers, speech, renderer]);
    process.exit(1);
  }
}
function launchApp() {
  if (appAlreadyAvailable) return null;
  console.log(`[app] lancement du serveur web sur 127.0.0.1:${appPortNumber}…`);
  return process.platform === "win32"
    // Vinext names this option `--hostname`; `--host` is silently ignored.
    // Desktop probes and opens the fixed 127.0.0.1 origin, so keep both sides aligned.
    ? spawn("cmd.exe", ["/d", "/s", "/c", `pnpm run dev:app -- --hostname 127.0.0.1 --port ${appPortNumber}`], { stdio: "inherit", windowsHide: true, env: serviceEnv })
    : spawn("pnpm", ["run", "dev:app", "--", "--hostname", "127.0.0.1", "--port", String(appPortNumber)], { stdio: "inherit", env: serviceEnv });
}

let app = launchApp();
let shuttingDown = false;
let appRestartUsed = false;
let appRestarting = false;

async function restartOwnedApp(reason) {
  if (!desktopManaged || appAlreadyAvailable) {
    console.error("[app] relance refusée : cette session n’a pas lancé le serveur; aucun processus existant ne sera arrêté.");
    return false;
  }
  if (appRestarting) {
    console.log("[app] une relance possédée est déjà en cours.");
    return false;
  }
  if (appRestartUsed) {
    console.error("[app] relance automatique déjà utilisée; arrêt de la tâche sans toucher à un autre processus.");
    return false;
  }
  appRestartUsed = true;
  appRestarting = true;
  const previous = app;
  app = null;
  console.error(`[app] ${reason}; arrêt de la chaîne lancée par cette session, puis une relance…`);
  if (previous && !(await terminateOwnedProcessTree(previous))) {
    console.error("[app] l’arrêt complet de la chaîne possédée n’a pas été confirmé; relance suspendue pour éviter deux serveurs concurrents.");
    appRestarting = false;
    return false;
  }
  if (shuttingDown) {
    appRestarting = false;
    return false;
  }
  await new Promise((resolve) => setTimeout(resolve, 350));
  if (shuttingDown) {
    appRestarting = false;
    return false;
  }
  app = launchApp();
  watchAppProcess(app);
  appRestarting = false;
  if (!app) {
    console.error("[app] aucun processus possédé à relancer.");
    return false;
  }
  console.log("[app] relance démarrée; attente de la route /api/desktop/session et de D1…");
  return true;
}

function watchAppProcess(child) {
  if (!child) return;
  child.once("error", (error) => console.error(`[app] erreur de lancement : ${error.message}`));
  child.once("close", (code, signal) => {
    if (shuttingDown || appRestarting || child !== app) return;
    const result = signal || code || "inconnu";
    if (desktopManaged && !appRestartUsed) {
      void restartOwnedApp(`le serveur lancé par cette session s’est arrêté (${result})`);
      return;
    }
    console.error(`[app] processus arrêté (${result}); aucune autre relance automatique n’est disponible.`);
    void shutdown(code || 1);
  });
}

function watchRequiredProcess(child, label, required = true) {
  if (!child) return;
  child.once("error", (error) => {
    console.error(`[${label}] ${error.message}`);
    if (required) shutdown(1);
  });
  child.once("exit", (code, signal) => {
    if (shuttingDown) return;
    console.error(`[${label}] processus arrêté (${signal || code || "inconnu"})`);
    if (required) shutdown(code || 1);
  });
}

async function shutdown(code = 0) {
  if (shuttingDown) return;
  shuttingDown = true;
  console.log("[superviseur] arrêt des seuls processus enfants lancés par cette session…");
  const results = await Promise.all([
    terminateOwnedProcessTree(renderer),
    terminateOwnedProcessTree(speech),
    terminateOwnedProcessTree(projectDossiers),
    terminateOwnedProcessTree(app),
  ]);
  if (results.some((result) => !result)) {
    console.error("[superviseur] l’arrêt d’au moins une chaîne enfant n’a pas été confirmé.");
    if (code === 0) code = 1;
  }
  process.exit(code);
}

process.once("SIGINT", () => void shutdown(0));
process.once("SIGTERM", () => void shutdown(0));
watchAppProcess(app);
if (desktopManaged) {
  const control = createInterface({ input: process.stdin, crlfDelay: Infinity });
  control.on("line", (line) => {
    if (line.length > 512) return;
    try {
      const message = JSON.parse(line);
      if (message?.schema_version !== 1) return;
      if (message.command === "shutdown") void shutdown(0);
      if (message.command === "restart-app") {
        void restartOwnedApp("la vérification /tools et D1 n’a pas abouti dans le délai prévu");
      }
    } catch {
      // Ignore malformed input; the control channel supports only fixed commands.
    }
  });
}
watchRequiredProcess(renderer, "video-render", !desktopManaged);
watchRequiredProcess(speech, "speech-remove", !desktopManaged);
watchRequiredProcess(projectDossiers, "project-dossiers", !desktopManaged);
