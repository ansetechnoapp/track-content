import { knownTrackContentStorageKeys } from "./local-cache-reset.ts";

export type ExportValue = null | boolean | number | string | ExportValue[] | { [key: string]: ExportValue };
const MAX_EXPORT_BYTES = 512 * 1024 * 1024;

function bytesToBase64(bytes: Uint8Array): string {
  const chunkSize = 0x8000;
  let binary = "";
  for (let offset = 0; offset < bytes.length; offset += chunkSize) {
    binary += String.fromCharCode(...bytes.subarray(offset, Math.min(offset + chunkSize, bytes.length)));
  }
  return btoa(binary);
}

export async function serializeBrowserStorageValue(value: unknown, seen = new WeakSet<object>()): Promise<ExportValue> {
  if (value === null || typeof value === "string" || typeof value === "boolean") return value;
  if (typeof value === "number") {
    if (Number.isFinite(value) && !Object.is(value, -0)) return value;
    return { $type: "number", value: Object.is(value, -0) ? "-0" : String(value) };
  }
  if (typeof value === "undefined") return { $type: "undefined" };
  if (typeof value === "bigint") return { $type: "bigint", value: value.toString() };
  if (typeof value === "symbol" || typeof value === "function") {
    throw new Error(`Une valeur IndexedDB de type ${typeof value} ne peut pas être exportée sans perte.`);
  }
  if (value instanceof Date) return { $type: "date", value: Number.isNaN(value.getTime()) ? "invalid" : value.toISOString() };
  if (typeof File !== "undefined" && value instanceof File) {
    return {
      $type: "file",
      name: value.name,
      lastModified: value.lastModified,
      mimeType: value.type,
      size: value.size,
      base64: bytesToBase64(new Uint8Array(await value.arrayBuffer())),
    };
  }
  if (value instanceof Blob) {
    return { $type: "blob", mimeType: value.type, size: value.size, base64: bytesToBase64(new Uint8Array(await value.arrayBuffer())) };
  }
  if (value instanceof ArrayBuffer) {
    const bytes = new Uint8Array(value);
    return { $type: "array-buffer", size: bytes.byteLength, base64: bytesToBase64(bytes) };
  }
  if (ArrayBuffer.isView(value)) {
    const bytes = new Uint8Array(value.buffer, value.byteOffset, value.byteLength);
    return { $type: value.constructor.name, size: bytes.byteLength, base64: bytesToBase64(bytes) };
  }
  if (typeof value !== "object") return String(value);
  if (seen.has(value)) throw new Error("Une valeur IndexedDB contient une référence circulaire; l’export est arrêté pour éviter une perte de données.");
  seen.add(value);
  try {
    if (Array.isArray(value)) {
      const items: ExportValue[] = [];
      for (const item of value) items.push(await serializeBrowserStorageValue(item, seen));
      return items;
    }
    if (value instanceof Map) {
      const entries: ExportValue[] = [];
      for (const [key, item] of value.entries()) entries.push([await serializeBrowserStorageValue(key, seen), await serializeBrowserStorageValue(item, seen)]);
      return { $type: "map", entries };
    }
    if (value instanceof Set) {
      const values: ExportValue[] = [];
      for (const item of value) values.push(await serializeBrowserStorageValue(item, seen));
      return { $type: "set", values };
    }
    if (value instanceof RegExp) return { $type: "regexp", source: value.source, flags: value.flags, lastIndex: value.lastIndex };
    if (value instanceof Error) {
      const error: Record<string, ExportValue> = { $type: "error", name: value.name, message: value.message };
      if (value.stack) error.stack = value.stack;
      if ("cause" in value) error.cause = await serializeBrowserStorageValue(value.cause, seen);
      return error;
    }
    const prototype = Object.getPrototypeOf(value);
    if (prototype !== Object.prototype && prototype !== null) {
      const typeName = value.constructor?.name || "objet";
      throw new Error(`Une valeur IndexedDB de type « ${typeName} » n’est pas encore prise en charge; aucun export incomplet n’a été téléchargé.`);
    }
    const output: Record<string, ExportValue> = {};
    for (const [key, item] of Object.entries(value)) output[key] = await serializeBrowserStorageValue(item, seen);
    return output;
  } finally {
    seen.delete(value);
  }
}

function readRequest<T>(request: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error || new Error("La lecture IndexedDB a échoué."));
  });
}

