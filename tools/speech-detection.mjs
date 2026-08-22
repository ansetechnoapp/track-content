const NON_SPEECH_LABELS = /^(?:blank[_ ]audio|silence|music|noise|applause|instrumental|inaudible|no speech|background noise|sound effect|♪+|…+)$/i;
const SPECIAL_TOKEN = /<\|[^>]+\|>/g;
const WORD = /[\p{L}\p{M}]+(?:['’-][\p{L}\p{M}]+)*/gu;

/**
 * Keep only segments supported by both voice activity and plausible speech.
 * Whisper can hallucinate words when it is fed music, applause or room tone,
 * so a VAD hit alone is deliberately never enough to remove a segment.
 */
export function normalizeSegments(raw, duration, sensitivity = "prudent", musicPresent = true, keepAmbiguous = true, mergeShortGaps = true, hasVad = false) {
  const source = Array.isArray(raw?.transcription) ? raw.transcription : Array.isArray(raw?.segments) ? raw.segments : [];
  const settings = getSpeechConfirmationSettings(sensitivity, musicPresent, keepAmbiguous, hasVad);
  const pad = hasVad ? 0 : sensitivity === "agressif" ? 0.10 : sensitivity === "normal" ? 0.07 : 0.04;
  const segments = source.map((item) => {
    const text = cleanText(item?.text || item?.content || "");
    const start = readTimestamp(item, "start");
    const end = readTimestamp(item, "end");
    const measuredConfidence = readSpeechConfidence(item);
    const noSpeechProbability = readNoSpeechProbability(item);
    return {
      start: Math.max(0, start - pad),
      end: Math.min(duration || end, end + pad),
      text,
      confidence: measuredConfidence ?? 0.75,
      confidenceEstimated: measuredConfidence === null,
      noSpeechProbability,
      hasVad,
    };
  }).filter((segment) => segment.end > segment.start && isConfirmedSpeech(segment, settings)).sort((a, b) => a.start - b.start);

  const merged = [];
  for (const segment of segments) {
    const previous = merged.at(-1);
    const canMerge = previous && (segment.start <= previous.end || (mergeShortGaps && segment.start - previous.end <= 0.35));
    if (canMerge) {
      previous.end = Math.max(previous.end, segment.end);
      previous.text = `${previous.text} ${segment.text}`.trim();
      previous.confidence = Math.min(previous.confidence, segment.confidence);
      previous.confidenceEstimated = previous.confidenceEstimated || segment.confidenceEstimated;
      previous.noSpeechProbability = Math.max(previous.noSpeechProbability ?? 0, segment.noSpeechProbability ?? 0);
    } else {
      merged.push({ ...segment });
    }
  }
  return merged.map((segment) => ({
    start: segment.start,
    end: segment.end,
    text: segment.text,
    confidence: segment.confidence,
    confidenceEstimated: segment.confidenceEstimated,
    reason: segment.confidence >= 0.75 && (segment.noSpeechProbability === null || segment.noSpeechProbability <= 0.35)
      ? "parole confirmée"
      : "parole probable",
  }));
}

export function getSpeechConfirmationSettings(sensitivity = "prudent", musicPresent = true, keepAmbiguous = true, hasVad = false) {
  const preset = sensitivity === "agressif"
    ? { minimumConfidence: 0.58, minimumWords: 1 }
    : sensitivity === "normal"
      ? { minimumConfidence: 0.64, minimumWords: 2 }
      : { minimumConfidence: 0.70, minimumWords: 2 };

  // The protection is intentionally conservative when music/ambience is present:
  // speech text, a low no-speech score and a reliable decoder score are required.
  const strictness = 0.04;
  return {
    minimumConfidence: Math.min(0.88, preset.minimumConfidence + strictness + (keepAmbiguous ? 0.04 : 0)),
    minimumWords: Math.max(2, preset.minimumWords),
    maxNoSpeechProbability: 0.45,
    hasVad,
    musicPresent,
    keepAmbiguous,
  };
}

export function isConfirmedSpeech(segment, settings) {
  const text = cleanText(segment.text);
  const words = text.match(WORD) || [];
  const normalizedText = text.toLocaleLowerCase();
  if (!text || words.length === 0 || NON_SPEECH_LABELS.test(normalizedText) || looksLikeDecoderHallucination(text, words)) return false;

  const noSpeechProbability = segment.noSpeechProbability;
  if (noSpeechProbability !== null && noSpeechProbability > settings.maxNoSpeechProbability) return false;
  if (segment.confidence < settings.minimumConfidence) return false;

  // Without VAD, accept only when Whisper itself supplies both scores. This
  // keeps a missing/weak local engine from cutting ambience by accident.
  if (settings.musicPresent && !settings.hasVad && (noSpeechProbability === null || segment.confidenceEstimated)) return false;

  if (words.length >= settings.minimumWords) return true;
  if (words.length !== 1) return false;

  // One-word replies are real speech too, but are easy for music to trigger.
  return words[0].length >= 3
    && !segment.confidenceEstimated
    && segment.confidence >= 0.82
    && noSpeechProbability !== null
    && noSpeechProbability <= 0.25;
}

function cleanText(value) {
  return String(value)
    .replace(SPECIAL_TOKEN, " ")
    .replace(/\[[^\]]+\]/g, " ")
    .replace(/\s+/g, " ")
    .trim();
}

function looksLikeDecoderHallucination(text, words) {
  if (/[♪♫]/u.test(text)) return true;
  if (words.length >= 4 && new Set(words.map((word) => word.toLocaleLowerCase())).size / words.length < 0.4) return true;
  if (/^(?:subtitles?|字幕|amara|www\.|https?:)/i.test(text)) return true;
  return false;
}

function readTimestamp(item, side) {
  const direct = item?.timestamps?.[side] ?? item?.[side];
  if (typeof direct === "number") return direct > 10000 ? direct / 1000 : direct;
  if (typeof direct === "string") return timestampToSeconds(direct);
  const offset = item?.offsets?.[side === "start" ? "from" : "to"];
  return typeof offset === "number" ? offset / 1000 : 0;
}

function timestampToSeconds(value) {
  const match = String(value).match(/(\d+):(\d+):(\d+)(?:[,.](\d+))?/);
  if (!match) return Number.parseFloat(value) || 0;
  return Number(match[1]) * 3600 + Number(match[2]) * 60 + Number(match[3]) + Number(`0.${match[4] || "0"}`);
}

function readSpeechConfidence(item) {
  if (typeof item?.confidence === "number") return clamp(item.confidence);
  const tokens = Array.isArray(item?.tokens)
    ? item.tokens.filter((token) => typeof token?.p === "number" && !String(token?.text || "").match(SPECIAL_TOKEN))
    : [];
  if (tokens.length) return tokens.reduce((total, token) => total + token.p, 0) / tokens.length;
  return null;
}

function readNoSpeechProbability(item) {
  const value = item?.no_speech_prob ?? item?.noSpeechProbability;
  return typeof value === "number" ? clamp(value) : null;
}

function clamp(value) {
  return Math.max(0, Math.min(1, value));
}
