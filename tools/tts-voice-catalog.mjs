import { TTS_LANGUAGE_HINTS, detectTtsLanguage } from "./tts-language-detection.mjs";

export const TTS_LANGUAGE_PROFILES = Object.freeze({
  fr: {
    key: "fr", label: "Français (France)", locale: "fr-FR", hints: TTS_LANGUAGE_HINTS.fr,
    voices: {
      male: { id: "fr-FR-RemyMultilingualNeural", label: "Voix masculine · Rémy" },
      female: { id: "fr-FR-VivienneMultilingualNeural", label: "Voix féminine · Vivienne" },
      henri: { id: "fr-FR-HenriNeural", label: "Voix masculine · Henri" },
    },
  },
  en: {
    key: "en", label: "English (United States)", locale: "en-US", hints: TTS_LANGUAGE_HINTS.en,
    voices: {
      male: { id: "en-US-AndrewMultilingualNeural", label: "Voix masculine · Andrew" },
      female: { id: "en-US-AvaMultilingualNeural", label: "Voix féminine · Ava" },
    },
  },
  es: {
    key: "es", label: "Español (España)", locale: "es-ES", hints: TTS_LANGUAGE_HINTS.es,
    voices: {
      male: { id: "es-ES-AlvaroNeural", label: "Voix masculine · Álvaro" },
      female: { id: "es-ES-ElviraNeural", label: "Voix féminine · Elvira" },
    },
  },
  it: {
    key: "it", label: "Italiano (Italia)", locale: "it-IT", hints: TTS_LANGUAGE_HINTS.it,
    voices: {
      male: { id: "it-IT-GiuseppeMultilingualNeural", label: "Voix masculine · Giuseppe" },
      female: { id: "it-IT-IsabellaNeural", label: "Voix féminine · Isabella" },
    },
  },
  de: {
    key: "de", label: "Deutsch (Deutschland)", locale: "de-DE", hints: TTS_LANGUAGE_HINTS.de,
    voices: {
      male: { id: "de-DE-FlorianMultilingualNeural", label: "Voix masculine · Florian" },
      female: { id: "de-DE-SeraphinaMultilingualNeural", label: "Voix féminine · Seraphina" },
    },
  },
  pt: {
    key: "pt", label: "Português (Brasil)", locale: "pt-BR", hints: TTS_LANGUAGE_HINTS.pt,
    voices: {
      male: { id: "pt-BR-AntonioNeural", label: "Voix masculine · Antônio" },
      female: { id: "pt-BR-FranciscaNeural", label: "Voix féminine · Francisca" },
    },
  },
});

export const TTS_LANGUAGE_KEYS = new Set(Object.keys(TTS_LANGUAGE_PROFILES));
export const TTS_VOICE_KEYS = new Set(["male", "female", "henri"]);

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
  if (voiceKey === "henri" && detection.language !== "fr") {
    throw new Error("La voix Henri est disponible uniquement pour le français.");
  }
  const profile = TTS_LANGUAGE_PROFILES[detection.language] || TTS_LANGUAGE_PROFILES.fr;
  const selectedVoice = profile.voices[voiceKey];
  if (!selectedVoice) throw new Error("Cette voix n’est pas disponible pour la langue choisie.");
  return {
    key: voiceKey,
    ...selectedVoice,
    language: profile.key,
    languageLabel: profile.label,
    languageConfidence: detection.confidence,
    languageSource: requestedLanguage === "auto" ? "auto" : "manual",
  };
}
