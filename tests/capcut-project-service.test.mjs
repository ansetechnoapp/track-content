import assert from "node:assert/strict";
import { mkdtemp, mkdir, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";

import { discoverCapcutProjects, findCapcutMedia, mapSourceRangesToTimeline, mapSourceRangesToTimelines, matchSourceToCapcut, normalizePath } from "../tools/capcut-project-service.mjs";

test("normalizes Windows path aliases before grouping physical media", () => {
  assert.equal(normalizePath("C:/media/one/../source.mp4"), normalizePath("\\\\?\\C:\\media\\source.mp4"));
  assert.equal(normalizePath("C:/media/source.mp4"), "c:\\media\\source.mp4");
});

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
  assert.match(projects[0].materials[0].mediaId, /^media-group-/);
  assert.equal(projects[0].materials[0].fileName, "Craftsman Cabin.mp4");
  assert.deepEqual(projects[0].materials[0].materialIds, ["MEDIA-1"]);
  assert.equal(projects[0].materials[0].occurrenceCount, 1);
  assert.deepEqual(projects[0].materials[0].trackIndexes, [0]);
  assert.equal(projects[0].materials[0].occurrences[0].materialId, "MEDIA-1");
  assert.equal(projects[0].materials[0].occurrences[0].trackId, "TRACK-1");
  assert.equal(projects[0].materials[0].occurrences[0].segmentId, "0");
  const match = matchSourceToCapcut({ name: "Craftsman Cabin.mp4", duration: 1268 }, projects);
  assert.equal(match.confident, true);
  assert.equal(match.best?.project.projectPath, projectPath);
  assert.equal(match.best?.score, 55);
  const mapping = mapSourceRangesToTimeline(match.best.project, [{ start: 110, end: 120 }], sourcePath);
  assert.equal(mapping.trackIndex, 0);
  assert.deepEqual(mapping.ranges, [{ start: 10, end: 20 }]);
});

test("groups repeated CapCut material ids by physical path without merging same names from different paths", async () => {
  const root = await mkdtemp(path.join(tmpdir(), "track-content-capcut-grouped-"));
  const projectPath = path.join(root, "grouped");
  await mkdir(projectPath, { recursive: true });
  const sourceA = path.join(root, "a", "same-name.mp4");
  const sourceB = path.join(root, "b", "same-name.mp4");
  const intro = path.join(root, "intro.webm");
  await mkdir(path.dirname(sourceA), { recursive: true });
  await mkdir(path.dirname(sourceB), { recursive: true });
  await Promise.all([writeFile(sourceA, "a"), writeFile(sourceB, "b"), writeFile(intro, "intro")]);
  const materials = [
    ...Array.from({ length: 12 }, (_, index) => ({ id: `A-${index}`, path: sourceA, material_name: "same-name.mp4", duration: 10_000_000, width: 720, height: 1280 })),
    ...Array.from({ length: 12 }, (_, index) => ({ id: `B-${index}`, path: sourceB, material_name: "same-name.mp4", duration: 10_000_000, width: 720, height: 1280 })),
    { id: "INTRO", path: intro, material_name: "intro.webm", duration: 5_000_000, width: 720, height: 1280 },
  ];
  const tracks = [
    { id: "A-TRACK", type: "video", segments: Array.from({ length: 12 }, (_, index) => ({ material_id: `A-${index}`, target_timerange: { start: index * 1_000_000, duration: 1_000_000 }, source_timerange: { start: 0, duration: 1_000_000 } })) },
    { id: "B-TRACK", type: "video", segments: Array.from({ length: 12 }, (_, index) => ({ material_id: `B-${index}`, target_timerange: { start: index * 1_000_000, duration: 1_000_000 }, source_timerange: { start: 0, duration: 1_000_000 } })) },
    { id: "INTRO-TRACK", type: "video", segments: [{ material_id: "INTRO", target_timerange: { start: 0, duration: 5_000_000 }, source_timerange: { start: 0, duration: 5_000_000 } }] },
  ];
  await writeFile(path.join(projectPath, "draft_content.json"), JSON.stringify({ id: "GROUPED", version: 360000, duration: 12_000_000, fps: 30, tracks, materials: { videos: materials } }), "utf8");

  const [project] = await discoverCapcutProjects([root]);
  assert.equal(project.materials.length, 3);
  const groupedA = project.materials.find((material) => material.path === sourceA);
  const groupedB = project.materials.find((material) => material.path === sourceB);
  const groupedIntro = project.materials.find((material) => material.path === intro);
  assert.equal(groupedA?.occurrenceCount, 12);
  assert.deepEqual(groupedA?.trackIndexes, [0]);
  assert.equal(groupedA?.materialIds.length, 12);
  assert.equal(groupedB?.occurrenceCount, 12);
  assert.deepEqual(groupedB?.trackIndexes, [1]);
  assert.equal(groupedIntro?.occurrenceCount, 1);
  assert.equal(groupedA?.fileName, "same-name.mp4");
  assert.equal(groupedB?.fileName, "same-name.mp4");
  assert.notEqual(groupedA?.mediaId, groupedB?.mediaId);
  assert.equal(findCapcutMedia(project, groupedA.materialIds[0])?.mediaId, groupedA.mediaId);
  assert.equal(findCapcutMedia(project, groupedA.mediaId)?.mediaId, groupedA.mediaId);
});

