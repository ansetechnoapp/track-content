export function clamp01(value: number): number {
  return Math.max(0, Math.min(1, value));
}

export function progressAt(frame: number, start: number, end: number): number {
  if (end <= start) return frame >= end ? 1 : 0;
  return clamp01((frame - start) / (end - start));
}

export function easeOutBack(value: number): number {
  const t = clamp01(value);
  const c1 = 1.70158;
  const c3 = c1 + 1;
  return 1 + c3 * Math.pow(t - 1, 3) + c1 * Math.pow(t - 1, 2);
}

export function overlayDurationFrames(durationSeconds: number, fps: number): number {
  if (!Number.isFinite(durationSeconds) || durationSeconds <= 0 || !Number.isFinite(fps) || fps < 1) {
    throw new Error("La durée de la scène overlay ou sa cadence est invalide.");
  }
  return Math.max(1, Math.round(durationSeconds * fps));
}
