import assert from "node:assert/strict";
import test from "node:test";
import { buildIntervalTimestamps } from "../tools/contact-sheet-service.mjs";

test("interval captures include the beginning and the end in chronological order", () => {
  assert.deepEqual(buildIntervalTimestamps(61, 5), [0, 5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60, 61]);
});

test("interval captures avoid duplicate timestamps when the interval reaches the end", () => {
  assert.deepEqual(buildIntervalTimestamps(60, 10), [0, 10, 20, 30, 40, 50, 60]);
});

test("invalid capture intervals are rejected", () => {
  assert.throws(() => buildIntervalTimestamps(60, 0), /compris entre 0,1 et 300/);
  assert.throws(() => buildIntervalTimestamps(60, 301), /compris entre 0,1 et 300/);
});
