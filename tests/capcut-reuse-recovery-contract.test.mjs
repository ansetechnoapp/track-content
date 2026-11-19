import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("les actions de récupération Reuse rendent les échecs de copie et téléchargement visibles", async () => {
  const reuse = await readFile(new URL("../app/components/capcut-reuse-studio.tsx", import.meta.url), "utf8");

  assert.match(reuse, /setRecoveryError\("La copie de l’identifiant a échoué/);
  assert.match(reuse, /setRecoveryError\("La copie du rapport JSON a échoué/);
  assert.match(reuse, /if \(blobUrl\) URL\.revokeObjectURL\(blobUrl\);[\s\S]*?setRecoveryError\("Le téléchargement du rapport JSON a échoué/);
  assert.match(reuse, /recoveryError,[\s\S]*?role="alert"/);
});
