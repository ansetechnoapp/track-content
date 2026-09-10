import assert from "node:assert/strict";
import test from "node:test";
import { buildWordSrt, validateWordCues, wordTimingAudit } from "../tools/word-subtitles.mjs";

test("le SRT mot par mot conserve les intervalles et laisse les pauses vides", () => {
  const cues = [
    { index: 0, text: "Un", startUs: 100_000, durationUs: 250_000 },
    { index: 1, text: "mot", startUs: 600_000, durationUs: 200_000 },
  ];
  const srt = buildWordSrt(cues);
  assert.match(srt, /00:00:00,100 --> 00:00:00,350\nUn/);
  assert.match(srt, /00:00:00,600 --> 00:00:00,800\nmot/);
  assert.equal(wordTimingAudit(cues, 1).pauseSeconds, 0.25);
});

test("les timecodes incohérents sont refusés avant CapCut", () => {
  assert.throws(() => validateWordCues([
    { text: "a", startUs: 500, durationUs: 1000 },
    { text: "b", startUs: 100, durationUs: 1000 },
  ]), /monotones/);
});

test("les valeurs numériques non finies sont neutralisées sans polluer le SRT", () => {
  const cues = validateWordCues([{ text: "sûr", startUs: Number.POSITIVE_INFINITY, durationUs: 250_000 }]);
  assert.equal(cues[0].startUs, 0);
  assert.match(buildWordSrt(cues), /00:00:00,000 --> 00:00:00,250/);
});

test("les valeurs temporelles hors entier sûr sont neutralisées", () => {
  const cues = validateWordCues([{ text: "sûr", startUs: Number.MAX_SAFE_INTEGER + 10_000, durationUs: 250_000 }]);
  assert.equal(cues[0].startUs, 0);
});

test("l’arrondi milliseconde SRT reste monotone pour des timecodes sub-millisecondes", () => {
  const srt = buildWordSrt([
    { text: "a", startUs: 100, durationUs: 800 },
    { text: "b", startUs: 900, durationUs: 100 },
    { text: "c", startUs: 1_050, durationUs: 100 },
  ]);
  assert.match(srt, /00:00:00,000 --> 00:00:00,001\na/);
  assert.match(srt, /00:00:00,001 --> 00:00:00,002\nb/);
  assert.match(srt, /00:00:00,002 --> 00:00:00,003\nc/);
});
