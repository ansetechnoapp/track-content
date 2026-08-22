import assert from "node:assert/strict";
import test from "node:test";
import { normalizeSegments } from "../tools/speech-detection.mjs";

function item(from, to, text, confidence, noSpeech) {
  return { offsets: { from, to }, text, confidence, no_speech_prob: noSpeech };
}

test("speech-only detection rejects music labels and noisy decoder text", () => {
  const raw = {
    transcription: [
      item(0, 2000, "music", 0.98, 0.92),
      item(2200, 4200, "la la la la", 0.91, 0.20),
      item(4500, 7000, "Hello, welcome here", 0.86, 0.04),
    ],
  };

  const segments = normalizeSegments(raw, 8, "prudent", true, true, true, true);
  assert.deepEqual(segments.map(({ start, end, text }) => ({ start, end, text })), [
    { start: 4.5, end: 7, text: "Hello, welcome here" },
  ]);
});

test("speech-only detection keeps an ambiguous transcription out of the export", () => {
  const raw = { transcription: [item(0, 2500, "beautiful singing in the background", 0.91, 0.72)] };
  assert.deepEqual(normalizeSegments(raw, 4, "agressif", true, false, true, true), []);
});

test("a short human reply needs stronger evidence than a full sentence", () => {
  const raw = {
    transcription: [
      item(0, 900, "oui", 0.90, 0.08),
      item(1200, 2100, "non", 0.70, 0.08),
    ],
  };
  const segments = normalizeSegments(raw, 3, "prudent", true, true, true, true);
  assert.deepEqual(segments.map((segment) => segment.text), ["oui"]);
});

test("without VAD, missing speech scores are kept rather than cut", () => {
  const raw = { transcription: [item(0, 2500, "Welcome to the video", undefined, undefined)] };
  assert.deepEqual(normalizeSegments(raw, 3, "prudent", true, true, true, false), []);
});

test("confirmed speech segments can still be merged across a short gap", () => {
  const raw = {
    transcription: [
      item(0, 1200, "First sentence", 0.88, 0.03),
      item(1400, 2800, "second sentence", 0.87, 0.03),
    ],
  };
  const segments = normalizeSegments(raw, 4, "prudent", true, true, true, true);
  assert.equal(segments.length, 1);
  assert.equal(segments[0].text, "First sentence second sentence");
  assert.equal(segments[0].start, 0);
  assert.equal(segments[0].end, 2.8);
});
