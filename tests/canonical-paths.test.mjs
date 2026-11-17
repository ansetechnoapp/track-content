import assert from "node:assert/strict";
import path from "node:path";
import test from "node:test";

import { isPathInside, relativePathOnDisk, samePathOnDisk } from "../tools/canonical-paths.mjs";

test("Windows canonical paths compare safely with ordinary paths", () => {
  const root = String.raw`C:\Users\tester\.track-content\TrackContent\Desktop\editing-studio\project\compositions\composition`;
  const canonicalRoot = path.win32.toNamespacedPath(root);
  const output = path.win32.join(root, ".cache", "motion", "cache.mp4");
  const canonicalOutput = path.win32.toNamespacedPath(output);

  assert.equal(samePathOnDisk(root, canonicalRoot, { platform: "win32" }), true);
  assert.equal(relativePathOnDisk(canonicalRoot, output, { platform: "win32" }), path.win32.join(".cache", "motion", "cache.mp4"));
  assert.equal(isPathInside(canonicalRoot, output, { platform: "win32" }), true);
  assert.equal(isPathInside(root, canonicalOutput, { platform: "win32" }), true);
  assert.equal(isPathInside(root, path.win32.toNamespacedPath(root + "-sibling"), { platform: "win32" }), false);
  assert.equal(isPathInside(root, canonicalRoot, { allowEqual: true, platform: "win32" }), true);
});
