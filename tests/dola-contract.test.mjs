import assert from "node:assert/strict";
import { readdir, readFile } from "node:fs/promises";
import { test } from "node:test";

const componentPath = new URL("../app/components/dola-operations-deck.tsx", import.meta.url);

test("AI Operations Deck exposes three local views and manual multi-platform guardrails", async () => {
  const component = await readFile(componentPath, "utf8");
  assert.match(component, /AI OPERATIONS DECK/);
  assert.match(component, /Matrice de production/);
  assert.match(component, /Laboratoire de validation/);
  assert.match(component, /Une seule prochaine action/);
  assert.match(component, /https:\/\/www\.dola\.com\/chat\//);
  assert.match(component, /https:\/\/vibes\.ai\//);
  assert.match(component, /https:\/\/chat\.qwen\.ai\//);
  assert.match(component, /Choisir la plateforme IA/);
  assert.match(component, /Actions \{platform\.name\} manuelles/);
  assert.match(component, /CapCut = montage final uniquement/);
  assert.match(component, /navigator\.clipboard/);
  assert.match(component, /localStorage/);
  assert.match(component, /storageKeyForPlatform/);
  assert.match(component, /ai-operations-deck-state-v3/);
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
