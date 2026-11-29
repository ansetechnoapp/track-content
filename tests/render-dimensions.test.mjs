import assert from "node:assert/strict";
import test from "node:test";

import {
  renderOutputDimensions,
  validateEncodedDimensions,
  validateRenderSourceDimensions,
  validateRenderedDimensions,
} from "../tools/render-dimensions.mjs";

test("preview dimensions cap landscape and portrait 1080p at 360 px on the short side", () => {
  assert.deepEqual(renderOutputDimensions(1920, 1080, true), {
    width: 640,
    height: 360,
    scale: 1 / 3,
  });
  assert.deepEqual(renderOutputDimensions(1080, 1920, true), {
    width: 360,
    height: 640,
    scale: 1 / 3,
  });
});

test("already-small 144p and 240p portrait and landscape inputs are not enlarged", () => {
  for (const dimensions of [
    [144, 256],
    [256, 144],
    [240, 426],
    [426, 240],
  ]) {
    assert.deepEqual(renderOutputDimensions(...dimensions, true), {
      width: dimensions[0],
      height: dimensions[1],
      scale: 1,
    });
  }
});

test("odd preview sources become even without exceeding either source side", () => {
  const large = renderOutputDimensions(1001, 701, true);
  assert.deepEqual(large, { width: 514, height: 360, scale: 514 / 1001 });
  assert.equal(large.width % 2, 0);
  assert.equal(large.height % 2, 0);
  assert.ok(large.width <= 1001);
  assert.ok(large.height <= 701);

  const small = renderOutputDimensions(425, 239, true);
  assert.deepEqual(small, { width: 424, height: 238, scale: 238 / 239 });
  assert.ok(small.width <= 425);
  assert.ok(small.height <= 239);
});

test("preview output never exceeds the 360 px short-side cap", () => {
  const output = renderOutputDimensions(2560, 1440, true);
  assert.deepEqual(output, { width: 640, height: 360, scale: 0.25 });
  assert.ok(Math.min(output.width, output.height) <= 360);
});

test("creative preview profiles use 360, 450, or 540 px without changing the source ratio", () => {
  assert.deepEqual(renderOutputDimensions(1920, 1080, true, { maxShortSidePx: 450 }), {
    width: 800,
    height: 450,
    scale: 450 / 1080,
  });
  assert.deepEqual(renderOutputDimensions(1920, 1080, true, { maxShortSidePx: 540 }), {
    width: 960,
    height: 540,
    scale: 540 / 1080,
  });
  assert.equal(validateRenderedDimensions(960, 540, 960, 540, true, 540), true);
  assert.throws(() => renderOutputDimensions(1920, 1080, true, { maxShortSidePx: 720 }), /360 et 540/u);
});

test("working preview tiers support 144p and 240p when allowWorkingTiers is enabled", () => {
  assert.deepEqual(
    renderOutputDimensions(1920, 1080, true, { maxShortSidePx: 144, allowWorkingTiers: true }),
    { width: 256, height: 144, scale: 144 / 1080 },
  );
  assert.deepEqual(
    renderOutputDimensions(1920, 1080, true, { maxShortSidePx: 240, allowWorkingTiers: true }),
    { width: 426, height: 240, scale: 426 / 1920 },
  );
  assert.equal(validateRenderedDimensions(426, 240, 426, 240, true, 240), true);
});

test("final dimensions remain unchanged", () => {
  assert.deepEqual(renderOutputDimensions(1920, 1080, false), {
    width: 1920,
    height: 1080,
    scale: 1,
  });
});

test("source and encoded dimensions reject invalid values", () => {
  assert.deepEqual(validateRenderSourceDimensions(1920, 1080), { width: 1920, height: 1080 });
  assert.deepEqual(validateEncodedDimensions(640, 360), { width: 640, height: 360 });
  assert.throws(() => validateRenderSourceDimensions(0, 1080), /entiers entre 1 et 8192/u);
  assert.throws(() => validateRenderSourceDimensions(8193, 1080), /entiers entre 1 et 8192/u);
  assert.throws(() => validateEncodedDimensions(641, 360), /doivent être paires/u);
  assert.throws(() => validateEncodedDimensions(3842, 2160), /entre 2 et 3840 px/u);
  assert.throws(() => renderOutputDimensions(1, 1080, true), /au moins 2 px par côté/u);
});

test("extreme ratios that cannot retain 2 px on both encoded sides are rejected", () => {
  assert.throws(
    () => renderOutputDimensions(8192, 2, true),
    /respecter le ratio source tout en gardant au moins 2 px par côté/u,
  );
});

test("rendered previews must match prepared even dimensions and respect the cap", () => {
  assert.equal(validateRenderedDimensions(360, 640, 360, 640, true), true);
  assert.throws(
    () => validateRenderedDimensions(362, 640, 362, 640, true),
    /petit côté de l’aperçu dépasse 360 px/u,
  );
  assert.throws(
    () => validateRenderedDimensions(360, 640, 358, 640, true),
    /ne correspond pas aux dimensions préparées/u,
  );
});
