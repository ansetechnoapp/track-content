import path from "node:path";

export const OTIO_TIMELINE_VERSION = "track-content-otio-v2";
export const DEFAULT_TIMELINE_RATE = 30;

const TIMELINE_VERSIONS = [
  { key: "full-segmented", label: "Version complète segmentée", decision: "source" },
  { key: "speech-candidates", label: "Proposition · passages parlés à supprimer", decision: "remove" },
  { key: "kept", label: "Version conservée · passages sans parole", decision: "keep" },
];

function finiteNumber(value, fallback = 0) {
  const number = Number(value);
  return Number.isFinite(number) ? number : fallback;
}

function roundTime(value) {
  return Math.round(value * 1000000) / 1000000;
}

function rationalTime(seconds, rate) {
  return {
    OTIO_SCHEMA: "RationalTime.1",
    rate,
    value: roundTime(Math.max(0, seconds) * rate),
  };
}

function timeRange(start, end, rate) {
  return {
    OTIO_SCHEMA: "TimeRange.1",
    duration: rationalTime(Math.max(0, end - start), rate),
    start_time: rationalTime(start, rate),
  };
}

function normalizeIntervals(intervals, duration) {
  const normalized = (Array.isArray(intervals) ? intervals : [])
    .map((interval) => ({
      start: Math.max(0, Math.min(duration, finiteNumber(interval?.start))),
      end: Math.max(0, Math.min(duration, finiteNumber(interval?.end))),
    }))
    .filter((interval) => interval.end > interval.start)
    .sort((a, b) => a.start - b.start || a.end - b.end);

  return normalized.reduce((merged, interval) => {
    const previous = merged[merged.length - 1];
    if (previous && interval.start <= previous.end) {
      previous.end = Math.max(previous.end, interval.end);
      return merged;
    }
    merged.push({ ...interval });
    return merged;
  }, []);
}

function buildFullSourceSegments(duration, kept, removed) {
  const boundaries = new Set([0, duration]);
  for (const interval of [...kept, ...removed]) {
    boundaries.add(interval.start);
    boundaries.add(interval.end);
  }
  const ordered = [...boundaries].sort((a, b) => a - b);
  const full = [];
  for (let index = 0; index < ordered.length - 1; index += 1) {
    if (ordered[index + 1] > ordered[index]) full.push({ start: ordered[index], end: ordered[index + 1] });
  }
  return full;
}

function normalizeDecisions(segments, duration) {
  return (Array.isArray(segments) ? segments : [])
    .map((segment) => ({
      id: typeof segment?.id === "string" ? segment.id : null,
      start: Math.max(0, Math.min(duration, finiteNumber(segment?.start))),
      end: Math.max(0, Math.min(duration, finiteNumber(segment?.end))),
      text: typeof segment?.text === "string" ? segment.text : "",
      confidence: Number.isFinite(Number(segment?.confidence)) ? Number(segment.confidence) : null,
      confidenceEstimated: Boolean(segment?.confidenceEstimated),
      reason: typeof segment?.reason === "string" ? segment.reason : null,
      review: segment?.review === "keep" ? "keep" : "remove",
    }))
    .filter((segment) => segment.end > segment.start)
    .sort((a, b) => a.start - b.start || a.end - b.end);
}

function externalReference(sourcePath, duration, rate, mediaReferencePath = null) {
  // Kdenlive's native OTIO importer passes target_url through
  // QUrl::fromLocalFile(). Supplying an already encoded file:/// URL makes
  // that importer treat the Windows path as relative to the .otio file,
  // producing paths such as media/export/file:///C:/... . Keep the
  // reference as an absolute local path; Kdenlive converts it to a file URL
  // itself.
  const targetUrl = typeof mediaReferencePath === "string" && mediaReferencePath.trim()
    ? mediaReferencePath.replaceAll("\\", "/")
    : path.resolve(sourcePath);
  return {
    OTIO_SCHEMA: "ExternalReference.1",
    metadata: {},
    name: "",
    available_range: timeRange(0, duration, rate),
    available_image_bounds: null,
    target_url: targetUrl,
  };
}

function buildClip({ sourcePath, sourceName, interval, index, duration, rate, trackKind, metadata, mediaReferencePath }) {
  const reference = externalReference(sourcePath, duration, rate, mediaReferencePath);
  return {
    OTIO_SCHEMA: "Clip.2",
    metadata: {
      "Track / Content": {
        source_start_seconds: interval.start,
        source_end_seconds: interval.end,
        source_duration_seconds: interval.end - interval.start,
        track_kind: trackKind,
        ...metadata,
      },
    },
    name: `${String(index + 1).padStart(3, "0")} · ${sourceName}`,
    source_range: timeRange(interval.start, interval.end, rate),
    effects: [],
    markers: [],
    enabled: true,
    color: null,
    media_references: { DEFAULT_MEDIA: reference },
    active_media_reference_key: "DEFAULT_MEDIA",
  };
}

