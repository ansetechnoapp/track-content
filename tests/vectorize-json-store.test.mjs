import test from "node:test";
import assert from "node:assert/strict";
import * as fs from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { createVectorizeJsonStore } from "../tools/vectorize-json-store.mjs";

async function temporaryDirectory(t) {
  const directory = await fs.mkdtemp(path.join(os.tmpdir(), "track-vectorize-store-"));
  t.after(() => fs.rm(directory, { recursive: true, force: true }));
  return directory;
}

test("Vectorize JSON writes preserve the old snapshot and recover after a failed rename", async (t) => {
  const directory = await temporaryDirectory(t);
  let failNextRename = false;
  const store = createVectorizeJsonStore({
    fsApi: {
      ...fs,
      rename: async (source, target) => {
        if (failNextRename) {
          failNextRename = false;
          throw Object.assign(new Error("injected rename failure"), { code: "EIO" });
        }
        return fs.rename(source, target);
      },
    },
  });
  const target = path.join(directory, "job.json");

  await store.writeJson(target, { revision: 1 });
  failNextRename = true;
  await assert.rejects(store.writeJson(target, { revision: 2 }), (error) => {
    assert.equal(error.code, "VECTORIZE_STORAGE_IO");
    assert.equal(error.causeCode, "EIO");
    assert.equal(error.cause.message, "injected rename failure");
    return true;
  });
  assert.deepEqual(JSON.parse(await fs.readFile(target, "utf8")), { revision: 1 });
  assert.deepEqual((await fs.readdir(directory)).sort(), ["job.json"]);

  await store.writeJson(target, { revision: 3 });
  assert.deepEqual(JSON.parse(await fs.readFile(target, "utf8")), { revision: 3 });

  await Promise.all([
    store.writeJson(target, { revision: 4 }),
    store.writeJson(target, { revision: 5 }),
  ]);
  assert.deepEqual(JSON.parse(await fs.readFile(target, "utf8")), { revision: 5 });
});

test("Vectorize JSON reads distinguish missing files, corrupt JSON and filesystem errors", async (t) => {
  const directory = await temporaryDirectory(t);
  const store = createVectorizeJsonStore();
  const missingPath = path.join(directory, "missing.json");
  assert.deepEqual(await store.readJson(missingPath), { found: false, value: undefined });
  assert.deepEqual(await store.readDirectory(missingPath, { withFileTypes: true }), []);

  const corruptPath = path.join(directory, "corrupt.json");
  await fs.writeFile(corruptPath, "{", "utf8");
  await assert.rejects(store.readJson(corruptPath), (error) => {
    assert.equal(error.code, "VECTORIZE_JSON_CORRUPT");
    assert.ok(error.cause instanceof SyntaxError);
    return true;
  });

  const ioStore = createVectorizeJsonStore({
    fsApi: {
      ...fs,
      readFile: async () => { throw Object.assign(new Error("injected read failure"), { code: "EACCES" }); },
      readdir: async () => { throw Object.assign(new Error("injected scan failure"), { code: "EIO" }); },
    },
  });
  await assert.rejects(ioStore.readJson(missingPath), (error) => {
    assert.equal(error.code, "VECTORIZE_STORAGE_IO");
    assert.equal(error.causeCode, "EACCES");
    return true;
  });
  await assert.rejects(ioStore.readDirectory(directory), (error) => {
    assert.equal(error.code, "VECTORIZE_STORAGE_IO");
    assert.equal(error.causeCode, "EIO");
    return true;
  });
});

test("Vectorize lifecycle persists the report before publishing completion and forwards cancel to the scheduler", async () => {
  const service = await fs.readFile(new URL("../tools/vectorize-service.mjs", import.meta.url), "utf8");
  assert.doesNotMatch(service, /persistChain/);
  assert.match(service, /await writeReport\(\{ \.\.\.job, \.\.\.completion \}\);\s*reportPrepared = true;\s*await update\(job, completion\);/u);
  assert.match(service, /signal: controller\.signal,/u);
  assert.match(service, /executeJob\(jobId\)\.catch\(\(cause\) => reportDetachedExecutionFailure\(jobId, cause\)\)/u);
  assert.match(service, /job\.prompt === String\(prompt \|\| ""\)\.slice\(0, 600\)/u);
  assert.match(service, /if \(childSettled\) releaseRegistration\(release\)/u);
  assert.match(service, /timeoutMs = PROCESS_TIMEOUT_MS/u);
  assert.match(service, /stdoutTruncated/u);
  assert.doesNotMatch(service, /spawnSync|runSync/u);
  assert.match(service, /await run\("ffmpeg"/u);
  assert.match(service, /importlib\.util\.find_spec/u);
});
