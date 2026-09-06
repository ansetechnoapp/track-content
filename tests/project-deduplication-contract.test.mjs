import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("la migration des projets legacy est idempotente", async () => {
  const workspace = await readFile(
    new URL("../app/features/production/workspace-store.ts", import.meta.url),
    "utf8",
  );

  assert.match(workspace, /function migrationFingerprint\(document: Document\)/);
  assert.match(workspace, /sortMigrationValue/);
  assert.match(workspace, /copie locale récupérée/);
  assert.match(workspace, /stableMigrationHash/);
  assert.match(
    workspace,
    /listFor\(kind\)\.some\(\(existing\) => migrationFingerprint\(existing\) === fingerprint\)/,
  );
  assert.doesNotMatch(workspace, /-recup-\$\{Date\.now\(\)\}/);
  assert.doesNotMatch(workspace, /ideaId: `recup-\$\{crypto\.randomUUID\(\)\}`/);
});

test("Production ne rend pas une seconde bibliothèque de projets", async () => {
  const [production, shell, manager] = await Promise.all([
    readFile(new URL("../app/components/content-production-studio.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/studio-project-manager.tsx", import.meta.url), "utf8"),
  ]);

  assert.doesNotMatch(production, /production-project-library|Mes projets/);
  assert.doesNotMatch(production, /projectLibraryFilter|projectQuery/);
  assert.match(production, /production-current-project/);
  assert.match(shell, /<StudioProjectManager/);
  assert.match(manager, /Gérer tes projets vidéo/);
  assert.equal((manager.match(/onClick=\{\(\) => onSelect\(project\.projectId\)\}/g) || []).length, 1);
});
