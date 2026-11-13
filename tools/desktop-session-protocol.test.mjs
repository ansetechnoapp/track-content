import assert from "node:assert/strict";
import test from "node:test";

import {
  desktopSessionWorktreeMismatch,
  isCompatibleDesktopSession,
} from "./desktop-session-protocol.mjs";

const compatibleSession = (worktreeId) => ({
  schema_version: 1,
  service_id: "track-content-web-dev",
  protocol_version: 1,
  environment: "development",
  tools_path: "/tools",
  worktree_id: worktreeId,
  instance_id: "123e4567-e89b-42d3-a456-426614174000",
  owner_key: "local-dev-user",
  persistence: { kind: "cloudflare-d1", ready: true, mode: "local-development" },
});

test("a session missing its worktree identity is rejected as a foreign instance", () => {
  const previous = process.env.TRACK_WORKTREE_ID;
  const expected = "50447a1ed2b54fde";
  process.env.TRACK_WORKTREE_ID = expected;

  try {
    const missingIdentity = compatibleSession(null);
    assert.equal(isCompatibleDesktopSession(missingIdentity), false);
    assert.equal(desktopSessionWorktreeMismatch(missingIdentity), true);
    assert.equal(desktopSessionWorktreeMismatch(compatibleSession(expected)), false);
  } finally {
    if (previous === undefined) delete process.env.TRACK_WORKTREE_ID;
    else process.env.TRACK_WORKTREE_ID = previous;
  }
});
