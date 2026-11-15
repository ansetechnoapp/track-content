import assert from "node:assert/strict";
import { mkdtemp, mkdir, rm, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { classifyMediaAsset, listMediaFiles, rewriteMarkdown, rewriteMetadataValue, runRollbackActions } from "../tools/migrate-media-hub.mjs";

test("migration inventories known media recursively, including graphics project files", async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), "track-media-inventory-"));
  try {
    await mkdir(path.join(root, "production", "revision-v3", "review"), { recursive: true });
    await mkdir(path.join(root, "production", "design-frames", "run-1"), { recursive: true });
    await writeFile(path.join(root, "production", "revision-v3", "review", "contact-sheet.jpg"), "image");
    await writeFile(path.join(root, "production", "design-frames", "run-1", "frame.xcf"), "graphic");
    await writeFile(path.join(root, "notes.md"), "text stays in the project dossier");

    const files = await listMediaFiles(root);
    assert.equal(files.length, 2);
    const review = classifyMediaAsset(files.find((file) => file.endsWith("contact-sheet.jpg")), root, null);
    const frame = classifyMediaAsset(files.find((file) => file.endsWith("frame.xcf")), root, null);
    assert.equal(review.category, "04_rendus/previews_240p");
    assert.equal(frame.category, "03_travail_scenes/assets_graphiques");
    assert.match(review.stem, /^REVUE_IMG_contact-sheet_raw$/u);
    assert.match(frame.stem, /^GLOBAL_GFX_frame_raw$/u);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test("metadata remapping is limited to path fields and writes hub-relative media paths", () => {
  const mapping = {
    folderId: "00000016",
    sourcePath: "C:\\projects\\project\\00000016\\production\\media\\sample.mp4",
    sourceRelative: "production/media/sample.mp4",
    targetRelative: "00000016/01_sources/b-roll/SC01_BROLL_sample_raw.mp4",
    category: "01_sources/b-roll",
    fileName: "SC01_BROLL_sample_raw.mp4",
  };
  const result = rewriteMetadataValue({
    title: "sample.mp4",
    localPath: "sample.mp4",
    note: "sample.mp4 is the valley video",
    audio: { storage: "project", path: "sample.mp4" },
  }, "", [mapping]);

  assert.equal(result.title, "sample.mp4");
  assert.equal(result.note, "sample.mp4 is the valley video");
  assert.equal(result.mediaStorage, "media-hub");
  assert.equal(result.localPath, mapping.targetRelative);
  assert.deepEqual(result.audio, { storage: "media-hub", path: mapping.fileName });

  const markdown = rewriteMarkdown("Source: `production/media/sample.mp4`; prose: sample.mp4.", [mapping]);
  assert.equal(markdown, "Source: `medias/00000016/01_sources/b-roll/SC01_BROLL_sample_raw.mp4`; prose: sample.mp4.");
});

test("rollback reports a failed restore and continues the remaining restores", async () => {
  let laterRestoreRan = false;
  const failures = await runRollbackActions([
    { label: "manifest", run: async () => { throw new Error("read-only"); } },
    { label: "metadata", run: async () => { laterRestoreRan = true; } },
  ]);
  assert.deepEqual(failures, ["manifest: read-only"]);
  assert.equal(laterRestoreRan, true);
});
