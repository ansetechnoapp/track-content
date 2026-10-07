"use client";

import { useEffect, useRef, useState } from "react";
import type { ContentProductionProject } from "../../domain/content-production";
import type { ThoughtTree } from "../../domain/thought-tree";
import type { ToolRun } from "../../domain/tools-workspace";
import type { LocalPersistenceRecord } from "../../store/local-persistence-slice";
import { flushIdeaDrafts as flushIdeaDraftsThunk } from "../../store/idea-drafts-thunks";
import { desktopLifecycleToolsBlock } from "../../store/desktop-lifecycle";
import { selectLocalPersistenceRecord } from "../../store/local-persistence-slice";
import { selectToolsHydrated, selectToolsRuns, toolsStorageKey } from "../../store/tools-slice";
import { flushWorkspaceDocument, readWorkspaceSnapshot as readWorkspaceSnapshotThunk } from "../../store/workspace-thunks";
import { useAppDispatch, useAppStore } from "../../store/hooks";
import {
  createToolsDesktopLifecycleHandler,
  subscribeToolsDesktopLifecycle,
  type DesktopLifecycleBridge,
} from "./tools-desktop-lifecycle";

type UseToolsDesktopLifecycleOptions = {
  enabled: boolean;
  ownerKey: string;
  projects: readonly ContentProductionProject[];
  trees: readonly ThoughtTree[];
  toolRuns: readonly ToolRun[];
  toolsHydrated: boolean;
  toolsPersistence: LocalPersistenceRecord | null | undefined;
};

export function useToolsDesktopLifecycle({
  enabled,
  ownerKey,
  projects,
  trees,
  toolRuns,
  toolsHydrated,
  toolsPersistence,
}: UseToolsDesktopLifecycleOptions) {
  const dispatch = useAppDispatch();
  const appStore = useAppStore();
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState("");
  const savedReleaseTimeout = useRef<unknown>(undefined);

  useEffect(() => {
    if (!enabled) return;
    const handleLifecycle = createToolsDesktopLifecycleHandler({
      projects,
      trees,
      toolRuns,
      toolsHydrated,
      toolsPersistence,
      flushProjectDocument: async (kind, id) => {
        await dispatch(flushWorkspaceDocument({ kind, id })).unwrap();
      },
      flushIdeaDrafts: () => dispatch(flushIdeaDraftsThunk()).unwrap(),
      readWorkspaceSnapshot: () => dispatch(readWorkspaceSnapshotThunk()).unwrap(),
      getBridge: () => (window as Window & { ipc?: DesktopLifecycleBridge }).ipc,
      getLatestToolsBlock: () => {
        const latestState = appStore.getState();
        const ownsToolsState = Boolean(ownerKey) && latestState.tools.ownerKey === ownerKey;
        const ownsWorkspace = Boolean(ownerKey) && latestState.workspace.owner === ownerKey;
        const latestRuns = ownsToolsState && ownsWorkspace ? selectToolsRuns(latestState) : [];
        const activeRuns = latestRuns.filter((run) => run.status === "queued" || run.status === "running");
        const storageKey = ownsToolsState ? toolsStorageKey(ownerKey) : null;
        return desktopLifecycleToolsBlock({
          workspaceOwnerMatches: ownsWorkspace,
          toolsHydrated: ownsToolsState && ownsWorkspace && selectToolsHydrated(latestState),
          toolsPersistence: storageKey ? selectLocalPersistenceRecord(latestState, storageKey) : null,
          activeRunCount: activeRuns.length,
          toolRunStatuses: latestRuns.map((run) => run.status),
        });
      },
      setBusy,
      setNotice,
      savedReleaseTimeout,
      scheduleTimeout: (callback, delayMs) => window.setTimeout(callback, delayMs),
      clearScheduledTimeout: (handle) => window.clearTimeout(handle as number),
    });
    const listener: EventListener = (event) => { void handleLifecycle(event); };
    return subscribeToolsDesktopLifecycle(window, listener);
  }, [appStore, dispatch, enabled, ownerKey, projects, toolRuns, toolsHydrated, toolsPersistence, trees]);

  return { busy, notice };
}
