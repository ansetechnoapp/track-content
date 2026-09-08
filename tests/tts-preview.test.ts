import assert from "node:assert/strict";
import test from "node:test";

import { buildTtsPreviewText, TTS_PREVIEW_MAX_CHARACTERS } from "../app/features/voice/tts-preview.ts";

test("l’aperçu vocal normalise un texte court sans le tronquer", () => {
  assert.equal(buildTtsPreviewText("  Bonjour\n\nà tous.  "), "Bonjour à tous.");
});

test("l’aperçu vocal s’arrête à une phrase utile", () => {
  const text = `${"Une maison lumineuse et chaleureuse accueille les visiteurs avec élégance et sérénité. "}${"La visite continue dans une cuisine moderne et fonctionnelle. ".repeat(4)}`;
  assert.equal(buildTtsPreviewText(text), "Une maison lumineuse et chaleureuse accueille les visiteurs avec élégance et sérénité.");
});

test("l’aperçu vocal tronque proprement un long passage sans ponctuation", () => {
  const preview = buildTtsPreviewText("architecture contemporaine chaleureuse et naturelle ".repeat(12));
  assert.ok([...preview].length <= TTS_PREVIEW_MAX_CHARACTERS + 1);
  assert.ok(preview.endsWith("…"));
  assert.ok(!preview.includes("  "));
});
