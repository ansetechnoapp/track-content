import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

import {
  TTS_ALLOWED_VOICE_GROUPS,
  TTS_DEFAULT_VOICE_KEY,
  TTS_FORBIDDEN_VOICE_IDS,
  TTS_FORBIDDEN_VOICE_KEYS,
  TTS_LANGUAGE_KEYS,
  TTS_LANGUAGE_PROFILES,
  TTS_VOICE_KEYS,
  resolveTtsVoice,
} from "../tools/tts-voice-catalog.mjs";
import { normalizeTtsRequest } from "../tools/native-tts-runner.mjs";

const FIFTEEN_RESOLUTIONS = [
  { voice: "male", language: "fr", expectedId: "fr-FR-RemyMultilingualNeural", name: "Rémy" },
  { voice: "female", language: "fr", expectedId: "fr-FR-VivienneMultilingualNeural", name: "Vivienne" },
  { voice: "denise", language: "fr", expectedId: "fr-FR-DeniseNeural", name: "Denise" },
  { voice: "ariane", language: "fr", expectedId: "fr-CH-ArianeNeural", name: "Ariane" },
  { voice: "charline", language: "fr", expectedId: "fr-BE-CharlineNeural", name: "Charline" },
  { voice: "male", language: "en", expectedId: "en-US-AndrewMultilingualNeural", name: "Andrew" },
  { voice: "female", language: "en", expectedId: "en-US-AvaMultilingualNeural", name: "Ava" },
  { voice: "male", language: "es", expectedId: "es-ES-AlvaroNeural", name: "Álvaro" },
  { voice: "female", language: "es", expectedId: "es-ES-ElviraNeural", name: "Elvira" },
  { voice: "male", language: "it", expectedId: "it-IT-GiuseppeMultilingualNeural", name: "Giuseppe" },
  { voice: "female", language: "it", expectedId: "it-IT-IsabellaNeural", name: "Isabella" },
  { voice: "male", language: "de", expectedId: "de-DE-FlorianMultilingualNeural", name: "Florian" },
  { voice: "female", language: "de", expectedId: "de-DE-SeraphinaMultilingualNeural", name: "Seraphina" },
  { voice: "male", language: "pt", expectedId: "pt-BR-AntonioNeural", name: "Antônio" },
  { voice: "female", language: "pt", expectedId: "pt-BR-FranciscaNeural", name: "Francisca" },
];

test("le catalogue TTS expose exactement les 15 voix autorisées par langue et région", () => {
  assert.equal(TTS_ALLOWED_VOICE_GROUPS.length, 15);
  const keys = new Set(
    TTS_ALLOWED_VOICE_GROUPS.map((entry) => `${entry.language}:${entry.key}`),
  );
  assert.equal(keys.size, 15);
  for (const { voice, language, expectedId } of FIFTEEN_RESOLUTIONS) {
    const entry = TTS_ALLOWED_VOICE_GROUPS.find(
      (item) => item.language === language && item.key === voice,
    );
    assert.ok(entry, `catalogue absent pour ${language}/${voice}`);
    assert.equal(entry.id, expectedId);
  }
});

test("le catalogue exclut Henri des voix exposées et le maintient dans l'interdit", () => {
  assert.ok(TTS_FORBIDDEN_VOICE_KEYS.has("henri"));
  assert.ok(TTS_FORBIDDEN_VOICE_IDS.has("fr-FR-HenriNeural"));
  assert.equal(TTS_ALLOWED_VOICE_GROUPS.find((e) => e.key === "henri"), undefined);
  for (const entry of TTS_ALLOWED_VOICE_GROUPS) {
    assert.ok(!TTS_FORBIDDEN_VOICE_IDS.has(entry.id));
  }
});

test("résoudre les 15 combinaisons voix/langue renvoie l'identifiant Edge TTS attendu", () => {
  for (const { voice, language, expectedId, name } of FIFTEEN_RESOLUTIONS) {
    const resolved = resolveTtsVoice(voice, language, `Bonjour ${name}, test de résolution.`);
    assert.equal(resolved.id, expectedId, `${language}/${voice}`);
    assert.equal(resolved.key, voice);
  }
});

test("la voix par défaut reste Vivienne (féminine française) sans voix explicite", () => {
  assert.equal(TTS_DEFAULT_VOICE_KEY, "female");
  const resolved = resolveTtsVoice(undefined, "fr", "Bonjour le monde.");
  assert.equal(resolved.id, "fr-FR-VivienneMultilingualNeural");
});

