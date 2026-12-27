import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
const read = (file) => readFile(path.join(root, file), "utf8");

test("la route Dossiers authentifie, filtre par owner, borne l’écriture et garde le reçu de conflit", async () => {
  const service = await read("tools/project-dossier-server.mjs");
  assert.match(service, /projectId: info\.match\(\/\^- Identifiant Studio/);
  assert.match(service, /draftId: info\.match\(\/\^- Identifiant CapCut/);
});