test("keeps paths resolvable when older CapCut materials use material_id", async () => {
  const root = await mkdtemp(path.join(tmpdir(), "track-content-capcut-legacy-material-id-"));
  const projectPath = path.join(root, "legacy");
  const sourcePath = path.join(root, "legacy-source.mp4");
  await mkdir(projectPath, { recursive: true });
  await writeFile(sourcePath, "fixture");
  await writeFile(path.join(projectPath, "draft_content.json"), JSON.stringify({
    id: "LEGACY-MATERIAL-ID",
    version: 360000,
    duration: 5_000_000,
    fps: 30,
    tracks: [{ id: "VIDEO", type: "video", segments: [{
      material_id: "LEGACY-MEDIA-1",
      target_timerange: { start: 0, duration: 5_000_000 },
      source_timerange: { start: 0, duration: 5_000_000 },
    }] }],
    materials: { videos: [{ material_id: "LEGACY-MEDIA-1", path: sourcePath, material_name: "legacy-source.mp4", duration: 5_000_000, width: 720, height: 1280 }] },
  }), "utf8");

  const [project] = await discoverCapcutProjects([root]);
  assert.equal(project.materials[0].materialIds[0], "LEGACY-MEDIA-1");
  assert.equal(project.timelineMappings[0].segments[0].materialPath, sourcePath);
  assert.deepEqual(mapSourceRangesToTimelines(project, [{ start: 1, end: 2 }], sourcePath).trackIndexes, [0]);
});

test("resolves either CapCut material id alias without losing occurrence details", async () => {
  const root = await mkdtemp(path.join(tmpdir(), "track-content-capcut-material-aliases-"));
  const projectPath = path.join(root, "aliases");
  const sourcePath = path.join(root, "alias-source.mp4");
  await mkdir(projectPath, { recursive: true });
  await writeFile(sourcePath, "fixture");
  await writeFile(path.join(projectPath, "draft_content.json"), JSON.stringify({
    id: "ALIASES",
    version: 360000,
    duration: 5_000_000,
    fps: 30,
    tracks: [{ id: "TRACK-ALIAS", type: "video", segments: [{
      id: "SEGMENT-ALIAS",
      material_id: "LEGACY-ALIAS",
      target_timerange: { start: 0, duration: 5_000_000 },
      source_timerange: { start: 0, duration: 5_000_000 },
    }] }],
    materials: { videos: [{ id: "PRIMARY-ALIAS", material_id: "LEGACY-ALIAS", path: sourcePath, material_name: "alias-source.mp4", duration: 5_000_000, width: 720, height: 1280 }] },
  }), "utf8");

  const [project] = await discoverCapcutProjects([root]);
  assert.deepEqual(project.materials[0].materialIds, ["PRIMARY-ALIAS", "LEGACY-ALIAS"]);
  assert.equal(project.materials[0].occurrenceCount, 1);
  assert.equal(project.materials[0].occurrences[0].trackId, "TRACK-ALIAS");
  assert.equal(project.materials[0].occurrences[0].segmentId, "SEGMENT-ALIAS");
  assert.equal(findCapcutMedia(project, "LEGACY-ALIAS")?.mediaId, project.materials[0].mediaId);
  assert.equal(mapSourceRangesToTimelines(project, [{ start: 1, end: 2 }], sourcePath).trackIndex, 0);
});

