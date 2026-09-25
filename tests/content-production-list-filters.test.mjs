import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("la liste des projets expose les filtres v4 origin et classification", async () => {
  const [listRoute, service] = await Promise.all([
    readFile(new URL("../app/api/content-production/projects/route.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/server/content-production-project-service.ts", import.meta.url), "utf8"),
  ]);
  // La route valide les filtres et les transmet au service.
  assert.match(listRoute, /params\.get\("origin"\)/);
  assert.match(listRoute, /params\.get\("classification"\)/);
  assert.match(listRoute, /Filtre d'origine invalide\./);
  assert.match(listRoute, /Filtre de classification invalide\./);
  assert.match(listRoute, /origin: origin \|\| undefined/);
  assert.match(listRoute, /classification: classification \|\| undefined/);
  // Le service filtre sur le résumé calculé en lecture seule, jamais sur
  // une classification manuelle globale : aucun residu `contentOrigin`.
  assert.doesNotMatch(service, /contentOrigin/);
  assert.match(service, /summary\.classification !== filters\.origin/);
  assert.match(service, /filters\.classification === "classified" && summary\.classifiedCount === 0/);
  assert.match(service, /filters\.classification === "unclassified" && summary\.classifiedCount > 0/);
});
