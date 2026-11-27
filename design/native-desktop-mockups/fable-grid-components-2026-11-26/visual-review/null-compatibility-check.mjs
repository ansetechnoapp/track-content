import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import vm from "node:vm";
import { vectorRigMarkup } from "../../../../tools/studio-hyperframes-scene.mjs";

const root = new URL("../../../../", import.meta.url);
const grid = {
  kind: "grid",
  x: 10,
  y: 12,
  w: 80,
  h: 70,
  cols: 7,
  rows: 7,
  gap: 2.4,
  rx: 1.8,
  fill: "#B6D27B",
  wave_fill: "#C7FF3F",
  center_fill: "#8B5FF0",
  active_col: 3,
  active_row: 3,
  wave_speed: 2,
};
const legacy = { accent: "#C7FF3F", vectorRig: { elements: [grid] } };
const withNulls = {
  accent: legacy.accent,
  vectorRig: {
    elements: [{
      ...grid,
      center_band_size: null,
      wave_scale_min: null,
      wave_rotation_degrees: null,
      wave_phase_offset: null,
    }],
  },
};

const hyperframesAbsent = vectorRigMarkup(legacy, 0.25, 1);
const hyperframesNull = vectorRigMarkup(withNulls, 0.25, 1);
assert.equal(hyperframesNull, hyperframesAbsent, "HyperFrames null options must match omitted legacy options");
assert.equal((hyperframesNull.match(/<rect\b/gu) || []).length, 49);
assert.equal((hyperframesNull.match(/transform="rotate/gu) || []).length, 0);

const rendererUrl = new URL("../../../../native/track-content-desktop/src/editing_studio/composition-renderer.js", import.meta.url);
let rendererSource = await readFile(rendererUrl, "utf8");
const exportMarker = "  global.TCCompositionRenderer = {";
assert.ok(rendererSource.includes(exportMarker), "composition renderer export marker must be present");
rendererSource = rendererSource.replace(exportMarker, "  global.__paintVectorRig = paintVectorRig;\n" + exportMarker);
const sandbox = { window: {} };
vm.runInNewContext(rendererSource, sandbox, { filename: "composition-renderer.js" });

function renderCaptured(rig) {
  const calls = [];
  const shape = (method) => (...args) => {
    calls.push([method, ...args]);
    return {
      fill: (style) => { calls.push(["fill", style]); return this; },
      stroke: (style) => { calls.push(["stroke", style]); return this; },
    };
  };
  const graphics = { roundRect: shape("roundRect"), poly: shape("poly") };
  sandbox.window.__paintVectorRig(graphics, rig, { x: 0, y: 0, w: 700, h: 700 }, {
    accent: "#C7FF3F",
    surface: "#080808",
    border: "#292929",
    width: 700,
  }, 0.25, 1);
  return calls;
}

const pixiAbsent = renderCaptured({ elements: [grid] });
const pixiNull = renderCaptured({
  elements: [{
    ...grid,
    center_band_size: null,
    wave_scale_min: null,
    wave_rotation_degrees: null,
    wave_phase_offset: null,
  }],
});
assert.deepEqual(pixiNull, pixiAbsent, "Pixi composition renderer null options must match omitted legacy options");
assert.equal(pixiAbsent.filter(([method]) => method === "roundRect").length, 49);
assert.equal(pixiAbsent.filter(([method]) => method === "poly").length, 0);

console.log("OK: null and omitted Grid options produce identical legacy output in both JS renderers (49 cells, no rotation).");
