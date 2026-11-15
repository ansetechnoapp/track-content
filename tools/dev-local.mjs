#!/usr/bin/env node

import { spawn } from "node:child_process";
import { createInterface } from "node:readline";
import { readFile } from "node:fs/promises";
import { createConnection } from "node:net";
import path from "node:path";
import { desktopSessionWorktreeMismatch, isCompatibleDesktopSession } from "./desktop-session-protocol.mjs";
import { startDevelopmentRuntime } from "./dev-local-startup.mjs";
import { DESKTOP_SESSION_PROBE_TIMEOUT_MS, desktopSessionProbeTimeoutMs } from "./desktop-session-probe-policy.mjs";
import { initializeWorktreeRuntime } from "./worktree-runtime.mjs";

const worktreeRuntime = initializeWorktreeRuntime();
const appPort = process.env.TRACK_APP_PORT || "3100";
const appPortNumber = Number.parseInt(appPort, 10);
const desktopManaged = process.argv.includes("--desktop-managed");
const existingAppStartupTimeoutMs = 600_000;
const videoPort = Number.parseInt(process.env.TRACK_VIDEO_PORT || "8788", 10);
const speechPort = Number.parseInt(process.env.TRACK_SPEECH_PORT || "8789", 10);
const projectDossierPort = Number.parseInt(process.env.PROJECT_DOSSIER_PORT || "8790", 10);
const serviceStartupTimeoutMs = Math.max(
  30000,
  Number.parseInt(process.env.TRACK_SERVICE_STARTUP_TIMEOUT_MS || "90000", 10),
);
const appLockPath = path.join(process.cwd(), ".vinext", "dev", "lock.json");
const optionalServicesAbortController = new AbortController();

function diagnostic(code, stage, transient, message, details = undefined) {
  return { code, stage, transient, message, ...(details ? { details } : {}) };
}

function diagnosticLine(value) {
  return `[diagnostic] ${JSON.stringify(value)}`;
}

function diagnosticError(value, explanation) {
  return new Error(`${diagnosticLine(value)} ${explanation}`);
}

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
  let lastDiagnostic = diagnostic(
    "SESSION_PROBE_PENDING",
    "session-probe",
    true,
    "La route de session n’a pas encore répondu.",
  );
  let reportedDiagnostic = null;
  const compatible = await waitForService(
    async (remainingMs) => {
      if (!(await appLockStillIdentifies(existing))) {
        lockChanged = true;
        return false;
      }
      const session = await inspectDesktopSession(appPortNumber, remainingMs);
      if (!session.compatible) {
        lastDiagnostic = session.diagnostic;
        const signature = `${lastDiagnostic.code}:${lastDiagnostic.message}`;
        if (reportedDiagnostic !== signature) {
          reportedDiagnostic = signature;
          console.log(diagnosticLine(lastDiagnostic));
        }
        if (!lastDiagnostic.transient) {
          throw diagnosticError(
            lastDiagnostic,
            `Le serveur existant (PID ${existing.pid}) répond avec un contrat incompatible. Aucun processus n’a été arrêté; consulte le journal de cette tâche.`,
          );
        }
        return false;
      }
      if (!(await appLockStillIdentifies(existing))) {
        lockChanged = true;
        return false;
      }
      return true;
    },
    existingAppStartupTimeoutMs,
    () => console.log("[app] le serveur existant est encore en démarrage; nouvel essai de /tools et D1 pendant 10 min max…"),
  );
  if (lockChanged || !(await appLockStillIdentifies(existing))) {
    const changed = diagnostic("APP_INSTANCE_CHANGED", "attach", true, "Le verrou ou le processus serveur a changé pendant la vérification.");
    throw diagnosticError(changed, `[app] PID ${existing.pid}. Aucun processus n’a été arrêté; relance le contrôle pour examiner la nouvelle instance.`);
  }
  if (!compatible) {
    const expired = diagnostic("APP_ATTACH_TIMEOUT", "attach", true, "Le serveur du dépôt n’a pas confirmé le contrat /tools et D1 après 10 minutes.", {
      cause_code: lastDiagnostic.code,
      cause_stage: lastDiagnostic.stage,
      cause: lastDiagnostic.message,
    });
    throw diagnosticError(expired, `[app] PID ${existing.pid}. Aucun processus n’a été arrêté; consulte le journal de cette tâche.`);
  }
  console.log(`[app] session /tools compatible déjà active sur 127.0.0.1:${appPortNumber}; attachement sans redémarrage (PID ${existing.pid})`);
  return true;
}

