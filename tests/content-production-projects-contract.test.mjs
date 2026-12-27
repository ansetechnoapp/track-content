import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("content production projects persist the complete editable graph", async () => {
  const [mediaService, ] = await Promise.all([
    readFile(new URL("../tools/production-media-service.mjs", import.meta.url), "utf8"),
    
  ]);
  assert.match(mediaService, /function capcutLinkInvariantError/);
  assert.match(mediaService, /const invariantError = capcutLinkInvariantError\(project\)/);
  assert.match(mediaService, /project\.capcutDrafts = \[\]/);
  assert.match(mediaService, /liaison CapCut non reprise/);
});

test("Studio and CapCut links are one-to-one and require an exact title", async () => {
  const [domain, speechServer,] = await Promise.all([
    readFile(new URL("../backend/domain/content-production.ts", import.meta.url), "utf8"),
    readFile(new URL("../tools/speech-removal-server.mjs", import.meta.url), "utf8"),
  ]);
  assert.match(domain, /exactTitleCapcutDrafts/);
  assert.match(speechServer, /const rawTitle = String\(payload\?\.title/);
  assert.match(speechServer, /const rawTitle = typeof payload\.title === "string"/);
  assert.match(speechServer, /title !== rawTitle/);
  assert.match(speechServer, /title\.length > 120/);
  assert.match(speechServer, /const requestId = typeof payload\.requestId === "string"/);
  assert.match(speechServer, /POST \/api\/capcut\/comparison\/create start requestId=/);
  assert.match(speechServer, /clé de création CapCut.*409/);
});
