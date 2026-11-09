import { TTS_LANGUAGE_HINTS, detectTtsLanguage } from "./tts-language-detection.mjs";
import { readFileSync } from "node:fs";

const voiceCatalog = JSON.parse(readFileSync(new URL("./tts-voice-catalog.json", import.meta.url), "utf8"));

const languageMetadata = {
  fr: { key: "fr", label: "Français (France)", locale: "fr-FR", hints: TTS_LANGUAGE_HINTS.fr },
  en: { key: "en", label: "English (United States)", locale: "en-US", hints: TTS_LANGUAGE_HINTS.en },
  es: { key: "es", label: "Español (España)", locale: "es-ES", hints: TTS_LANGUAGE_HINTS.es },
  it: { key: "it", label: "Italiano (Italia)", locale: "it-IT", hints: TTS_LANGUAGE_HINTS.it },
  de: { key: "de", label: "Deutsch (Deutschland)", locale: "de-DE", hints: TTS_LANGUAGE_HINTS.de },
  pt: { key: "pt", label: "Português (Brasil)", locale: "pt-BR", hints: TTS_LANGUAGE_HINTS.pt },
};

export const TTS_LANGUAGE_PROFILES = Object.freeze(Object.fromEntries(
  Object.entries(languageMetadata).map(([language, metadata]) => [language, Object.freeze({
    ...metadata,
    voices: Object.freeze(Object.fromEntries(
      voiceCatalog.voices
        .filter((voice) => voice.language === language)
        .map((voice) => [voice.key, {
          id: voice.id,
          label: voice.label,
          locale: voice.locale,
        }]),
    )),
  })]),
));

export const TTS_LANGUAGE_KEYS = new Set(Object.keys(TTS_LANGUAGE_PROFILES));
// Voix strictement interdites en production (projets actuels et futurs)
// conformément à la décision utilisateur : 02 (Henri), 05 (Éloïse), 07 (Fabrice), 09 (Gérard).
export const TTS_FORBIDDEN_VOICE_KEYS = new Set(["henri"]);
export const TTS_FORBIDDEN_VOICE_IDS = new Set([
  "fr-FR-HenriNeural",
  "fr-FR-EloiseNeural",
  "fr-CH-FabriceNeural",
  "fr-BE-GerardNeural",
]);

export const TTS_ALLOWED_VOICE_GROUPS = Object.freeze(voiceCatalog.voices.filter(
  (voice) => !TTS_FORBIDDEN_VOICE_KEYS.has(voice.key)
    && !TTS_FORBIDDEN_VOICE_IDS.has(voice.id),
));
export const TTS_ALLOWED_VOICES = TTS_ALLOWED_VOICE_GROUPS;
export const TTS_VOICE_KEYS = new Set(TTS_ALLOWED_VOICE_GROUPS.map((voice) => voice.key));

export function getVoicesByLanguageRegion(language = "auto") {
  const resolvedLanguage = language === "auto" ? "fr" : String(language);
  return TTS_ALLOWED_VOICE_GROUPS
    .filter((voice) => voice.language === resolvedLanguage)
    .slice()
    .sort((left, right) => left.region.localeCompare(right.region) || left.name.localeCompare(right.name));
}

// Voix appliquée quand aucune voix n’est précisée : en français, la clé « female »
// est fr-FR-VivienneMultilingualNeural. Règle et portée dans
// memory/agents/03-video-capcut-medias.md (§ « Voix de synthèse »).
export const TTS_DEFAULT_VOICE_KEY = "female";

export function resolveTtsVoice(value, language, text) {
  const voiceKey = String(value || TTS_DEFAULT_VOICE_KEY);
  if (!TTS_VOICE_KEYS.has(voiceKey)) throw new Error("Voix invalide : choisissez une voix proposée.");
  const requestedLanguage = String(language || "auto");
  if (requestedLanguage !== "auto" && !TTS_LANGUAGE_KEYS.has(requestedLanguage)) {
    throw new Error("Langue invalide : choisissez une langue proposée.");
  }
  const detection = requestedLanguage === "auto"
    ? detectTtsLanguage(text)
    : { language: requestedLanguage, confidence: "manual" };
  if (["denise", "ariane", "charline"].includes(voiceKey) && detection.language !== "fr") {
    throw new Error("Cette voix est disponible uniquement pour le français.");
  }
  const profile = TTS_LANGUAGE_PROFILES[detection.language] || TTS_LANGUAGE_PROFILES.fr;
  const selectedVoice = profile.voices[voiceKey];
  if (!selectedVoice) throw new Error("Cette voix n’est pas disponible pour la langue choisie.");
  if (TTS_FORBIDDEN_VOICE_IDS.has(selectedVoice.id)) throw new Error("Cette voix est interdite en production.");
  return {
    key: voiceKey,
    ...selectedVoice,
    language: profile.key,
    languageLabel: profile.label,
    languageConfidence: detection.confidence,
    languageSource: requestedLanguage === "auto" ? "auto" : "manual",
  };
}
