import test from "node:test";
import assert from "node:assert/strict";
import { collectReferencedAssets } from "./studio-composition-render.mjs";

function fixture() {
  return {
    assets: [
      { asset_id: "video-a", kind: "video", duration_us: 10_000_000 },
      { asset_id: "audio-a", kind: "audio", duration_us: 8_000_000 },
      { asset_id: "deleted-orphan", kind: "audio", duration_us: 8_000_000, path: "missing.wav" },
    ],
    video_clips: [{ asset_id: "video-a", start_us: 0, source_in_us: 1_000_000, duration_us: 3_000_000 }],
    audio_clips: [{ asset_id: "audio-a", start_us: 500_000, source_in_us: 2_000_000, duration_us: 2_000_000 }],
  };
}

test("render dependencies include referenced media and skip removed clip assets", () => {
  const assets = collectReferencedAssets(fixture());

  assert.deepEqual([...assets.keys()], ["video-a", "audio-a"]);
  assert.equal(assets.has("deleted-orphan"), false);
});

test("render dependencies reject a missing or duplicated referenced asset", () => {
  const missing = fixture();
  missing.video_clips[0].asset_id = "absent";
  assert.throws(() => collectReferencedAssets(missing), /absent ou dupliqué/u);

  const duplicated = fixture();
  duplicated.assets.push({ ...duplicated.assets[0] });
  assert.throws(() => collectReferencedAssets(duplicated), /absent ou dupliqué/u);
});

test("render dependencies reject clip ranges that exceed the source or use the wrong kind", () => {
  const outOfRange = fixture();
  outOfRange.audio_clips[0].source_in_us = 7_000_001;
  assert.throws(() => collectReferencedAssets(outOfRange), /bornes ou le média source/u);

  const wrongKind = fixture();
  wrongKind.assets.push({ asset_id: "audio-b", kind: "audio", duration_us: 8_000_000 });
  wrongKind.video_clips[0].asset_id = "audio-b";
  assert.throws(() => collectReferencedAssets(wrongKind), /type de média incompatible/u);
});
