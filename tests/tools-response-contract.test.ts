import assert from "node:assert/strict";
import test from "node:test";
import { parseAgentScriptCatalogResponse, parseAgentScriptRunResponse } from "../app/domain/agent-scripts.ts";
import { parseToolArtifactListResponse, parseToolArtifactResponse } from "../backend/domain/tools-workspace.ts";
import { listAgentScripts } from "../tools/agent-script-registry.mjs";

const timestamp = "2026-10-07T12:00:00.000Z";

function artifact() {
  return {
    artifactId: "voice-audition-1",
    projectId: "project-1",
    toolId: "voice",
    name: "Audition · voix A",
    kind: "audio",
    mimeType: "audio/mpeg",
    data: { audioUrl: "/output/audition.mp3", audit: { durationSeconds: 4.2 } },
    prompt: "Texte de démonstration",
    review: { status: "pending", groupId: "batch-1", choiceId: "voice-a", requestedAt: timestamp },
    metadata: { action: "voice-audition", reviewGroupId: "batch-1", extra: { source: "local" } },
    createdAt: timestamp,
    updatedAt: timestamp,
    downloadUrl: "/api/tools/artifacts/voice-audition-1?projectId=project-1",
  };
}

function scriptDefinition() {
  return {
    id: "runtime.node-version",
    name: "Vérifier Node.js",
    type: "utility",
    family: "Diagnostic",
    description: "Confirme la disponibilité de Node.js.",
    agentRole: "diagnostic",
    language: "node",
    risk: "read",
    resources: { profile: "light", memoryMiB: 256, cpuThreads: 1, locks: [] },
    entrypoint: "node --version",
    commandPreview: "node --version",
    inputs: [{ id: "notes", label: "Notes", type: "textarea", hidden: true, step: 0.5 }],
    steps: [],
    outputs: ["Version Node.js dans le journal"],
    estimatedDurationSeconds: 2,
    reversible: true,
    desktopApprovalOnly: true,
    registerProjectArtifacts: true,
    timeoutSeconds: 90,
    gracefulCancellation: true,
    automaticMaintenance: false,
    reviewApprovalRequired: "audio.voice-review-status",
  };
}

function agentRun() {
  return {
    runId: "agent-run-1",
    processId: 1234,
    projectId: "project-1",
    scriptId: "runtime.node-version",
    scriptType: "utility",
    status: "completed",
    dryRun: false,
    resources: { profile: "light", memoryMiB: 256, cpuThreads: 1, locks: [] },
    inputs: { projectId: "project-1" },
    commandPreview: ["node", "--version"],
    steps: [{ stepId: "runtime.node-version", label: "Version Node.js", status: "completed", exitCode: 0 }],
    logs: [{ timestamp, stream: "stdout", message: "v22.13.0" }],
    createdAt: timestamp,
    startedAt: timestamp,
    completedAt: timestamp,
    updatedAt: timestamp,
    humanApproval: null,
  };
}

test("tool artifact response parsers accept service fields and persisted JSON metadata", () => {
  const item = artifact();
  assert.deepEqual(parseToolArtifactListResponse({ artifacts: [item] }), [item]);
  assert.deepEqual(parseToolArtifactResponse({ artifact: item }), item);
});

test("tool artifact response parsers reject malformed envelopes and rows", () => {
  assert.throws(() => parseToolArtifactListResponse({}), /artifacts/);
  assert.throws(() => parseToolArtifactListResponse({ artifacts: [{ ...artifact(), toolId: "unknown" }] }), /artifacts\[0\]\.toolId/);
  const missingData = artifact() as Record<string, unknown>;
  delete missingData.data;
  assert.throws(() => parseToolArtifactResponse({ artifact: missingData }), /artifact\.data/);
  assert.throws(() => parseToolArtifactResponse({ artifact: { ...artifact(), downloadUrl: undefined } }), /artifact\.downloadUrl/);
});

test("agent script parsers preserve actual catalog, run, and optional runtime fields", () => {
  const definition = scriptDefinition();
  const run = agentRun();
  const catalog = parseAgentScriptCatalogResponse({
    scripts: [definition],
    runs: [run],
    activeRunId: "agent-run-1",
    activeRunIds: ["agent-run-1"],
  });
  assert.deepEqual(catalog.scripts[0], definition);
  assert.deepEqual(catalog.runs[0], run);
  assert.equal(catalog.activeRunId, "agent-run-1");
  assert.deepEqual(catalog.activeRunIds, ["agent-run-1"]);
  assert.deepEqual(parseAgentScriptRunResponse({ run }), run);
});

test("current registry serialization conforms to the catalog contract", () => {
  const scripts = listAgentScripts();
  const catalog = parseAgentScriptCatalogResponse({ scripts, runs: [], activeRunId: "", activeRunIds: [] });
  assert.equal(catalog.scripts.length, scripts.length);
  assert.equal(catalog.scripts[0]?.commandPreview, scripts[0]?.commandPreview);
});

test("agent script parsers reject malformed catalog, definition, and run shapes", () => {
  assert.throws(() => parseAgentScriptCatalogResponse({ runs: [] }), /scripts/);
  assert.throws(() => parseAgentScriptCatalogResponse({ scripts: [{ ...scriptDefinition(), inputs: [{ id: "x", label: "X", type: "shell" }] }], runs: [] }), /scripts\[0\]\.inputs\[0\]\.type/);
  assert.throws(() => parseAgentScriptRunResponse({ run: { ...agentRun(), status: "unknown" } }), /run\.status/);
  assert.throws(() => parseAgentScriptRunResponse({ run: { ...agentRun(), commandPreview: "node --version" } }), /run\.commandPreview/);
});
