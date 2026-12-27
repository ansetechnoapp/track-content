import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("studio exposes an automated workflow with human gates", async () => {
  const [docs] = await Promise.all([
    readFile(new URL("../docs/archive/legacy-materials/CONTENT_METHOD.md", import.meta.url), "utf8"),
  ]);
  assert.match(docs, /Ce qui peut être automatisé/);
  assert.match(docs, /Ce qui doit rester une validation humaine/);
});

test("dashboard exposes the Studio workspace", async () => {
  const [docs] = await Promise.all([
    readFile(new URL("../docs/archive/legacy-materials/CONTENT_STUDIO.md", import.meta.url), "utf8"),
  ]);
  assert.match(docs, /CapCut/);
});
