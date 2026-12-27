import assert from "node:assert/strict";
import { Readable } from "node:stream";
import { after, test } from "node:test";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { parseToolArtifactListResponse, parseToolArtifactResponse } from "../backend/domain/tools-workspace.ts";
import { TOOL_IDS } from "../backend/domain/tool-catalog.ts";

const artifactRoot = await mkdtemp(path.join(os.tmpdir(), "track-content-artifacts-"));
const originalRoot = process.env.TRACK_TOOLS_ARTIFACT_ROOT;
process.env.TRACK_TOOLS_ARTIFACT_ROOT = artifactRoot;
const { handleToolArtifacts } = await import("../tools/tool-artifact-service.mjs");

after(async () => {
  if (originalRoot === undefined) delete process.env.TRACK_TOOLS_ARTIFACT_ROOT;
  else process.env.TRACK_TOOLS_ARTIFACT_ROOT = originalRoot;
  await rm(artifactRoot, { recursive: true, force: true });
});

function request(method, pathname, body) {
  const bytes = body === undefined ? [] : [Buffer.from(JSON.stringify(body), "utf8")];
  const stream = Readable.from(bytes);
  stream.method = method;
  stream.url = pathname;
  stream.headers = { "x-track-internal": "tools-v1", "x-track-owner": "artifact-catalog-test" };
  return stream;
}

function rawRequest(method, pathname, body) {
  const stream = Readable.from([Buffer.from(body, "utf8")]);
  stream.method = method;
  stream.url = pathname;
  stream.headers = { "x-track-internal": "tools-v1", "x-track-owner": "artifact-catalog-test" };
  return stream;
}

function response() {
  return {
    status: 0,
    headers: {},
    body: "",
    writeHead(status, headers) { this.status = status; this.headers = headers; },
    end(body) { this.body = body || ""; },
  };
}

