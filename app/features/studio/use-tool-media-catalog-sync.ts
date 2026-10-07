import { useEffect, useState } from "react";
import type { ContentProductionProject } from "../../domain/content-production";
import type { MediaAsset } from "../../domain/tools-workspace";
import { useAppDispatch } from "../../store/hooks";
import { syncToolMediaCatalog } from "../../store/workspace-thunks";

type ToolCatalogSyncFailure = {
  projectId: string;
  error: string;
};

type Options = {
  activeProject: ContentProductionProject | undefined;
  assets: MediaAsset[];
  workspaceHydrated: boolean;
  toolsHydrated: boolean;
};

export function useToolMediaCatalogSync({
  activeProject,
  assets,
  workspaceHydrated,
  toolsHydrated,
}: Options) {
  const dispatch = useAppDispatch();
  const [failure, setFailure] = useState<ToolCatalogSyncFailure | null>(null);
  const [retryCount, setRetryCount] = useState(0);

  useEffect(() => {
    if (!workspaceHydrated || !toolsHydrated || !activeProject) return;
    let cancelled = false;
    void dispatch(
      syncToolMediaCatalog({
        projectId: activeProject.projectId,
        assets,
        updatedAt: new Date().toISOString(),
      }),
    )
      .unwrap()
      .then(() => {
        if (!cancelled) setFailure(null);
      })
      .catch((error: unknown) => {
        if (cancelled) return;
        setFailure({
          projectId: activeProject.projectId,
          error:
            error instanceof Error
              ? error.message
              : "Le catalogue local des outils n’a pas pu être synchronisé.",
        });
      });
    return () => {
      cancelled = true;
    };
  }, [
    activeProject,
    assets,
    dispatch,
    retryCount,
    toolsHydrated,
    workspaceHydrated,
  ]);

  return {
    failure,
    retry: () => setRetryCount((count) => count + 1),
  };
}