async function inspectDesktopSession(port, timeoutMs = DESKTOP_SESSION_PROBE_TIMEOUT_MS) {
  const controller = new AbortController();
  let timedOut = false;
  const probeTimeoutMs = desktopSessionProbeTimeoutMs(timeoutMs);
  const timeout = setTimeout(() => {
    timedOut = true;
    controller.abort();
  }, probeTimeoutMs);
  try {
    const response = await fetch(`http://127.0.0.1:${port}/api/desktop/session`, {
      signal: controller.signal,
      cache: "no-store",
    });
    if (!response.ok) {
      const payload = await response.json().catch(() => null);
      return { compatible: false, diagnostic: desktopSessionHttpFailure(response.status, payload) };
    }
    const payload = await response.json().catch(() => null);
    if (isCompatibleDesktopSession(payload)) return { compatible: true, diagnostic: null };
    return { compatible: false, diagnostic: desktopSessionPayloadFailure(payload) };
  } catch (error) {
    if (timedOut) return { compatible: false, diagnostic: diagnostic("SESSION_PROBE_TIMEOUT", "session-probe", true, `Délai de la sonde locale dépassé (${probeTimeoutMs} ms).`) };
    const code = error?.cause?.code;
    if (code === "ECONNREFUSED") return { compatible: false, diagnostic: diagnostic("LOOPBACK_CONNECTION_REFUSED", "session-probe", true, "Connexion loopback refusée; le serveur n’écoute pas encore.") };
    if (code === "ECONNRESET") return { compatible: false, diagnostic: diagnostic("LOOPBACK_CONNECTION_RESET", "session-probe", true, "Connexion loopback interrompue pendant le démarrage.") };
    return { compatible: false, diagnostic: diagnostic("LOOPBACK_CONNECTION_ERROR", "session-probe", true, `Erreur de connexion locale${code ? ` (${code})` : ""}.`) };
  } finally {
    clearTimeout(timeout);
  }
}

function desktopSessionHttpFailure(status, payload) {
  const errorPayload = payload?.error;
  const code = payload?.schema_version === 1 && typeof errorPayload === "object" && errorPayload !== null
    ? errorPayload.code
    : undefined;
  const knownFailures = {
    SESSION_ENVIRONMENT_MISMATCH: ["session-probe", false, "La route Desktop refuse cette instance hors environnement local."],
    SESSION_USER_UNAVAILABLE: ["session-probe", false, "L’utilisateur de la session locale n’a pas pu être confirmé."],
    SESSION_AUTH_CHECK_FAILED: ["session-probe", true, "La vérification de la session utilisateur locale a échoué."],
    D1_NOT_READY: ["d1-check", true, "D1 locale en cours d’initialisation."],
    D1_UNAVAILABLE: ["d1-check", true, "La base D1 locale n’est pas disponible dans cette instance."],
    D1_INITIALIZATION_FAILED: ["d1-check", true, "L’initialisation de la base D1 locale a échoué."],
    D1_PROBE_FAILED: ["d1-check", true, "La vérification de disponibilité de D1 a échoué."],
  };
  const known = Object.hasOwn(knownFailures, code) ? knownFailures[code] : null;
  if (known) {
    return diagnostic(code, known[0], known[1], `${known[2]} (HTTP ${status}).`, { http_status: status });
  }
  if (status === 503 && errorPayload === "La base D1 locale n’a pas confirmé sa disponibilité.") {
    return diagnostic("D1_NOT_READY", "d1-check", true, "D1 locale en cours d’initialisation (HTTP 503).", { http_status: status });
  }
  if (status === 404 && errorPayload === "Session Desktop disponible uniquement en développement local.") {
    return diagnostic("SESSION_ENVIRONMENT_MISMATCH", "session-probe", false, "La route Desktop refuse cette instance hors environnement local (HTTP 404).", { http_status: status });
  }
  return diagnostic("SESSION_HTTP_ERROR", "session-probe", status >= 500, `Route de session indisponible (HTTP ${status}).`, { http_status: status });
}

