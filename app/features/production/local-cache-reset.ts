/**
 * Clés localStorage Track Content exportables et remise à zéro de la reprise
 * de navigation dans l’onglet courant.
 *
 * L’export peut lire les clés localStorage Track Content connues. Le reset,
 * lui, supprime uniquement les deux clés sessionStorage de navigation
 * explicitement régénérables. Il ne modifie ni localStorage ni IndexedDB.
 */

const LOCAL_STORAGE_PREFIXES = [
  "track-content:",
  "track-production",
  "content-atlas:",
  "track-content-production-studio-v1",
  "track-content-v3-thought-tree-v1",
  "track-content-production-niches-v1",
  "track-content-production-types-v1",
  "track-content-capcut-transition-templates",
  "track-content-frame-animation-templates-v1",
  "track-content-compilation-templates-v1",
] as const;

const NAVIGATION_SESSION_STORAGE_KEYS = [
  "track-content:studio-session:v3",
  "track-content:tools-session:v1",
] as const;

export type LocalCacheResetFailure = {
  storage: "sessionStorage";
  key: string;
  reason: string;
};

export type LocalCacheResetReport = {
  /** Clés effectivement supprimées, après vérification. */
  removedSessionStorageKeys: string[];
  /** Suppressions échouées ou dont le résultat n’a pas pu être vérifié. */
  failures: LocalCacheResetFailure[];
};

function matchesKnownKey(key: string): boolean {
  return LOCAL_STORAGE_PREFIXES.some((prefix) => key === prefix || key.startsWith(prefix));
}

/**
 * Liste les seules clés localStorage Track Content du format d’export actuel.
 *
 * Le format d’import Desktop v1 n’archive pas sessionStorage. La remise à
 * zéro applique une liste séparée composée uniquement des clés de reprise.
 */
export function knownTrackContentLocalStorageKeys(options: { strict?: boolean } = {}): string[] {
  if (typeof window === "undefined") return [];
  const local: string[] = [];
  try {
    for (let index = 0; index < window.localStorage.length; index += 1) {
      const key = window.localStorage.key(index);
      if (key && matchesKnownKey(key)) local.push(key);
    }
  } catch (error) {
    if (options.strict) throw error;
    /* localStorage unavailable */
  }
  return local;
}

function errorReason(error: unknown): string {
  if (error instanceof Error && error.message) return error.message;
  return String(error);
}

/** Supprime uniquement les clés de reprise de navigation de l’onglet courant. */
export async function resetLocalNavigationState(): Promise<LocalCacheResetReport> {
  const report: LocalCacheResetReport = { removedSessionStorageKeys: [], failures: [] };
  if (typeof window === "undefined") return report;

  for (const key of NAVIGATION_SESSION_STORAGE_KEYS) {
    try {
      const storage = window.sessionStorage;
      if (storage.getItem(key) === null) continue;
      storage.removeItem(key);
      if (storage.getItem(key) === null) {
        report.removedSessionStorageKeys.push(key);
      } else {
        report.failures.push({
          storage: "sessionStorage",
          key,
          reason: "La clé est toujours présente après la demande de suppression.",
        });
      }
    } catch (error) {
      report.failures.push({ storage: "sessionStorage", key, reason: errorReason(error) });
    }
  }

  return report;
}
