import { knownTrackContentStorageKeys } from "./local-cache-reset.ts";

export type ExportValue = null | boolean | number | string | ExportValue[] | { [key: string]: ExportValue };
const MAX_EXPORT_BYTES = 512 * 1024 * 1024;

function storageExportTooLarge(): Error {
  return new Error("L’export dépasse la limite Desktop de 512 Mio. Réduis les fichiers conservés dans IndexedDB puis relance l’export; aucune donnée source n’a été modifiée.");
}

function utf8ByteLength(value: string, limit = MAX_EXPORT_BYTES): number {
  let bytes = 0;
  for (let index = 0; index < value.length; index += 1) {
    const code = value.charCodeAt(index);
    if (code >= 0xd800 && code <= 0xdbff && value.charCodeAt(index + 1) >= 0xdc00 && value.charCodeAt(index + 1) <= 0xdfff) {
      bytes += 4;
      index += 1;
    } else if (code < 0x80) bytes += 1;
    else if (code < 0x800) bytes += 2;
    else bytes += 3;
    if (bytes > limit) throw storageExportTooLarge();
  }
  return bytes;
}

function jsonStringByteLength(value: string, limit = MAX_EXPORT_BYTES): number {
  let bytes = 2; // JSON quotes
  for (let index = 0; index < value.length; index += 1) {
    const code = value.charCodeAt(index);
    if (code === 0x22 || code === 0x5c) bytes += 2;
    else if (code === 0x08 || code === 0x09 || code === 0x0a || code === 0x0c || code === 0x0d) bytes += 2;
    else if (code < 0x20) bytes += 6;
    else if (code >= 0xd800 && code <= 0xdbff) {
      const next = value.charCodeAt(index + 1);
      if (next >= 0xdc00 && next <= 0xdfff) {
        bytes += 4;
        index += 1;
      } else bytes += 6;
    } else if (code >= 0xdc00 && code <= 0xdfff) bytes += 6;
    else if (code < 0x80) bytes += 1;
    else if (code < 0x800) bytes += 2;
    else bytes += 3;
    if (bytes > limit) throw storageExportTooLarge();
  }
  return bytes;
}

/** @internal Exposed so the export-size contract can be compared to JSON.stringify. */
export function estimateBrowserExportStringJsonBytes(value: string): number {
  return jsonStringByteLength(value);
}

function jsonNumberByteLength(value: number): number {
  return String(value).length;
}

function jsonObjectByteLength(properties: Array<[string, number]>): number {
  let bytes = 2;
  for (let index = 0; index < properties.length; index += 1) {
    const [key, valueBytes] = properties[index];
    bytes += (index === 0 ? 0 : 1) + jsonStringByteLength(key) + 1 + valueBytes;
  }
  return bytes;
}

function jsonArrayByteLength(items: number[]): number {
  return 2 + items.reduce((total, item, index) => total + item + (index === 0 ? 0 : 1), 0);
}

