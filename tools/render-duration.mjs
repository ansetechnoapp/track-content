export function validateRenderedDuration(
  streamDuration,
  formatDuration,
  expectedDuration,
  fps,
  { toleranceSeconds = Number.isFinite(fps) && fps > 0 ? Math.max(0.05, 1 / fps) : Number.NaN } = {},
) {
  const actualDuration = [streamDuration, formatDuration]
    .map((value) => typeof value === "string" ? value.trim() : value)
    .filter((value) => value !== "" && value !== null && value !== undefined)
    .map(Number)
    .find((value) => Number.isFinite(value) && value > 0);

  if (!Number.isFinite(actualDuration)) {
    throw new Error("FFprobe n’a fourni aucune durée de rendu finie et positive.");
  }
  if (!Number.isFinite(expectedDuration) || expectedDuration <= 0
    || !Number.isFinite(fps) || fps <= 0) {
    throw new Error("La durée ou la cadence attendue du rendu est invalide.");
  }
  if (!Number.isFinite(toleranceSeconds) || toleranceSeconds < 0) {
    throw new Error("La tolérance de durée attendue est invalide.");
  }
  if (Math.abs(actualDuration - expectedDuration) > toleranceSeconds) {
    throw new Error("La durée du rendu ne correspond pas à la durée attendue.");
  }
  return actualDuration;
}
