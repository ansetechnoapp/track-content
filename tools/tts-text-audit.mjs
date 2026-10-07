// Edge TTS emits WordBoundary cues for spoken text units, not standalone punctuation.
// Keep whitespace grouping (as required by the returned cue text) but ignore tokens
// that contain no Unicode letter or number, such as the separated "?" in French.
export function tokenizeTtsWords(value) {
  return String(value ?? "")
    .match(/\S+/gu)
    ?.filter((token) => /[\p{L}\p{N}]/u.test(token)) || [];
}

export function countTtsWords(value) {
  return tokenizeTtsWords(value).length;
}
