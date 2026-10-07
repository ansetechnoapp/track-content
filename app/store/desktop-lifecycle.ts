import type { LocalPersistenceRecord } from "./local-persistence-slice.ts";

const RECOGNIZED_TOOL_RUN_STATUSES = new Set(["queued", "running", "completed", "failed", "cancelled", "interrupted"]);

export interface DesktopLifecycleToolsGateInput {
  workspaceOwnerMatches?: boolean;
  toolsHydrated: boolean;
  toolsPersistence: LocalPersistenceRecord | null;
  activeRunCount: number;
  toolRunStatuses: readonly string[];
}

export interface DesktopLifecycleToolsBlock {
  pendingCount: number;
  notice: string;
}

/** Fail closed until the persisted tools state is known and contains no active work. */
export function desktopLifecycleToolsBlock(
  input: DesktopLifecycleToolsGateInput,
): DesktopLifecycleToolsBlock | null {
  const { toolsHydrated, toolsPersistence, activeRunCount } = input;

  if (input.workspaceOwnerMatches === false) {
    return {
      pendingCount: Math.max(1, activeRunCount),
      notice: "L’identité du workspace ne correspond pas à la session /tools. Aucune sauvegarde n’a été lancée; attends la vérification du propriétaire puis réessaie.",
    };
  }

  if (toolsPersistence?.operation === "read" && toolsPersistence.status === "failed") {
    return {
      pendingCount: Math.max(1, activeRunCount),
      notice: `La lecture de l’état outils a échoué; la sauvegarde ne peut pas être confirmée. ${toolsPersistence.error || "Réessaie après avoir rechargé /tools."}`,
    };
  }

  if (toolsPersistence?.status === "failed") {
    const operation = toolsPersistence.operation === "write" ? "écriture" : "suppression";
    return {
      pendingCount: Math.max(1, activeRunCount),
      notice: `L’${operation} de l’état outils local a échoué; la sauvegarde ne peut pas être confirmée. ${toolsPersistence.error || "Réessaie après avoir vérifié le stockage local."}`,
    };
  }

  if (toolsPersistence?.status === "pending") {
    if (toolsPersistence.operation === "read") {
      return {
        pendingCount: Math.max(1, activeRunCount),
        notice: "Le chargement de l’état outils est en cours. /tools reste ouverte; réessaie après la fin du chargement.",
      };
    }
    const operation = toolsPersistence.operation === "write" ? "écriture" : "suppression";
    return {
      pendingCount: Math.max(1, activeRunCount),
      notice: `L’${operation} de l’état outils local est encore en cours. /tools reste ouverte; réessaie après sa confirmation.`,
    };
  }

  if (!toolsHydrated) {
    return {
      pendingCount: Math.max(1, activeRunCount),
      notice: "L’état outils n’est pas encore fiable. /tools reste ouverte; attends la fin du chargement puis réessaie.",
    };
  }

  const unrecognizedRunCount = input.toolRunStatuses.filter((status) => !RECOGNIZED_TOOL_RUN_STATUSES.has(status)).length;
  if (unrecognizedRunCount > 0) {
    return {
      pendingCount: unrecognizedRunCount,
      notice: `L’état de ${unrecognizedRunCount} opération(s) outil n’est pas reconnu. /tools reste ouverte; vérifie la file avant de changer d’interface.`,
    };
  }

  if (activeRunCount > 0) {
    return {
      pendingCount: activeRunCount,
      notice: `${activeRunCount} opération(s) outil sont encore en cours. Laisse-les finir avant de changer d’interface, fermer ou recharger.`,
    };
  }

  return null;
}
