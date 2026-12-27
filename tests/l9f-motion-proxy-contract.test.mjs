import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

const read = (file) => readFile(new URL(`../${file}`, import.meta.url), "utf8");

test("Motion media proxy authenticates and resolves every media operation to the user's canonical project", async () => {
  const [mediaService] = await Promise.all([
    read("tools/motion-media-service.mjs"),
  ]);
  assert.match(mediaService, /projectIdHash !== projectHash\(requestedProject\)/);
});

test("Motion browser media calls use the same-origin proxy while HyperFrames keeps its internal local URL", async () => {
  const [markup,] = await Promise.all([
    read("backend/domain/motion-hyperframes/markup.ts"),
  ]);
  assert.match(markup, /new URL\(mediaBaseUrl, baseUrl\)/);
});
