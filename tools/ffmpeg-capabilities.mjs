export function parseFfmpegFilterNames(output) {
  return new Set(
    [...String(output || "").matchAll(/^\s*[TSC.]{2,3}\s+([a-z0-9_]+)/gim)]
      .map((match) => match[1]),
  );
}
