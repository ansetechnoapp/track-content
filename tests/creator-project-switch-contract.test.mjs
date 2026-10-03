import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("Creator Studio n’affiche que le plan correspondant au projet actuellement ouvert", async () => {
  const component = await readFile(new URL("../app/components/creator-studio.tsx", import.meta.url), "utf8");

  assert.match(component, /const loadedProjectPlan = projectQuery\.currentData/);
  assert.match(component, /loadedProjectPlan\?\.projectId === openingProject \? loadedProjectPlan : null/);
  assert.match(component, /projectQuery\.isFetching && !displayedPlan[\s\S]*?Chargement du projet sélectionné/);
  assert.doesNotMatch(component, /const displayedPlan = openingProject \? projectQuery\.data : plan/);
});
