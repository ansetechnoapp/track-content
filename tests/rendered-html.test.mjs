import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("starter preview infrastructure is removed from the finished site", async () => {
  const [packageJson,] = await Promise.all([
    readFile(new URL("../package.json", import.meta.url), "utf8"),
  ]);
  assert.doesNotMatch(packageJson, /react-loading-skeleton/);
});
