import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("track route delegates collection to the server service", async () => {
  const route = await readFile(new URL("../app/api/track/route.ts", import.meta.url), "utf8");
  assert.match(route, /import\s+\{\s*collectChannel\s*\}\s+from\s+"\.\.\/\.\.\/server\/tracking-service"/);
  assert.match(route, /Response\.json\(await collectChannel/);
  assert.doesNotMatch(route, /trackChannel|saveSnapshot/);
});

test("history route validates its required query parameter", async () => {
  const route = await readFile(new URL("../app/api/history/route.ts", import.meta.url), "utf8");
  assert.match(route, /if\s*\(!channelId\)/);
  assert.match(route, /channelId requis/);
  assert.match(route, /await getSnapshots\(user\.userId, channelId\)/);
});

test("niche comparison route delegates to the free reference collector", async () => {
  const [route, service] = await Promise.all([
    readFile(new URL("../app/api/niches/compare/route.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/server/niche-analysis-service.ts", import.meta.url), "utf8"),
  ]);
  assert.match(route, /compareReferenceChannels/);
  assert.match(route, /referenceIds/);
  assert.match(service, /MAX_REFERENCE_CHANNELS/);
  assert.match(service, /trackChannel\(normalizeChannelUrl\(reference\.url\)\)/);
  assert.match(service, /medianViewsPerSubscriber/);
  assert.match(service, /sourceNote/);
});
