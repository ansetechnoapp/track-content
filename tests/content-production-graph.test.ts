import assert from "node:assert/strict";
import test from "node:test";
import { makeBlankProductionProject, makeDefaultProductionProject, parseContentProductionProject } from "../app/domain/content-production.ts";

test("production graph preserves one-to-many and many-to-one connections", () => {
  const project = makeDefaultProductionProject();
  const ideaOutputs = project.connections.filter((connection) => connection.sourceStageId === "idea");
  const briefInputs = project.connections.filter((connection) => connection.targetStageId === "brief");

  assert.equal(ideaOutputs.length, 2);
  assert.deepEqual(ideaOutputs.map((connection) => connection.targetStageId), ["niche", "rights"]);
  assert.equal(briefInputs.length, 2);
  assert.deepEqual(briefInputs.map((connection) => connection.sourceStageId), ["rights", "type"]);
});

test("production graph parser rejects invalid edges and keeps valid branches", () => {
  const project = makeDefaultProductionProject();
  const parsed = parseContentProductionProject({
    ...project,
    connections: [
      { id: "valid-a", sourceStageId: "idea", targetStageId: "niche" },
      { id: "valid-b", sourceStageId: "rights", targetStageId: "brief" },
      { id: "duplicate", sourceStageId: "rights", targetStageId: "brief" },
      { id: "self", sourceStageId: "brief", targetStageId: "brief" },
      { id: "unknown", sourceStageId: "missing", targetStageId: "brief" },
    ],
  });

  assert.ok(parsed);
  assert.deepEqual(parsed.connections.map((connection) => connection.id), ["valid-a", "valid-b"]);
});

test("production graph parser repairs duplicate connection ids and unsafe asset urls", () => {
  const project = makeDefaultProductionProject();
  const parsed = parseContentProductionProject({
    ...project,
    connections: [
      { id: "same-id", sourceStageId: "idea", targetStageId: "niche" },
      { id: "same-id", sourceStageId: "idea", targetStageId: "rights" },
    ],
    scenes: [project.scenes[0], project.scenes[0]],
    assets: [{ ...project.assets[0], src: "//example.com/remote.webp" }, project.assets[0]],
  });

  assert.ok(parsed);
  assert.deepEqual(parsed.connections.map((connection) => connection.id), ["same-id", "same-id-2"]);
  assert.equal(parsed.scenes.filter((scene) => scene.id === project.scenes[0]?.id).length, 1);
  assert.equal(parsed.assets.filter((asset) => asset.id === project.assets[0]?.id).length, 1);
  assert.equal(parsed.assets[0]?.src, ""); // A missing source must not silently become another image.
});

test("new production projects stay blank after parsing", () => {
  const project = makeBlankProductionProject("nouveau-projet-1", "Mon nouveau projet");
  const parsed = parseContentProductionProject(project);

  assert.ok(parsed);
  assert.equal(parsed.title, "Mon nouveau projet");
  assert.equal(parsed.scenes.length, 0);
  assert.equal(parsed.assets.length, 0);
  assert.equal(parsed.niche, "");
  assert.equal(parsed.rights, "unknown");
  assert.equal(parsed.archivedAt, null);
});

test("project parser preserves valid archive timestamps and ignores invalid ones", () => {
  const project = makeBlankProductionProject("archive-test", "Projet archivable");
  const archived = parseContentProductionProject({ ...project, archivedAt: "2026-08-30T12:00:00.000Z" });
  const active = parseContentProductionProject({ ...project, archivedAt: "not-a-date" });

  assert.equal(archived?.archivedAt, "2026-08-30T12:00:00.000Z");
  assert.equal(active?.archivedAt, null);
});

test("existing project preserves its chosen PNG files instead of silently replacing them", () => {
  const project = makeDefaultProductionProject();
  const parsed = parseContentProductionProject({
    ...project,
    assets: project.assets.map((asset) => ({
      ...asset,
      fileName: asset.fileName.replace(/\.webp$/i, ".png"),
      src: asset.src.replace(/\.webp$/i, ".png"),
    })),
  });

  assert.equal(parsed?.assets[0]?.fileName, "01_deblaiement_brouette.png");
  assert.equal(parsed?.assets[0]?.src, "/production/renovation/01_deblaiement_brouette.png");
});
