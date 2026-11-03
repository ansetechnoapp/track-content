import assert from "node:assert/strict";
import test from "node:test";

import {
  canvasStyleFrameRenderProof,
  isSameOriginMutation,
  renderDimensions,
  validateProjectDimensions,
  validateRenderDimensions,
  validateVideoColorRange,
} from "../tools/canvas-webcodecs-render.mjs";

test("Canvas/WebCodecs previews use the 360p short-side tier", () => {
  assert.deepEqual(
    renderDimensions({ width: 1080, height: 1920 }, "preview"),
    { width: 360, height: 640 },
  );
  assert.deepEqual(
    renderDimensions({ width: 1920, height: 1080 }, "preview"),
    { width: 640, height: 360 },
  );
});

test("Canvas/WebCodecs preview never upscales small input and finals keep source size", () => {
  assert.deepEqual(
    renderDimensions({ width: 360, height: 640 }, "preview"),
    { width: 360, height: 640 },
  );
  assert.deepEqual(
    renderDimensions({ width: 1080, height: 1920 }, "final"),
    { width: 1080, height: 1920 },
  );
});

test("Canvas/WebCodecs previews accept already-small sources without upscaling", () => {
  for (const dimensions of [
    { width: 144, height: 256 },
    { width: 240, height: 426 },
    { width: 256, height: 144 },
    { width: 426, height: 240 },
  ]) {
    const source = validateProjectDimensions(dimensions.width, dimensions.height, "preview");
    assert.deepEqual(renderDimensions(source, "preview"), source);
    assert.deepEqual(validateRenderDimensions(source, "preview"), source);
  }
});

test("Canvas/WebCodecs final output retains its 360 px minimum", () => {
  assert.deepEqual(
    validateRenderDimensions({ width: 360, height: 640 }, "final"),
    { width: 360, height: 640 },
  );
  assert.throws(
    () => validateProjectDimensions(358, 640, "final"),
    /comprise entre 360 et 3840 px/u,
  );
  assert.throws(
    () => validateRenderDimensions({ width: 240, height: 426 }, "final"),
    /comprise entre 360 et 3840 px/u,
  );
  assert.throws(
    () => validateProjectDimensions(1, 256, "preview"),
    /comprise entre 2 et 3840 px/u,
  );
});

test("Canvas/WebCodecs accepts mutation requests only from its exact same origin", () => {
  const origin = "http://127.0.0.1:43123";
  const request = (headers = {}) => ({ headers });

  assert.equal(isSameOriginMutation(request({ origin, "sec-fetch-site": "same-origin" }), origin), true);
  assert.equal(isSameOriginMutation(request({ origin: `${origin}/`, "sec-fetch-site": "same-origin" }), origin), false);
  assert.equal(isSameOriginMutation(request({ origin }), origin), false);
  assert.equal(isSameOriginMutation(request({ "sec-fetch-site": "same-origin" }), origin), false);
  assert.equal(isSameOriginMutation(request({ origin, "sec-fetch-site": "same-site" }), origin), false);
  assert.equal(isSameOriginMutation(request({ origin, "sec-fetch-site": "cross-site" }), origin), false);
});

test("Canvas/WebCodecs output must declare limited BT.709 video range", () => {
  assert.equal(validateVideoColorRange({ color_range: "tv" }), "tv");
  assert.throws(() => validateVideoColorRange({ color_range: "pc" }), /plage couleur limitée tv/u);
  assert.throws(() => validateVideoColorRange({}), /plage couleur limitée tv.*absente/u);
});

test("Canvas style-frame proof records a visible isolated OSR target", () => {
  assert.deepEqual(canvasStyleFrameRenderProof({
    renderMode: "cef_osr",
    targetId: "renderer-page",
    rendererHostTargetId: "renderer-host",
    visibilityState: "visible",
  }, "cef_osr"), {
    renderMode: "cef_osr",
    renderSurface: "CanvasRenderer CEF windowless",
    renderTargetId: "renderer-page",
    rendererHostTargetId: "renderer-host",
    rendererVisibilityState: "visible",
  });
});

test("Canvas style-frame proof identifies the tools iframe host and preserves unknown visibility", () => {
  assert.deepEqual(canvasStyleFrameRenderProof({
    renderMode: "tools_iframe",
    targetId: "tools-host",
    rendererHostTargetId: "tools-host",
  }, "tools_iframe"), {
    renderMode: "tools_iframe",
    renderSurface: "Outils web CEF iframe",
    renderTargetId: "tools-host",
    rendererHostTargetId: "tools-host",
    rendererVisibilityState: null,
  });
});

test("Canvas style-frame proof rejects mismatched mode, target, or hidden OSR surface", () => {
  assert.throws(() => canvasStyleFrameRenderProof({
    renderMode: "cef_osr", targetId: "page", rendererHostTargetId: "host", visibilityState: "visible",
  }, "tools_iframe"), /ne correspond pas/u);
  assert.throws(() => canvasStyleFrameRenderProof({
    renderMode: "cef_osr", targetId: "host", rendererHostTargetId: "host", visibilityState: "visible",
  }, "cef_osr"), /distincte de son hôte/u);
  assert.throws(() => canvasStyleFrameRenderProof({
    renderMode: "cef_osr", targetId: "page", rendererHostTargetId: "host", visibilityState: "hidden",
  }, "cef_osr"), /distincte de son hôte/u);
  assert.throws(() => canvasStyleFrameRenderProof({
    renderMode: "tools_iframe", targetId: "other-page", rendererHostTargetId: "tools-host",
  }, "tools_iframe"), /héberge son iframe/u);
});
