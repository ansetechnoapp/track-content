import assert from "node:assert/strict";
import test from "node:test";

import { appendAgentRunLog, MAX_AGENT_RUN_LOG_LINE_CHARACTERS, MAX_AGENT_RUN_LOG_LINES } from "../tools/agent-run-log.mjs";
import { parseAgentScriptRunResponse } from "../app/domain/agent-scripts.ts";

function makeRun(overrides = {}) {
  return {
    runId: "agent-run-test",
    projectId: "project-test",
    scriptId: "video.preflight",
    scriptType: "workflow",
    status: "completed",
    dryRun: false,
    resources: { profile: "light", memoryMiB: 256, cpuThreads: 1, locks: [] },
    inputs: {},
    commandPreview: [],
    steps: [],
    logs: [],
    createdAt: "2026-10-24T00:00:00.000Z",
    ...overrides,
  };
}

test("runner helper records lines dropped by the 500-line cap", () => {
  const run = makeRun({ logsTruncated: false, droppedLogLines: 0, droppedLogCharacters: 0 });
  const message = Array.from({ length: MAX_AGENT_RUN_LOG_LINES + 1 }, (_, index) => `line-${index}`).join("\n");

  appendAgentRunLog(run, "stdout", message, { now: () => "2026-10-24T01:00:00.000Z" });

  assert.equal(run.logs.length, MAX_AGENT_RUN_LOG_LINES);
  assert.equal(run.logs[0].message, "line-1");
  assert.equal(run.logs.at(-1).message, `line-${MAX_AGENT_RUN_LOG_LINES}`);
  assert.equal(run.droppedLogLines, 1);
  assert.equal(run.droppedLogCharacters, 0);
  assert.equal(run.logsTruncated, true);
});

test("runner helper counts characters removed from an overlong line", () => {
  const run = makeRun({ logsTruncated: false, droppedLogLines: 0, droppedLogCharacters: 0 });

  appendAgentRunLog(run, "stderr", "x".repeat(MAX_AGENT_RUN_LOG_LINE_CHARACTERS + 7));

  assert.equal(run.logs[0].message.length, MAX_AGENT_RUN_LOG_LINE_CHARACTERS);
  assert.equal(run.droppedLogLines, 0);
  assert.equal(run.droppedLogCharacters, 7);
  assert.equal(run.logsTruncated, true);
});

test("old run snapshots without truncation metadata remain readable and unmarked until a loss is observed", () => {
  const oldRun = makeRun({ logs: [{ timestamp: "2026-10-24T00:00:00.000Z", stream: "system", message: "legacy" }] });

  const parsed = parseAgentScriptRunResponse({ run: oldRun });
  appendAgentRunLog(parsed, "system", "continued", { now: () => "2026-10-24T01:00:00.000Z" });

  assert.equal(parsed.logs.length, 2);
  assert.equal(parsed.logsTruncated, undefined);
  assert.equal(parsed.droppedLogLines, undefined);
  assert.equal(parsed.droppedLogCharacters, undefined);
  assert.equal(parsed.logs[0].message, "legacy");
});

test("old run snapshots accept the optional counters when a new truncation is observed", () => {
  const oldRun = makeRun({
    logs: Array.from({ length: MAX_AGENT_RUN_LOG_LINES }, (_, index) => ({
      timestamp: "2026-10-24T00:00:00.000Z",
      stream: "stdout",
      message: `line-${index}`,
    })),
  });
  const parsed = parseAgentScriptRunResponse({ run: oldRun });

  appendAgentRunLog(parsed, "system", "new line", { now: () => "2026-10-24T01:00:00.000Z" });
  const updated = parseAgentScriptRunResponse({ run: parsed });

  assert.equal(updated.logs.length, MAX_AGENT_RUN_LOG_LINES);
  assert.equal(updated.logsTruncated, true);
  assert.equal(updated.droppedLogLines, 1);
  assert.equal(updated.droppedLogCharacters, undefined);
});
