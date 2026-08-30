import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("private insight routes require the authenticated user", async () => {
  const routes = await Promise.all([
    readFile(new URL("../app/api/compare/route.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/api/research/keywords/route.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/api/videos/analyze/route.ts", import.meta.url), "utf8"),
  ]);
  for (const route of routes) {
    assert.match(route, /requireRequestUser/);
    assert.match(route, /status: 401/);
  }
});

test("user-owned storage queries include the owner boundary", async () => {
  const [channels, snapshots] = await Promise.all([
    readFile(new URL("../app/lib/tracked-channels.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/lib/snapshots.ts", import.meta.url), "utf8"),
  ]);
  assert.match(channels, /owner_user_id = \?/);
  assert.match(snapshots, /owner_user_id = \?/);
  assert.match(snapshots, /LIMIT 365/);
});

