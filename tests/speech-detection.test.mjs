import assert from "node:assert/strict";
import test from "node:test";
import { normalizeSegments, restrictSegmentsToInaSpeech } from "../tools/speech-detection.mjs";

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

test("word timestamps replace oversized VAD windows", () => {
  const raw = {
    transcription: [
      {
        offsets: { from: 0, to: 10000 },
        text: "hello there",
        confidence: 0.90,
        no_speech_prob: 0.05,
        tokens: [
          { text: " hello", offsets: { from: 500, to: 1000 }, p: 0.95 },
          { text: " there", offsets: { from: 1100, to: 1600 }, p: 0.95 },
        ],
      },
      {
        offsets: { from: 10000, to: 20000 },
        text: "again friend",
        confidence: 0.90,
        no_speech_prob: 0.05,
        tokens: [
          { text: " again", offsets: { from: 10400, to: 10900 }, p: 0.95 },
          { text: " friend", offsets: { from: 11000, to: 11600 }, p: 0.95 },
        ],
      },
    ],
  };

  const segments = normalizeSegments(raw, 20, "prudent", true, true, true, true);
  assert.deepEqual(segments.map(({ start, end }) => ({ start, end })), [
    { start: 0.32, end: 1.78 },
    { start: 10.22, end: 11.78 },
  ]);
});

test("Whisper full JSON with token probabilities accepts a real VAD speech window", () => {
  const raw = {
    transcription: [{
      offsets: { from: 0, to: 3510 },
      text: " Bonjour, ceci est un test de parole humaine.",
      tokens: [
        { text: "[_BEG_]", offsets: { from: 0, to: 0 }, p: 0.96 },
        { text: " Bonjour", offsets: { from: 140, to: 700 }, p: 0.42 },
        { text: " ceci", offsets: { from: 1190, to: 1520 }, p: 0.82 },
        { text: " est", offsets: { from: 1660, to: 1890 }, p: 0.91 },
        { text: " un", offsets: { from: 1890, to: 2020 }, p: 0.63 },
        { text: " test", offsets: { from: 2050, to: 2270 }, p: 0.96 },
        { text: " parole", offsets: { from: 2500, to: 2950 }, p: 0.97 },
        { text: " humaine", offsets: { from: 2960, to: 3240 }, p: 0.98 },
        { text: "[_TT_180]", offsets: { from: 3600, to: 3600 }, p: 0.02 },
      ],
    }],
  };
  const segments = normalizeSegments(raw, 5, "prudent", true, true, true, true);
  assert.equal(segments.length, 1);
  assert.equal(segments[0].start, 0);
  assert.ok(Math.abs(segments[0].end - 3.42) < 0.001);
});

test("inaSpeechSegmenter zones protect music and noise from Whisper cuts", () => {
  const clipped = restrictSegmentsToInaSpeech(
    [{ start: 0, end: 3, text: "spoken words", confidence: 0.9 }],
    [
      { label: "music", start: 0, end: 1.2 },
      { label: "speech", start: 1.2, end: 2.1 },
      { label: "noise", start: 2.1, end: 3 },
    ],
    0,
  );
  assert.deepEqual(clipped.map(({ start, end }) => ({ start, end })), [{ start: 1.2, end: 2.1 }]);
});
