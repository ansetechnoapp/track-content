import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("legacy environment URLs redirect into the unified studio", async () => {
  const paths = [
    ["../app/v2/page.tsx", 'redirectLegacy("production"'],
    ["../app/v3/page.tsx", 'redirectLegacy("idea"'],
    ["../app/v4/page.tsx", 'redirectLegacy("atlas"'],
    ["../app/v2/dola/page.tsx", 'redirectLegacy("operations"'],
    ["../app/v2/dola/matrice/page.tsx", 'view: "matrix"'],
    ["../app/v2/dola/validation/page.tsx", 'view: "validation"'],
    ["../app/v2/motion/page.tsx", 'redirectLegacy("motion"'],
    ["../app/v2/speech/page.tsx", 'tool: "speech"'],
    ["../app/v2/captures/page.tsx", 'tool: "captures"'],
    ["../app/v2/voice/page.tsx", 'tool: "voice"'],
    ["../app/v2/capcut/page.tsx", 'tool: "capcut"'],
    ["../app/v2/guide/page.tsx", 'tool: "guide"'],
    ["../app/v2/analyse-cto/page.tsx", 'tool: "analyse-cto"'],
  ];
  for (const [path, marker] of paths) {
    const source = await readFile(new URL(path, import.meta.url), "utf8");
    assert.match(source, /redirectLegacy/);
    assert.match(source, new RegExp(marker.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")));
  }
});

test("the unified shell owns every environment and keeps the existing tools mounted", async () => {
  const source = await readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8");
  for (const marker of ["ContentThoughtTreeV3", "ContentProductionStudio", "DolaOperationsDeck", "MotionStudio", "ContentAtlasV4", "CapCutSpeechStudio", "VideoCapture", "VoicePolishPanel", "CapCutControlRoom", "CtoAuditReport"]) {
    assert.match(source, new RegExp(marker));
  }
  assert.match(source, /history\[replace \? "replaceState" : "pushState"\]/);
  assert.match(source, /features\/studio\/studio-session/);
  assert.match(source, /visitedTools/);
  assert.match(source, /studio-tool-environments/);
  assert.match(source, /key=\{activeProjectId\}/);
});
