export const MAX_AGENT_RUN_LOG_LINES = 500;
export const MAX_AGENT_RUN_LOG_LINE_CHARACTERS = 4_000;
export const MAX_AGENT_RUN_LOG_STRUCTURED_LINE_CHARACTERS = 16_384;

function knownNonNegativeCount(value) {
  return Number.isSafeInteger(value) && value >= 0 ? value : null;
}

function truncateCodePoints(value, maximum) {
  let offset = 0;
  let characters = 0;
  for (const character of value) {
    if (characters === maximum) break;
    offset += character.length;
    characters += 1;
  }
  if (offset === value.length) return { text: value, dropped: 0 };
  let dropped = 0;
  for (const _character of value.slice(offset)) dropped += 1;
  return { text: value.slice(0, offset), dropped };
}

/** Append runner output while keeping a bounded receipt and recording runner-side losses. */
export function appendAgentRunLog(run, stream, message, {
  now = () => new Date().toISOString(),
  maxLineCharacters = MAX_AGENT_RUN_LOG_LINE_CHARACTERS,
} = {}) {
  const text = String(message ?? "");
  if (!text) return run;
  const lineLimit = Number.isSafeInteger(maxLineCharacters)
    ? Math.min(Math.max(maxLineCharacters, 1), MAX_AGENT_RUN_LOG_STRUCTURED_LINE_CHARACTERS)
    : MAX_AGENT_RUN_LOG_LINE_CHARACTERS;

  if (!Array.isArray(run.logs)) run.logs = [];
  const previousDroppedLines = knownNonNegativeCount(run.droppedLogLines);
  const previousDroppedCharacters = knownNonNegativeCount(run.droppedLogCharacters);
  let droppedCharacters = 0;

  const lines = text.split(/\r?\n/);
  if (text.endsWith("\n")) lines.pop();
  for (const line of lines) {
    const { text: storedMessage, dropped } = truncateCodePoints(line, lineLimit);
    droppedCharacters += dropped;
    run.logs.push({ timestamp: now(), stream, message: storedMessage });
  }

  const droppedLines = Math.max(0, run.logs.length - MAX_AGENT_RUN_LOG_LINES);
  if (droppedLines) run.logs.splice(0, droppedLines);

  // Older snapshots have no counters; only create a counter when this runner
  // can record a new loss, so absence never becomes a false claim of zero.
  if (previousDroppedLines !== null || droppedLines > 0) {
    run.droppedLogLines = (previousDroppedLines ?? 0) + droppedLines;
  }
  if (previousDroppedCharacters !== null || droppedCharacters > 0) {
    run.droppedLogCharacters = (previousDroppedCharacters ?? 0) + droppedCharacters;
  }

  const hasKnownLoss = (run.droppedLogLines ?? 0) > 0 || (run.droppedLogCharacters ?? 0) > 0;
  if (run.logsTruncated === true || droppedLines > 0 || droppedCharacters > 0 || hasKnownLoss) {
    run.logsTruncated = true;
  } else if (run.logsTruncated !== undefined || previousDroppedLines !== null || previousDroppedCharacters !== null) {
    run.logsTruncated = false;
  }

  run.updatedAt = now();
  return run;
}
