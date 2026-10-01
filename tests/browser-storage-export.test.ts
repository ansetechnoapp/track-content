import assert from "node:assert/strict";
import test from "node:test";
import { createBrowserStorageExport, serializeBrowserStorageValue } from "../app/features/production/browser-storage-export.ts";

test("browser export preserves File identity metadata and exact bytes", async () => {
  const file = new File([new Uint8Array([1, 2, 3, 254])], "narration.wav", {
    type: "audio/wav",
    lastModified: 1_759_320_000_000,
  });

  assert.deepEqual(await serializeBrowserStorageValue(file), {
    $type: "file",
    name: "narration.wav",
    lastModified: 1_759_320_000_000,
    mimeType: "audio/wav",
    size: 4,
    base64: "AQID/g==",
  });
});

test("browser export preserves Blob and typed-array bytes", async () => {
  const blob = new Blob([new Uint8Array([0, 255])], { type: "image/png" });
  assert.deepEqual(await serializeBrowserStorageValue(blob), {
    $type: "blob",
    mimeType: "image/png",
    size: 2,
    base64: "AP8=",
  });
  assert.deepEqual(await serializeBrowserStorageValue(new Uint16Array([0x1234])), {
    $type: "Uint16Array",
    size: 2,
    base64: "NBI=",
  });
});

test("browser export preserves non-JSON primitives and structured values", async () => {
  assert.deepEqual(await serializeBrowserStorageValue({
    missing: undefined,
    integer: BigInt("12"),
    notANumber: Number.NaN,
    negativeZero: -0,
    pattern: /track-content/gi,
    tags: new Set(["native", "desktop"]),
  }), {
    missing: { $type: "undefined" },
    integer: { $type: "bigint", value: "12" },
    notANumber: { $type: "number", value: "NaN" },
    negativeZero: { $type: "number", value: "-0" },
    pattern: { $type: "regexp", source: "track-content", flags: "gi", lastIndex: 0 },
    tags: { $type: "set", values: ["native", "desktop"] },
  });
});

test("browser export stops on cycles instead of silently replacing data", async () => {
  const circular: { self?: unknown } = {};
  circular.self = circular;
  await assert.rejects(
    serializeBrowserStorageValue(circular),
    /référence circulaire.*éviter une perte de données/u,
  );
});

test("browser export creates the versioned archive from one readonly transaction per database", async () => {
  const previousWindow = Object.getOwnPropertyDescriptor(globalThis, "window");
  const previousIndexedDb = Object.getOwnPropertyDescriptor(globalThis, "indexedDB");
  const localValues = new Map([
    ["track-content:tools-state:v1", JSON.stringify({ assets: [], runs: [] })],
    ["unrelated-app-state", "leave out"],
  ]);
  const localStorage = {
    get length() { return localValues.size; },
    key(index: number) { return [...localValues.keys()][index] ?? null; },
    getItem(key: string) { return localValues.get(key) ?? null; },
  };
  const contents = {
    records: [{ projectId: "project-1", title: "Draft", capcutDrafts: [] }],
    files: [new File([new Uint8Array([9, 8, 7])], "frame.png", { type: "image/png", lastModified: 1_750_000_000_000 })],
  };
  const keys = { records: ["project-1"], files: ["frame-1"] };
  const schema = ["files", "records"];
  const transactions: Array<{ names: string[]; mode: IDBTransactionMode }> = [];
  let databaseClosed = false;

  const database = {
    name: "track-production-drafts-v2",
    version: 2,
    objectStoreNames: schema,
    close() { databaseClosed = true; },
    transaction(names: string[], mode: IDBTransactionMode) {
      transactions.push({ names, mode });
      let completed = 0;
      const expected = names.length * 2;
      const transaction: { oncomplete?: () => void; onabort?: () => void; onerror?: () => void; error: null; objectStore: (name: string) => object } = {
        oncomplete: undefined,
        onabort: undefined,
        onerror: undefined,
        error: null,
        objectStore(name: string) {
          const makeRequest = <T,>(result: T) => {
            const request: { result: T; error: null; onsuccess?: () => void; onerror?: () => void } = { result, error: null };
            setTimeout(() => {
              request.onsuccess?.();
              completed += 1;
              if (completed === expected) transaction.oncomplete?.();
            }, 0);
            return request;
          };
          return {
            keyPath: null,
            autoIncrement: false,
            getAllKeys: () => makeRequest(keys[name as keyof typeof keys]),
            getAll: () => makeRequest(contents[name as keyof typeof contents]),
          };
        },
      };
      return transaction;
    },
  };
  const indexedDb = {
    async databases() { return [{ name: "track-production-drafts-v2", version: 2 }, { name: "" }]; },
    open() {
      const request: { result: typeof database; onsuccess?: () => void; onerror?: () => void; onblocked?: () => void; onupgradeneeded?: () => void; transaction?: { abort: () => void } } = { result: database };
      setTimeout(() => request.onsuccess?.(), 0);
      return request;
    },
  };
  Object.defineProperty(globalThis, "window", {
    configurable: true,
    value: { localStorage, location: { origin: "https://track-content.example" } },
  });
  Object.defineProperty(globalThis, "indexedDB", { configurable: true, value: indexedDb });

  try {
    const result = await createBrowserStorageExport();
    const archive = JSON.parse(await result.blob.text());
    assert.equal(result.databaseCount, 1);
    assert.equal(result.keyCount, 1);
    assert.equal(result.recordCount, 2);
    assert.equal(archive.schema_version, 1);
    assert.equal(archive.kind, "track-content-browser-storage-export");
    assert.equal(archive.origin, "https://track-content.example");
    assert.deepEqual(Object.keys(archive.local_storage), ["track-content:tools-state:v1"]);
    assert.deepEqual(transactions, [{ names: schema, mode: "readonly" }]);
    assert.equal(archive.indexed_db[0].stores[0].entries[0].value.name, "frame.png");
    assert.equal(archive.indexed_db[0].stores[0].entries[0].value.base64, "CQgH");
    assert.equal(archive.indexed_db[0].stores[1].entries[0].value.projectId, "project-1");
    assert.equal(databaseClosed, true);
  } finally {
    if (previousWindow) Object.defineProperty(globalThis, "window", previousWindow);
    else delete (globalThis as { window?: Window }).window;
    if (previousIndexedDb) Object.defineProperty(globalThis, "indexedDB", previousIndexedDb);
    else delete (globalThis as { indexedDB?: IDBFactory }).indexedDB;
  }
});
