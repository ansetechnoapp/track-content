import assert from "node:assert/strict";
import test from "node:test";
import { waitForAgentScriptRun } from "../tools/agent-script-run-wait.mjs";

test("the CLI wait helper returns terminal run states without another poll", async () => {
  for (const status of ["completed", "failed", "cancelled"]) {
    let calls = 0;
    const result = await waitForAgentScriptRun("owner-a", "project-a", "agent-run-terminal", async () => {
      calls += 1;
      return { runId: "agent-run-terminal", status };
    }, { timeoutMs: 500, statusReadTimeoutMs: 100 });

    assert.equal(result.status, status);
    assert.equal(calls, 1);
  }
});

test("the CLI wait helper polls through progress until a terminal state", async () => {
  const states = ["queued", "running", "completed"];
  let calls = 0;
  const result = await waitForAgentScriptRun("owner-a", "project-a", "agent-run-progress", async () => ({
    runId: "agent-run-progress",
    status: states[calls++],
  }), {
    timeoutMs: 1_000,
    statusReadTimeoutMs: 100,
    initialPollIntervalMs: 1,
    maxPollIntervalMs: 2,
  });

  assert.equal(result.status, "completed");
  assert.equal(calls, 3);
});

test("overall wait timeout leaves the run queryable and includes a status command", async () => {
  await assert.rejects(
    waitForAgentScriptRun("owner-a", "project-a", "agent-run-stuck", async () => ({ status: "running" }), {
      timeoutMs: 12,
      statusReadTimeoutMs: 6,
      initialPollIntervalMs: 1,
      maxPollIntervalMs: 1,
    }),
    (error) => {
      assert.equal(error.code, "AGENT_RUN_WAIT_TIMEOUT");
      assert.equal(error.runId, "agent-run-stuck");
      assert.match(error.message, /dernier état : running/);
      assert.match(error.message, /status agent-run-stuck --project-id project-a/);
      assert.match(error.message, /Le run continue/);
      return true;
    },
  );
});

test("a stalled status read is bounded and does not cancel the run", async () => {
  let receivedSignal;
  await assert.rejects(
    waitForAgentScriptRun("owner-a", "project-a", "agent-run-stalled-read", ({ signal }) => {
      receivedSignal = signal;
      return new Promise(() => {});
    }, {
      timeoutMs: 500,
      statusReadTimeoutMs: 8,
      initialPollIntervalMs: 1,
      maxPollIntervalMs: 1,
    }),
    (error) => {
      assert.equal(error.code, "AGENT_RUN_STATUS_READ_TIMEOUT");
      assert.match(error.message, /Le run peut continuer/);
      assert.match(error.message, /status agent-run-stalled-read/);
      return true;
    },
  );
  assert.equal(receivedSignal.aborted, true);
});

test("missing runs and invalid timeout settings are reported distinctly", async () => {
  await assert.rejects(
    waitForAgentScriptRun("owner-a", "project-a", "agent-run-missing", async () => null, { timeoutMs: 100 }),
    /agent-run-missing est introuvable/,
  );
  await assert.rejects(
    waitForAgentScriptRun("owner-a", "project-a", "agent-run-invalid", async () => ({ status: "running" }), { timeoutMs: 0 }),
    RangeError,
  );
});
