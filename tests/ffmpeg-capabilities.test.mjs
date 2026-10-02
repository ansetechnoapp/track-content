import assert from "node:assert/strict";
import test from "node:test";
import { parseFfmpegFilterNames } from "../tools/ffmpeg-capabilities.mjs";

test("FFmpeg filter parsing accepts current two-flag and legacy three-flag listings", () => {
  const output = [
    " .. fps                 V->V       Force constant framerate.",
    " .. pad                 V->V       Pad the input video.",
    " .. scale              V->V       Scale the input video.",
    " TSC drawbox            V->V       Draw a colored box.",
    " T. volume              A->A       Change volume.",
    "This line is not a filter entry.",
  ].join("\n");

  assert.deepEqual([...parseFfmpegFilterNames(output)], ["fps", "pad", "scale", "drawbox", "volume"]);
});
