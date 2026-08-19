import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

const root = new URL("../", import.meta.url);

test("platform data and idea routes are present and private", async () => {
  const [platform, ideas, alerts] = await Promise.all([
    readFile(new URL("app/domain/platform.ts", root), "utf8"),
    readFile(new URL("app/api/ideas/route.ts", root), "utf8"),
    readFile(new URL("app/api/alerts/route.ts", root), "utf8"),
  ]);
  assert.match(platform, /"youtube" \| "tiktok"/);
  assert.match(ideas, /requireRequestUser/);
  assert.match(ideas, /generateIdeas/);
  assert.match(alerts, /listChangeEvents/);
  assert.match(alerts, /markChangeEventsRead/);
});

test("comparison and research routes carry platform selection", async () => {
  const [compare, keywords, trends] = await Promise.all([
    readFile(new URL("app/api/compare/route.ts", root), "utf8"),
    readFile(new URL("app/api/research/keywords/route.ts", root), "utf8"),
    readFile(new URL("app/api/research/trends/route.ts", root), "utf8"),
  ]);
  assert.match(compare, /body\.platform/);
  assert.match(keywords, /researchKeywords\(user\.userId, query, channelIds, \{ platform/);
  assert.match(trends, /researchTrends\(user\.userId, query, channelIds, \{ platform/);
});

