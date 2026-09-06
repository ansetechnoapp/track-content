import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("content production project routes are private and owner-scoped", async () => {
  const [listRoute, detailRoute] = await Promise.all([
    readFile(new URL("../app/api/content-production/projects/route.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/api/content-production/projects/[projectId]/route.ts", import.meta.url), "utf8"),
  ]);
  assert.match(listRoute, /requireRequestUser/);
  assert.match(listRoute, /saveContentProductionProject/);
  assert.match(listRoute, /includeArchived/);
  assert.match(detailRoute, /requireRequestUser/);
  assert.match(detailRoute, /projectId\s*!==\s*projectId/);
  assert.match(detailRoute, /saveContentProductionProject/);
});

test("content production projects persist the complete editable graph", async () => {
  const [service, schema, component, manager] = await Promise.all([
    readFile(new URL("../app/server/content-production-project-service.ts", import.meta.url), "utf8"),
    readFile(new URL("../db/schema.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/components/content-production-studio.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/studio-project-manager.tsx", import.meta.url), "utf8"),
  ]);
  assert.match(service, /content_production_projects/);
  assert.match(service, /JSON\.stringify\(next\)/);
  assert.doesNotMatch(service, /memoryProjects/);
  assert.match(service, /RevisionConflict/);
  assert.match(service, /requestAlreadyApplied/);
  assert.match(service, /json_extract\(project_json/);
  assert.match(schema, /contentProductionProjects/);
  assert.match(component, /useProductionWorkspace/);
  assert.match(component, /D1 SYNCHRONISÉ/);
  assert.match(component, /Sauvegarder/);
  assert.doesNotMatch(component, /production-project-library|toggleProjectArchive/);
  assert.match(manager, /toggleArchive/);
  assert.match(manager, /Archives/);
});
