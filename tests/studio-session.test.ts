import assert from "node:assert/strict";
import test from "node:test";
import {
  defaultStudioRoute,
  normalizeStudioRoute,
  parseStudioSearch,
  studioHref,
  studioSearch,
  toolsHref,
  toolsSearch,
} from "../app/features/studio/studio-session.ts";

test("studio route keeps the shared project while changing environments", () => {
  const route = parseStudioSearch("?environment=operations&projectId=maison-renovee-verticale&ideaId=renovation-thought&view=matrix");
  assert.equal(route.environment, "operations");
  assert.equal(route.projectId, "maison-renovee-verticale");
  assert.equal(route.ideaId, "renovation-thought");
  assert.equal(route.view, "matrix");
  assert.equal(studioHref(route), "/studio?environment=operations&projectId=maison-renovee-verticale&ideaId=renovation-thought&view=matrix");
});

test("inbox route carries a draft id and is the default for new sessions", () => {
  assert.equal(defaultStudioRoute.environment, "inbox");
  const route = parseStudioSearch("?environment=inbox&draftId=draft-123");
  assert.equal(route.draftId, "draft-123");
  assert.equal(studioHref(route), "/studio?draftId=draft-123");
});

test("invalid session values fall back without throwing", () => {
  const route = parseStudioSearch("?environment=unknown&view=bad&tool=bad&projectId=p");
  assert.equal(route.environment, defaultStudioRoute.environment);
  assert.equal(route.view, defaultStudioRoute.view);
  assert.equal(route.tool, defaultStudioRoute.tool);
  assert.equal(studioSearch(route), "?projectId=p");
});

test("tools and operation subviews are encoded only in their environment", () => {
  assert.equal(studioSearch({ ...defaultStudioRoute, environment: "tools", tool: "speech", projectId: "p" }), "?environment=tools&projectId=p");
  assert.equal(studioSearch({ ...defaultStudioRoute, environment: "tools", tool: "speech", projectId: "p", capcutDraftId: "draft-1", capcutMediaId: "media-2" }), "?environment=tools&projectId=p&capcutDraftId=draft-1&capcutMediaId=media-2");
  const selected = parseStudioSearch("?environment=tools&tool=speech&projectId=p&capcutDraftId=draft-1&capcutMediaId=media-2");
  assert.equal(selected.capcutDraftId, "draft-1");
  assert.equal(selected.capcutMediaId, "media-2");
  assert.equal(studioSearch({ ...defaultStudioRoute, environment: "tools", tool: "comparison", projectId: "p" }), "?environment=tools&projectId=p&tool=comparison");
  assert.equal(studioSearch({ ...defaultStudioRoute, environment: "operations", view: "validation", projectId: "p" }), "?environment=operations&projectId=p&view=validation");
});

test("legacy and browser values are canonicalized before entering the studio", () => {
  const route = normalizeStudioRoute({
    environment: "operations",
    projectId: "project with spaces",
    view: "matrice" as never,
    tool: "unknown" as never,
  });
  assert.equal(route.view, "cockpit");
  assert.equal(route.tool, "speech");
  assert.equal(studioHref(route), "/studio?environment=operations&projectId=project+with+spaces");
});

test("tools workspace has an independent dashboard URL and preserves CapCut identity", () => {
  const route = {
    ...defaultStudioRoute,
    environment: "tools" as const,
    projectId: "project-1",
    tool: "speech" as const,
    capcutDraftId: "draft-1",
    capcutMediaId: "media-1",
  };
  assert.equal(toolsSearch(route, true), "?projectId=project-1&capcutDraftId=draft-1&capcutMediaId=media-1");
  assert.equal(toolsHref(route, true), "/tools?projectId=project-1&capcutDraftId=draft-1&capcutMediaId=media-1");
  assert.equal(toolsSearch(route), "?projectId=project-1&tool=speech&capcutDraftId=draft-1&capcutMediaId=media-1");
  assert.equal(toolsHref({ ...route, tool: "comparison", capcutDraftId: "", capcutMediaId: "" }), "/tools?projectId=project-1&tool=comparison");
});

test("Motion belongs to the tools workspace and legacy environment URLs are canonicalized", () => {
  const route = parseStudioSearch("?environment=motion&projectId=motion-project");
  assert.equal(route.environment, "tools");
  assert.equal(route.tool, "motion");
  assert.equal(toolsHref(route), "/tools?projectId=motion-project&tool=motion");
});
