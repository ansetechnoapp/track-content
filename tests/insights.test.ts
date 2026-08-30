import assert from "node:assert/strict";
import test from "node:test";
import { normalizeVideoUrl } from "../app/domain/youtube-url.ts";

test("normalizes watch, shorts and youtu.be video URLs", () => {
  assert.deepEqual(normalizeVideoUrl("https://www.youtube.com/watch?v=abc12345678"), { url: "https://www.youtube.com/watch?v=abc12345678", videoId: "abc12345678" });
  assert.equal(normalizeVideoUrl("https://youtu.be/abc12345678").videoId, "abc12345678");
  assert.equal(normalizeVideoUrl("/shorts/abc12345678").url, "https://www.youtube.com/watch?v=abc12345678");
});
