import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("le panneau CapCut de Studio expose les erreurs, la reprise et les fichiers de résultat", async () => {
  const [panel, worker] = await Promise.all([
    readFile(new URL("../native/track-content-desktop/src/app/editing_studio_capcut_ui.rs", import.meta.url), "utf8"),
    readFile(new URL("../native/track-content-desktop/src/app/editing_studio_capcut_conversion.rs", import.meta.url), "utf8"),
  ]);

  assert.match(panel, /state\.result_error/);
  assert.match(panel, /Réessayer la lecture du résultat/);
  assert.match(panel, /Ouvrir le rapport JSON/);
  assert.match(panel, /Ouvrir la sauvegarde CapCut/);
  assert.match(worker, /caption_conversion_context_is_current/);
  assert.match(worker, /Le rapport disque ne correspond pas au reçu du run/);
});
