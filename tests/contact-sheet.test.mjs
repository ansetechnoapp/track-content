import assert from "node:assert/strict";
import test from "node:test";
import { buildAiPrompt, buildIntervalTimestamps } from "../tools/contact-sheet-service.mjs";

test("interval captures include the beginning and the end in chronological order", () => {
  assert.deepEqual(buildIntervalTimestamps(61, 5), [0, 5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60, 61]);
});

test("interval captures avoid duplicate timestamps when the interval reaches the end", () => {
  assert.deepEqual(buildIntervalTimestamps(60, 10), [0, 10, 20, 30, 40, 50, 60]);
});

test("invalid capture intervals are rejected", () => {
  assert.throws(() => buildIntervalTimestamps(60, 0), /compris entre 0,1 et 300/);
  assert.throws(() => buildIntervalTimestamps(60, 301), /compris entre 0,1 et 300/);
});

test("editorial AI prompt prioritizes viewer experience over shot-by-shot description", () => {
  const prompt = buildAiPrompt({
    sourceName: "cabane.mp4",
    sheets: [{ index: 1 }, { index: 2 }],
    timelineText: "F001 | 00:00:00.000 | début du rush",
  });

  assert.match(prompt, /directeur éditorial/i);
  assert.match(prompt, /expérience que la vidéo doit faire vivre/i);
  assert.match(prompt, /Aucune voix off recommandée/i);
  assert.match(prompt, /4 à 6 temps forts/i);
  assert.doesNotMatch(prompt, /Commence par produire une description chronologique/i);
  assert.doesNotMatch(prompt, /observation visuelle, action probable, ambiance et confiance/i);
});
