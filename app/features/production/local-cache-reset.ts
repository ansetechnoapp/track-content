/**
 * Reset centralisé des caches applicatifs Track Content.
 *
 * Supprime uniquement les clés connues de l'application (IndexedDB
 * `track-production-drafts-v2`, clés localStorage/sessionStorage préfixées
 * `track-content:` / `track-production` / `content-atlas:`) sans effacer
 * arbitrairement le stockage d'autres applications.
 *
 * Ce module n'est importé que côté client : il ne touche jamais au D1.
 */

const INDEXEDDB_DATABASES = ["track-production-drafts-v2"] as const;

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

const SESSION_STORAGE_KEYS = [
  "track-content:studio-session:v3",
  "track-content:tools-session:v1",
] as const;

export type LocalCacheResetReport = {
  indexedDbDeleted: string[];
  localStorageKeys: string[];
  sessionStorageKeys: string[];
  skipped: string[];
};

function matchesKnownKey(key: string): boolean {
  return LOCAL_STORAGE_PREFIXES.some((prefix) => key === prefix || key.startsWith(prefix));
}

function matchesSessionKey(key: string): boolean {
  return matchesKnownKey(key) || (SESSION_STORAGE_KEYS as readonly string[]).includes(key);
}

export function knownTrackContentStorageKeys(options: { strictLocal?: boolean } = {}): { local: string[]; session: string[] } {
  if (typeof window === "undefined") return { local: [], session: [] };
  const local: string[] = [];
  const session: string[] = [];
  try {
    for (let index = 0; index < window.localStorage.length; index += 1) {
      const key = window.localStorage.key(index);
      if (key && matchesKnownKey(key)) local.push(key);
    }
  } catch (error) {
    if (options.strictLocal) throw error;
    /* localStorage unavailable */
  }
  try {
    for (let index = 0; index < window.sessionStorage.length; index += 1) {
      const key = window.sessionStorage.key(index);
      if (key && matchesSessionKey(key)) session.push(key);
    }
  } catch {
    /* sessionStorage unavailable */
  }
  return { local, session };
}

/** Supprime les caches applicatifs Track Content du navigateur courant. */
export async function resetLocalAppCaches(): Promise<LocalCacheResetReport> {
  const report: LocalCacheResetReport = { indexedDbDeleted: [], localStorageKeys: [], sessionStorageKeys: [], skipped: [] };
  if (typeof window === "undefined") return report;

  const { local, session } = knownTrackContentStorageKeys();
  report.localStorageKeys = local;
  report.sessionStorageKeys = session;
  try {
    for (const key of local) window.localStorage.removeItem(key);
    for (const key of session) window.sessionStorage.removeItem(key);
  } catch {
    report.skipped.push("localStorage/sessionStorage indisponible");
  }

  if (typeof indexedDB !== "undefined" && typeof indexedDB.deleteDatabase === "function") {
    for (const name of INDEXEDDB_DATABASES) {
      try {
        await new Promise<void>((resolve) => {
          const request = indexedDB.deleteDatabase(name);
          request.onsuccess = () => resolve();
          request.onerror = () => resolve();
          request.onblocked = () => resolve();
        });
        report.indexedDbDeleted.push(name);
      } catch {
        report.skipped.push(`IndexedDB ${name}`);
      }
    }
  }
  return report;
}
