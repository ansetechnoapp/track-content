import {
  localPersistenceOperationFailed,
  localPersistenceOperationStarted,
  localPersistenceOperationSucceeded,
} from "./local-persistence-slice.ts";
import type { LocalPersistenceOperation, LocalPersistenceState } from "./local-persistence-slice.ts";

type PersistenceLifecycleAction =
  | ReturnType<typeof localPersistenceOperationStarted>
  | ReturnType<typeof localPersistenceOperationSucceeded>
  | ReturnType<typeof localPersistenceOperationFailed>;

export type PersistenceListenerApi = {
  dispatch: (action: PersistenceLifecycleAction) => unknown;
  getState: () => unknown;
};

function persistenceErrorMessage(error: unknown): string {
  if (error instanceof Error && error.message.trim()) return error.message.slice(0, 500);
  try {
    const message = String(error);
    return message && message !== "[object Object]" ? message.slice(0, 500) : "Erreur de persistance locale inconnue.";
  } catch {
    return "Erreur de persistance locale inconnue.";
  }
}

function safelyRunLocalStorageOperation<T>(
  key: string,
  operation: LocalPersistenceOperation,
  listenerApi: PersistenceListenerApi,
  execute: () => T,
): T | null {
  if (typeof window === "undefined") return null;

  listenerApi.dispatch(localPersistenceOperationStarted({ key, operation }));
  const state = listenerApi.getState() as { localPersistence: LocalPersistenceState };
  const attemptId = state.localPersistence.byKey[key]?.attemptId;
  if (attemptId === undefined) throw new Error(`État Redux de persistance absent pour la clé « ${key} ».`);

  let value: T;
  try {
    value = execute();
  } catch (error) {
    listenerApi.dispatch(localPersistenceOperationFailed({ key, attemptId, error: persistenceErrorMessage(error) }));
    return null;
  }

  listenerApi.dispatch(localPersistenceOperationSucceeded({ key, attemptId }));
  return value;
}

export function readLocalStorageValue<T>(key: string, listenerApi: PersistenceListenerApi): T | null {
  return safelyRunLocalStorageOperation(key, "read", listenerApi, () => {
    const raw = window.localStorage.getItem(key);
    return raw === null ? null : JSON.parse(raw) as T;
  });
}

export function writeLocalStorageValue<T>(key: string, value: T, listenerApi: PersistenceListenerApi): void {
  safelyRunLocalStorageOperation(key, "write", listenerApi, () => {
    const serialized = JSON.stringify(value);
    if (serialized === undefined) throw new TypeError("Les données locales ne peuvent pas être sérialisées en JSON.");
    window.localStorage.setItem(key, serialized);
  });
}

export function removeLocalStorageValue(key: string, listenerApi: PersistenceListenerApi): void {
  safelyRunLocalStorageOperation(key, "remove", listenerApi, () => window.localStorage.removeItem(key));
}
