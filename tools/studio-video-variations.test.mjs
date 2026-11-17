import assert from "node:assert/strict";
import test from "node:test";
import { summarizeAppliedVideoVariations } from "./studio-video-variations.mjs";

test("variation receipts stay empty for legacy compositions and disabled options", () => {
  assert.deepEqual(summarizeAppliedVideoVariations({ video_clips: [{ clip_id: "v1" }] }), []);
  assert.deepEqual(summarizeAppliedVideoVariations({
    video_clips: [{ clip_id: "v1" }],
    clip_visual_variations: {
      v1: { flip_horizontal: false, reframe_crop: false, slow_zoom: false, subtle_look: false },
    },
    source_audio_muted_clip_ids: [],
  }), []);
});

test("variation receipts identify active visual options and source-audio mute per clip", () => {
  assert.deepEqual(summarizeAppliedVideoVariations({
    video_clips: [{ clip_id: "v1" }, { clip_id: "v2" }, { clip_id: "v3" }],
    clip_visual_variations: {
      v1: { flip_horizontal: true, slow_zoom: true },
      v3: { subtle_look: true },
    },
    source_audio_muted_clip_ids: ["v2", "v3"],
  }), [
    {
      clipId: "v1", flipHorizontal: true, reframeCrop: false, slowZoom: true,
      subtleLook: false, sourceAudioMuted: false,
    },
    {
      clipId: "v2", flipHorizontal: false, reframeCrop: false, slowZoom: false,
      subtleLook: false, sourceAudioMuted: true,
    },
    {
      clipId: "v3", flipHorizontal: false, reframeCrop: false, slowZoom: false,
      subtleLook: true, sourceAudioMuted: true,
    },
  ]);
});

test("variation receipts accept camel-case desktop payloads and skip orphan map entries", () => {
  assert.deepEqual(summarizeAppliedVideoVariations({
    videoClips: [{ clipId: "v1" }, { id: "v2" }, {}],
    clipVisualVariations: { v1: { reframeCrop: true }, orphan: { slowZoom: true } },
    sourceAudioMutedClipIds: ["v2"],
  }), [
    {
      clipId: "v1", flipHorizontal: false, reframeCrop: true, slowZoom: false,
      subtleLook: false, sourceAudioMuted: false,
    },
    {
      clipId: "v2", flipHorizontal: false, reframeCrop: false, slowZoom: false,
      subtleLook: false, sourceAudioMuted: true,
    },
  ]);
});
