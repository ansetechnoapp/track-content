import assert from "node:assert/strict";
import test from "node:test";
import { makeDefaultProductionProject, parseContentProductionProject } from "../app/domain/content-production.ts";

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
