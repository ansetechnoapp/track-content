/**
 * Lightweight, deterministic language detection for the local TTS catalogue.
 *
 * This is intentionally not presented as a general-purpose language detector:
 * it chooses between the languages for which this project has native voices.
 * Phrases are matched against token sequences so that multi-word hints are not
 * silently ignored by a set-of-words comparison.
 */

export const TTS_LANGUAGE_HINTS = Object.freeze({
  fr: Object.freeze({
    strong: ["bonjour", "bienvenue", "maison", "lumière naturelle", "espaces ouverts", "élégante", "chaleureuse", "narration", "voix", "français", "aujourd'hui", "parce que"],
    common: ["dans", "avec", "pour", "cette", "une", "des", "les", "et", "est", "sur", "vous", "nous", "qui", "mais", "comme", "plus", "être"],
  }),
  en: Object.freeze({
    strong: ["hello", "welcome", "house", "home", "natural light", "open spaces", "elegant", "warm", "atmosphere", "narration", "voice", "english", "today", "because"],
    common: ["the", "this", "with", "for", "and", "is", "are", "to", "of", "in", "on", "you", "we", "that", "but", "as", "more", "be"],
  }),
  es: Object.freeze({
    strong: ["hola", "bienvenidos", "casa", "luz natural", "espacios abiertos", "elegante", "acogedora", "narración", "voz", "español", "hoy", "porque"],
    common: ["esta", "una", "el", "la", "los", "las", "y", "con", "para", "que", "es", "en", "por", "usted", "pero", "como", "más", "ser"],
  }),
  it: Object.freeze({
    strong: ["ciao", "benvenuti", "casa", "luce naturale", "spazi aperti", "elegante", "accogliente", "narrazione", "voce", "italiano", "oggi", "perché"],
    common: ["questa", "una", "il", "la", "gli", "le", "e", "con", "per", "che", "è", "in", "di", "sono", "ma", "come", "più", "essere"],
  }),
  de: Object.freeze({
    strong: ["hallo", "willkommen", "haus", "natürliches licht", "offene räume", "elegante", "atmosphäre", "erzählung", "stimme", "deutsch", "heute", "weil"],
    common: ["diesem", "eine", "der", "die", "das", "und", "mit", "für", "ist", "in", "auf", "sie", "wir", "zu", "aber", "wie", "mehr", "sein"],
  }),
  pt: Object.freeze({
    strong: ["olá", "bem-vindo", "bem-vindos", "casa", "luz natural", "espaços abertos", "elegante", "acolhedora", "narração", "voz", "português", "hoje", "porque"],
    common: ["esta", "uma", "o", "a", "os", "as", "e", "com", "para", "que", "é", "em", "por", "você", "mas", "como", "mais", "ser"],
  }),
});

export function normalizeTtsTokens(value) {
  return String(value || "")
    .toLocaleLowerCase("fr-FR")
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .match(/\p{L}+/gu) || [];
}

function containsSequence(tokens, sequence) {
  if (!sequence.length || sequence.length > tokens.length) return false;
  for (let index = 0; index <= tokens.length - sequence.length; index += 1) {
    if (sequence.every((token, offset) => tokens[index + offset] === token)) return true;
  }
  return false;
}

function scoreLanguage(tokens, hints) {
  const tokenSet = new Set(tokens);
  const strong = hints.strong.map(normalizeTtsTokens);
  const common = hints.common.map(normalizeTtsTokens);
  const strongPhraseHits = strong.filter((hint) => hint.length > 1 && containsSequence(tokens, hint)).length;
  const strongWordHits = strong.filter((hint) => hint.length === 1 && tokenSet.has(hint[0])).length;
  const commonWordHits = common.filter((hint) => hint.length === 1 && tokenSet.has(hint[0])).length;
  const commonTokenHits = tokens.reduce((count, token) => count + (common.some((hint) => hint.length === 1 && hint[0] === token) ? 1 : 0), 0);
  return {
    score: strongPhraseHits * 8 + strongWordHits * 4 + Math.min(commonWordHits, 8) + Math.min(commonTokenHits, 6),
    strongPhraseHits,
    strongWordHits,
    commonWordHits,
  };
}

export function detectTtsLanguage(text, profiles = TTS_LANGUAGE_HINTS) {
  const tokens = normalizeTtsTokens(text);
  const ranked = Object.entries(profiles).map(([key, hints]) => ({ key, ...scoreLanguage(tokens, hints) }))
    .sort((a, b) => b.score - a.score || b.strongPhraseHits - a.strongPhraseHits || b.strongWordHits - a.strongWordHits || b.commonWordHits - a.commonWordHits);
  const best = ranked[0] || { key: "fr", score: 0, strongPhraseHits: 0, strongWordHits: 0, commonWordHits: 0 };
  const runnerUp = ranked[1] || { score: 0 };
  const scoreGap = best.score - runnerUp.score;
  const hasEnoughEvidence = best.strongPhraseHits > 0 || best.strongWordHits >= 2 || best.commonWordHits >= 4;
  const confidence = best.score >= 10 && scoreGap >= 3 ? "high" : best.score >= 4 && scoreGap >= 2 && hasEnoughEvidence ? "medium" : "low";
  return { language: best.key, confidence, score: best.score, scoreGap };
}
