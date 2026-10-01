import assert from "node:assert/strict";
import { mkdtemp, mkdir, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";

import { inspectCapcutProject, resolveCapcutCutPreview } from "../tools/capcut-control-service.mjs";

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
      videos: [
        { id: "MEDIA-0", path: "C:/media/plan-0.mp4" },
        { id: "MEDIA-1", path: "C:/media/plan-1.mp4" },
        { id: "MEDIA-2", path: "C:/media/plan-2.mp4" },
      ],
      transitions: [{
        id: "TRANSITION-1",
        type: "transition",
        name: "Fondu test",
        category_name: "Flou",
        resource_id: "RESOURCE-1",
        duration: 33333,
        is_overlap: true,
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

  if (process.platform === "win32") {
    assert.equal(audit.capcut.detectable, true, `La détection Windows de CapCut doit fonctionner : ${audit.capcut.detectionError || "sans détail"}`);
  }
  assert.equal(audit.timelineFiles.length, 4);
  assert.equal(audit.mirrorsInSync, true);
  assert.equal(audit.aligned, true);
  assert.equal(audit.transitionRefCount, 2);
  assert.equal(audit.cuts[0].transitions.filter(Boolean).length, 2);
  assert.equal(audit.cuts[0].transitions[0].overlap, true);
  assert.equal(audit.cuts[1].transitions.filter(Boolean).length, 0);
  assert.equal(audit.tracks[0].coveragePercent, 50);
  assert.equal(audit.tracks[1].coveragePercent, 50);
});

test("resolves real before and after media positions for a raccord preview", async () => {
  const root = await mkdtemp(path.join(tmpdir(), "track-content-capcut-preview-"));
  await writeFile(path.join(root, "draft_content.json"), JSON.stringify(draftWithOutgoingTransition()), "utf8");

  const before = await resolveCapcutCutPreview(root, 1, "before", 0);
  const after = await resolveCapcutCutPreview(root, 1, "after", 0);

  assert.equal(before.filePath, "C:/media/plan-0.mp4");
  assert.equal(before.timestamp, 0.92);
  assert.equal(after.filePath, "C:/media/plan-1.mp4");
  assert.equal(after.timestamp, 1.08);
});