test("artifact API accepts every active web origin while the native catalog remains a separate 12-module inventory", async () => {
  // L’inventaire natif est celui des invocations module! de tool_catalog.rs. Les écrans
  // L’ancien écran web Reuse, Quiz vidéo, Compilation rapide, Animation des captures,
  // Variations visuelles et Comparaison vidéo n’y figurent plus. Le module natif
  // `reuse` expose séparément le flux de conversion CapCut de l’atelier de montage.
  const nativeToolIds = [
    "speech", "captures", "audio", "capcut", "reuse", "motion",
    "dynamic-text",
    "hyperframes", "vectorize", "scripts", "dossiers", "media",
  ];
  assert.equal(new Set(nativeToolIds).size, 12, "the native catalog must contain 12 unique modules");
  const nativeCatalog = await readFile(new URL("../native/track-content-desktop/src/tool_catalog.rs", import.meta.url), "utf8");
  const catalogIds = [...nativeCatalog.matchAll(/module!\(\s*"([^"]+)"/g)].map((match) => match[1]);
  assert.equal(catalogIds.length, 12, "the native catalog must expose 12 modules through module! invocations");
  assert.deepEqual(new Set(nativeToolIds), new Set(catalogIds), "the declared native inventory must match its Rust catalog");

  const domainSource = await readFile(new URL("../backend/domain/tools-workspace.ts", import.meta.url), "utf8");
  assert.match(domainSource, /\(TOOL_IDS as readonly string\[\]\)\.includes/);
  const webToolIds = [...TOOL_IDS];
  assert.equal(new Set(webToolIds).size, 12, "the shared web catalog must contain 12 active tool origins");
  const artifactService = await readFile(new URL("../tools/tool-artifact-service.mjs", import.meta.url), "utf8");
  const serviceIdsBlock = artifactService.match(/const TOOL_IDS = new Set\(\[([^\]]+)\]\)/)?.[1] || "";
  const serviceIds = [...serviceIdsBlock.matchAll(/"([^"]+)"/g)].map((match) => match[1]);
  assert.deepEqual(new Set(webToolIds), new Set(serviceIds), "service allowlist and typed web catalog must stay aligned");

  const sessionSource = await readFile(new URL("../app/features/studio/studio-session.ts", import.meta.url), "utf8");
  assert.match(sessionSource, /export type StudioTool = ToolId/);
  assert.match(sessionSource, /new Set<StudioTool>\(TOOL_IDS\)/);

  for (const [fileName, declaration] of [
    ["tools-result-center.tsx", "ARTIFACT_LABELS"],
    ["tools-operations-panel.tsx", "LABELS"],
  ]) {
    const source = await readFile(new URL(`../app/components/${fileName}`, import.meta.url), "utf8");
    const block = source.match(new RegExp(`const ${declaration}:[\\s\\S]*?= \\{([\\s\\S]*?)\\n\\};`))?.[1] || "";
    const labelIds = [...block.matchAll(/^\s*(?:"([^"]+)"|([a-z][a-z-]*))\s*:/gm)]
      .map((match) => match[1] || match[2]);
    assert.ok(webToolIds.every((id) => labelIds.includes(id)), `${fileName} must label every registered result module`);
  }

  for (const [index, toolId] of webToolIds.entries()) {
    const res = response();
    const handled = await handleToolArtifacts(request("POST", "/api/tools/artifacts?projectId=parity-check", {
      artifactId: `catalog-${index}`,
      toolId,
      kind: "json",
      name: `${toolId}.json`,
      mimeType: "application/json",
      data: { ok: true },
    }), res);
    assert.equal(handled, true, `${toolId} route handled`);
    assert.equal(res.status, 201, `${toolId} is accepted`);
    assert.equal(JSON.parse(res.body).artifact.toolId, toolId);
  }

  const list = response();
  await handleToolArtifacts(request("GET", "/api/tools/artifacts?projectId=parity-check"), list);
  assert.equal(list.status, 200);
  assert.deepEqual(new Set(JSON.parse(list.body).artifacts.map((artifact) => artifact.toolId)), new Set(webToolIds));
});

test("artifact API continues to reject unknown tool module IDs", async () => {
  const res = response();
  const handled = await handleToolArtifacts(request("POST", "/api/tools/artifacts?projectId=parity-check", {
    artifactId: "unknown-module",
    toolId: "unknown-tool",
    kind: "json",
    name: "unknown.json",
    mimeType: "application/json",
    data: { ok: true },
  }), res);
  assert.equal(handled, true);
  assert.equal(res.status, 422);
  assert.match(JSON.parse(res.body).error, /Outil d’origine invalide/);
});

test("artifact API returns a client error for invalid JSON", async () => {
  const res = response();
  const handled = await handleToolArtifacts(rawRequest("POST", "/api/tools/artifacts?projectId=invalid-json", "{"), res);
  assert.equal(handled, true);
  assert.equal(res.status, 400);
  assert.match(JSON.parse(res.body).error, /JSON valide/);
});

test("artifact service responses satisfy the client runtime contract", async () => {
  const created = response();
  await handleToolArtifacts(request("POST", "/api/tools/artifacts?projectId=response-contract", {
    artifactId: "response-contract-item",
    toolId: "voice",
    kind: "json",
    name: "résultat.json",
    mimeType: "application/json",
    data: { values: [1, "ok", null] },
    metadata: { nested: { source: "local" } },
  }), created);
  assert.equal(created.status, 201);
  assert.equal(parseToolArtifactResponse(JSON.parse(created.body)).downloadUrl, "/api/tools/artifacts/response-contract-item?projectId=response-contract");

  const listed = response();
  await handleToolArtifacts(request("GET", "/api/tools/artifacts?projectId=response-contract"), listed);
  assert.deepEqual(
    parseToolArtifactListResponse(JSON.parse(listed.body)).map((artifact) => artifact.artifactId),
    ["response-contract-item"],
  );
});

test("voice review decisions share one validated and serialized approval event", async () => {
  for (const choiceId of ["voice-a", "voice-b"]) {
    const item = response();
    await handleToolArtifacts(request("POST", "/api/tools/artifacts?projectId=review-sync", {
      artifactId: `review-${choiceId}`,
      toolId: "voice",
      kind: "audio",
      name: `${choiceId}.mp3`,
      mimeType: "audio/mpeg",
      data: { audioUrl: `/production/${choiceId}.mp3` },
      review: { status: "pending", groupId: "review-batch", choiceId },
      metadata: { action: "voice-audition", reviewStatus: "pending", reviewGroupId: "review-batch", reviewChoiceId: choiceId },
    }), item);
    assert.equal(item.status, 201);
  }

  const decide = (choiceId) => request("POST", "/api/tools/artifacts?projectId=review-sync", {
    artifactId: `decision-${choiceId}`,
    toolId: "voice",
    kind: "json",
    name: `Décision ${choiceId}`,
    mimeType: "application/json",
    data: { schema_version: 1, reviewGroupId: "review-batch", reviewChoiceId: choiceId, decision: "approved", artifactIds: [`review-${choiceId}`] },
    metadata: { action: "voice-review-decision", reviewGroupId: "review-batch", reviewChoiceId: choiceId, decision: "approved" },
  });
  const responses = [response(), response()];
  await Promise.all([
    handleToolArtifacts(decide("voice-a"), responses[0]),
    handleToolArtifacts(decide("voice-b"), responses[1]),
  ]);
  assert.deepEqual(responses.map((item) => item.status).sort(), [201, 409]);

  const list = response();
  await handleToolArtifacts(request("GET", "/api/tools/artifacts?projectId=review-sync"), list);
  const artifacts = JSON.parse(list.body).artifacts;
  assert.equal(artifacts.filter((item) => item.metadata.action === "voice-review-decision").length, 1);
});

test("voice review decision requires the exact current audio artifact set and is idempotent", async () => {
  const audio = response();
  await handleToolArtifacts(request("POST", "/api/tools/artifacts?projectId=narration-review", {
    artifactId: "full-narration-audio",
    toolId: "voice",
    kind: "audio",
    name: "Narration complète.mp3",
    mimeType: "audio/mpeg",
    data: { audioUrl: "/production/narration.mp3" },
    review: { status: "pending", groupId: "narration-request", choiceId: "full-narration" },
    metadata: { action: "voice-narration", reviewStatus: "pending", reviewGroupId: "narration-request", reviewChoiceId: "full-narration" },
  }), audio);
  assert.equal(audio.status, 201);

  const decisionBody = (artifactId, ids) => ({
    artifactId,
    toolId: "voice",
    kind: "json",
    name: "Validation de narration",
    mimeType: "application/json",
    data: { schema_version: 1, reviewGroupId: "narration-request", reviewChoiceId: "full-narration", decision: "approved", artifactIds: ids },
    metadata: { action: "voice-review-decision", reviewGroupId: "narration-request", reviewChoiceId: "full-narration", decision: "approved" },
  });
  const mismatch = response();
  await handleToolArtifacts(request("POST", "/api/tools/artifacts?projectId=narration-review", decisionBody("wrong-decision", ["other-audio"])), mismatch);
  assert.equal(mismatch.status, 422);

  const saved = response();
  await handleToolArtifacts(request("POST", "/api/tools/artifacts?projectId=narration-review", decisionBody("narration-approved", ["full-narration-audio"])), saved);
  assert.equal(saved.status, 201);
  const retry = response();
  await handleToolArtifacts(request("POST", "/api/tools/artifacts?projectId=narration-review", decisionBody("narration-approved-retry", ["full-narration-audio"])), retry);
  assert.equal(retry.status, 200);
  assert.equal(JSON.parse(retry.body).idempotent, true);
  assert.equal(JSON.parse(retry.body).artifact.artifactId, "narration-approved");
});
