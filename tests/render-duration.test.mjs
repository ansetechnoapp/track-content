import assert from "node:assert/strict";
import test from "node:test";

import { validateRenderedDuration } from "../tools/render-duration.mjs";

test("duration accepts a finite stream duration, then a finite format fallback", () => {
  assert.equal(validateRenderedDuration("12.5", "12.5", 12.5, 30), 12.5);
  assert.equal(validateRenderedDuration("N/A", "12.5", 12.5, 30), 12.5);
  assert.equal(validateRenderedDuration("0", "12.5", 12.5, 30), 12.5);
});

test("duration rejects missing or non-finite FFprobe values", () => {
  for (const [stream, format] of [["N/A", "N/A"], [undefined, undefined], ["", null], ["Infinity", "NaN"]]) {
    assert.throws(() => validateRenderedDuration(stream, format, 12.5, 30), /aucune durée.*finie et positive/u);
  }
});

test("duration rejects invalid expectations and material mismatches", () => {
  assert.throws(() => validateRenderedDuration("12.5", null, Number.NaN, 30), /durée ou la cadence attendue/u);
  assert.throws(() => validateRenderedDuration("12.5", null, 12.5, 0), /durée ou la cadence attendue/u);
  assert.throws(() => validateRenderedDuration("13", null, 12.5, 30), /ne correspond pas/u);
});

test("duration supports a caller-supplied tolerance for media container padding", () => {
  assert.equal(
    validateRenderedDuration("12.5", null, 12.5, 30, { toleranceSeconds: 1024 / 48_000 }),
    12.5,
  );
  assert.throws(
    () => validateRenderedDuration("12.53", null, 12.5, 30, { toleranceSeconds: 0.02 }),
    /ne correspond pas/u,
  );
  assert.throws(
    () => validateRenderedDuration("12.5", null, 12.5, 30, { toleranceSeconds: -1 }),
    /tolérance de durée/u,
  );
});
