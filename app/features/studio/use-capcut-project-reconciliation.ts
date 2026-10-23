import { useEffect, useRef, useState } from "react";
import {
  linkedCapCutDraftIds,
  type ContentProductionProject,
} from "../../domain/content-production";
import {
  studioHref,
  toolsHref,
  type StudioRoute,
  type StudioWorkspace,
} from "./studio-session";
import { routeChanged } from "../../store/studio-slice";
import { useAppDispatch } from "../../store/hooks";
import {
  archiveCapcutDraftIfStillMissing,
  flushWorkspaceDocument,
} from "../../store/workspace-thunks";
import type { CapCutInventory } from "../../store/api";

type Options = {
  inventory: CapCutInventory | undefined;
  inventoryError: boolean;
  workspaceHydrated: boolean;
  projects: ContentProductionProject[];
  route: StudioRoute;
  toolsDashboard: boolean;
  workspace: StudioWorkspace;
  projectSelectionControlled?: boolean;
};

function capcutLinkIsNewerThanInventory(
  project: ContentProductionProject,
  draftId: string,
  checkedAt: string,
): boolean {
  const inventoryTime = Date.parse(checkedAt);
  if (!Number.isFinite(inventoryTime)) return false;
  const linkTime =
    project.capcutDrafts.find((draft) => draft.draftId === draftId)?.linkedAt ||
    (project.comparison?.capcutDraftId === draftId
      ? project.comparison.capcutCreatedAt
      : "");
  const createdTime = Date.parse(linkTime || "");
  return Number.isFinite(createdTime) && createdTime > inventoryTime;
}

export function useCapcutProjectReconciliation({
  inventory,
  inventoryError,
  workspaceHydrated,
  projects,
  route,
  toolsDashboard,
  workspace,
  projectSelectionControlled = false,
}: Options) {
  const dispatch = useAppDispatch();
  const deletionInFlightRef = useRef(new Set<string>());
  const [notice, setNotice] = useState("");

  useEffect(() => {
    if (
      !workspaceHydrated ||
      !inventory?.inventoryReady ||
      inventoryError ||
      (!inventory.projects.length &&
        !projects.some((project) => linkedCapCutDraftIds(project).length))
    ) {
      return;
    }
    const availableDraftIds = new Set(
      inventory.projects.map((project) => project.draftId),
    );
    const candidates = projects.filter((project) => {
      if (projectSelectionControlled && (!route.projectId || project.projectId !== route.projectId)) return false;
      if (project.archivedAt) return false;
      const linkedIds = linkedCapCutDraftIds(project);
      return linkedIds.some(
        (draftId) =>
          !availableDraftIds.has(draftId) &&
          !capcutLinkIsNewerThanInventory(
            project,
            draftId,
            inventory.checkedAt,
          ),
      );
    });
    if (!candidates.length) return;
    const candidateIds = new Set(
      candidates.map((project) => project.projectId),
    );
    let cancelled = false;
    const reconcileDeletedCapCutProjects = async () => {
      const archivedTitles: string[] = [];
      for (const project of candidates) {
        if (cancelled || deletionInFlightRef.current.has(project.projectId)) {
          continue;
        }
        const missingDraftId = linkedCapCutDraftIds(project).find(
          (draftId) =>
            !availableDraftIds.has(draftId) &&
            !capcutLinkIsNewerThanInventory(
              project,
              draftId,
              inventory.checkedAt,
            ),
        );
        if (!missingDraftId) continue;
        deletionInFlightRef.current.add(project.projectId);
        try {
          const archived = await dispatch(
            archiveCapcutDraftIfStillMissing({
              projectId: project.projectId,
              draftId: missingDraftId,
              availableDraftIds: [...availableDraftIds],
              inventoryCheckedAt: inventory.checkedAt,
              archivedAt: new Date().toISOString(),
            }),
          ).unwrap();
          if (!archived) continue;
          await dispatch(
            flushWorkspaceDocument({
              kind: "project",
              id: project.projectId,
            }),
          ).unwrap();
          if (cancelled) continue;
          archivedTitles.push(project.title);
          if (!projectSelectionControlled && route.projectId === project.projectId) {
            const replacement = projects.find(
              (item) => !item.archivedAt && !candidateIds.has(item.projectId),
            );
            const nextRoute = {
              ...route,
              projectId: replacement?.projectId || "",
              ideaId: replacement?.origin?.ideaId || "",
              capcutDraftId: "",
              capcutMediaId: "",
            };
            dispatch(routeChanged(nextRoute));
            window.history.replaceState(
              null,
              "",
              workspace === "tools"
                ? toolsHref(nextRoute, toolsDashboard)
                : studioHref(nextRoute),
            );
          }
        } catch {
          // The next inventory refresh retries if the authoritative save failed.
        } finally {
          deletionInFlightRef.current.delete(project.projectId);
        }
      }
      if (!cancelled && archivedTitles.length) {
        setNotice(
          archivedTitles.length === 1
            ? `« ${archivedTitles[0]} » a été archivé après sa suppression dans CapCut.`
            : `${archivedTitles.length} projets ont été archivés après leur suppression dans CapCut.`,
        );
        window.setTimeout(() => setNotice(""), 7000);
      }
    };
    void reconcileDeletedCapCutProjects();
    return () => {
      cancelled = true;
    };
  }, [
    dispatch,
    inventory,
    inventoryError,
    projects,
    route,
    toolsDashboard,
    workspace,
    workspaceHydrated,
    projectSelectionControlled,
  ]);

  return { notice };
}
