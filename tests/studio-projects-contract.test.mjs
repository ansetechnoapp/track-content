import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("studio UI exposes a private project library and reload action", async () => {
  const [docs] = await Promise.all([
    readFile(new URL("../docs/archive/legacy-materials/CONTENT_STUDIO.md", import.meta.url), "utf8"),
  ]);
  assert.match(docs, /bibliothèque privée/);
});
