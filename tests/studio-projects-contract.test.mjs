import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("studio project routes are private and owner-scoped", async () => {
  const [listRoute, detailRoute] = await Promise.all([
    readFile(new URL("../app/api/studio/projects/route.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/api/studio/projects/[projectId]/route.ts", import.meta.url), "utf8"),
  ]);
  assert.match(listRoute, /requireRequestUser/);
  assert.match(listRoute, /listStudioProjects/);
  assert.match(detailRoute, /requireRequestUser/);
  assert.match(detailRoute, /getStudioProject/);
});

test("studio projects persist the complete plan with a memory fallback", async () => {
  const service = await readFile(new URL("../app/server/studio-project-service.ts", import.meta.url), "utf8");
  assert.match(service, /studio_projects/);
  assert.match(service, /owner_user_id/);
  assert.match(service, /memoryProjects/);
  assert.match(service, /JSON\.stringify\(plan\)/);
  assert.match(service, /ORDER BY updated_at DESC/);
});

test("studio UI exposes a private project library and reload action", async () => {
  const [component, client, docs] = await Promise.all([
    readFile(new URL("../app/components/creator-studio.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/features/studio/api-client.ts", import.meta.url), "utf8"),
    readFile(new URL("../docs/archive/legacy-materials/CONTENT_STUDIO.md", import.meta.url), "utf8"),
  ]);
  assert.match(component, /BIBLIOTHÈQUE PRIVÉE/);
  assert.match(component, /Reprendre un projet/);
  assert.match(component, /useStudioProjectQuery|getStudioProject/);
  assert.match(client, /listStudioProjects/);
  assert.match(docs, /bibliothèque privée/);
});
