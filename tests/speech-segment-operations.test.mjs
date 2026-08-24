import assert from "node:assert/strict";
import test from "node:test";
import { buildNonSpeechSegments, subtractProtectedSegments } from "../tools/speech-segment-operations.mjs";

test("the export keeps only intervals outside confirmed speech", () => {
  assert.deepEqual(
    buildNonSpeechSegments(10, [
      { start: 2, end: 4 },
      { start: 6, end: 7 },
    ]),
    [
      { start: 0, end: 2 },
      { start: 4, end: 6 },
      { start: 7, end: 10 },
    ],
  );
});

test("overlapping speech intervals cannot reintroduce spoken material", () => {
  assert.deepEqual(
    buildNonSpeechSegments(8, [
      { start: 1, end: 3 },
      { start: 2.5, end: 5 },
    ]),
    [
      { start: 0, end: 1 },
      { start: 5, end: 8 },
    ],
  );
});

test("manual protected intervals survive the final speech verification", () => {
  assert.deepEqual(
    subtractProtectedSegments(
      [{ start: 1, end: 9 }],
      [{ start: 3, end: 6 }],
    ),
    [
      { start: 1, end: 3 },
      { start: 6, end: 9 },
    ],
  );
});

test("fully protected and too-short verification intervals are ignored", () => {
  assert.deepEqual(
    subtractProtectedSegments(
      [{ start: 0, end: 4 }, { start: 7, end: 8 }],
      [{ start: -1, end: 5 }, { start: 7, end: 8 }],
    ),
    [],
  );
});
