import assert from "node:assert/strict";
import test from "node:test";
import { activeCapCutLinkRequirementError, archiveAfterCapCutDeletion, capCutDraftLinkInvariantError, detachCapCutDraft, linkedCapCutDraftIds, makeBlankProductionProject, makeDefaultProductionProject, parseContentProductionProject } from "../app/domain/content-production.ts";
import { blankVideoComparisonProject, COMPARISON_TIMELINE_PROFILE } from "../app/domain/video-comparison.ts";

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
  assert.equal(parsed.contentOrigin, "unclassified");
  assert.equal(parsed.archivedAt, null);
});

test("new project creation preserves the declared content origin", () => {
  assert.equal(makeBlankProductionProject("original-project", "Original", "original").contentOrigin, "original");
  assert.equal(makeBlankProductionProject("reused-project", "Reused", "reused").contentOrigin, "reused");
  assert.equal(makeBlankProductionProject("mixed-project", "Mixed", "mixed").contentOrigin, "mixed");
});

test("active Studio projects require one canonical CapCut link while archives may be linkless", () => {
  const project = makeBlankProductionProject("link-required", "Projet lié");
  assert.match(activeCapCutLinkRequirementError(project) || "", /exactement un projet CapCut/);
  assert.equal(activeCapCutLinkRequirementError({ ...project, archivedAt: "2026-09-12T10:00:00.000Z" }), null);

  const linked = {
    ...project,
    capcutDrafts: [{ draftId: "draft-linked", label: project.title, linkedAt: project.updatedAt, relation: "linked" as const }],
  };
  assert.equal(activeCapCutLinkRequirementError(linked), null);
});

test("legacy projects migrate to one exact-title CapCut link", () => {
  const project = makeBlankProductionProject("migration-capcut", "Migration CapCut");
  const parsed = parseContentProductionProject({
    ...project,
    schemaVersion: 2,
    capcutDrafts: undefined,
  });
  assert.equal(parsed?.schemaVersion, 3);
  assert.deepEqual(parsed?.capcutDrafts, []);

  const linked = parseContentProductionProject({
    ...project,
    capcutDrafts: [
      { draftId: "draft-a", label: "Migration CapCut", linkedAt: "2026-09-06T10:00:00.000Z", relation: "created" },
      { draftId: "draft-b", label: "Migration CapCut", linkedAt: "2026-09-06T11:00:00.000Z", relation: "linked" },
      { draftId: "draft-a", label: "duplicate", linkedAt: "2026-09-06T12:00:00.000Z", relation: "linked" },
    ],
  });
  assert.deepEqual(linked?.capcutDrafts.map((draft) => draft.draftId), ["draft-a"]);
  assert.equal(linked?.capcutDrafts[0]?.relation, "created");
});

test("comparison CapCut output becomes the canonical Studio link", () => {
  const project = makeBlankProductionProject("comparison-link", "Comparatif maisons");
  const parsed = parseContentProductionProject({
    ...project,
    comparison: {
      ...blankVideoComparisonProject(),
      enabled: true,
      capcutDraftId: "comparison-draft",
      capcutProjectPath: "C:\\CapCut\\comparison-draft",
      capcutCreatedAt: "2026-09-07T10:00:00.000Z",
      capcutTimelineProfile: COMPARISON_TIMELINE_PROFILE,
      planStatus: "monté dans CapCut",
    },
  });
  assert.deepEqual(parsed?.capcutDrafts.map((draft) => draft.draftId), ["comparison-draft"]);
  assert.equal(parsed?.capcutDrafts[0]?.label, "Comparatif maisons");
});

test("CapCut links with another title are not exposed as Studio links", () => {
  const project = makeBlankProductionProject("title-guard", "Titre Studio");
  const parsed = parseContentProductionProject({
    ...project,
    capcutDrafts: [{ draftId: "wrong-title", label: "Titre CapCut", linkedAt: "2026-09-07T10:00:00.000Z", relation: "linked" }],
  });
  assert.deepEqual(parsed?.capcutDrafts, []);
});

