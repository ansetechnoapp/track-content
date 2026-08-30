const NON_SPEECH_LABELS = /^(?:blank[_ ]audio|silence|music|noise|applause|instrumental|inaudible|no speech|background noise|sound effect|♪+|…+)$/i;
const SPECIAL_TOKEN = /<\|[^>]+\|>/g;
const SPECIAL_TOKEN_SINGLE = /<\|[^>]+\|>/;
const WORD = /[\p{L}\p{M}]+(?:['’-][\p{L}\p{M}]+)*/gu;

/**
 * Keep only segments supported by both voice activity and plausible speech.
 * Whisper can hallucinate words when it is fed music, applause or room tone,
 * so a VAD hit alone is deliberately never enough to remove a segment.
 */
export function normalizeSegments(raw, duration, sensitivity = "prudent", musicPresent = true, keepAmbiguous = true, mergeShortGaps = true, hasVad = false) {
  const source = Array.isArray(raw?.transcription) ? raw.transcription : Array.isArray(raw?.segments) ? raw.segments : [];
  const settings = getSpeechConfirmationSettings(sensitivity, musicPresent, keepAmbiguous, hasVad);
  const segments = source.map((item) => {
    const text = cleanText(item?.text || item?.content || "");
    // With Silero VAD, Whisper's segment timestamps describe the complete VAD
    // window, not necessarily the words inside it. Those windows can contain
    // long music/ambience gaps. Use word timestamps when available so only the
    // actual human speech is removed.
    const tokenBounds = readTokenBounds(item);
    // Word timestamps are tighter than the VAD window. Restore a small part
    // of Silero's speech padding so the first/last syllables are not left in
    // the exported video.
    const pad = tokenBounds ? (hasVad ? 0.18 : 0.10) : hasVad ? 0 : sensitivity === "agressif" ? 0.10 : sensitivity === "normal" ? 0.07 : 0.04;
    const start = tokenBounds?.start ?? readTimestamp(item, "start");
    const end = tokenBounds?.end ?? readTimestamp(item, "end");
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
    kind: "speech",
    sources: ["speech"],
    confidence: segment.confidence,
    confidenceEstimated: segment.confidenceEstimated,
    reason: segment.confidence >= 0.75 && (segment.noSpeechProbability === null || segment.noSpeechProbability <= 0.35)
      ? "parole confirmée"
      : "parole probable",
  }));
}

/**
 * Restrict Whisper-confirmed intervals to zones classified as speech by
 * inaSpeechSegmenter. Music, noise and noEnergy zones can never turn a
 * transcription hallucination into a cut, while speech over music/noise
 * remains eligible for removal.
 */
export function restrictSegmentsToInaSpeech(segments, inaSegments, padding = 0) {
  const speechZones = (Array.isArray(inaSegments) ? inaSegments : [])
    .filter((zone) => ["speech", "male", "female"].includes(String(zone?.label || "").toLowerCase()))
    .map((zone) => ({
      start: Math.max(0, Number(zone.start) - padding),
      end: Number(zone.end) + padding,
    }))
    .filter((zone) => zone.end > zone.start)
    .sort((a, b) => a.start - b.start);

  return (Array.isArray(segments) ? segments : []).flatMap((segment) => speechZones.map((zone) => ({
    ...segment,
    start: Math.max(segment.start, zone.start),
    end: Math.min(segment.end, zone.end),
  })).filter((candidate) => candidate.end - candidate.start >= 0.08)).sort((a, b) => a.start - b.start);
}

export function getSpeechConfirmationSettings(sensitivity = "prudent", musicPresent = true, keepAmbiguous = true, hasVad = false) {
  const preset = sensitivity === "agressif"
    ? { minimumConfidence: 0.30, minimumWords: 1 }
    : sensitivity === "normal"
      ? { minimumConfidence: 0.34, minimumWords: 2 }
      : { minimumConfidence: 0.38, minimumWords: 2 };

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
    ? item.tokens.filter((token) => typeof token?.p === "number" && isLexicalToken(token))
    : [];
  if (tokens.length) return tokens.reduce((total, token) => total + token.p, 0) / tokens.length;
  return null;
}

function isLexicalToken(token) {
  const text = String(token?.text || "");
  return Boolean(text.match(/[\p{L}\p{N}]/u)) && !SPECIAL_TOKEN_SINGLE.test(text) && !/^\[[^\]]+\]$/u.test(text);
}

function readTokenBounds(item) {
  const tokens = Array.isArray(item?.tokens)
    ? item.tokens.filter((token) => isSpeechToken(token))
    : [];
  const bounds = tokens.map((token) => ({
    start: readTimestamp(token, "start"),
    end: readTimestamp(token, "end"),
  })).filter((token) => token.end > token.start);
  if (!bounds.length) return null;
  return {
    start: Math.min(...bounds.map((token) => token.start)),
    end: Math.max(...bounds.map((token) => token.end)),
  };
}

function isSpeechToken(token) {
  const text = String(token?.text || "").trim();
  return Boolean(text) && !SPECIAL_TOKEN_SINGLE.test(text) && !/^\[[^\]]+\]$/u.test(text);
}

function readNoSpeechProbability(item) {
  const value = item?.no_speech_prob ?? item?.noSpeechProbability;
  return typeof value === "number" ? clamp(value) : null;
}

function clamp(value) {
  return Math.max(0, Math.min(1, value));
}
