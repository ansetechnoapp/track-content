import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("CapCut follows the active Studio project and names the final copy after it", async () => {
  const [component, shell] = await Promise.all([
    readFile(new URL("../app/components/capcut-speech-studio.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8"),
  ]);

  assert.match(shell, /const linkedCapcutDraftId = explicitCapcutDraftId[\s\S]*project\?\.capcutDrafts\?\.\[0\]\?\.draftId[\s\S]*project\?\.comparison\?\.capcutDraftId/);
  assert.match(shell, /capcutDraftId: linkedCapcutDraftId/);
  assert.match(component, /Source et résultat CapCut/);
  assert.match(component, /RÉSULTAT DU PROJET ACTIF/);
  assert.match(component, /studioProjectTitle\.trim\(\)/);
  assert.match(component, /Créer la copie CapCut finale/);
  assert.match(component, /Créer le projet CapCut final/);
  assert.match(component, /Changer de source/);
  assert.doesNotMatch(component, /Nouvelle session vidéo/);
  assert.doesNotMatch(component, /mustRenameStudio|onRenameStudioProject|sera renommé/);
});
