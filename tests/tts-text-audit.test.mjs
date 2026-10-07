import assert from "node:assert/strict";
import test from "node:test";
import { countTtsWords, tokenizeTtsWords } from "../tools/tts-text-audit.mjs";

test("le comptage de mots TTS ignore une ponctuation isolée sans séparer les contractions", () => {
  const text = "Tu attends d’avoir envie de t’entraîner ? C’est souvent là.";
  assert.equal(countTtsWords(text), 9);
  assert.deepEqual(tokenizeTtsWords(text), [
    "Tu", "attends", "d’avoir", "envie", "de", "t’entraîner", "C’est", "souvent", "là.",
  ]);
});

test("le comptage TTS conserve les symboles dans un mot écrit sans espace", () => {
  assert.equal(countTtsWords("Format 9:16 et porte-monnaie"), 4);
});
