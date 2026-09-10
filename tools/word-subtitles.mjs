/** Utilities shared by the TTS server and tests for exact word subtitles. */

export function normalizeWordCues(value) {
  const cues = Array.isArray(value) ? value : Array.isArray(value?.cues) ? value.cues : [];
  return cues.map((cue, index) => ({
    index: Number.isInteger(cue?.index) ? cue.index : index,
    text: String(cue?.text || "").trim(),
    startUs: finiteMicroseconds(cue?.startUs),
    durationUs: finiteMicroseconds(cue?.durationUs),
  })).filter((cue) => cue.text && cue.durationUs > 0);
}

function finiteMicroseconds(value) {
  const parsed = Number(value);
  const rounded = Number.isFinite(parsed) ? Math.round(parsed) : 0;
  return Number.isSafeInteger(rounded) ? Math.max(0, rounded) : 0;
}

export function validateWordCues(cues, durationUs = 0) {
  const normalized = normalizeWordCues(cues);
  let previousEnd = 0;
  for (const cue of normalized) {
    if (cue.startUs < previousEnd) throw new Error("Les timecodes mot par mot ne sont pas monotones.");
    if (durationUs > 0 && cue.startUs + cue.durationUs > durationUs + 100_000) {
      throw new Error("Un timecode mot par mot dépasse la durée audio.");
    }
    previousEnd = cue.startUs + cue.durationUs;
  }
  return normalized;
}

function srtTimestamp(milliseconds) {
  const safeMilliseconds = Math.max(0, Math.round(milliseconds));
  const hours = Math.floor(safeMilliseconds / 3_600_000);
  const minutes = Math.floor((safeMilliseconds % 3_600_000) / 60_000);
  const seconds = Math.floor((safeMilliseconds % 60_000) / 1_000);
  const millis = safeMilliseconds % 1_000;
  return `${String(hours).padStart(2, "0")}:${String(minutes).padStart(2, "0")}:${String(seconds).padStart(2, "0")},${String(millis).padStart(3, "0")}`;
}

export function buildWordSrt(cues) {
  let previousEndMs = 0;
  return validateWordCues(cues).map((cue, index) => {
    // SRT only has millisecond precision. Floor starts and ceil ends while
    // carrying the previous end forward so rounding never creates overlap.
    const startMs = Math.max(previousEndMs, Math.floor(Math.max(0, cue.startUs) / 1_000));
    const endMs = Math.max(startMs + 1, Math.ceil((Math.max(0, cue.startUs) + cue.durationUs) / 1_000));
    previousEndMs = endMs;
    return `${index + 1}\n${srtTimestamp(startMs)} --> ${srtTimestamp(endMs)}\n${cue.text}\n`;
  }).join("\n");
}

export function wordTimingAudit(cues, durationSeconds = 0) {
  const normalized = validateWordCues(cues, Math.round(Number(durationSeconds) * 1_000_000));
  const gapsUs = normalized.slice(1).reduce((total, cue, index) => {
    const previous = normalized[index];
    return total + Math.max(0, cue.startUs - (previous.startUs + previous.durationUs));
  }, 0);
  return {
    cueCount: normalized.length,
    firstStartSeconds: normalized[0] ? Number((normalized[0].startUs / 1_000_000).toFixed(3)) : 0,
    lastEndSeconds: normalized.length ? Number(((normalized.at(-1).startUs + normalized.at(-1).durationUs) / 1_000_000).toFixed(3)) : 0,
    pauseSeconds: Number((gapsUs / 1_000_000).toFixed(3)),
    syncMode: "word-boundary-exact",
  };
}
