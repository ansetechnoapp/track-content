export function parseFfmpegFilterNames(output) {
  return new Set(
    [...String(output || "").matchAll(/^\s*[TSC.]{2,3}\s+([a-z0-9_]+)/gim)]
      .map((match) => match[1]),
  );
}

/**
 * Returns the FFmpeg thread count respecting an explicit reservation override,
 * defaulting to "0" (use all available logical CPU cores).
 */
export function resolveFfmpegThreads(env = process.env) {
  const parsed = Number.parseInt(String(env?.TRACK_CONTENT_RESERVED_CPU_THREADS || ""), 10);
  return Number.isInteger(parsed) && parsed > 0 ? String(parsed) : "0";
}
