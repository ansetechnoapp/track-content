import assert from "node:assert/strict";
import test from "node:test";
import { normalizeTikTokProfileUrl, normalizeTikTokVideoUrl } from "../app/domain/tiktok-url.ts";
import { compareSnapshots, type Snapshot } from "../app/lib/snapshots.ts";

test("normalizes public TikTok profile and video URLs", () => {
  assert.equal(normalizeTikTokProfileUrl("@createur.test"), "https://www.tiktok.com/@createur.test");
  assert.deepEqual(normalizeTikTokVideoUrl("https://www.tiktok.com/@createur/video/1234567890"), {
    url: "https://www.tiktok.com/@createur/video/1234567890",
    contentId: "1234567890",
  });
});

test("computes public profile deltas without inventing missing values", () => {
  const previous: Snapshot = { id: 1, ownerUserId: "user", platform: "youtube", channelId: "channel", capturedAt: "2026-08-18T06:00:00.000Z", subscriberCount: 100, videoCount: 10, totalViews: 1000, subscribers: "100" };
  const current: Snapshot = { ...previous, id: 2, capturedAt: "2026-08-19T06:00:00.000Z", subscriberCount: 125, videoCount: 11, totalViews: null, subscribers: "125" };
  assert.deepEqual(compareSnapshots(previous, current), { subscriberDelta: 25, viewDelta: null, videoDelta: 1, daysSincePrevious: 1 });
});
