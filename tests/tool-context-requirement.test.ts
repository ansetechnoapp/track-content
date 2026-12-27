import assert from "node:assert/strict";
import test from "node:test";
import { TOOL_IDS, toolContextRequirement } from "../backend/domain/tool-catalog.ts";

test("local project tools do not require a CapCut draft", () => {
  for (const tool of ["media", "vectorize", "hyperframes", "motion-hyperframes"] as const) {
    assert.equal(toolContextRequirement(tool), "project");
  }
  assert.equal(toolContextRequirement("dossiers"), "none");
});

test("CapCut tools retain their opening guard", () => {
  for (const tool of TOOL_IDS.filter((id) => !["media", "vectorize", "hyperframes", "motion-hyperframes", "dossiers"].includes(id))) {
    assert.equal(toolContextRequirement(tool), "capcut", tool);
  }
});
