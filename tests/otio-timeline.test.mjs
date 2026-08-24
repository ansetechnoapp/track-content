import assert from "node:assert/strict";
import test from "node:test";
import { buildOtioTimeline, buildTimelineDecisions, OTIO_TIMELINE_VERSION } from "../tools/otio-timeline.mjs";

const fixture = {
  projectId: "speech-test-project",
  sourcePath: "C:\\video\\source.mp4",
  sourceName: "source.mp4",
  duration: 10,
  hasAudio: true,
  keptSegments: [
    { start: 0, end: 2 },
    { start: 4, end: 6 },
    { start: 8, end: 10 },
  ],
  removedSegments: [
    { start: 2, end: 4 },
    { start: 6, end: 8 },
  ],
  editableSegments: [
    { id: "speech-1", start: 2, end: 4, text: "Bonjour", confidence: 0.92, review: "remove" },
    { id: "speech-2", start: 6, end: 8, text: "Musique", confidence: 0.4, review: "keep" },
  ],
  analysisVersion: "word-timecodes-v3",
  generatedAt: "2026-08-24T00:00:00.000Z",
};

test("OTIO timeline contains aligned video and audio clips", () => {
  const timeline = buildOtioTimeline(fixture);
  assert.equal(timeline.OTIO_SCHEMA, "Timeline.1");
  assert.equal(timeline.metadata["Track / Content"].schema_version, OTIO_TIMELINE_VERSION);
  assert.equal(timeline.tracks.children.length, 6);
  assert.equal(timeline.tracks.children[0].kind, "Video");
  assert.equal(timeline.tracks.children[1].kind, "Audio");
  assert.equal(timeline.tracks.children[0].metadata["Track / Content"].version_key, "full-segmented");
  assert.equal(timeline.tracks.children[2].metadata["Track / Content"].version_key, "speech-candidates");
  assert.equal(timeline.tracks.children[4].metadata["Track / Content"].version_key, "kept");
  assert.equal(timeline.tracks.children[0].children.length, 5);
  assert.equal(timeline.tracks.children[2].children[0].OTIO_SCHEMA, "Gap.1");
  assert.equal(timeline.tracks.children[2].children[1].source_range.start_time.value, 60);
  assert.equal(timeline.tracks.children[2].children[1].source_range.duration.value, 60);
  assert.match(timeline.tracks.children[0].children[0].media_references.DEFAULT_MEDIA.target_url, /^file:\/\//);
  assert.equal(timeline.metadata["Track / Content"].versions.length, 3);
});

test("OTIO timeline can omit audio when the source has no audio", () => {
  const timeline = buildOtioTimeline({ ...fixture, hasAudio: false });
  assert.equal(timeline.tracks.children.length, 3);
  assert.equal(timeline.tracks.children[0].kind, "Video");
  assert.equal(timeline.tracks.children[2].metadata["Track / Content"].version_key, "kept");
});

test("timeline decisions preserve manual keep/remove choices", () => {
  const decisions = buildTimelineDecisions({
    ...fixture,
    analysis: { analysisVersion: fixture.analysisVersion, engine: "test-engine", warnings: [] },
  });
  assert.equal(decisions.schema_version, OTIO_TIMELINE_VERSION);
  assert.equal(decisions.editable_segments[1].review, "keep");
  assert.equal(decisions.analysis.version, "word-timecodes-v3");
  assert.equal(decisions.source.has_audio, true);
});

test("timeline keeps the three version groups even when one category is empty", () => {
  const timeline = buildOtioTimeline({
    ...fixture,
    keptSegments: [],
    removedSegments: [{ start: 0, end: 10 }],
    editableSegments: [{ id: "speech-all", start: 0, end: 10, review: "remove" }],
  });
  assert.equal(timeline.tracks.children.length, 6);
  assert.equal(timeline.metadata["Track / Content"].versions[2].content_duration_seconds, 0);
  assert.equal(timeline.tracks.children[4].children.every((item) => item.OTIO_SCHEMA === "Gap.1"), true);
});
