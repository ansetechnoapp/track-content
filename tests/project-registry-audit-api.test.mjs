import assert from "node:assert/strict";
import test from "node:test";
import {
  capcutInventoryUnavailableNotice,
  readProjectRegistryApi,
  validateCapcutInventoryResponse,
} from "../tools/project-registry-audit-api.mjs";

function timeoutError() {
  return new DOMException("The operation was aborted due to timeout", "TimeoutError");
}

function normalizeWindowsPath(value) {
  return String(value || "").replaceAll("/", "\\").replace(/\\+$/u, "").toLowerCase();
}

const capcutRoot = "C:\\Users\\kevin\\AppData\\Local\\CapCut\\User Data\\Projects\\com.lveditor.draft";

test("a transient source timeout is retried and can recover", async () => {
  let calls = 0;
  const result = await readProjectRegistryApi({
    url: "http://127.0.0.1:8789/health/liveness",
    fetchImpl: async () => {
      calls += 1;
      if (calls === 1) throw timeoutError();
      return new Response(JSON.stringify({ ready: true }), { status: 200 });
    },
    validate: (body) => body.ready ? body : null,
    retryDelayMs: 0,
  });

  assert.equal(result.status, "available");
  assert.equal(result.attempts, 2);
  assert.equal(calls, 2);
});

test("a repeated timeout remains a timeout and is never labeled as a CapCut root mismatch", async () => {
  let calls = 0;
  const result = await readProjectRegistryApi({
    url: "http://127.0.0.1:8789/api/capcut/control/projects",
    fetchImpl: async () => { calls += 1; throw timeoutError(); },
    validate: (body) => body.projects,
    retryDelayMs: 0,
  });

  assert.equal(result.status, "unavailable");
  assert.equal(result.failureKind, "timeout");
  assert.equal(result.attempts, 2);
  assert.equal(calls, 2);
  assert.equal(capcutInventoryUnavailableNotice({ healthAvailable: true, failureKind: result.failureKind }), null);
});

test("only an observed path outside managed CapCut roots gets the root-mismatch notice", async () => {
  const result = await readProjectRegistryApi({
    url: "http://127.0.0.1:8789/api/capcut/control/projects",
    fetchImpl: async () => new Response(JSON.stringify({
      inventoryReady: true,
      projects: [{ projectPath: "D:\\Other\\draft" }],
    }), { status: 200 }),
    validate: (body) => validateCapcutInventoryResponse(body, [capcutRoot], normalizeWindowsPath),
    retryDelayMs: 0,
  });

  assert.equal(result.failureKind, "outside-managed-roots");
  assert.match(
    capcutInventoryUnavailableNotice({ healthAvailable: true, failureKind: result.failureKind }),
    /racines de brouillons gérées/u,
  );
});

test("a malformed inventory response is not classified as a root mismatch", async () => {
  const result = await readProjectRegistryApi({
    url: "http://127.0.0.1:8789/api/capcut/control/projects",
    fetchImpl: async () => new Response(JSON.stringify({ inventoryReady: true, projects: [{ draftId: "id" }] }), { status: 200 }),
    validate: (body) => validateCapcutInventoryResponse(body, [capcutRoot], normalizeWindowsPath),
    retryDelayMs: 0,
  });

  assert.equal(result.failureKind, "invalid-response");
  assert.equal(capcutInventoryUnavailableNotice({ healthAvailable: true, failureKind: result.failureKind }), null);
});
