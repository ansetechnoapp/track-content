import assert from "node:assert/strict";
import { mkdtemp, mkdir, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";

import { discoverCapcutProjects, mapSourceRangesToTimeline, matchSourceToCapcut } from "../tools/capcut-project-service.mjs";

test("discovers CapCut drafts and matches a rush by name and duration", async () => {
  const root = await mkdtemp(path.join(tmpdir(), "track-content-capcut-"));
  const projectPath = path.join(root, "0820");
  await mkdir(path.join(projectPath, "Timelines", "DRAFT-1"), { recursive: true });
  await mkdir(path.join(root, ".recycle_bin", "deleted"), { recursive: true });
  const sourcePath = path.join(root, "Craftsman Cabin.mp4");
  await writeFile(sourcePath, "fixture");
  const draft = {
    id: "DRAFT-1",
    version: 360000,
    duration: 75_000_000,
    fps: 30,
    platform: { app_source: "cc", app_version: "9.2.0", os: "windows" },
    tracks: [{ id: "TRACK-1", type: "video", segments: [{
      material_id: "MEDIA-1",
      target_timerange: { start: 0, duration: 100_000_000 },
      source_timerange: { start: 100_000_000, duration: 100_000_000 },
    }] }],
    materials: { videos: [{ id: "MEDIA-1", path: sourcePath, material_name: "Craftsman Cabin.mp4", duration: 1_268_000_000, width: 640, height: 360 }] },
  };
  await writeFile(path.join(projectPath, "draft_content.json"), JSON.stringify(draft), "utf8");
  await writeFile(path.join(root, ".recycle_bin", "deleted", "draft_content.json"), JSON.stringify({ ...draft, id: "DELETED" }), "utf8");
  const projects = await discoverCapcutProjects([root]);
  assert.equal(projects.length, 1);
  assert.equal(projects[0].projectPath, projectPath);
  const match = matchSourceToCapcut({ name: "Craftsman Cabin.mp4", duration: 1268 }, projects);
  assert.equal(match.confident, true);
  assert.equal(match.best?.project.projectPath, projectPath);
  assert.equal(match.best?.score, 55);
  const mapping = mapSourceRangesToTimeline(match.best.project, [{ start: 110, end: 120 }], sourcePath);
  assert.equal(mapping.trackIndex, 0);
  assert.deepEqual(mapping.ranges, [{ start: 10, end: 20 }]);
});

test("uses CapCut root metadata for names, ids, duration and display order", async () => {
  const root = await mkdtemp(path.join(tmpdir(), "track-content-capcut-meta-"));
  const makeDraft = (folder, id) => ({
    id: `CONTENT-${id}`,
    version: 360000,
    duration: 1_000_000,
    fps: 30,
    tracks: [{ id: `TRACK-${id}`, type: "video", segments: [] }],
    materials: { videos: [] },
  });
  const metadata = [];
  for (const [index, name] of ["2-copie", "old", "1", "2"].entries()) {
    const projectPath = path.join(root, name);
    await mkdir(projectPath, { recursive: true });
    await writeFile(path.join(projectPath, "draft_content.json"), JSON.stringify(makeDraft(name, index)), "utf8");
    metadata.push({ draft_fold_path: projectPath.replaceAll("\\", "/"), draft_name: name, draft_id: `META-${index}`, tm_duration: (index + 1) * 1_000_000 });
  }
  await writeFile(path.join(root, "root_meta_info.json"), JSON.stringify({ all_draft_store: metadata }), "utf8");

  const projects = await discoverCapcutProjects([root]);
  assert.deepEqual(projects.map((project) => project.name), ["2-copie", "old", "1", "2"]);
  assert.equal(projects[0].draftId, "META-0");
  assert.equal(projects[0].duration, 1);
  assert.equal(projects[3].duration, 4);
});

test("does not claim a confident match when two drafts are indistinguishable", async () => {
  const root = await mkdtemp(path.join(tmpdir(), "track-content-capcut-"));
  const draft = (id) => ({
    id,
    version: 360000,
    duration: 75_000_000,
    fps: 30,
    platform: { app_source: "cc", app_version: "9.2.0", os: "windows" },
    tracks: [{ id: "TRACK-1", type: "video", segments: [] }],
    materials: { videos: [{ path: "C:/media/source.mp4", material_name: "source.mp4", duration: 1_268_000_000 }] },
  });
  for (const name of ["0820", "0820-copie"]) {
    const directory = path.join(root, name);
    await mkdir(directory, { recursive: true });
    await writeFile(path.join(directory, "draft_content.json"), JSON.stringify(draft(name)), "utf8");
  }
  const match = matchSourceToCapcut({ name: "source.mp4", duration: 1268 }, await discoverCapcutProjects([root]));
  assert.equal(match.confident, false);
  assert.equal(match.candidates.length, 2);
});

test("aligns mapped overlaps to CapCut frames and drops sub-frame ranges", () => {
  const project = {
    fps: 30,
    timelineMappings: [{
      index: 0,
      type: "video",
      segments: [{
        materialPath: "C:/media/source.mp4",
        targetStart: 0,
        targetDuration: 1 / 30,
        sourceStart: 10,
        sourceDuration: 1 / 30,
      }],
    }],
  };

  assert.deepEqual(
    mapSourceRangesToTimeline(project, [{ start: 10, end: 10.005 }], "C:/media/source.mp4").ranges,
    [],
  );
  assert.deepEqual(
    mapSourceRangesToTimeline(project, [{ start: 10, end: 10.02 }], "C:/media/source.mp4").ranges,
    [{ start: 0, end: 1 / 30 }],
  );
});

test("chooses the video track with the largest source overlap", () => {
  const project = {
    fps: 30,
    timelineMappings: [0, 1].map((index) => ({
      index,
      type: "video",
      segments: [{
        materialPath: "C:/media/source.mp4",
        targetStart: 0,
        targetDuration: 1,
        sourceStart: index === 0 ? 100 : 10,
        sourceDuration: 1,
      }],
    })),
  };

  const mapping = mapSourceRangesToTimeline(
    project,
    [{ start: 10.1, end: 10.9 }],
    "C:/media/source.mp4",
  );
  assert.equal(mapping.trackIndex, 1);
  assert.deepEqual(mapping.ranges, [{ start: 0.1, end: 0.9 }]);
});
