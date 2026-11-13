import { isCompatibleDesktopSession } from "./desktop-session-protocol.mjs";
import { localAppUrl, localServiceUrl } from "./local-service-urls.mjs";

export async function projectServicesReady() {
  if (!process.env.TRACK_WORKTREE_ID) return false;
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

/** Attach to the stack owned by the native Desktop's managed Terminal session. */
export async function ensureProjectServices() {
  if (await projectServicesReady()) return;
  throw new Error("Les services projet requis ne sont pas prêts. Ouvre /tools dans Track Content Desktop et laisse le Terminal intégré démarrer et superviser les services, puis réessaie.");
}
