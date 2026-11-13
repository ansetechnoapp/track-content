import { spawn } from "node:child_process";
import { mkdir, open, readFile, rm, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { isCompatibleDesktopSession } from "./desktop-session-protocol.mjs";
import { localAppUrl, localServiceUrl } from "./local-service-urls.mjs";
import { desktopDataRoot, desktopNodeExecutable } from "./desktop-data-root.mjs";

const ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const LOCK = path.join(ROOT, "work", "project-services-start.lock");

export async function projectServicesReady() {
  try {
    const [session, capcutApi, dossiers] = await Promise.all([
      fetch(localAppUrl("/api/desktop/session"), { signal: AbortSignal.timeout(5000) }).then(r => r.json()),
      fetch(localServiceUrl("speech", "/health/liveness"), { signal: AbortSignal.timeout(5000) }).then(r => r.json()),
      fetch(localServiceUrl("dossier", "/health"), { signal: AbortSignal.timeout(5000) }).then(r => r.json()),
    ]);
    return isCompatibleDesktopSession(session)
      && capcutApi.service === "speech-removal"
      && capcutApi.processReady === true
      && capcutApi.capabilities?.includes("capcut.project-inventory.v1")
      && capcutApi.worktreeId === process.env.TRACK_WORKTREE_ID
      && dossiers.worktreeId === process.env.TRACK_WORKTREE_ID
      && dossiers.service === "project-dossier-v1" && dossiers.capabilities?.includes("registry.create.v1");
  } catch { return false; }
}

export function projectServicesAutoStartAllowed(env = process.env) {
  return env.TRACK_CONTENT_PROJECT_SERVICES_NO_START !== "1";
}

/** Attach or start the existing supervised local stack. Never stop a foreign listener. */
export async function ensureProjectServices() {
  if (await projectServicesReady()) return;
  if (!projectServicesAutoStartAllowed()) {
    throw new Error("Les services projet requis ne sont pas déjà prêts; leur démarrage automatique est interdit dans ce contexte.");
  }
  await mkdir(path.dirname(LOCK), { recursive: true });
  let owner = false;
  try {
    try {
      await mkdir(LOCK);
      owner = true;
      await writeFile(path.join(LOCK, "owner.json"), JSON.stringify({ pid: process.pid, at: Date.now() }));
    } catch (error) {
      if (error.code !== "EEXIST") throw error;
      const previous = await readFile(path.join(LOCK, "owner.json"), "utf8").then(JSON.parse).catch(() => null);
      if (previous?.pid && Date.now() - previous.at > 5000) {
        let dead = false;
        try { process.kill(previous.pid, 0); } catch (error) { dead = error.code === "ESRCH"; }
        if (dead) {
          await rm(LOCK, { recursive: true });
          return ensureProjectServices();
        }
      }
    }
    let child;
    let logPath;
    if (owner) {
      const logs = path.join(desktopDataRoot(), "logs");
      await mkdir(logs, { recursive: true });
      logPath = path.join(logs, `project-services-${Date.now()}.log`);
      const log = await open(logPath, "a");
      const env = { ...process.env, TRACK_CONTENT_DESKTOP_DATA_DIR: desktopDataRoot() };
      for (const key of ["TRACK_CONTENT_RESOURCE_LEASE", "TRACK_AGENT_SCRIPT_RUN_ID", "TRACK_AGENT_CANCEL_FILE"]) delete env[key];
      try {
        child = spawn(desktopNodeExecutable(), [path.join(ROOT, "tools/dev-local.mjs"), "--desktop-managed"], {
          cwd: ROOT, env, detached: true, windowsHide: true, stdio: ["ignore", log.fd, log.fd],
        });
        await new Promise((resolve, reject) => { child.once("spawn", resolve); child.once("error", reject); });
        child.unref();
      } finally { await log.close(); }
    }
    const deadline = Date.now() + 300_000;
    while (Date.now() < deadline) {
      if (await projectServicesReady()) return;
      if (child && child.exitCode !== null) break;
      await new Promise(resolve => setTimeout(resolve, 1000));
    }
    throw new Error(`Services projets non vérifiés après leur démarrage supervisé.${logPath ? ` Journal : ${logPath}` : " Un autre démarrage est en cours."}`);
  } finally {
    if (owner) await rm(LOCK, { recursive: true, force: true });
  }
}
