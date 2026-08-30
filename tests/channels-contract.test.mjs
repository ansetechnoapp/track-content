import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("channels route exposes the watchlist boundary", async () => {
  const route = await readFile(new URL("../app/api/channels/route.ts", import.meta.url), "utf8");
  assert.match(route, /listTrackedChannels/);
  assert.match(route, /channels/);
  assert.match(route, /force-dynamic/);
});