function buildGap({ interval, index, rate, trackKind, versionKey, versionLabel }) {
  const gapDuration = Math.max(0, interval.end - interval.start);
  return {
    OTIO_SCHEMA: "Gap.1",
    metadata: {
      "Track / Content": {
        source_start_seconds: interval.start,
        source_end_seconds: interval.end,
        source_duration_seconds: gapDuration,
        track_kind: trackKind,
        version_key: versionKey,
        version_label: versionLabel,
        item_index: index,
        role: "alignment-gap",
      },
    },
    name: `Vide · ${interval.start.toFixed(3)}–${interval.end.toFixed(3)}`,
    source_range: timeRange(0, gapDuration, rate),
    effects: [],
    markers: [],
    enabled: true,
    color: null,
  };
}

function buildAlignedItems({ sourcePath, sourceName, intervals, duration, rate, trackKind, versionKey, versionLabel, decision, mediaReferencePath }) {
  const items = [];
  let cursor = 0;
  intervals.forEach((interval, index) => {
    if (interval.start > cursor) {
      items.push(buildGap({
        interval: { start: cursor, end: interval.start },
        index: items.length,
        rate,
        trackKind,
        versionKey,
        versionLabel,
      }));
    }
    items.push(buildClip({
      sourcePath,
      sourceName,
      interval,
      index,
      duration,
      rate,
      trackKind,
      metadata: { decision, version_key: versionKey, version_label: versionLabel },
      mediaReferencePath,
    }));
    cursor = Math.max(cursor, interval.end);
  });
  if (cursor < duration) {
    items.push(buildGap({
      interval: { start: cursor, end: duration },
      index: items.length,
      rate,
      trackKind,
      versionKey,
      versionLabel,
    }));
  }
  return items;
}

function buildTrack({ name, kind, clips, projectId, versionKey, versionLabel, duration, rate }) {
  return {
    OTIO_SCHEMA: "Track.1",
    metadata: {
      "Track / Content": {
        project_id: projectId,
        role: kind.toLowerCase(),
        version_key: versionKey,
        version_label: versionLabel,
        alignment: "source-timecode",
      },
    },
    name,
    source_range: timeRange(0, duration, rate),
    effects: [],
    markers: [],
    enabled: true,
    color: null,
    children: clips,
    kind,
  };
}

export function buildOtioTimeline({
  projectId,
  sourcePath,
  sourceName,
  duration,
  hasAudio,
  keptSegments,
  removedSegments,
  editableSegments,
  analysisVersion,
  generatedAt = new Date().toISOString(),
  rate = DEFAULT_TIMELINE_RATE,
  mediaReferencePath = null,
  timelineLabel = "Kdenlive",
}) {
  const safeDuration = Math.max(0, finiteNumber(duration));
  const safeRate = Math.max(1, finiteNumber(rate, DEFAULT_TIMELINE_RATE));
  const kept = normalizeIntervals(keptSegments, safeDuration);
  const removed = normalizeIntervals(removedSegments, safeDuration);
  const decisions = normalizeDecisions(editableSegments, safeDuration);
  const full = buildFullSourceSegments(safeDuration, kept, removed);
  const versionIntervals = { "full-segmented": full, "speech-candidates": removed, kept };
  const children = [];
  const versionMetadata = TIMELINE_VERSIONS.map((version) => {
    const intervals = versionIntervals[version.key];
    const contentDuration = intervals.reduce((total, interval) => total + interval.end - interval.start, 0);
    const videoTrackName = `${version.label} · vidéo`;
    const audioTrackName = `${version.label} · audio`;
    children.push(buildTrack({
      name: videoTrackName,
      kind: "Video",
      clips: buildAlignedItems({ sourcePath, sourceName, intervals, duration: safeDuration, rate: safeRate, trackKind: "Video", versionKey: version.key, versionLabel: version.label, decision: version.decision, mediaReferencePath }),
      projectId,
      versionKey: version.key,
      versionLabel: version.label,
      duration: safeDuration,
      rate: safeRate,
    }));
    if (hasAudio) {
      children.push(buildTrack({
        name: audioTrackName,
        kind: "Audio",
        clips: buildAlignedItems({ sourcePath, sourceName, intervals, duration: safeDuration, rate: safeRate, trackKind: "Audio", versionKey: version.key, versionLabel: version.label, decision: version.decision, mediaReferencePath }),
        projectId,
        versionKey: version.key,
        versionLabel: version.label,
        duration: safeDuration,
        rate: safeRate,
      }));
    }
    return {
      key: version.key,
      label: version.label,
      decision: version.decision,
      source_duration_seconds: safeDuration,
      content_duration_seconds: contentDuration,
      aligned_to_source_timecode: true,
      video_track: videoTrackName,
      audio_track: hasAudio ? audioTrackName : null,
    };
  });

  return {
    OTIO_SCHEMA: "Timeline.1",
    metadata: {
      "Track / Content": {
        schema_version: OTIO_TIMELINE_VERSION,
        project_id: projectId,
        source_name: sourceName,
        source_path: path.resolve(sourcePath),
        source_duration_seconds: safeDuration,
        timeline_rate: safeRate,
        has_audio: Boolean(hasAudio),
        media_reference_mode: mediaReferencePath ? "relative-portable" : "absolute-local",
        media_reference_path: mediaReferencePath || null,
        analysis_version: analysisVersion || null,
        generated_at: generatedAt,
        track_layout: "three-version-groups-aligned-to-source-timecode",
        versions: versionMetadata,
        kept_segments: kept,
        removed_segments: removed,
        editable_decisions: decisions,
      },
    },
    name: `${sourceName} · trois versions · ${timelineLabel}`,
    global_start_time: rationalTime(0, safeRate),
    tracks: {
      OTIO_SCHEMA: "Stack.1",
      metadata: {},
      name: "03 versions · source · suppression · conservation",
      source_range: null,
      effects: [],
      markers: [],
      enabled: true,
      color: null,
      children,
    },
  };
}

