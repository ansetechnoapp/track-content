import assert from "node:assert/strict";
import path from "node:path";
import test from "node:test";
import { buildCompactSrt, createZip } from "../tools/handoff-export.mjs";
import { buildOtioTimeline, buildTimelineDecisions, OTIO_TIMELINE_VERSION } from "../tools/otio-timeline.mjs";
import { buildPremiereEdl, buildPremiereXml } from "../tools/premiere-handoff-export.mjs";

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
  const targetUrl = timeline.tracks.children[0].children[0].media_references.DEFAULT_MEDIA.target_url;
  assert.equal(targetUrl, path.resolve(fixture.sourcePath));
  assert.equal(path.isAbsolute(targetUrl), true);
  assert.equal(targetUrl.startsWith("file://"), false);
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

test("portable OTIO uses a relative media reference for professional handoff", () => {
  const timeline = buildOtioTimeline({ ...fixture, mediaReferencePath: "media/source.mp4", timelineLabel: "portable" });
  const targetUrl = timeline.tracks.children[0].children[0].media_references.DEFAULT_MEDIA.target_url;
  assert.equal(targetUrl, "media/source.mp4");
  assert.equal(timeline.metadata["Track / Content"].media_reference_mode, "relative-portable");
});

test("compact subtitles follow the retained timeline", () => {
  const subtitles = buildCompactSrt({
    analysisSegments: [{ start: 0, end: 2, text: "Conserver", review: "keep" }],
    keptSegments: [{ start: 0, end: 1 }, { start: 3, end: 4 }],
  });
  assert.match(subtitles, /00:00:00,000 --> 00:00:01,000/);
  assert.match(subtitles, /Conserver/);
  assert.doesNotMatch(subtitles, /00:00:03/);
});

test("zip handoff has a standard archive signature", () => {
  const archive = createZip([{ name: "timeline.otio", data: "{}" }, { name: "media/source.mp4", data: Buffer.from([1, 2, 3]), compress: false }]);
  assert.equal(archive.readUInt32LE(0), 0x04034b50);
  assert.equal(archive.includes(Buffer.from("timeline.otio")), true);
  assert.equal(archive.readUInt32LE(archive.length - 22), 0x06054b50);
});

test("Premiere XML contains a compact editable sequence", () => {
  const xml = buildPremiereXml({ ...fixture, keptSegments: fixture.keptSegments, sourcePath: "C:\\handoff\\media\\source.mp4" });
  assert.match(xml, /<xmeml version="5">/);
  assert.match(xml, /<pathurl>file:\/\/\/C:\/handoff\/media\/source\.mp4<\/pathurl>/);
  assert.match(xml, /<start>0<\/start><end>60<\/end><in>0<\/in><out>60<\/out>/);
  assert.match(xml, /<start>60<\/start><end>120<\/end><in>120<\/in><out>180<\/out>/);
});

test("Premiere EDL contains source and record timecodes", () => {
  const edl = buildPremiereEdl({ sourceName: "source.mp4", keptSegments: fixture.keptSegments });
  assert.match(edl, /TITLE: TRACK CONTENT/);
  assert.match(edl, /001 {2}AX {7}A\/V {5}C/);
  assert.match(edl, /00:00:00:00 00:00:02:00 00:00:00:00 00:00:02:00/);
  assert.match(edl, /FROM CLIP NAME: source\.mp4/);
});