test("CapCut links without an exact title are not exposed as Studio links", () => {
  const project = makeBlankProductionProject("missing-title-guard", "Brouillon CapCut");
  const parsed = parseContentProductionProject({
    ...project,
    capcutDrafts: [{ draftId: "missing-title", linkedAt: "2026-09-07T10:00:00.000Z", relation: "linked" }],
  });
  assert.deepEqual(parsed?.capcutDrafts, []);
});

test("a comparison id cannot mask an explicit CapCut link with the wrong title", () => {
  const project = makeBlankProductionProject("mixed-link-guard", "Titre Studio");
  const comparison = {
    ...blankVideoComparisonProject(),
    capcutProjectPath: "C:\\CapCut\\wrong-title",
    capcutDraftId: "wrong-title-draft",
    capcutCreatedAt: "2026-09-07T10:00:00.000Z",
    capcutTimelineProfile: COMPARISON_TIMELINE_PROFILE,
    planStatus: "monté dans CapCut" as const,
  };
  const raw = {
    ...project,
    capcutDrafts: [{ draftId: "wrong-title-draft", label: "Titre CapCut", linkedAt: "2026-09-07T10:00:00.000Z", relation: "linked" as const }],
    comparison,
  };
  assert.match(capCutDraftLinkInvariantError(raw) || "", /exactement identique/);
  const parsed = parseContentProductionProject(raw);
  assert.deepEqual(parsed?.capcutDrafts, []);
  assert.equal(parsed?.comparison?.capcutDraftId, "");
});

test("a malformed explicit CapCut list cannot be masked by a legacy comparison id", () => {
  const project = makeBlankProductionProject("malformed-link-guard", "Titre Studio");
  const parsed = parseContentProductionProject({
    ...project,
    capcutDrafts: [{}],
    comparison: {
      ...blankVideoComparisonProject(),
      capcutDraftId: "legacy-draft",
      capcutProjectPath: "C:\\CapCut\\legacy-draft",
    },
  });
  assert.deepEqual(parsed?.capcutDrafts, []);
  assert.equal(parsed?.comparison?.capcutDraftId, "");
});

test("project parser preserves valid archive timestamps and ignores invalid ones", () => {
  const project = makeBlankProductionProject("archive-test", "Projet archivable");
  const archived = parseContentProductionProject({ ...project, archivedAt: "2026-08-30T12:00:00.000Z" });
  const active = parseContentProductionProject({ ...project, archivedAt: "not-a-date" });

  assert.equal(archived?.archivedAt, "2026-08-30T12:00:00.000Z");
  assert.equal(active?.archivedAt, null);
});

test("external CapCut deletion detaches every reference and archives the Studio project", () => {
  const project = makeBlankProductionProject("external-delete", "Projet supprimé dans CapCut");
  const linked = {
    ...project,
    capcutDrafts: [{ draftId: "draft-deleted", label: project.title, linkedAt: "2026-09-08T08:00:00.000Z", relation: "created" as const }],
    comparison: {
      ...blankVideoComparisonProject(),
      capcutDraftId: "draft-deleted",
      capcutProjectPath: "C:\\CapCut\\draft-deleted",
      capcutCreatedAt: "2026-09-08T08:00:00.000Z",
      capcutTimelineProfile: COMPARISON_TIMELINE_PROFILE,
      planStatus: "monté dans CapCut" as const,
    },
  };

  assert.deepEqual(linkedCapCutDraftIds(linked), ["draft-deleted"]);
  const detached = detachCapCutDraft(linked, "draft-deleted");
  assert.deepEqual(detached.capcutDrafts, []);
  assert.equal(detached.comparison?.capcutDraftId, "");
  assert.equal(detached.comparison?.capcutProjectPath, "");
  assert.equal(archiveAfterCapCutDeletion(linked, "unknown", "2026-09-08T09:00:00.000Z"), null);
  const archived = archiveAfterCapCutDeletion(linked, "draft-deleted", "2026-09-08T09:00:00.000Z");
  assert.equal(archived?.archivedAt, "2026-09-08T09:00:00.000Z");
  assert.equal(archived?.updatedAt, "2026-09-08T09:00:00.000Z");
  assert.deepEqual(archived?.capcutDrafts, []);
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
