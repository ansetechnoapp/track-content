import type { ContentProductionProject } from "../../domain/content-production";
import type { ThoughtTree } from "../../domain/thought-tree";
import type { ToolRun } from "../../domain/tools-workspace";
import type { LocalPersistenceRecord } from "../../store/local-persistence-slice";
import { desktopLifecycleToolsBlock } from "../../store/desktop-lifecycle.ts";

export const TOOLS_DESKTOP_LIFECYCLE_EVENT = "track-content:desktop-lifecycle";

type DesktopLifecycleOperation = "close" | "reload" | "surface-change";
type DesktopLifecycleStatus = "saved" | "cached" | "failed";

type DesktopLifecycleRequest = {
  schema_version: 1;
  session_id: string;
  request_id: string;
  operation: DesktopLifecycleOperation;
};

export type DesktopLifecycleBridge = {
  postMessage: (message: string) => void;
};

type DesktopLifecycleHandlerOptions = {
  projects: readonly ContentProductionProject[];
  trees: readonly ThoughtTree[];
  toolRuns: readonly ToolRun[];
  toolsHydrated: boolean;
  toolsPersistence: LocalPersistenceRecord | null | undefined;
  flushProjectDocument: (kind: "project" | "idea", id: string) => Promise<unknown>;
  flushIdeaDrafts: () => Promise<LifecycleSyncState>;
  readWorkspaceSnapshot: () => Promise<LifecycleSyncState>;
  getBridge: () => DesktopLifecycleBridge | undefined;
  getLatestToolsBlock: () => ReturnType<typeof desktopLifecycleToolsBlock>;
  setBusy: (busy: boolean) => void;
  setNotice: (notice: string) => void;
  savedReleaseTimeout: { current: unknown | undefined };
  scheduleTimeout: (callback: () => void, delayMs: number) => unknown;
  clearScheduledTimeout: (handle: unknown) => void;
  timeoutMs?: number;
};

type LifecycleSyncState = {
  pending: number;
  conflicts: Record<string, unknown>;
  cacheError?: unknown;
  cacheRepairing?: unknown;
  phase: string;
};