export function buildTimelineDecisions({
  projectId,
  sourcePath,
  sourceName,
  duration,
  hasAudio,
  keptSegments,
  removedSegments,
  editableSegments,
  analysis,
  generatedAt = new Date().toISOString(),
}) {
  const safeDuration = Math.max(0, finiteNumber(duration));
  return {
    schema_version: OTIO_TIMELINE_VERSION,
    project_id: projectId,
    generated_at: generatedAt,
    source: {
      name: sourceName,
      path: path.resolve(sourcePath),
      duration_seconds: safeDuration,
      has_audio: Boolean(hasAudio),
    },
    analysis: {
      version: analysis?.analysisVersion || null,
      engine: analysis?.engine || null,
      warnings: Array.isArray(analysis?.warnings) ? analysis.warnings : [],
    },
    kept_segments: normalizeIntervals(keptSegments, safeDuration),
    removed_segments: normalizeIntervals(removedSegments, safeDuration),
    editable_segments: normalizeDecisions(editableSegments, safeDuration),
    versions: TIMELINE_VERSIONS.map(({ key, label, decision }) => ({ key, label, decision })),
  };
}

export function buildTimelineManifest({ projectId, sourcePath, sourceName, duration, hasAudio, analysisVersion, generatedAt, timelineFile, decisionsFile, handoff = null }) {
  return {
    schema_version: OTIO_TIMELINE_VERSION,
    project_id: projectId,
    generated_at: generatedAt,
    timeline_file: timelineFile,
    decisions_file: decisionsFile,
    source: {
      name: sourceName,
      path: path.resolve(sourcePath),
      duration_seconds: Math.max(0, finiteNumber(duration)),
      has_audio: Boolean(hasAudio),
    },
    handoff: {
      editor: "Kdenlive",
      format: "OpenTimelineIO",
      analysis_version: analysisVersion || null,
      media_policy: "Les médias restent locaux ; le fichier OTIO référence le chemin source stable du projet.",
      note: "La timeline contient trois groupes alignés sur le timecode source : complète segmentée, passages parlés à supprimer et passages sans parole à conserver. Les titres, effets et réglages propres à Kdenlive se font après import.",
      versions: TIMELINE_VERSIONS.map(({ key, label, decision }) => ({ key, label, decision })),
      profiles: handoff?.profiles || [
        { key: "kdenlive", editor: "Kdenlive", timeline_file: timelineFile, media_policy: "chemin absolu local" },
        { key: "portable-professional", editor: "Resolve / Premiere Pro / Avid", timeline_file: "output/handoff/timeline.otio", otioz_file: "output/handoff/timeline.otioz", media_policy: "média inclus dans le pack" },
        { key: "practical-preview", editor: "Movavi / PowerDirector / VideoStudio / CapCut", preview_file: "output/handoff/preview.mp4", subtitles_file: "output/handoff/subtitles.srt", media_policy: "MP4 aplati + SRT" },
      ],
    },
  };
}
