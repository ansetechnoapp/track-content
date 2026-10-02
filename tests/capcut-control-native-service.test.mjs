import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";
import { mkdtemp, mkdir, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import test from "node:test";

import { inspectNativeCapcutControlAudit, isAcceptedPythonResult, renderNativeCapcutCutPreviews } from "../tools/capcut-control-native-service.mjs";

test("Python CapCut adapters accept their explicit restore result contract", () => {
  assert.equal(isAcceptedPythonResult(0, { ok: true }), true);
  assert.equal(isAcceptedPythonResult(0, { operation: "restore" }, ["restore"]), true);
  assert.equal(isAcceptedPythonResult(0, { operation: "remove-all" }, ["restore"]), false);
  assert.equal(isAcceptedPythonResult(1, { operation: "restore" }, ["restore"]), false);
  assert.equal(isAcceptedPythonResult(0, null, ["restore"]), false);
});

function draft(title, draftId, mediaPaths = ["C:/media/a.mp4", "C:/media/b.mp4"]) {
  const segments = [0, 1].map((index) => ({
    id: `SEG-${index}`,
    material_id: `MEDIA-${index}`,
    target_timerange: { start: index * 1_000_000, duration: 1_000_000 },
    source_timerange: { start: 0, duration: 1_000_000 },
    extra_material_refs: [],
  }));
  return {
    id: draftId,
    name: title,
    version: 360000,
    duration: 2_000_000,
    fps: 30,
    tracks: [
      { id: "VIDEO-1", type: "video", segments: structuredClone(segments) },
      { id: "VIDEO-2", type: "video", segments: structuredClone(segments) },
    ],
    materials: { videos: [
      { id: "MEDIA-0", path: mediaPaths[0] },
      { id: "MEDIA-1", path: mediaPaths[1] },
    ], transitions: [] },
  };
}

async function createFixture({ duplicate = false } = {}) {
  const root = await mkdtemp(path.join(tmpdir(), "track-content-capcut-native-audit-"));
  const dataRoot = path.join(root, "Desktop");
  const capcutRoot = path.join(root, "CapCut", "Projects");
  const draftDirectory = path.join(capcutRoot, "draft-exact");
  await mkdir(dataRoot, { recursive: true });
  await mkdir(draftDirectory, { recursive: true });

  const content = JSON.stringify(draft("Exact project title", "DRAFT-EXACT"));
  await writeFile(path.join(draftDirectory, "draft_content.json"), content);
  await writeFile(path.join(draftDirectory, "template-2.tmp"), content);
  await writeFile(path.join(draftDirectory, "draft_meta_info.json"), JSON.stringify({
    draft_id: "DRAFT-EXACT",
    draft_name: "Exact project title",
  }));
  if (duplicate) {
    const duplicateDirectory = path.join(capcutRoot, "draft-duplicate");
    await mkdir(duplicateDirectory, { recursive: true });
    await writeFile(path.join(duplicateDirectory, "draft_content.json"), content);
    await writeFile(path.join(duplicateDirectory, "draft_meta_info.json"), JSON.stringify({
      draft_id: "DRAFT-EXACT",
      draft_name: "Exact project title",
    }));
  }

  const database = new DatabaseSync(path.join(dataRoot, "track-content.db"));
  database.exec(`
    CREATE TABLE projects(project_id TEXT PRIMARY KEY, title TEXT NOT NULL, archived_at_ms INTEGER);
    CREATE TABLE capcut_links(project_id TEXT PRIMARY KEY, draft_id TEXT NOT NULL, studio_title TEXT NOT NULL, capcut_title TEXT NOT NULL);
  `);
  database.prepare("INSERT INTO projects(project_id,title,archived_at_ms) VALUES(?,?,NULL)").run("project-1", "Exact project title");
  database.prepare("INSERT INTO capcut_links(project_id,draft_id,studio_title,capcut_title) VALUES(?,?,?,?)")
    .run("project-1", "DRAFT-EXACT", "Exact project title", "Exact project title");
  database.close();
  return { root, dataRoot, capcutRoot, draftDirectory };
}

test("native CapCut audit resolves the unique persistent draft link and remains read-only", async () => {
  const fixture = await createFixture();
  try {
    const before = await readFile(path.join(fixture.draftDirectory, "draft_content.json"));
    const result = await inspectNativeCapcutControlAudit({
      dataRoot: fixture.dataRoot,
      projectId: "project-1",
      draftId: "DRAFT-EXACT",
      projectTitle: "Exact project title",
      roots: [fixture.capcutRoot],
    });
    const after = await readFile(path.join(fixture.draftDirectory, "draft_content.json"));

    assert.equal(result.format, "track-content-capcut-control-audit-v1");
    assert.equal(result.projectId, "project-1");
    assert.equal(result.audit.draftId, "DRAFT-EXACT");
    assert.equal(result.audit.name, "Exact project title");
    assert.equal(result.audit.cutCount, 1);
    assert.equal(result.audit.mirrorsInSync, true);
    assert.deepEqual(after, before);
  } finally {
    await rm(fixture.root, { recursive: true, force: true });
  }
});

test("native CapCut audit rejects a mismatched link title and duplicate local draft IDs", async () => {
  const titleFixture = await createFixture();
  try {
    await assert.rejects(
      inspectNativeCapcutControlAudit({
        dataRoot: titleFixture.dataRoot,
        projectId: "project-1",
        draftId: "DRAFT-EXACT",
        projectTitle: "Similar title",
        roots: [titleFixture.capcutRoot],
      }),
      /titres Studio\/CapCut strictement identiques/,
    );
  } finally {
    await rm(titleFixture.root, { recursive: true, force: true });
  }

  const duplicateFixture = await createFixture({ duplicate: true });
  try {
    await assert.rejects(
      inspectNativeCapcutControlAudit({
        dataRoot: duplicateFixture.dataRoot,
        projectId: "project-1",
        draftId: "DRAFT-EXACT",
        projectTitle: "Exact project title",
        roots: [duplicateFixture.capcutRoot],
      }),
      /Plusieurs brouillons CapCut portent le draftId lié/,
    );
  } finally {
    await rm(duplicateFixture.root, { recursive: true, force: true });
  }
});

test("native CapCut cut previews create verified local before/after JPEG artifacts without changing the draft", async (context) => {
  const ffmpeg = process.env.TRACK_CONTENT_DESKTOP_FFMPEG_PATH || process.env.FFMPEG_PATH || (process.platform === "win32" ? "ffmpeg.exe" : "ffmpeg");
  const available = spawnSync(ffmpeg, ["-version"], { encoding: "utf8", windowsHide: true, timeout: 5_000 });
  if (available.error || available.status !== 0) return context.skip("FFmpeg is unavailable in this test environment.");
  const fixture = await createFixture();
  const priorFfmpeg = process.env.TRACK_CONTENT_DESKTOP_FFMPEG_PATH;
  const mediaPaths = [path.join(fixture.root, "source-a.mp4"), path.join(fixture.root, "source-b.mp4")];
  try {
    process.env.TRACK_CONTENT_DESKTOP_FFMPEG_PATH = ffmpeg;
    for (const [index, color] of ["red", "blue"].entries()) {
      const rendered = spawnSync(ffmpeg, ["-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", `color=c=${color}:s=160x90:r=10:d=2`, "-c:v", "mpeg4", "-pix_fmt", "yuv420p", "-y", mediaPaths[index]], { encoding: "utf8", windowsHide: true, timeout: 30_000 });
      assert.equal(rendered.status, 0, rendered.stderr || rendered.error?.message || "FFmpeg fixture generation failed");
    }
    const contentPath = path.join(fixture.draftDirectory, "draft_content.json");
    const timeline = JSON.stringify(draft("Exact project title", "DRAFT-EXACT", mediaPaths));
    await writeFile(contentPath, timeline);
    await writeFile(path.join(fixture.draftDirectory, "template-2.tmp"), timeline);
    const before = await readFile(contentPath);
    const result = await renderNativeCapcutCutPreviews({
      dataRoot: fixture.dataRoot, projectId: "project-1", draftId: "DRAFT-EXACT", projectTitle: "Exact project title",
      cut: 1, roots: [fixture.capcutRoot],
    });
    assert.equal(result.format, "track-content-capcut-cut-preview-v1");
    assert.equal(result.cut, 1);
    for (const side of ["before", "after"]) {
      const image = await readFile(result[side].storageRef);
      assert.ok(image.length > 200);
      assert.equal(image[0], 0xff);
      assert.equal(image[1], 0xd8);
      assert.equal(result[side].sizeBytes, image.length);
      assert.match(result[side].sha256, /^[a-f0-9]{64}$/);
    }
    assert.deepEqual(await readFile(contentPath), before);
  } finally {
    if (priorFfmpeg === undefined) delete process.env.TRACK_CONTENT_DESKTOP_FFMPEG_PATH;
    else process.env.TRACK_CONTENT_DESKTOP_FFMPEG_PATH = priorFfmpeg;
    await rm(fixture.root, { recursive: true, force: true });
  }
});