async function readDatabase(name: string, version?: number): Promise<ExportValue> {
  const database = await new Promise<IDBDatabase>((resolve, reject) => {
    let settled = false;
    const fail = (error: Error) => {
      if (settled) return;
      settled = true;
      reject(error);
    };
    const request = indexedDB.open(name, version);
    request.onupgradeneeded = () => {
      request.transaction?.abort();
      fail(new Error(`La base « ${name} » n’était pas disponible sans mise à niveau; elle n’a pas été modifiée.`));
    };
    request.onsuccess = () => {
      if (settled) {
        request.result.close();
        return;
      }
      settled = true;
      resolve(request.result);
    };
    request.onerror = () => fail(request.error || new Error(`Impossible d’ouvrir « ${name} » en lecture.`));
    request.onblocked = () => fail(new Error(`L’ouverture en lecture de « ${name} » est bloquée par un autre onglet.`));
  });

  try {
    const storeNames = [...database.objectStoreNames];
    if (storeNames.length === 0) return { name: database.name, version: database.version, stores: [] };

    // Read every store through one readonly transaction so the database has one consistent snapshot.
    const transaction = database.transaction(storeNames, "readonly");
    const transactionDone = new Promise<void>((resolve, reject) => {
      transaction.oncomplete = () => resolve();
      transaction.onabort = () => reject(transaction.error || new Error(`La lecture de « ${name} » a été interrompue.`));
      transaction.onerror = () => reject(transaction.error || new Error(`La lecture de « ${name} » a échoué.`));
    });
    const reads = storeNames.map((storeName) => {
      const store = transaction.objectStore(storeName);
      return {
        name: storeName,
        keyPath: store.keyPath,
        autoIncrement: store.autoIncrement,
        keys: readRequest(store.getAllKeys()),
        values: readRequest(store.getAll()),
      };
    });
    const snapshots = await Promise.all([
      Promise.all(reads.map(async (read) => ({
        ...read,
        keys: await read.keys,
        values: await read.values,
      }))),
      transactionDone,
    ]).then(([stores]) => stores);

    const stores: ExportValue[] = [];
    for (const snapshot of snapshots) {
      const entries: ExportValue[] = [];
      for (let index = 0; index < snapshot.keys.length; index += 1) {
        entries.push({
          key: await serializeBrowserStorageValue(snapshot.keys[index]),
          value: await serializeBrowserStorageValue(snapshot.values[index]),
        });
      }
      stores.push({
        name: snapshot.name,
        keyPath: await serializeBrowserStorageValue(snapshot.keyPath),
        autoIncrement: snapshot.autoIncrement,
        count: entries.length,
        entries,
      });
    }
    return { name: database.name, version: database.version, stores };
  } finally {
    database.close();
  }
}

export async function createBrowserStorageExport(): Promise<{ blob: Blob; databaseCount: number; keyCount: number; recordCount: number }> {
  if (typeof indexedDB.databases !== "function") {
    throw new Error("Ce navigateur ne permet pas d’énumérer les bases IndexedDB. Réessaie depuis l’ancien Track Content ouvert dans un navigateur récent.");
  }
  let storage: Storage;
  try {
    // Reading length verifies access before the known-key helper can interpret a storage error as an empty archive.
    storage = window.localStorage;
    void storage.length;
  } catch {
    throw new Error("Le stockage local de l’ancien Track Content est inaccessible; aucun export incomplet n’a été téléchargé.");
  }
  const localStorageData: Record<string, string> = {};
  let localStorageKeys: string[];
  try {
    localStorageKeys = knownTrackContentStorageKeys({ strictLocal: true }).local;
  } catch {
    throw new Error("Les clés du stockage local Track Content n’ont pas toutes pu être énumérées; aucun export incomplet n’a été téléchargé.");
  }
  for (const key of localStorageKeys) {
    try {
      const value = storage.getItem(key);
      if (value !== null) localStorageData[key] = value;
    } catch {
      throw new Error(`La clé localStorage « ${key} » n’a pas pu être lue; aucun export incomplet n’a été téléchargé.`);
    }
  }
  const databases = (await indexedDB.databases())
    .filter((database): database is IDBDatabaseInfo & { name: string } => typeof database.name === "string" && Boolean(database.name))
    .sort((left, right) => left.name.localeCompare(right.name));
  const exportedDatabases: ExportValue[] = [];
  let recordCount = 0;
  for (const database of databases) {
    const exported = await readDatabase(database.name, database.version);
    if (exported && typeof exported === "object" && !Array.isArray(exported) && Array.isArray(exported.stores)) {
      for (const store of exported.stores) {
        if (store && typeof store === "object" && !Array.isArray(store) && typeof store.count === "number") recordCount += store.count;
      }
    }
    exportedDatabases.push(exported);
  }
  const payload = {
    schema_version: 1,
    kind: "track-content-browser-storage-export",
    exported_at: new Date().toISOString(),
    origin: window.location.origin,
    local_storage: localStorageData,
    indexed_db: exportedDatabases,
  };
  const json = JSON.stringify(payload);
  const blob = new Blob([json], { type: "application/json;charset=utf-8" });
  if (blob.size > MAX_EXPORT_BYTES) {
    throw new Error("L’export dépasse la limite Desktop de 512 Mio. Réduis les fichiers conservés dans IndexedDB puis relance l’export; aucune donnée source n’a été modifiée.");
  }
  return {
    blob,
    databaseCount: exportedDatabases.length,
    keyCount: Object.keys(localStorageData).length,
    recordCount,
  };
}
