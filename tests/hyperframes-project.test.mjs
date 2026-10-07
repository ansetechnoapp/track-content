import test from "node:test";
import assert from "node:assert/strict";
import os from "node:os";
import path from "node:path";
import { mkdtemp, mkdir, rm, writeFile } from "node:fs/promises";
import { resolveCanonicalHyperFramesProject } from "../tools/hyperframes-project.mjs";

test("HyperFrames resolves by exact projectId from the canonical numeric project dossier", async () => {
  const project = await resolveCanonicalHyperFramesProject("projet-0e75c0b0-fc58-4341-a72b-9cc23c87f952");
  assert.equal(project.folderId, "00000002");
  assert.equal(project.title, "La discipline bat la motivation");
  assert.equal(project.draftId, "DED06DD1-9616-4ac0-AB0B-E3DDF4A78D84");
  assert.equal(project.compositionRoot, path.join(project.projectDirectory, "production", "hyperframes"));
});

test("HyperFrames refuses a duplicated canonical projectId instead of selecting a folder by order", async (t) => {
  const root = await mkdtemp(path.join(os.tmpdir(), "track-hyperframes-project-map-"));
  t.after(async () => {
    assert.equal(path.dirname(path.resolve(root)), path.resolve(os.tmpdir()));
    await rm(root, { recursive: true, force: true });
  });
  for (const folderId of ["00000001", "00000002"]) {
    const folder = path.join(root, folderId);
    await mkdir(folder, { recursive: true });
    await writeFile(path.join(folder, "Info.md"), [
      "- Titre exact du projet : `Même projet`",
      "- Identifiant Studio (`projectId`) : `same-project-id`",
      "- Identifiant CapCut (`draftId`) : `draft-" + folderId + "`",
      "",
    ].join("\n"));
  }
  await assert.rejects(resolveCanonicalHyperFramesProject("same-project-id", { projectsRoot: root }), /plusieurs dossiers/u);
});
