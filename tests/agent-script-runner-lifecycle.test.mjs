import assert from "node:assert/strict";
import test from "node:test";
import { activeRunId, executeDefinition, executeRun } from "../tools/agent-script-runner.mjs";
import { getAgentScript } from "../tools/agent-script-registry.mjs";

function makeRun(runId) {
  const now = new Date().toISOString();
  return {
    runId,
    projectId: "l10a-project",
    scriptId: "video.preflight",
    scriptType: "workflow",
    status: "queued",
    dryRun: true,
    inputs: {},
    resources: {},
    commandPreview: [],
    steps: [],
    logs: [],
    createdAt: now,
    updatedAt: now,
    controller: null,
  };
}

test("a running-state persistence failure becomes a terminal failed run and cleans up", async () => {
  const run = makeRun("agent-run-l10a-initial-persist");
  const persisted = [];
  let attempts = 0;

  const result = await executeRun(run, "l10a-owner", getAgentScript("video.preflight"), {
    persist: async (currentRun) => {
      attempts += 1;
      if (attempts === 1) throw Object.assign(new Error("disque indisponible"), { code: "EIO" });
      persisted.push({ status: currentRun.status, error: currentRun.error });
    },
  });

  assert.equal(attempts, 2);
  assert.equal(result.status, "failed");
  assert.match(result.error, /disque indisponible/);
  assert.match(result.logs.at(-1).message, /disque indisponible/);
  assert.deepEqual(persisted, [{ status: "failed", error: result.error }]);
  assert.equal(result.controller, undefined);
  assert.notEqual(activeRunId, run.runId);
});

test("a failed terminal snapshot is surfaced as a failed run and retried once", async () => {
  const run = makeRun("agent-run-l10a-final-persist");
  const persistedStatuses = [];
  let attempts = 0;

  const result = await executeRun(run, "l10a-owner", getAgentScript("video.preflight"), {
    persist: async (currentRun) => {
      attempts += 1;
      if (attempts === 2) throw Object.assign(new Error("volume plein"), { code: "ENOSPC" });
      persistedStatuses.push(currentRun.status);
    },
  });

  assert.equal(attempts, 3);
  assert.equal(result.status, "failed");
  assert.match(result.error, /volume plein/);
  assert.ok(result.logs.some((entry) => /statut terminal n’a pas pu être sauvegardé/.test(entry.message)));
  assert.deepEqual(persistedStatuses, ["running", "failed"]);
  assert.notEqual(activeRunId, run.runId);
});

test("a workflow cannot execute a disabled child script", async () => {
  const run = makeRun("agent-run-l10a-disabled-child");
  const workflow = {
    id: "test.workflow",
    type: "workflow",
    steps: [{
      scriptId: "capcut.production-export",
      label: "Export CapCut",
      inputs: { manifestPath: "C:\\temp\\manifest.json" },
    }],
  };

  await assert.rejects(
    executeDefinition(workflow, run, "l10a-owner", new AbortController(), null, {}, async () => undefined),
    /ne vérifie pas la liaison canonique projectId\/draftId/,
  );
  assert.deepEqual(run.logs.map((entry) => entry.message), ["Étape : Export CapCut"]);
});
