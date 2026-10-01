import assert from "node:assert/strict";
import { Readable } from "node:stream";
import { after, test } from "node:test";
import { mkdtemp, rm } from "node:fs/promises";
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

test("artifact API accepts every existing tool module that persists results", async () => {
  const toolIds = [
    "speech", "captures", "voice", "audio", "capcut", "reuse", "comparison", "motion",
    "dynamic-text", "quiz-video", "frame-animation", "visual-variation", "compilation",
    "hyperframes", "vectorize",
  ];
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
