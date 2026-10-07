import assert from "node:assert/strict";
import test from "node:test";
import {
  defaultStudioRoute,
  normalizeStudioRoute,
  parseStudioSearch,
  readStudioSession,
  studioHref,
  studioSearch,
  toolsHref,
  toolsSearch,
  writeStudioSession,
} from "../app/features/studio/studio-session.ts";

function installWindow(sessionStorage: {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}): () => void {
  const previous = Object.getOwnPropertyDescriptor(globalThis, "window");
  Object.defineProperty(globalThis, "window", {
    configurable: true,
    value: { sessionStorage },
  });
  return () => {
    if (previous) Object.defineProperty(globalThis, "window", previous);
    else Reflect.deleteProperty(globalThis, "window");
  };
}

function memoryStorage() {
  const values = new Map<string, string>();
  return {
    getItem: (key: string) => values.get(key) ?? null,
    setItem: (key: string, value: string) => values.set(key, value),
  };
}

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

test("content and tools sessions restore independently within the same tab", (t) => {
  t.after(installWindow(memoryStorage()));
  const contentRoute = {
    ...defaultStudioRoute,
    environment: "production" as const,
    projectId: "content-project",
  };
  const toolsRoute = {
    ...defaultStudioRoute,
    environment: "tools" as const,
    projectId: "tools-project",
    tool: "speech" as const,
  };

  writeStudioSession(contentRoute, "content");
  writeStudioSession({ ...toolsRoute, toolsDashboard: true }, "tools");

  assert.equal(readStudioSession("content")?.environment, "production");
  assert.equal(readStudioSession("content")?.projectId, "content-project");
  assert.equal(readStudioSession("tools")?.environment, "tools");
  assert.equal(readStudioSession("tools")?.projectId, "tools-project");
  assert.equal(readStudioSession("tools")?.toolsDashboard, true);
});

test("session restoration rejects malformed JSON and normalizes stored route values", (t) => {
  const storage = memoryStorage();
  t.after(installWindow(storage));

  storage.setItem("track-content:studio-session:v3", "{");
  assert.equal(readStudioSession("content"), null);

  storage.setItem("track-content:studio-session:v3", JSON.stringify({
    environment: "tools",
    projectId: 42,
    tool: "unknown",
    view: "unknown",
  }));
  const restored = readStudioSession("content");
  assert.equal(restored?.environment, "inbox");
  assert.equal(restored?.projectId, "");
  assert.equal(restored?.tool, "speech");
  assert.equal(restored?.view, "cockpit");
});

test("session storage failures do not prevent reading or writing a route", (t) => {
  t.after(installWindow({
    getItem() { throw new Error("storage unavailable"); },
    setItem() { throw new Error("storage unavailable"); },
  }));
  const route = { ...defaultStudioRoute, environment: "tools" as const };

  assert.equal(readStudioSession("tools"), null);
  assert.doesNotThrow(() => writeStudioSession(route, "tools"));
});
