import assert from "node:assert/strict";
import test from "node:test";

import {
  appendAgentRunLog,
  MAX_AGENT_RUN_LOG_LINE_CHARACTERS,
  MAX_AGENT_RUN_LOG_LINES,
  MAX_AGENT_RUN_LOG_STRUCTURED_LINE_CHARACTERS,
} from "../tools/agent-run-log.mjs";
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

test("runner helper preserves bounded Audacity run-file JSON above the ordinary line cap", () => {
  const run = makeRun({ scriptId: "audacity.run-files" });
  const runRoot = `C:\\Users\\kevin\\AppData\\Local\\TrackContent\\Desktop\\artifacts\\audacity-pipeline\\${"0".repeat(36)}\\${"1".repeat(36)}\\${"2".repeat(36)}`;
  const kinds = ["source", "manifest", "report", "report-claire", "report-secours", "audio-naturelle", "audio-claire", "audio-secours", "srt", "cues"];
  const files = kinds.map((kind, index) => ({
    kind,
    name: `sortie-${kind}-${index}.json`,
    mimeType: kind.startsWith("audio") || kind === "source" ? "audio/wav" : "application/json",
    storageRef: `${runRoot}\\sortie-${kind}-${index}.json`,
    sizeBytes: 123_456_789,
    sha256: "a".repeat(64),
    available: true,
  }));
  const message = JSON.stringify({
    format: "track-content-audacity-run-files-v1",
    schemaVersion: 1,
    projectId: "0".repeat(36),
    runId: "2".repeat(36),
    files,
  });

  assert.ok(message.length > MAX_AGENT_RUN_LOG_LINE_CHARACTERS);
  assert.ok(message.length < MAX_AGENT_RUN_LOG_STRUCTURED_LINE_CHARACTERS);
  appendAgentRunLog(run, "stdout", message, {
    maxLineCharacters: MAX_AGENT_RUN_LOG_STRUCTURED_LINE_CHARACTERS,
  });

  assert.equal(run.logs[0].message, message);
  assert.equal(run.droppedLogCharacters, undefined);
  assert.equal(run.logsTruncated, undefined);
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
