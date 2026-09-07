import assert from "node:assert/strict";
import { readdir, readFile } from "node:fs/promises";
import { test } from "node:test";

const componentPath = new URL("../app/components/dola-operations-deck.tsx", import.meta.url);

test("AI Operations Deck exposes three local views and manual multi-platform guardrails", async () => {
  const component = await readFile(componentPath, "utf8");
  assert.match(component, /AI Operations Deck/);
  assert.match(component, /Matrice de production/);
  assert.match(component, /Comparer et valider les clips réels/);
  assert.match(component, /useAppSelector|useProductionWorkspace/);
  assert.match(component, /type:\s*"prepare-attempt"/);
  assert.match(component, /type:\s*"review-media"/);
  assert.match(component, /type:\s*"learning"/);
  assert.match(component, /<video\s+controls/);
  assert.match(component, /Sauvegarde complète/);
  assert.match(component, /montage dans CapCut/);
  assert.doesNotMatch(component, /storageKeyForPlatform|ai-operations-deck-state-v3|DEMO_SCENES/);
});

test("Dola demo includes six local source images", async () => {
  const assets = await readdir(new URL("../public/dola/", import.meta.url));
  assert.deepEqual(assets.filter((asset) => asset.endsWith(".png")).sort(), [
    "scene-01.png",
    "scene-02.png",
    "scene-03.png",
    "scene-04.png",
    "scene-05.png",
    "scene-06.png",
  ]);
});
