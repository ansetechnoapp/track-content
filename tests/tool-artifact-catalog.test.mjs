import assert from "node:assert/strict";
import { Readable } from "node:stream";
import { after, test } from "node:test";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import os from "node:os";
import path from "node:path";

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

function response() {
  return {
    status: 0,
    headers: {},
    body: "",
    writeHead(status, headers) { this.status = status; this.headers = headers; },
    end(body) { this.body = body || ""; },
  };
}

test("artifact API accepts all 18 native tool module IDs", async () => {
  const toolIds = [
    "speech", "captures", "voice", "audio", "capcut", "reuse", "comparison", "motion",
    "dynamic-text", "quiz-video", "frame-animation", "visual-variation", "compilation",
    "hyperframes", "vectorize", "scripts", "dossiers", "media",
  ];
  assert.equal(new Set(toolIds).size, 18, "the API parity list must contain 18 unique modules");
  const nativeCatalog = await readFile(new URL("../native/track-content-desktop/src/tool_catalog.rs", import.meta.url), "utf8");
  const catalogIds = [...nativeCatalog.matchAll(/module!\(\s*"([^\"]+)"/g)].map((match) => match[1]);
  assert.equal(catalogIds.length, 18, "the native catalog must expose 18 modules through module! invocations");
  assert.deepEqual(new Set(toolIds), new Set(catalogIds), "artifact persistence and the native catalog must cover the same modules");

  const domainSource = await readFile(new URL("../app/domain/tools-workspace.ts", import.meta.url), "utf8");
  const domainToolIdBlock = domainSource.match(/export type ToolId =([\s\S]*?);/)?.[1] || "";
  const domainIds = [...domainToolIdBlock.matchAll(/"([^\"]+)"/g)].map((match) => match[1]);
  assert.deepEqual(new Set(toolIds), new Set(domainIds), "the shared web domain must type every registered result module");

  for (const [fileName, declaration] of [
    ["tools-result-center.tsx", "ARTIFACT_LABELS"],
    ["tools-operations-panel.tsx", "LABELS"],
  ]) {
    const source = await readFile(new URL(`../app/components/${fileName}`, import.meta.url), "utf8");
    const block = source.match(new RegExp(`const ${declaration}:[\\s\\S]*?= \\{([\\s\\S]*?)\\n\\};`))?.[1] || "";
    const labelIds = [...block.matchAll(/^\s*(?:"([^\"]+)"|([a-z][a-z-]*))\s*:/gm)]
      .map((match) => match[1] || match[2]);
    assert.deepEqual(new Set(toolIds), new Set(labelIds), `${fileName} must label every registered result module`);
  }

  for (const [index, toolId] of toolIds.entries()) {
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
  assert.deepEqual(new Set(JSON.parse(list.body).artifacts.map((artifact) => artifact.toolId)), new Set(toolIds));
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