function measureSerializedValue(value: unknown, limit = MAX_EXPORT_BYTES, seen = new WeakSet<object>()): number {
  if (value === null) return 4;
  if (typeof value === "string") return jsonStringByteLength(value, limit);
  if (typeof value === "boolean") return value ? 4 : 5;
  if (typeof value === "number") {
    if (Number.isFinite(value) && !Object.is(value, -0)) return jsonNumberByteLength(value);
    const text = Object.is(value, -0) ? "-0" : String(value);
    return jsonObjectByteLength([["$type", jsonStringByteLength("number")], ["value", jsonStringByteLength(text)]]);
  }
  if (typeof value === "undefined") return jsonObjectByteLength([["$type", jsonStringByteLength("undefined")]]);
  if (typeof value === "bigint") return jsonObjectByteLength([["$type", jsonStringByteLength("bigint")], ["value", jsonStringByteLength(value.toString())]]);
  if (typeof value === "symbol" || typeof value === "function") {
    throw new Error(`Une valeur IndexedDB de type ${typeof value} ne peut pas être exportée sans perte.`);
  }
  if (value instanceof Date) return jsonObjectByteLength([["$type", jsonStringByteLength("date")], ["value", jsonStringByteLength(Number.isNaN(value.getTime()) ? "invalid" : value.toISOString())]]);
  if (typeof File !== "undefined" && value instanceof File) {
    const base64Length = 2 + 4 * Math.ceil(value.size / 3);
    return jsonObjectByteLength([
      ["$type", jsonStringByteLength("file")],
      ["name", jsonStringByteLength(value.name)],
      ["lastModified", jsonNumberByteLength(value.lastModified)],
      ["mimeType", jsonStringByteLength(value.type)],
      ["size", jsonNumberByteLength(value.size)],
      ["base64", base64Length],
    ]);
  }
  if (value instanceof Blob) {
    const base64Length = 2 + 4 * Math.ceil(value.size / 3);
    return jsonObjectByteLength([
      ["$type", jsonStringByteLength("blob")],
      ["mimeType", jsonStringByteLength(value.type)],
      ["size", jsonNumberByteLength(value.size)],
      ["base64", base64Length],
    ]);
  }
  if (value instanceof ArrayBuffer) {
    return jsonObjectByteLength([["$type", jsonStringByteLength("array-buffer")], ["size", jsonNumberByteLength(value.byteLength)], ["base64", 2 + 4 * Math.ceil(value.byteLength / 3)]]);
  }
  if (ArrayBuffer.isView(value)) {
    return jsonObjectByteLength([["$type", jsonStringByteLength(value.constructor.name)], ["size", jsonNumberByteLength(value.byteLength)], ["base64", 2 + 4 * Math.ceil(value.byteLength / 3)]]);
  }
  if (typeof value !== "object") return jsonStringByteLength(String(value));
  if (seen.has(value)) throw new Error("Une valeur IndexedDB contient une référence circulaire; l’export est arrêté pour éviter une perte de données.");
  seen.add(value);
  try {
    if (Array.isArray(value)) {
      if (value.length > limit) throw storageExportTooLarge();
      let bytes = 2;
      for (let index = 0; index < value.length; index += 1) {
        const itemBytes = measureSerializedValue(value[index], limit - bytes, seen);
        bytes += itemBytes + (index === 0 ? 0 : 1);
        if (bytes > limit) throw storageExportTooLarge();
      }
      return bytes;
    }
    if (value instanceof Map) {
      const entries: number[] = [];
      let bytes = 2;
      for (const [key, item] of value.entries()) {
        const pairBytes = jsonArrayByteLength([measureSerializedValue(key, limit - bytes, seen), measureSerializedValue(item, limit - bytes, seen)]);
        bytes += pairBytes + (entries.length === 0 ? 0 : 1);
        if (bytes > limit) throw storageExportTooLarge();
        entries.push(pairBytes);
      }
      return jsonObjectByteLength([["$type", jsonStringByteLength("map")], ["entries", bytes]]);
    }
    if (value instanceof Set) {
      let bytes = 2;
      let count = 0;
      for (const item of value.values()) {
        bytes += measureSerializedValue(item, limit - bytes, seen) + (count === 0 ? 0 : 1);
        count += 1;
        if (bytes > limit) throw storageExportTooLarge();
      }
      return jsonObjectByteLength([["$type", jsonStringByteLength("set")], ["values", bytes]]);
    }
    if (value instanceof RegExp) {
      return jsonObjectByteLength([["$type", jsonStringByteLength("regexp")], ["source", jsonStringByteLength(value.source)], ["flags", jsonStringByteLength(value.flags)], ["lastIndex", jsonNumberByteLength(value.lastIndex)]]);
    }
    if (value instanceof Error) {
      const properties: Array<[string, number]> = [["$type", jsonStringByteLength("error")], ["name", jsonStringByteLength(value.name)], ["message", jsonStringByteLength(value.message)]];
      if (value.stack) properties.push(["stack", jsonStringByteLength(value.stack)]);
      if ("cause" in value) properties.push(["cause", measureSerializedValue(value.cause, limit, seen)]);
      return jsonObjectByteLength(properties);
    }
    const prototype = Object.getPrototypeOf(value);
    if (prototype !== Object.prototype && prototype !== null) {
      const typeName = (value as { constructor?: { name?: string } }).constructor?.name || "objet";
      throw new Error(`Une valeur IndexedDB de type « ${typeName} » n’est pas encore prise en charge; aucun export incomplet n’a été téléchargé.`);
    }
    let bytes = 2;
    let propertyCount = 0;
    for (const key of Object.keys(value)) {
      bytes += (propertyCount === 0 ? 0 : 1)
        + jsonStringByteLength(key, limit - bytes)
        + 1
        + measureSerializedValue((value as Record<string, unknown>)[key], limit - bytes, seen);
      propertyCount += 1;
      if (bytes > limit) throw storageExportTooLarge();
    }
    return bytes;
  } finally {
    seen.delete(value);
  }
}

