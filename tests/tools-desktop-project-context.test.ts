import assert from "node:assert/strict";
import test from "node:test";
import {
  desktopProjectContextKey,
  desktopProjectContextResultMessage,
  parseDesktopProjectContext,
  TOOLS_DESKTOP_PROJECT_CONTEXT_EVENT,
} from "../app/features/studio/tools-desktop-project-context.ts";

const snapshot = {
  schema_version: 1,
  session_id: "123e4567-e89b-42d3-a456-426614174000",
  request_id: "123e4567-e89b-42d3-b456-426614174001",
  revision: 7,
  project: {
    project_id: "project-local-1",
    title: "Projet de test",
    draft_id: "draft-local-1",
  },
};

test("Desktop project context parses the native envelope and keeps null as an explicit selection", () => {
  assert.deepEqual(parseDesktopProjectContext(snapshot), snapshot);
  assert.equal(parseDesktopProjectContext({ ...snapshot, project: null })?.project, null);
  assert.equal(TOOLS_DESKTOP_PROJECT_CONTEXT_EVENT, "track-content:desktop-project-context");
});

test("Desktop project context rejects malformed or non-monotonic metadata shapes", () => {
  for (const invalid of [
    { ...snapshot, schema_version: 2 },
    { ...snapshot, session_id: "session" },
    { ...snapshot, request_id: "request" },
    { ...snapshot, revision: Number.MAX_SAFE_INTEGER + 1 },
    { ...snapshot, revision: -1 },
    { ...snapshot, project: { ...snapshot.project, draft_id: null } },
  ]) {
    assert.equal(parseDesktopProjectContext(invalid), null);
  }
});

test("Desktop project acknowledgements echo the complete request identity", () => {
  const parsed = parseDesktopProjectContext(snapshot);
  assert.ok(parsed);
  assert.equal(desktopProjectContextKey(parsed), `${snapshot.session_id}:${snapshot.revision}:${snapshot.request_id}`);
  assert.deepEqual(desktopProjectContextResultMessage(parsed, "applied"), {
    type: "desktop-project-context-result",
    schema_version: 1,
    session_id: snapshot.session_id,
    request_id: snapshot.request_id,
    revision: snapshot.revision,
    status: "applied",
    project_id: snapshot.project.project_id,
  });
  assert.equal(desktopProjectContextResultMessage({ ...parsed, project: null }, "rejected").project_id, "");
});
