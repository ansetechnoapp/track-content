export const TTS_PREVIEW_MAX_CHARACTERS = 180;

const MIN_USEFUL_BOUNDARY = 70;

export function buildTtsPreviewText(value: string): string {
  const normalized = value.replace(/\s+/gu, " ").trim();
  const characters = [...normalized];
  if (characters.length <= TTS_PREVIEW_MAX_CHARACTERS) return normalized;

  const clipped = characters.slice(0, TTS_PREVIEW_MAX_CHARACTERS).join("");
  const sentenceBoundaries = [".", "!", "?"]
    .map((punctuation) => clipped.indexOf(punctuation, MIN_USEFUL_BOUNDARY))
    .filter((index) => index >= MIN_USEFUL_BOUNDARY);
  if (sentenceBoundaries.length) {
    const sentenceBoundary = Math.min(...sentenceBoundaries);
    return clipped.slice(0, sentenceBoundary + 1).trim();
  }

  const wordBoundary = clipped.lastIndexOf(" ");
  const safeBoundary = wordBoundary >= MIN_USEFUL_BOUNDARY ? wordBoundary : clipped.length;
  return `${clipped.slice(0, safeBoundary).replace(/[,:;\-–—]+$/u, "").trim()}…`;
}
