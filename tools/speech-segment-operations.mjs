/**
 * Return only the intervals that do not overlap confirmed human speech.
 *
 * The speech detector returns intervals to remove. This helper deliberately
 * exposes the opposite set as `nonSpeechSegments` so the export cannot be
 * confused with a "keep speech" operation.
 */
export function buildNonSpeechSegments(duration, speechSegments, minimumDuration = 0.25) {
  const safeDuration = Math.max(0, Number(duration) || 0);
  const orderedSpeech = (Array.isArray(speechSegments) ? speechSegments : [])
    .map((segment) => ({
      start: Math.max(0, Number(segment?.start) || 0),
      end: Math.min(safeDuration, Number(segment?.end) || 0),
    }))
    .filter((segment) => segment.end > segment.start)
    .sort((a, b) => a.start - b.start);

  const nonSpeechSegments = [];
  let cursor = 0;
  for (const speech of orderedSpeech) {
    if (speech.start - cursor >= minimumDuration) {
      nonSpeechSegments.push({ start: cursor, end: speech.start });
    }
    cursor = Math.max(cursor, speech.end);
  }
  if (safeDuration - cursor >= minimumDuration) {
    nonSpeechSegments.push({ start: cursor, end: safeDuration });
  }
  return nonSpeechSegments;
}

/**
 * Remove explicitly protected intervals from a list of detected speech
 * intervals. Manual review is allowed to keep a false positive, so the final
 * verification must not reintroduce that interval into the removal plan.
 */
export function subtractProtectedSegments(speechSegments, protectedSegments, minimumDuration = 0.08) {
  const normalize = (segments) => (Array.isArray(segments) ? segments : [])
    .map((segment) => ({
      start: Math.max(0, Number(segment?.start) || 0),
      end: Math.max(0, Number(segment?.end) || 0),
    }))
    .filter((segment) => segment.end - segment.start >= minimumDuration)
    .sort((a, b) => a.start - b.start || a.end - b.end);

  let remaining = normalize(speechSegments);
  for (const protectedSegment of normalize(protectedSegments)) {
    remaining = remaining.flatMap((speech) => {
      if (protectedSegment.end <= speech.start || protectedSegment.start >= speech.end) return [speech];
      const pieces = [];
      if (speech.start < protectedSegment.start) pieces.push({ start: speech.start, end: protectedSegment.start });
      if (speech.end > protectedSegment.end) pieces.push({ start: protectedSegment.end, end: speech.end });
      return pieces;
    }).filter((segment) => segment.end - segment.start >= minimumDuration);
  }
  return remaining;
}