class JsonExportBudget {
  private bytes: number;
  private readonly recordCounts = new Map<string, number>();
  private localStorageCount = 0;

  constructor(origin: string, exportedAt: string) {
    this.bytes = utf8ByteLength(JSON.stringify({
      schema_version: 1,
      kind: "track-content-browser-storage-export",
      exported_at: exportedAt,
      origin,
      local_storage: {},
      indexed_db: [],
    }));
    this.ensure(0);
  }

  private ensure(extra: number): void {
    if (!Number.isSafeInteger(extra) || extra < 0 || this.bytes + extra > MAX_EXPORT_BYTES) throw storageExportTooLarge();
    this.bytes += extra;
  }

  addLocalStorage(key: string, value: string): void {
    this.ensure((this.localStorageCount === 0 ? 0 : 1) + jsonStringByteLength(key) + 1 + jsonStringByteLength(value));
    this.localStorageCount += 1;
  }

  addDatabase(name: string, version: number, databaseIndex: number): void {
    const emptyDatabaseBytes = jsonObjectByteLength([
      ["name", jsonStringByteLength(name)],
      ["version", jsonNumberByteLength(version)],
      ["stores", 2],
    ]);
    this.ensure(databaseIndex === 0 ? emptyDatabaseBytes - 2 : emptyDatabaseBytes + 1);
  }

  addStore(databaseIndex: number, storeName: string, keyPath: unknown, autoIncrement: boolean, storeIndex: number): void {
    const id = `${databaseIndex}:${storeIndex}`;
    const emptyStoreBytes = jsonObjectByteLength([
      ["name", jsonStringByteLength(storeName)],
      ["keyPath", measureSerializedValue(keyPath)],
      ["autoIncrement", autoIncrement ? 4 : 5],
      ["count", 1],
      ["entries", 2],
    ]);
    this.ensure(storeIndex === 0 ? emptyStoreBytes - 2 : emptyStoreBytes + 1);
    this.recordCounts.set(id, 0);
  }

  addRecord(databaseIndex: number, storeIndex: number, key: unknown, value: unknown): void {
    const id = `${databaseIndex}:${storeIndex}`;
    const count = this.recordCounts.get(id) ?? 0;
    const keyBytes = measureSerializedValue(key);
    const valueBytes = measureSerializedValue(value);
    const entryBytes = jsonObjectByteLength([["key", keyBytes], ["value", valueBytes]]);
    const arrayDelta = count === 0 ? entryBytes - 2 : entryBytes + 1;
    const countDelta = String(count + 1).length - String(count).length;
    this.ensure(arrayDelta + countDelta);
    this.recordCounts.set(id, count + 1);
  }
}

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

