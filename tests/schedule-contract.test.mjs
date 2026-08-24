import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("the Worker declares a daily UTC cron and a scheduled handler", async () => {
  const [config, worker, scheduler] = await Promise.all([
    readFile(new URL("../wrangler.jsonc", import.meta.url), "utf8"),
    readFile(new URL("../worker/index.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/server/scheduler-service.ts", import.meta.url), "utf8"),
  ]);
  assert.match(config, /"crons"\s*:\s*\[\s*"0 6 \* \* \*"\s*\]/);
  assert.match(worker, /async scheduled\(/);
  assert.match(worker, /trackAllChannels\(\)/);
  assert.match(scheduler, /listTrackedChannels\(\)/);
  assert.match(scheduler, /collectChannel\(tracked\.channelUrl, \{ register: false, ownerUserId: tracked\.ownerUserId \}\)/);
});

test("the watch endpoint exposes the free schedule", async () => {
  const route = await readFile(new URL("../app/api/watch/route.ts", import.meta.url), "utf8");
  assert.match(route, /0 6 \* \* \*/);
  assert.match(route, /listTrackedChannels/);
  assert.match(route, /Africa\/Porto-Novo/);
});
