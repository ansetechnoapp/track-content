import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("private insight routes require the authenticated user", async () => {
  const [routes, productionHttp] = await Promise.all([
    Promise.all([
    readFile(new URL("../app/api/compare/route.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/api/research/keywords/route.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/api/videos/analyze/route.ts", import.meta.url), "utf8"),
    ]),
    readFile(new URL("../app/server/production-http.ts", import.meta.url), "utf8"),
  ]);
  for (const route of routes) {
    assert.match(route, /requireRequestUser/);
    assert.ok(/status:\s*401/.test(route) || /productionFailure\(error/.test(route), "la route doit renvoyer 401 directement ou déléguer au gestionnaire partagé");
  }
  assert.match(productionHttp, /if \(isUnauthorized\(error\)[\s\S]*?status: 401/);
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

