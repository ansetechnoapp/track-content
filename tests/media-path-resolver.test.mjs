import assert from "node:assert/strict";
import { mkdtemp, rm, stat } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import {
  ensureCommonMediaTree,
  ensureProjectMediaTree,
  getMediaRoot,
  getProjectMediaDir,
} from "../tools/media-path-resolver.mjs";

test("media root resolves from an explicit shared override or the canonical project root", () => {
  const tempRoot = path.join(os.tmpdir(), "track-content-primary");
  const override = path.join(os.tmpdir(), "track-content-media-store");
  assert.equal(getMediaRoot({ env: { TRACK_CONTENT_MEDIA_ROOT: override } }), path.resolve(override));
  assert.equal(getMediaRoot({ env: { TRACK_CONTENT_PROJECT_ROOT: path.join(tempRoot, "project") } }), path.join(tempRoot, "medias"));
  assert.equal(getMediaRoot({ env: {}, primaryWorktreeRoot: tempRoot }), path.join(tempRoot, "medias"));
  assert.throws(() => getMediaRoot({ env: { TRACK_CONTENT_MEDIA_ROOT: "relative" } }), /chemin absolu/u);
  assert.throws(() => getMediaRoot({ env: { TRACK_CONTENT_PROJECT_ROOT: path.join(tempRoot, "projects") } }), /project\//u);
});

test("rejects media-root overrides inside project, work, analysis, or public", () => {
  const tempRoot = path.join(os.tmpdir(), "track-content-primary");
  const projectRoot = path.join(tempRoot, "project");
  for (const forbidden of ["project", "work", "analysis", "public"]) {
    const mediaRoot = path.join(tempRoot, forbidden, "medias");
    assert.throws(
      () => getMediaRoot({ env: { TRACK_CONTENT_PROJECT_ROOT: projectRoot, TRACK_CONTENT_MEDIA_ROOT: mediaRoot } }),
      new RegExp(`${forbidden}\\/`, "u"),
    );
  }
});

test("project media paths accept only known categories and numeric folder identities", () => {
  const mediaRoot = path.join(os.tmpdir(), "tc-media-path-test");
  const options = { env: { TRACK_CONTENT_MEDIA_ROOT: mediaRoot } };
  assert.equal(getProjectMediaDir("00000016", "01_sources/b-roll", options), path.join(mediaRoot, "00000016", "01_sources", "b-roll"));
  assert.equal(getProjectMediaDir("00000016", "03_travail_scenes/scene_17", options), path.join(mediaRoot, "00000016", "03_travail_scenes", "scene_17"));
  assert.throws(() => getProjectMediaDir("16", "01_sources/b-roll", options), /huit chiffres/u);
  assert.throws(() => getProjectMediaDir("00000016", "01_sources/../../project", options), /interdite/u);
});

test("ensureProjectMediaTree and ensureCommonMediaTree create the reusable layout", async () => {
  const mediaRoot = await mkdtemp(path.join(os.tmpdir(), "track-content-medias-"));
  const options = { env: { TRACK_CONTENT_MEDIA_ROOT: mediaRoot } };
  try {
    const project = await ensureProjectMediaTree("00000016", options);
    const common = await ensureCommonMediaTree(options);
    assert.ok(project.directories.some((directory) => directory.endsWith(path.join("01_sources", "b-roll"))));
    assert.ok(project.directories.some((directory) => directory.endsWith(path.join("04_rendus", "master_1080p"))));
    assert.ok(common.directories.some((directory) => directory.endsWith(path.join("_communs", "polices"))));
    assert.equal((await stat(path.join(mediaRoot, "00000016", "02_generations", "voix"))).isDirectory(), true);
  } finally {
    await rm(mediaRoot, { recursive: true, force: true });
  }
});
