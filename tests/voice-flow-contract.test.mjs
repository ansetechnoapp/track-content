import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("le parcours voix demande une source avant d’afficher un formulaire", async () => {
  const panel = await readFile(new URL("../app/components/voice-polish-panel.tsx", import.meta.url), "utf8");

  assert.match(panel, /type VoiceFlow = "choose" \| "generate" \| "polish"/);
  assert.match(panel, /useState<VoiceFlow>\("choose"\)/);
  assert.match(panel, /flow === "choose"/);
  assert.match(panel, /flow === "generate"/);
  assert.match(panel, /flow === "polish"/);
  assert.match(panel, /L’autre formulaire restera masqué/);
  assert.match(panel, /Générer une voix/);
  assert.match(panel, /Importer ma voix/);
});

test("une narration générée peut devenir automatiquement l’entrée du nettoyage", async () => {
  const panel = await readFile(new URL("../app/components/voice-polish-panel.tsx", import.meta.url), "utf8");

  assert.match(panel, /async function prepareGeneratedVoice/);
  assert.match(panel, /response = await fetch\(ttsOutputUrl/);
  assert.match(panel, /new File\(\[blob\]/);
  assert.match(panel, /setSource\("generated"\)/);
  assert.match(panel, /setFlow\("polish"\)/);
  assert.match(panel, /Étape suivante : nettoyer la voix/);
  assert.match(panel, /Nettoyer la voix avant le rendu/);
});
