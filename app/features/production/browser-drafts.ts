const DATABASE = "track-production-drafts-v2";
const OPEN_TIMEOUT_MS = 5000;
let database: Promise<IDBDatabase> | undefined;
let activeDatabase: IDBDatabase | undefined;

export function resetDraftStorageConnection(): void {
  activeDatabase?.close();
  activeDatabase = undefined;
  database = undefined;
}

function open() {
  database ??= new Promise<IDBDatabase>((resolve, reject) => {
    let settled = false;
    const fail = (reason: unknown) => {
      if (settled) return;
      settled = true;
      if (timeout) clearTimeout(timeout);
      database = undefined;
      reject(reason instanceof Error ? reason : new Error("La sauvegarde locale est indisponible."));
    };
    const timeout = setTimeout(() => fail(new Error("La sauvegarde locale est bloquée par un autre onglet. Ferme les anciens onglets du studio puis réessaie.")), OPEN_TIMEOUT_MS);
    if (typeof indexedDB === "undefined") {
      fail(new Error("La sauvegarde locale IndexedDB est indisponible dans ce navigateur. Les données D1 restent accessibles."));
      return;
    }
    let request: IDBOpenDBRequest;
    try {
      request = indexedDB.open(DATABASE, 2);
    } catch (error) {
      fail(error);
      return;
    }
    request.onupgradeneeded = () => {
      try {
        const db = request.result;
        if (!db.objectStoreNames.contains("records")) db.createObjectStore("records");
        if (!db.objectStoreNames.contains("files")) db.createObjectStore("files");
      } catch (error) {
        fail(error);
      }
    };
    request.onblocked = () => fail(new Error("La sauvegarde locale est bloquée par un autre onglet. Ferme les anciens onglets du studio puis réessaie."));
    request.onsuccess = () => {
      if (settled) {
        request.result.close();
        return;
      }
      settled = true;
      if (timeout) clearTimeout(timeout);
      const db = request.result;
      activeDatabase = db;
      db.onversionchange = () => {
        db.close();
        if (activeDatabase === db) activeDatabase = undefined;
        database = undefined;
      };
      resolve(db);
    };
    request.onerror = () => fail(request.error || new Error("La sauvegarde locale IndexedDB a échoué."));
  });
  return database;
}
export async function readDraftRecord<T>(key: string): Promise<T | undefined> {
  const db = await open();
  return new Promise((resolve, reject) => {
    const tx = db.transaction("records", "readonly");
    const r = tx.objectStore("records").get(key);
    r.onsuccess = () => resolve(r.result as T | undefined);
    r.onerror = () => reject(r.error);
    tx.onabort = () => reject(tx.error || new Error("La lecture de la sauvegarde locale a été interrompue."));
    tx.onerror = () => reject(tx.error || new Error("La lecture de la sauvegarde locale a échoué."));
  });
}
export async function writeDraftRecord(
  key: string,
  value: unknown,
): Promise<void> {
  const db = await open();
  return new Promise((resolve, reject) => {
    const tx = db.transaction("records", "readwrite");
    tx.objectStore("records").put(value, key);
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error);
    tx.onabort = () => reject(tx.error);
  });
}

export async function readDraftFile(key: string): Promise<Blob | undefined> {
  const db = await open();
  return new Promise((resolve, reject) => {
    const tx = db.transaction("files", "readonly");
    const r = tx.objectStore("files").get(key);
    r.onsuccess = () => resolve(r.result as Blob | undefined);
    r.onerror = () => reject(r.error);
    tx.onabort = () => reject(tx.error || new Error("La lecture du fichier local a été interrompue."));
    tx.onerror = () => reject(tx.error || new Error("La lecture du fichier local a échoué."));
  });
}

export async function writeDraftFile(key: string, file: Blob): Promise<void> {
  const db = await open();
  return new Promise((resolve, reject) => {
    const tx = db.transaction("files", "readwrite");
    tx.objectStore("files").put(file, key);
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error);
    tx.onabort = () => reject(tx.error);
  });
}

export async function deleteDraftFile(key: string): Promise<void> {
  const db = await open();
  return new Promise((resolve, reject) => {
    const tx = db.transaction("files", "readwrite");
    tx.objectStore("files").delete(key);
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error);
    tx.onabort = () => reject(tx.error);
  });
}
