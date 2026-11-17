function readField(value, ...names) {
  if (!value || typeof value !== "object") return undefined;
  for (const name of names) {
    if (Object.hasOwn(value, name)) return value[name];
  }
  return undefined;
}

/** Return a stable, auditable summary of the video variations in a composition. */
export function summarizeAppliedVideoVariations(composition) {
  const clips = readField(composition, "video_clips", "videoClips");
  if (!Array.isArray(clips)) return [];

  const variations = readField(composition, "clip_visual_variations", "clipVisualVariations");
  const variationMap = variations && typeof variations === "object" && !Array.isArray(variations)
    ? variations
    : {};
  const mutedIds = readField(composition, "source_audio_muted_clip_ids", "sourceAudioMutedClipIds");
  const muted = new Set(Array.isArray(mutedIds) ? mutedIds.map((id) => String(id)) : []);

  return clips.flatMap((clip) => {
    const clipId = readField(clip, "clip_id", "clipId", "id");
    if (clipId === undefined || clipId === null || String(clipId) === "") return [];
    const id = String(clipId);
    const values = variationMap[id] || {};
    const summary = {
      clipId: id,
      flipHorizontal: readField(values, "flip_horizontal", "flipHorizontal") === true,
      reframeCrop: readField(values, "reframe_crop", "reframeCrop") === true,
      slowZoom: readField(values, "slow_zoom", "slowZoom") === true,
      subtleLook: readField(values, "subtle_look", "subtleLook") === true,
      sourceAudioMuted: muted.has(id),
    };
    return Object.values(summary).some((value) => value === true) ? [summary] : [];
  });
}
