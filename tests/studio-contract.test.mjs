import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("studio route requires a rights status and delegates to the service", async () => {
  const route = await readFile(new URL("../app/api/studio/plan/route.ts", import.meta.url), "utf8");
  assert.match(route, /rightsStatus/);
  assert.match(route, /createStudioPlan/);
  assert.match(route, /statut des droits requis/);
});

test("studio service contains the legal reuse guard", async () => {
  const service = await readFile(new URL("../app/server/studio-service.ts", import.meta.url), "utf8");
  assert.match(service, /CLEARED_RIGHTS/);
  assert.match(service, /sourceRightsCleared/);
  assert.match(service, /ne télécharge ni ne republie automatiquement/);
  assert.match(service, /buildStrategy/);
  assert.match(service, /Validation humaine avant export/);
});

test("studio exposes an automated workflow with human gates", async () => {
  const [domain, component, docs] = await Promise.all([
    readFile(new URL("../app/domain/studio.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/components/creator-studio.tsx", import.meta.url), "utf8"),
    readFile(new URL("../docs/archive/legacy-materials/CONTENT_METHOD.md", import.meta.url), "utf8"),
  ]);
  assert.match(domain, /StudioStrategy/);
  assert.match(domain, /StudioAutomationOwner/);
  assert.match(component, /MÉTHODE OPÉRATIONNELLE/);
  assert.match(component, /Règles non négociables/);
  assert.match(docs, /Ce qui peut être automatisé/);
  assert.match(docs, /Ce qui doit rester une validation humaine/);
});

test("studio exposes local production pack exports", async () => {
  const [pack, component] = await Promise.all([
    readFile(new URL("../app/features/studio/production-pack.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/components/creator-studio.tsx", import.meta.url), "utf8"),
  ]);
  assert.match(pack, /studioPlanToMarkdown/);
  assert.match(pack, /studioPlanToManifest/);
  assert.match(pack, /sourcePolicy/);
  assert.match(component, /Télécharger \.md/);
  assert.match(component, /Télécharger \.json/);
});

test("dashboard exposes the Studio workspace", async () => {
  const [dashboard, workspace, docs] = await Promise.all([
    readFile(new URL("../app/components/track-dashboard.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/insight-workspace.tsx", import.meta.url), "utf8"),
    readFile(new URL("../docs/archive/legacy-materials/CONTENT_STUDIO.md", import.meta.url), "utf8"),
  ]);
  assert.match(dashboard, />Studio</);
  assert.match(workspace, /CreatorStudio/);
  assert.match(docs, /CapCut/);
});
