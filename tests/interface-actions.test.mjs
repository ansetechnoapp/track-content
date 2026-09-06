import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

const componentPaths = [
  "content-thought-tree-v3.tsx",
  "content-production-studio.tsx",
  "capcut-speech-studio.tsx",
  "motion-studio.tsx",
  "video-comparison-builder.tsx",
  "capcut-control-room.tsx",
];

test("les menus de la barre contextuelle ont un libellé visible", async () => {
  for (const name of componentPaths) {
    const source = await readFile(new URL(`../app/components/${name}`, import.meta.url), "utf8");
    assert.doesNotMatch(source, /<summary className="studio-contextbar-icon"[^>]*>···<\/summary>/, name);
  }
});

test("les contrôles Atlas sans action ont été supprimés ou raccordés", async () => {
  const atlas = await readFile(new URL("../app/components/content-atlas-v4.tsx", import.meta.url), "utf8");
  const legacyAtlas = await readFile(new URL("../app/v4/content-atlas-v4.tsx", import.meta.url), "utf8");

  assert.doesNotMatch(atlas, /className="atlas-v4-more"/);
  assert.doesNotMatch(legacyAtlas, /moreButton|nodeMenu/);
  assert.doesNotMatch(legacyAtlas, /<summary className="studio-contextbar-icon"[^>]*>···<\/summary>/);
  assert.match(legacyAtlas, /window\.confirm\("Réinitialiser toutes les relations du canvas/);
  assert.match(atlas, /VariantComparePanel selected=\{selectedVariant\} onChoose=\{chooseVariant\} onClose=/);
  assert.match(atlas, /title="Fermer la comparaison" onClick=\{onClose\}/);
  assert.match(atlas, /window\.confirm\("Réinitialiser toutes les relations/);
  assert.match(atlas, /function deleteSelectedLink\(\)/);
});

test("les suppressions locales sensibles demandent une confirmation", async () => {
  const controlRoom = await readFile(new URL("../app/components/capcut-control-room.tsx", import.meta.url), "utf8");

  assert.match(controlRoom, /Supprimer le template « \$\{template\.name\} »/);
  assert.match(controlRoom, /window\.confirm\(`Supprimer le template/);
});
