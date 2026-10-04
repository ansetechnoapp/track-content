import assert from "node:assert/strict";
import test from "node:test";
import {
  audacitySelectionIdentity,
  resolveAudacitySelection,
  type AudacitySelectionOverride,
} from "../app/domain/audacity-selection.ts";

test("Audacity selection follows a persisted link that arrives after the component mounts", () => {
  const projectId = "project-a";
  const emptyLink = { projectPath: "", trackId: "" };
  const initialIdentity = audacitySelectionIdentity(projectId, emptyLink);
  const notYetLinked = resolveAudacitySelection(initialIdentity, emptyLink, null);
  assert.deepEqual(notYetLinked, emptyLink);

  const hydratedLink = { projectPath: "C:/Audio/project.aup3", trackId: "track-2" };
  const hydratedIdentity = audacitySelectionIdentity(projectId, hydratedLink);
  assert.notEqual(hydratedIdentity, initialIdentity);
  assert.deepEqual(resolveAudacitySelection(hydratedIdentity, hydratedLink, null), hydratedLink);
});

test("manual selection stays local to its project and exact linked selection", () => {
  const linkedSelection = { projectPath: "C:/Audio/project.aup3", trackId: "track-2" };
  const identity = audacitySelectionIdentity("project-a", linkedSelection);
  const override: AudacitySelectionOverride = {
    identity,
    projectPath: "C:/Audio/other.aup3",
    trackId: "",
  };

  assert.deepEqual(resolveAudacitySelection(identity, linkedSelection, override), {
    projectPath: "C:/Audio/other.aup3",
    trackId: "",
  });
  assert.deepEqual(resolveAudacitySelection(
    audacitySelectionIdentity("project-b", linkedSelection),
    linkedSelection,
    override,
  ), linkedSelection);
  assert.deepEqual(resolveAudacitySelection(
    audacitySelectionIdentity("project-a", { ...linkedSelection, trackId: "track-3" }),
    { ...linkedSelection, trackId: "track-3" },
    override,
  ), { projectPath: "C:/Audio/project.aup3", trackId: "track-3" });
});
