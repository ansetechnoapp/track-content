import assert from "node:assert/strict";
import test from "node:test";
import { buildTtsToneFilter, edgeTtsProsodyArgs, resolveTtsSettings } from "../tools/tts-controls.mjs";

test("les réglages TTS conservent un profil naturel par défaut", () => {
  assert.deepEqual(resolveTtsSettings(), {
    rate: 2,
    pitch: 0,
    volume: 0,
    bass: 0,
    presence: 0,
    brilliance: 0,
  });
  assert.deepEqual(edgeTtsProsodyArgs(), ["--rate", "+2%", "--volume", "+0%", "--pitch", "+0Hz"]);
  assert.equal(buildTtsToneFilter(), "");
});

test("les réglages TTS produisent les paramètres de prosodie et les fréquences demandées", () => {
  const settings = { rate: -12, pitch: -8, volume: 4, bass: 3, presence: -2, brilliance: 1 };
  assert.deepEqual(edgeTtsProsodyArgs(settings), ["--rate", "-12%", "--volume", "+4%", "--pitch", "-8Hz"]);
  const filter = buildTtsToneFilter(settings);
  assert.match(filter, /equalizer=f=120.*g=3/);
  assert.match(filter, /equalizer=f=3000.*g=-2/);
  assert.match(filter, /equalizer=f=8000.*g=1/);
  assert.match(filter, /alimiter=limit=0\.95/);
});

test("les réglages TTS refusent les valeurs hors limites", () => {
  assert.throws(() => resolveTtsSettings({ pitch: 41 }), /entre -40 et 40 Hz/);
  assert.throws(() => resolveTtsSettings({ bass: -7 }), /entre -6 et 6 dB/);
  assert.throws(() => resolveTtsSettings({ rate: 2.5 }), /valeur entière/);
});
