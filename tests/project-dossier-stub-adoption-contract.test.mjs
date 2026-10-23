import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

async function managerSource() {
  return readFile(new URL("../tools/project-dossier-manager.mjs", import.meta.url), "utf8");
}

test("un dossier précréé sans identifiants est repris par create, jamais contourné", async () => {
  const manager = await managerSource();
  // Le stub se reconnaît au titre exact confirmé et à l’absence des deux identifiants de liaison.
  assert.match(manager, /function isStubInfo\(folder, title\)/);
  assert.match(manager, /folder\.title === title && !folder\.projectId && !folder\.draftId/);
  // L’identifiant local reprend le dossier stub au lieu d’attribuer le prochain numéro.
  assert.match(manager, /localId: registeredFolder\?\.folderId \|\| stubFolder\?\.folderId \|\| state\.result\.nextId/);
  // L’adoption n’est tolérée que si tous les écarts relèvent de create.
  assert.match(manager, /const stubAdopt = exactStudio\.length === 0/);
  assert.match(manager, /&& state\.result\.errors\.every\(isRecoverableByCreate\)/);
  // Les écarts acceptés restent une liste fermée : un écart d’identité doit bloquer.
  const recoverable = manager.slice(manager.indexOf("function isRecoverableByCreate"), manager.indexOf("\n}", manager.indexOf("function isRecoverableByCreate")));
  assert.ok(recoverable.length > 80, "Le contrat des écarts résorbables doit rester une liste explicite.");
  for (const forbidden of ["ambigus", "absent de l’inventaire", "apparaît dans plusieurs dossiers", "Dossiers inattendus"]) {
    assert.ok(!recoverable.includes(forbidden), `L’écart « ${forbidden} » ne doit jamais être traité comme résorbable par create.`);
  }
  // Les gardes existantes ne sont pas relâchées pour autant.
  assert.match(manager, /existe déjà avec d’autres identifiants; aucun fichier utilisateur n’a été remplacé/);
  assert.match(manager, /est déjà lié au projet Studio/);
  assert.match(manager, /portent déjà le titre exact .*; aucune modification n’a été faite/);
});

test("les canevas générés laissent les choix de production propres à chaque projet", async () => {
  const manager = await managerSource();
  const plan = manager.slice(manager.indexOf("function buildGenericPlan"), manager.indexOf("function buildPromptPlaceholder"));
  const prompts = manager.slice(manager.indexOf("function buildPromptPlaceholder"), manager.indexOf("function replaceSectionTable"));
  assert.match(plan, /Canevas adaptable/);
  assert.match(plan, /conserver seulement les étapes nécessaires à ce projet/);
  assert.match(plan, /prompts, médias, voix ou animation sont conditionnels/);
  assert.match(prompts, /Canevas conditionnel/);
  assert.match(prompts, /uniquement si le profil de production retient un générateur ou un prompt/);
  assert.match(manager, /if \(!present\) await writeAtomic\(target, contents\)/, "Un users.md déjà présent doit rester la propriété de l’utilisateur.");
  assert.doesNotMatch(plan, /Préparer la structure des scènes ou des séquences/);
  assert.doesNotMatch(plan, /Préparer les références, les prompts et les médias sources/);
});