test("Henri est rejeté à la résolution, quel que soit la langue demandée", () => {
  for (const language of ["fr", "auto"]) {
    assert.throws(
      () => resolveTtsVoice("henri", language, "Bonjour, test Henri."),
      /Voix invalide/,
    );
  }
});

test("les trois voix françaises réservées sont refusées pour une autre langue", () => {
  for (const voice of ["denise", "ariane", "charline"]) {
    assert.throws(
      () => resolveTtsVoice(voice, "en", "Hello, this is an English sentence."),
      /uniquement pour le français/,
    );
  }
});

test("le runner natif accepte les 15 clés valides et refuse Henri ou une voix inconnue", () => {
  const base = {
    schema_version: 1,
    request_id: "6f0e4a1c-1a1c-4a1e-8a1a-6f0e4a1c1a1c",
    project_id: "project-1",
    purpose: "audition",
    text: "Bonjour.\nVoici un second paragraphe avec 123.",
    language: "fr",
    settings: { rate: 0, pitch: 0, volume: 0, bass: 0, presence: 0, brilliance: 0 },
    profile: "natural",
  };
  for (const { voice, language } of FIFTEEN_RESOLUTIONS) {
    const value = { ...base, voice, language };
    assert.doesNotThrow(() => normalizeTtsRequest(value));
  }
  assert.throws(() => normalizeTtsRequest({ ...base, voice: "henri" }), /Voix invalide/);
  assert.throws(() => normalizeTtsRequest({ ...base, voice: "gerard" }), /Voix invalide/);
  assert.throws(() => normalizeTtsRequest({ ...base, voice: "eloise" }), /Voix invalide/);
  assert.throws(() => normalizeTtsRequest({ ...base, voice: "fabrice" }), /Voix invalide/);
});

test("les schémas v1 et v2 listent uniquement les clés autorisées par le catalogue", async () => {
  const v1Url = new URL(
    "../native/track-content-desktop/schemas/voice-tts-request.v1.schema.json",
    import.meta.url,
  );
  const v2Url = new URL(
    "../native/track-content-desktop/schemas/voice-tts-batch-request.v2.schema.json",
    import.meta.url,
  );
  const v1 = JSON.parse(await readFile(v1Url, "utf8"));
  const v2 = JSON.parse(await readFile(v2Url, "utf8"));
  const expected = Array.from(TTS_VOICE_KEYS).sort();
  const v1Voices = [...v1.properties.voice.enum].sort();
  assert.deepEqual(v1Voices, expected);
  const v2VoiceSection = v2.definitions?.voice ?? v2.allOf?.[0]?.then?.properties?.voice;
  const collect = (schema) => {
    if (!schema) return null;
    if (Array.isArray(schema.enum)) return [...schema.enum].sort();
    if (schema.properties?.voice?.enum) return [...schema.properties.voice.enum].sort();
    if (schema.items?.properties?.voice?.enum)
      return [...schema.items.properties.voice.enum].sort();
    return null;
  };
  const v2Voices = collect(v2) ?? collect(v2VoiceSection);
  assert.ok(v2Voices, "le schéma v2 doit exposer la liste des voix autorisées");
  assert.deepEqual(v2Voices, expected);
});

test("l'interface native egui propose les 15 clés et omet Henri", async () => {
  const rust = await readFile(
    new URL(
      "../native/track-content-desktop/src/app/editing_studio_audio_ui/tts_generation.rs",
      import.meta.url,
    ),
    "utf8",
  );
  assert.doesNotMatch(rust, /"henri"/);
  for (const key of ["male", "female", "denise", "ariane", "charline"]) {
    assert.match(rust, new RegExp(`"${key}"`));
  }
});

test("le panneau web expose les mêmes clés que le catalogue", async () => {
  const panel = await readFile(
    new URL("../app/components/voice-polish-panel.tsx", import.meta.url),
    "utf8",
  );
  assert.doesNotMatch(panel, /value:\s*"henri"/);
  for (const key of ["male", "female", "denise", "ariane", "charline"]) {
    assert.match(panel, new RegExp(`"${key}"`));
  }
});

test("les langues du catalogue couvrent les six déclarées par le runner", () => {
  assert.deepEqual(
    [...TTS_LANGUAGE_KEYS].sort(),
    ["de", "en", "es", "fr", "it", "pt"],
  );
  for (const lang of TTS_LANGUAGE_KEYS) {
    assert.ok(TTS_LANGUAGE_PROFILES[lang].voices.male, `male manquant pour ${lang}`);
    assert.ok(TTS_LANGUAGE_PROFILES[lang].voices.female, `female manquant pour ${lang}`);
  }
});
