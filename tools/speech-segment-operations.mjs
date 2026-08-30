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

/**
 * Build the final removal plan from confirmed speech and visual presence.
 *
 * The product rule is an OR, not an AND: a confirmed speech interval or a
 * visible-human interval is removable. Keeping the source labels lets the UI
 * explain why a range was selected without changing CapCut's range contract.
 */
export function unionRemovalSegments(speechSegments, visualSegments, duration, minimumDuration = 0.08) {
  const safeDuration = Math.max(0, Number(duration) || 0);
  const normalize = (segments, kind) => (Array.isArray(segments) ? segments : [])
    .map((segment) => ({
      start: Math.max(0, Math.min(safeDuration, Number(segment?.start) || 0)),
      end: Math.max(0, Math.min(safeDuration, Number(segment?.end) || 0)),
      kind,
      text: kind === "speech" ? String(segment?.text || "").trim() : "",
      confidence: Number.isFinite(Number(segment?.confidence)) ? Number(segment.confidence) : undefined,
      speechReason: kind === "speech" ? String(segment?.reason || "parole confirmée") : "",
    }))
    .filter((segment) => segment.end - segment.start >= minimumDuration)
    .sort((a, b) => a.start - b.start || a.end - b.end);

  const speech = normalize(speechSegments, "speech");
  const visual = normalize(visualSegments, "human-visible");
  const boundaries = [...new Set([...speech, ...visual].flatMap((segment) => [segment.start, segment.end]))].sort((a, b) => a - b);
  const output = [];

  for (let index = 0; index < boundaries.length - 1; index += 1) {
    const start = boundaries[index];
    const end = boundaries[index + 1];
    if (end - start < minimumDuration) continue;
    const activeSpeech = speech.filter((segment) => segment.start < end && segment.end > start);
    const activeVisual = visual.filter((segment) => segment.start < end && segment.end > start);
    if (!activeSpeech.length && !activeVisual.length) continue;
    const sources = [];
    if (activeSpeech.length) sources.push("speech");
    if (activeVisual.length) sources.push("human-visible");
    const text = activeSpeech.map((segment) => segment.text).filter(Boolean).join(" ").trim();
    const confidenceValues = activeSpeech.concat(activeVisual).map((segment) => segment.confidence).filter((value) => Number.isFinite(value));
    const reason = activeSpeech.length && activeVisual.length
      ? "parole confirmée + humain visible"
      : activeSpeech.length
        ? activeSpeech[0].speechReason
        : "humain visible";
    const previous = output.at(-1);
    if (previous && previous.end >= start - 0.000001) {
      previous.end = end;
      previous.sources = [...new Set([...previous.sources, ...sources])];
      previous.reason = previous.sources.includes("speech") && previous.sources.includes("human-visible")
        ? "parole confirmée + humain visible"
        : previous.sources.includes("speech")
          ? reason
          : "humain visible";
      if (text && !previous.text) previous.text = text;
      else if (text && previous.text !== text && !previous.text.includes(text)) previous.text = `${previous.text} ${text}`.trim();
      if (confidenceValues.length) previous.confidence = Math.min(previous.confidence ?? 1, ...confidenceValues);
      continue;
    }
    output.push({
      start,
      end,
      ...(text ? { text } : {}),
      ...(confidenceValues.length ? { confidence: Math.min(...confidenceValues) } : {}),
      sources,
      reason,
    });
  }
  return output;
}
