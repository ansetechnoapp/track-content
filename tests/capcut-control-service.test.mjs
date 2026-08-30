import assert from "node:assert/strict";
import { mkdtemp, mkdir, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";

import { inspectCapcutProject } from "../tools/capcut-control-service.mjs";

function draftWithOutgoingTransition() {
  const segment = (index, refs = []) => ({
    id: `SEGMENT-${index}`,
    material_id: `MEDIA-${index}`,
    target_timerange: { start: index * 1_000_000, duration: 1_000_000 },
    source_timerange: { start: index * 1_000_000, duration: 1_000_000 },
    extra_material_refs: refs,
  });
  const segments = [segment(0, ["TRANSITION-1"]), segment(1), segment(2)];
  return {
    id: "DRAFT-1",
    version: 360000,
    duration: 3_000_000,
    fps: 30,
    platform: { app_source: "cc", app_version: "9.2.0", os: "windows" },
    tracks: [
      { id: "VIDEO-1", type: "video", segments },
      { id: "VIDEO-2", type: "video", segments: structuredClone(segments) },
    ],
    materials: {
      transitions: [{
        id: "TRANSITION-1",
        type: "transition",
        name: "Fondu test",
        category_name: "Flou",
        resource_id: "RESOURCE-1",
        duration: 33333,
        path: "C:/CapCut/Cache/transition",
      }],
    },
  };
}

test("audits transitions on the outgoing segment and counts every timeline mirror", async () => {
  const root = await mkdtemp(path.join(tmpdir(), "track-content-capcut-control-"));
  const nested = path.join(root, "Timelines", "DRAFT-1");
  await mkdir(nested, { recursive: true });
  const content = JSON.stringify(draftWithOutgoingTransition());
  for (const filePath of [
    path.join(root, "draft_content.json"),
    path.join(root, "template-2.tmp"),
    path.join(nested, "draft_content.json"),
    path.join(nested, "template-2.tmp"),
  ]) {
    await writeFile(filePath, content, "utf8");
  }

  const audit = await inspectCapcutProject(root);

  assert.equal(audit.timelineFiles.length, 4);
  assert.equal(audit.mirrorsInSync, true);
  assert.equal(audit.aligned, true);
  assert.equal(audit.transitionRefCount, 2);
  assert.equal(audit.cuts[0].transitions.filter(Boolean).length, 2);
  assert.equal(audit.cuts[1].transitions.filter(Boolean).length, 0);
  assert.equal(audit.tracks[0].coveragePercent, 50);
  assert.equal(audit.tracks[1].coveragePercent, 50);
});