async function readDatabase(name: string, version: number | undefined, databaseIndex: number, budget: JsonExportBudget): Promise<ExportValue> {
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
    budget.addDatabase(database.name, database.version, databaseIndex);
    if (storeNames.length === 0) return { name: database.name, version: database.version, stores: [] };

    // Read every store through one readonly transaction so the database has one consistent snapshot.
    const transaction = database.transaction(storeNames, "readonly");
    const transactionDone = new Promise<void>((resolve, reject) => {
      transaction.oncomplete = () => resolve();
      transaction.onabort = () => reject(transaction.error || new Error(`La lecture de « ${name} » a été interrompue.`));
      transaction.onerror = () => reject(transaction.error || new Error(`La lecture de « ${name} » a échoué.`));
    });
    const serializations: Promise<void>[] = [];
    let serializationError: unknown;
    const reads = storeNames.map((storeName, storeIndex) => {
      const store = transaction.objectStore(storeName);
      try {
        budget.addStore(databaseIndex, storeName, store.keyPath, store.autoIncrement, storeIndex);
      } catch (error) {
        try { transaction.abort(); } catch { /* The transaction may already be aborting. */ }
        throw error;
      }
      const entries: ExportValue[] = [];
      const cursorRead = new Promise<void>((resolve, reject) => {
        const request = store.openCursor();
        request.onerror = () => reject(request.error || new Error(`La lecture du magasin « ${storeName} » a échoué.`));
        request.onsuccess = () => {
          const cursor = request.result;
          if (!cursor) {
            resolve();
            return;
          }
          const entryIndex = entries.length;
          try {
            // Estimate the fully serialized row before starting Blob/File base64 work.
            budget.addRecord(databaseIndex, storeIndex, cursor.key, cursor.value);
          } catch (error) {
            reject(error);
            try { transaction.abort(); } catch { /* The transaction may already be aborting. */ }
            return;
          }
          entries.push(null);
          const serialization = Promise.all([
            serializeBrowserStorageValue(cursor.key),
            serializeBrowserStorageValue(cursor.value),
          ]).then(([key, value]) => {
            entries[entryIndex] = { key, value };
          }).catch((error: unknown) => {
            serializationError ??= error;
            try { transaction.abort(); } catch { /* The transaction may already be complete. */ }
          });
          serializations.push(serialization);
          // Keep the single readonly transaction alive while each cursor request is advanced.
          cursor.continue();
        };
      });
      return {
        name: storeName,
        keyPath: store.keyPath,
        autoIncrement: store.autoIncrement,
        entries,
        cursorRead,
      };
    });
    try {
      await Promise.all([Promise.all(reads.map((read) => read.cursorRead)), transactionDone]);
    } catch (error) {
      throw serializationError ?? error;
    }
    if (serializationError) throw serializationError;
    await Promise.all(serializations);
    const stores: ExportValue[] = await Promise.all(reads.map(async (read) => ({
      name: read.name,
      keyPath: await serializeBrowserStorageValue(read.keyPath),
      autoIncrement: read.autoIncrement,
      count: read.entries.length,
      entries: read.entries,
    })));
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
  const exportedAt = new Date().toISOString();
  const origin = window.location.origin;
  const budget = new JsonExportBudget(origin, exportedAt);
  let localStorageKeys: string[];
  try {
    localStorageKeys = knownTrackContentStorageKeys({ strictLocal: true }).local;
  } catch {
    throw new Error("Les clés du stockage local Track Content n’ont pas toutes pu être énumérées; aucun export incomplet n’a été téléchargé.");
  }
  for (const key of localStorageKeys) {
    try {
      const value = storage.getItem(key);
      if (value !== null) {
        budget.addLocalStorage(key, value);
        localStorageData[key] = value;
      }
    } catch {
      throw new Error(`La clé localStorage « ${key} » n’a pas pu être lue; aucun export incomplet n’a été téléchargé.`);
    }
  }
  const databases = (await indexedDB.databases())
    .filter((database): database is IDBDatabaseInfo & { name: string } => typeof database.name === "string" && Boolean(database.name))
    .sort((left, right) => left.name.localeCompare(right.name));
  const exportedDatabases: ExportValue[] = [];
  let recordCount = 0;
  for (let databaseIndex = 0; databaseIndex < databases.length; databaseIndex += 1) {
    const database = databases[databaseIndex];
    const exported = await readDatabase(database.name, database.version, databaseIndex, budget);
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
    exported_at: exportedAt,
    origin,
    local_storage: localStorageData,
    indexed_db: exportedDatabases,
  };
  const json = JSON.stringify(payload);
  if (utf8ByteLength(json) > MAX_EXPORT_BYTES) throw storageExportTooLarge();
  const blob = new Blob([json], { type: "application/json;charset=utf-8" });
  if (blob.size > MAX_EXPORT_BYTES) throw storageExportTooLarge();
  return {
    blob,
    databaseCount: exportedDatabases.length,
    keyCount: Object.keys(localStorageData).length,
    recordCount,
  };
}
