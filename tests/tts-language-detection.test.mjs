import assert from "node:assert/strict";
import test from "node:test";
import { detectTtsLanguage } from "../tools/tts-language-detection.mjs";

const samples = [
  ["fr", "Bonjour et bienvenue dans cette maison. La lumière naturelle rend les espaces chaleureux."],
  ["en", "Hello and welcome to this house. Natural light makes the open spaces warm."],
  ["es", "Hola y bienvenidos a esta casa. La luz natural hace acogedores los espacios abiertos."],
  ["it", "Ciao e benvenuti in questa casa. La luce naturale rende accoglienti gli spazi aperti."],
  ["de", "Hallo und willkommen in diesem Haus. Natürliches Licht macht die offenen Räume warm."],
  ["pt", "Olá e bem-vindos a esta casa. A luz natural torna acolhedores os espaços abertos."],
];

test("détecte les six langues proposées sur des narrations représentatives", () => {
  for (const [expected, text] of samples) {
    const result = detectTtsLanguage(text);
    assert.equal(result.language, expected, `${expected} détecté comme ${result.language}`);
    assert.notEqual(result.confidence, "low", `${expected} ne devrait pas être faiblement identifié`);
  }
});

test("reconnaît les indices multi-mots et reste prudent sur un texte ambigu", () => {
  const phrase = detectTtsLanguage("The open spaces receive natural light.");
  assert.equal(phrase.language, "en");
  assert.ok(phrase.scoreGap >= 3);

  const ambiguous = detectTtsLanguage("Bonjour.");
  assert.equal(ambiguous.language, "fr");
  assert.equal(ambiguous.confidence, "low");
});