function desktopSessionPayloadFailure(payload) {
  if (!payload || typeof payload !== "object") return diagnostic("SESSION_RESPONSE_INVALID", "session-probe", false, "Réponse de session vide ou illisible.");
  if (payload.schema_version !== 1 || payload.protocol_version !== 1) return diagnostic("SESSION_PROTOCOL_MISMATCH", "session-probe", false, "Version du protocole de session incompatible.");
  if (payload.service_id !== "track-content-web-dev") return diagnostic("SESSION_SERVICE_MISMATCH", "session-probe", false, "Le service local ne s’identifie pas comme Track Content.");
  if (payload.environment !== "development") return diagnostic("SESSION_ENVIRONMENT_MISMATCH", "session-probe", false, "Le service local n’est pas en environnement développement.");
  if (payload.tools_path !== "/tools") return diagnostic("TOOLS_ROUTE_MISMATCH", "session-probe", false, "La route /tools attendue est absente.");
  if (desktopSessionWorktreeMismatch(payload)) return diagnostic("WORKTREE_SESSION_MISMATCH", "session-probe", false, "Le port local répond avec une session qui n’annonce pas l’identité du worktree courant.");
  if (typeof payload.instance_id !== "string" || !/^[0-9a-f]{8}-[0-9a-f]{4}-[1-8][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/iu.test(payload.instance_id)) return diagnostic("SESSION_INSTANCE_NOT_READY", "session-probe", true, "L’identifiant d’instance n’est pas encore prêt.");
  if (typeof payload.owner_key !== "string" || payload.owner_key.length === 0) return diagnostic("SESSION_OWNER_NOT_READY", "session-probe", true, "Le propriétaire de session n’est pas encore prêt.");
  if (payload.persistence?.kind !== "cloudflare-d1") return diagnostic("D1_STORAGE_MISMATCH", "d1-check", false, "Le stockage local annoncé n’est pas D1.");
  if (payload.persistence?.ready !== true) return diagnostic("D1_NOT_READY", "d1-check", true, "D1 locale non prête.");
  if (payload.persistence?.mode !== "local-development") return diagnostic("D1_MODE_MISMATCH", "d1-check", false, "Le mode de persistance locale est incompatible.");
  return diagnostic("SESSION_CONTRACT_MISMATCH", "session-probe", false, "Le contrat de session est incompatible.");
}

// Un serveur laissé par une session précédente peut dater d'avant le code actuel :
// il répond à /health mais ignore les routes ajoutées depuis (ex. Audacity).
// On exige donc une preuve que l'instance répond avec le code d'aujourd'hui.
async function localServiceIsCurrent(port, route, requiredString) {
  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(), 8000);
  try {
    const response = await fetch(`http://127.0.0.1:${port}${route}`, { signal: AbortSignal.any([controller.signal, optionalServicesAbortController.signal]), cache: "no-store" });
    if (!response.ok) return false;
    const body = await response.text();
    if (!body.includes(requiredString)) return false;
    if (!process.env.TRACK_WORKTREE_ID) return true;
    try {
      return JSON.parse(body)?.worktreeId === worktreeRuntime.id;
    } catch {
      return false;
    }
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
    const response = await fetch(`http://127.0.0.1:${port}${pathname}`, { signal: AbortSignal.any([controller.signal, optionalServicesAbortController.signal]), cache: "no-store" });
    if (!response.ok) return false;
    if (!requireReady) return true;
    const payload = await response.json().catch(() => null);
    return payload?.ready === true && payload?.worktreeId === worktreeRuntime.id;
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

console.log(`[worktree] ${worktreeRuntime.id} · ${worktreeRuntime.isPrimary ? "principal" : "profil .env explicite"} · app ${appPortNumber}, services ${videoPort}/${speechPort}/${projectDossierPort}`);
console.log("[superviseur] contrôle de l’instance /tools et de son propriétaire…");
let appAlreadyAvailable;
try {
  appAlreadyAvailable = await existingAppServerIsCompatible();
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  process.exit(1);
}
const appPortOccupied = !appAlreadyAvailable && await localPortIsOccupied(appPortNumber);
if (appPortOccupied) {
  console.error(diagnosticLine(diagnostic("APP_PORT_OWNERSHIP_UNKNOWN", "app-bind", false, `Le port ${appPortNumber} est occupé par un processus qui n’est pas prouvé comme session /tools compatible de ce dépôt.`)));
  console.error("[app] Aucun processus n’a été arrêté.");
  process.exit(1);
}

async function inspectOptionalServices() {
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
    console.error(diagnosticLine(diagnostic("SPEECH_SERVICE_STALE", "service-preflight", false, `Le port ${speechPort} est occupé par une instance qui ne répond pas avec le contrat courant.`)));
    console.error(`[speech-remove] le port ${speechPort} est occupé par une instance obsolète du serveur local (elle ne répond pas avec le code actuel). Arrête ce processus puis relance : « netstat -ano | findstr :${speechPort} » puis « taskkill /PID <pid> ».`);
    process.exit(1);
  }
  if (!desktopManaged && projectDossierPortOccupied) {
    console.error(diagnosticLine(diagnostic("PROJECT_DOSSIER_PORT_OWNERSHIP_UNKNOWN", "service-preflight", false, `Le port ${projectDossierPort} est occupé par un service non reconnu.`)));
    console.error(`[project-dossiers] le port ${projectDossierPort} est occupé par un service non reconnu; aucun processus n’a été arrêté.`);
    process.exit(1);
  }
  return { speechCurrent, rendererAlreadyAvailable, speechAlreadyAvailable, projectDossierAlreadyAvailable, rendererPortOccupied, speechPortOccupied, projectDossierPortOccupied };
}

const serviceEnv = {
  ...process.env,
  TRACK_APP_PORT: appPort,
  TRACK_VIDEO_PORT: String(videoPort),
  TRACK_SPEECH_PORT: String(speechPort),
  PROJECT_DOSSIER_PORT: String(projectDossierPort),
  VITE_TRACK_SPEECH_PORT: String(speechPort),
  VITE_TRACK_APP_PORT: String(appPortNumber),
  TRACK_TTS_SERVER_URL: `http://127.0.0.1:${speechPort}`,
  TRACK_APP_URL: `http://127.0.0.1:${appPortNumber}`,
  TRACK_WORKTREE_ID: worktreeRuntime.id,
  TRACK_CONTENT_DESKTOP_DATA_DIR: worktreeRuntime.desktopDataDir,
  TRACK_RESOURCE_SCHEDULER_DIR: worktreeRuntime.schedulerDir,
  TRACK_AGENT_SCRIPT_RUNS_DIR: path.join(worktreeRuntime.desktopDataDir, "agent-script-runs"),
  TRACK_ALLOWED_ORIGINS: `http://localhost:${appPort},http://127.0.0.1:${appPort}`,
};
let renderer = null;
let speech = null;
let projectDossiers = null;

async function startOptionalServices({ speechCurrent, rendererAlreadyAvailable, speechAlreadyAvailable, projectDossierAlreadyAvailable, rendererPortOccupied, speechPortOccupied, projectDossierPortOccupied }) {
  renderer = rendererAlreadyAvailable
    ? null
    : rendererPortOccupied
      ? null
      : spawn(process.execPath, ["tools/video-render-server.mjs"], { stdio: ["ignore", "inherit", "inherit"], windowsHide: true, env: serviceEnv });
  watchRequiredProcess(renderer, "video-render", !desktopManaged);
  speech = speechAlreadyAvailable
    ? null
    : speechPortOccupied
      ? null
      : spawn(process.execPath, ["tools/speech-removal-server.mjs"], { stdio: ["ignore", "inherit", "inherit"], windowsHide: true, env: serviceEnv });
  watchRequiredProcess(speech, "speech-remove", !desktopManaged);
  projectDossiers = projectDossierAlreadyAvailable
    ? null
    : spawn(process.execPath, ["tools/project-dossier-server.mjs"], { stdio: ["ignore", "inherit", "inherit"], windowsHide: true, env: serviceEnv });
  watchRequiredProcess(projectDossiers, "project-dossiers", !desktopManaged);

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
}

function launchApp() {
  if (appAlreadyAvailable) return null;
  console.log(`[app] lancement du serveur web sur 127.0.0.1:${appPortNumber}…`);
  // Keep the server inside the Desktop-managed Terminal process tree. Calling
  // pnpm.cmd through cmd.exe on Windows left a console child waiting forever.
  // Vinext names this option `--hostname`; `--host` is silently ignored.
  return spawn(process.execPath, [
    "--env-file-if-exists=.env",
    "tools/dev-app.mjs",
    "--hostname",
    "127.0.0.1",
    "--port",
    String(appPortNumber),
    "--strictPort",
  ], { stdio: ["ignore", "inherit", "inherit"], windowsHide: true, env: serviceEnv });
}

let app = null;
let shuttingDown = false;
const maxAppRestarts = 1;
let appRestartCount = 0;
let appRestarting = false;

async function restartOwnedApp(reason) {
  if (!desktopManaged) {
    console.error("[app] relance refusée hors du Terminal Desktop géré.");
    return false;
  }
  if (appAlreadyAvailable) {
    console.error(diagnosticLine(diagnostic(
      "APP_RESTART_NOT_OWNED",
      "app-restart",
      false,
      "Le serveur /tools existant n’appartient pas à ce Terminal; aucune relance ne peut être demandée sans risquer d’arrêter un autre processus.",
    )));
    console.error("[app] fermeture du superviseur de cette tâche; le serveur attaché reste intact et aucune nouvelle sonde ne sera relancée.");
    void shutdown(1);
    return false;
  }
  if (appRestarting) {
    console.log("[app] une relance possédée est déjà en cours.");
    return false;
  }
  if (appRestartCount >= maxAppRestarts) {
    console.error(`[app] limite de ${maxAppRestarts} relances automatiques atteinte; arrêt de la tâche sans toucher à un autre processus.`);
    return false;
  }
  appRestarting = true;
  const restartNumber = appRestartCount + 1;
  const previous = app;
  app = null;
  console.error(`[app] ${reason}; arrêt de la chaîne lancée par cette session, puis relance ${restartNumber}/${maxAppRestarts}…`);
  if (previous && !(await terminateOwnedProcessTree(previous))) {
    console.error(diagnosticLine(diagnostic("APP_STOP_UNCONFIRMED", "app-restart", false, "L’arrêt complet de la chaîne possédée n’a pas été confirmé.")));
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
  appRestartCount = restartNumber;
  app = launchApp();
  watchAppProcess(app);
  appRestarting = false;
  if (!app) {
    console.error(diagnosticLine(diagnostic("APP_RESTART_LAUNCH_FAILED", "app-restart", false, "Aucun processus serveur possédé n’a pu être relancé.")));
    console.error("[app] aucun processus possédé à relancer.");
    return false;
  }
  console.log(`[app] relance ${restartNumber}/${maxAppRestarts} démarrée; attente de la route /api/desktop/session et de D1…`);
  return true;
}

function watchAppProcess(child) {
  if (!child) return;
  child.once("error", (error) => {
    console.error(diagnosticLine(diagnostic("APP_LAUNCH_FAILED", "app-launch", true, `Échec du lancement du serveur web : ${error.message}`)));
    console.error(`[app] erreur de lancement : ${error.message}`);
  });
  child.once("close", (code, signal) => {
    if (shuttingDown || appRestarting || child !== app) return;
    const result = signal || code || "inconnu";
    if (desktopManaged && appRestartCount < maxAppRestarts) {
      console.error(diagnosticLine(diagnostic("APP_PROCESS_EXITED", "app-runtime", true, `Le serveur lancé par cette session s’est arrêté (${result}); une relance reste disponible.`)));
      void restartOwnedApp(`le serveur lancé par cette session s’est arrêté (${result})`);
      return;
    }
    console.error(diagnosticLine(diagnostic("APP_RESTARTS_EXHAUSTED", "app-runtime", false, `Le serveur s’est arrêté (${result}) après épuisement des relances autorisées.`, { restart_count: appRestartCount })));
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
  optionalServicesAbortController.abort();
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
if (desktopManaged) {
  const control = createInterface({ input: process.stdin, crlfDelay: Infinity });
  control.once("close", () => {
    if (shuttingDown) return;
    console.error("[superviseur] le Terminal propriétaire est fermé; arrêt des processus de cette session…");
    void shutdown(0);
  });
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
void startDevelopmentRuntime({
  desktopManaged,
  startApp: () => {
    app = launchApp();
    watchAppProcess(app);
  },
  inspectServices: inspectOptionalServices,
  startServices: startOptionalServices,
  isStopping: () => shuttingDown,
  onOptionalError: (error) => {
    console.error(diagnosticLine(diagnostic("OPTIONAL_SERVICE_STARTUP_FAILED", "service-preflight", true, "Le démarrage des services facultatifs a échoué; le serveur web reste disponible.")));
    console.error(error instanceof Error ? error.message : String(error));
  },
}).catch((error) => {
  console.error(error instanceof Error ? error.message : String(error));
  void shutdown(1);
});