const DESKTOP_UUID_PATTERN = /^[0-9a-f]{8}-[0-9a-f]{4}-[1-8][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;

function parseDesktopLifecycleRequest(event: Event): DesktopLifecycleRequest | null {
  const detail = (event as CustomEvent<unknown>).detail;
  if (!detail || typeof detail !== "object") return null;
  const value = detail as Record<string, unknown>;
  const operation = value.operation;
  if (value.schema_version !== 1
    || typeof value.session_id !== "string"
    || !DESKTOP_UUID_PATTERN.test(value.session_id)
    || typeof value.request_id !== "string"
    || !DESKTOP_UUID_PATTERN.test(value.request_id)
    || (operation !== "close" && operation !== "reload" && operation !== "surface-change")) return null;
  return {
    schema_version: 1,
    session_id: value.session_id,
    request_id: value.request_id,
    operation,
  };
}

/** Runs the versioned save-before-lifecycle protocol for one native request. */
export function createToolsDesktopLifecycleHandler(options: DesktopLifecycleHandlerOptions) {
  return async function handleToolsDesktopLifecycle(event: Event): Promise<void> {
    const request = parseDesktopLifecycleRequest(event);
    if (!request) return;

    const bridge = options.getBridge();
    if (!bridge) return;

    if (options.savedReleaseTimeout.current !== undefined) {
      options.clearScheduledTimeout(options.savedReleaseTimeout.current);
      options.savedReleaseTimeout.current = undefined;
      options.setBusy(false);
    }

    const postResult = (status: DesktopLifecycleStatus, pendingCount: number) => {
      try {
        bridge.postMessage(JSON.stringify({
          schema_version: request.schema_version,
          session_id: request.session_id,
          request_id: request.request_id,
          operation: request.operation,
          status,
          pending_count: Math.max(0, Math.min(1_000_000, Math.trunc(pendingCount))),
        }));
        return true;
      } catch (error) {
        options.setBusy(false);
        options.setNotice(`Le logiciel n’a pas reçu la confirmation de sauvegarde : ${error instanceof Error ? error.message : String(error)}`);
        return false;
      }
    };

    const activeRuns = options.toolRuns.filter((run) => run.status === "queued" || run.status === "running");
    const lifecycleBlock = desktopLifecycleToolsBlock({
      toolsHydrated: options.toolsHydrated,
      toolsPersistence: options.toolsPersistence ?? null,
      activeRunCount: activeRuns.length,
      toolRunStatuses: options.toolRuns.map((run) => run.status),
    });
    const latestLifecycleBlock = options.getLatestToolsBlock();
    const preflightBlock = latestLifecycleBlock ?? lifecycleBlock;
    if (preflightBlock) {
      options.setNotice(preflightBlock.notice);
      postResult("failed", preflightBlock.pendingCount);
      options.scheduleTimeout(() => options.setNotice(""), 10_000);
      return;
    }

    options.setBusy(true);
    options.setNotice("Synchronisation du travail web avant l’action du logiciel de bureau…");
    let responseSent = false;
    const flushDeadline = options.scheduleTimeout(() => {
      if (responseSent) return;
      responseSent = true;
      try {
        postResult("failed", 1);
      } finally {
        options.setBusy(false);
        options.setNotice("La vérification de sauvegarde dépasse le délai prévu. La page reste disponible; vérifie l’état de synchronisation puis réessaie.");
      }
    }, options.timeoutMs ?? 22_000);
    const respond = (status: DesktopLifecycleStatus, pendingCount: number) => {
      if (responseSent) return false;
      responseSent = true;
      options.clearScheduledTimeout(flushDeadline);
      return postResult(status, pendingCount);
    };
    const describeError = (error: unknown) => error instanceof Error ? error.message : String(error);

    let flushFailed = false;
    const failures: string[] = [];
    try {
      for (const project of options.projects) {
        try {
          await options.flushProjectDocument("project", project.projectId);
        } catch (error) {
          flushFailed = true;
          failures.push(`projet ${project.projectId}: ${describeError(error)}`);
        }
      }
      for (const tree of options.trees) {
        try {
          await options.flushProjectDocument("idea", tree.ideaId);
        } catch (error) {
          flushFailed = true;
          failures.push(`arbre ${tree.ideaId}: ${describeError(error)}`);
        }
      }

      let ideaState: LifecycleSyncState | undefined;
      try {
        ideaState = await options.flushIdeaDrafts();
      } catch (error) {
        flushFailed = true;
        failures.push(`brouillons d’idées: ${describeError(error)}`);
      }

      let workspaceState: LifecycleSyncState | undefined;
      try {
        workspaceState = await options.readWorkspaceSnapshot();
      } catch (error) {
        flushFailed = true;
        failures.push(`état des projets: ${describeError(error)}`);
      }
      if (responseSent) return;
      if (!workspaceState || !ideaState) {
        respond("failed", 1);
        options.setBusy(false);
        options.setNotice(`Impossible de confirmer l’état des sauvegardes. ${failures.slice(0, 2).join(" · ") || "La page reste ouverte."}`);
        return;
      }
      const workspacePending = workspaceState.pending + Object.keys(workspaceState.conflicts).length;
      const ideaPending = ideaState.pending + Object.keys(ideaState.conflicts).length;
      const pendingCount = workspacePending + ideaPending;
      const cacheFailure = Boolean(workspaceState.cacheError || workspaceState.cacheRepairing
        || ideaState.cacheError || ideaState.cacheRepairing);
      if (cacheFailure) {
        respond("failed", Math.max(1, pendingCount));
        options.setBusy(false);
        options.setNotice("Une copie locale de récupération n’a pas pu être confirmée. Consulte l’état de sauvegarde et conserve les documents avant de réessayer.");
        return;
      }
      if (flushFailed) {
        respond("failed", Math.max(1, pendingCount));
        options.setBusy(false);
        options.setNotice(`La sauvegarde n’a pas été confirmée. ${failures.slice(0, 2).join(" · ") || "Réessaie depuis /tools."}`);
        return;
      }
      const d1Confirmed = pendingCount === 0
        && workspaceState.phase === "synced"
        && ideaState.phase === "synced";
      if (!d1Confirmed) {
        respond("cached", pendingCount);
        options.setBusy(false);
        const offline = workspaceState.phase === "offline" || ideaState.phase === "offline";
        options.setNotice(offline
          ? "Le stockage D1 est hors ligne. Le logiciel garde /tools ouverte; rétablis la connexion et synchronise avant de changer d’interface."
          : pendingCount > 0
            ? `${pendingCount} élément(s) restent en attente ou en conflit. D1 n’a pas confirmé toutes les sauvegardes; /tools reste ouverte.`
            : `La synchronisation est encore en état ${workspaceState.phase}/${ideaState.phase}. D1 n’a pas confirmé toutes les sauvegardes; /tools reste ouverte.`);
        return;
      }

      const latestToolsBlock = options.getLatestToolsBlock();
      if (latestToolsBlock) {
        respond("failed", latestToolsBlock.pendingCount);
        options.setBusy(false);
        options.setNotice(latestToolsBlock.notice);
        return;
      }

      options.setNotice("Les documents sont synchronisés dans D1.");
      if (respond("saved", 0)) {
        const releaseTimeout = options.scheduleTimeout(() => {
          if (options.savedReleaseTimeout.current !== releaseTimeout) return;
          options.savedReleaseTimeout.current = undefined;
          options.setBusy(false);
        }, 8_000);
        options.savedReleaseTimeout.current = releaseTimeout;
      }
    } catch (error) {
      if (responseSent) return;
      respond("failed", 1);
      options.setBusy(false);
      options.setNotice(`Le contrôle de sauvegarde a échoué; la page reste disponible. ${describeError(error)}`);
    }
  };
}

export function subscribeToolsDesktopLifecycle(target: EventTarget, listener: EventListener): () => void {
  target.addEventListener(TOOLS_DESKTOP_LIFECYCLE_EVENT, listener);
  return () => target.removeEventListener(TOOLS_DESKTOP_LIFECYCLE_EVENT, listener);
}
