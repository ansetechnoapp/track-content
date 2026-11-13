import test from "node:test";
import assert from "node:assert/strict";
import { isCompatibleDesktopSession, isLocalDesktopHost } from "../tools/desktop-session-protocol.mjs";

const compatibleSession = {
  schema_version: 1,
  service_id: "track-content-web-dev",
  protocol_version: 1,
  environment: "development",
  tools_path: "/tools",
  instance_id: "123e4567-e89b-42d3-a456-426614174000",
  owner_key: "local-dev-user",
  persistence: { kind: "cloudflare-d1", ready: true, mode: "local-development" },
};

test("accepts a local development session only when Tools and D1 are ready", () => {
  assert.equal(isCompatibleDesktopSession(compatibleSession), true);
});

test("accepts only the fixed loopback host and port used by the desktop", () => {
  for (const host of ["localhost:3100", "127.0.0.1:3100"]) {
    assert.equal(isLocalDesktopHost(host), true);
  }
  for (const host of ["localhost", "127.0.0.1", "localhost:3101", "127.0.0.1:3101", "localhost.evil:3100", "localhost:abc", "localhost:65536", "127.0.0.1.evil", "127.0.0.1:3100.evil", "127.0.0.1:3100@evil.test", "::1", "example.com:3100"]) {
    assert.equal(isLocalDesktopHost(host), false);
  }
});

test("rejects a production, outdated, ownerless, or non-durable session", () => {
  for (const patch of [
    { environment: "production" },
    { protocol_version: 2 },
    { tools_path: "/studio" },
    { instance_id: "session-test-1" },
    { owner_key: "" },
    { persistence: { kind: "indexeddb", ready: true, mode: "local-development" } },
    { persistence: { kind: "cloudflare-d1", ready: false, mode: "local-development" } },
  ]) {
    assert.equal(isCompatibleDesktopSession({ ...compatibleSession, ...patch }), false);
  }
});

test("rejects a local session owned by another worktree", () => {
  const previous = process.env.TRACK_WORKTREE_ID;
  process.env.TRACK_WORKTREE_ID = "current-worktree";
  try {
    assert.equal(isCompatibleDesktopSession({ ...compatibleSession, worktree_id: "current-worktree" }), true);
    assert.equal(isCompatibleDesktopSession({ ...compatibleSession, worktree_id: "other-worktree" }), false);
    assert.equal(isCompatibleDesktopSession(compatibleSession), false);
  } finally {
    if (previous === undefined) delete process.env.TRACK_WORKTREE_ID;
    else process.env.TRACK_WORKTREE_ID = previous;
  }
});