test("does not resolve an ambiguous CapCut material id across different paths", async () => {
  const root = await mkdtemp(path.join(tmpdir(), "track-content-capcut-ambiguous-material-"));
  const projectPath = path.join(root, "ambiguous");
  const sourceA = path.join(root, "a.mp4");
  const sourceB = path.join(root, "b.mp4");
  await mkdir(projectPath, { recursive: true });
  await Promise.all([writeFile(sourceA, "a"), writeFile(sourceB, "b")]);
  await writeFile(path.join(projectPath, "draft_content.json"), JSON.stringify({
    id: "AMBIGUOUS",
    version: 360000,
    duration: 1_000_000,
    fps: 30,
    tracks: [{ id: "TRACK", type: "video", segments: [{ material_id: "SHARED-ID", target_timerange: { start: 0, duration: 1_000_000 }, source_timerange: { start: 0, duration: 1_000_000 } }] }],
    materials: { videos: [
      { id: "SHARED-ID", path: sourceA, material_name: "a.mp4", duration: 1_000_000, width: 720, height: 1280 },
      { id: "SHARED-ID", path: sourceB, material_name: "b.mp4", duration: 1_000_000, width: 720, height: 1280 },
    ] },
  }), "utf8");

  const [project] = await discoverCapcutProjects([root]);
  assert.equal(findCapcutMedia(project, "SHARED-ID"), null);
  assert.equal(project.timelineMappings[0].segments[0].materialPath, "");
  assert.deepEqual(mapSourceRangesToTimelines(project, [{ start: 0, end: 1 }], sourceA).trackIndexes, []);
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

test("maps a grouped source to all matching video tracks and merges duplicate ranges", () => {
  const project = {
    fps: 30,
    timelineMappings: [0, 1, 2].map((index) => ({
      index,
      type: "video",
      segments: [{
        materialPath: index === 2 ? "C:/media/other.mp4" : "C:/media/source.mp4",
        targetStart: index === 0 ? 0 : index === 1 ? 20 : 40,
        targetDuration: 10,
        sourceStart: 0,
        sourceDuration: 10,
      }],
    })),
  };

  const mapping = mapSourceRangesToTimelines(project, [{ start: 2, end: 4 }], "C:/media/source.mp4");
  assert.deepEqual(mapping.trackIndexes, [0, 1]);
  assert.deepEqual(mapping.ranges, [{ start: 2, end: 4 }, { start: 22, end: 24 }]);
  assert.equal(mapping.trackMappings.length, 2);
});

test("does not map a known source path onto unrelated video tracks", () => {
  const project = {
    fps: 30,
    timelineMappings: [{
      index: 0,
      type: "video",
      segments: [{
        materialPath: "C:/media/other.mp4",
        targetStart: 0,
        targetDuration: 10,
        sourceStart: 0,
        sourceDuration: 10,
      }],
    }],
  };

  assert.deepEqual(mapSourceRangesToTimelines(project, [{ start: 2, end: 4 }], "C:/media/source.mp4"), {
    trackIndex: null,
    trackIndexes: [],
    trackMappings: [],
    ranges: [],
  });
});
