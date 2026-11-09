import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("the authenticated tools owner gates project state and offers workspace recovery", async () => {
  const [shell, header, navigation] = await Promise.all([
    readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/studio-shell-header.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/studio-shell-navigation.tsx", import.meta.url), "utf8"),
  ]);

  assert.match(shell, /workspaceOwnerKey === authenticatedOwnerKey/);
  assert.match(shell, /workspaceOwnerMatches \? storedProjects : NO_PROJECTS/);
  assert.match(shell, /workspaceOwnerMatches \? storedTrees : NO_TREES/);
  assert.match(shell, /if \(!workspaceOwnerMatches && \(toolsDashboard \|\| route\.tool !== "dossiers"\)\)/);
  assert.match(shell, /dispatch\(retryWorkspace\(\)\)/);
  assert.match(shell, /Vérifier l’espace de travail/);
  assert.match(shell, /projectManagerOwnerKey === ownerKey/);
  assert.match(header, /projectActionsEnabled \? <StudioProjectSelector/);
  assert.match(navigation, /projectActionsEnabled \?/);
});

test("the standalone dossiers tool receives no project context", async () => {
  const shell = await readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8");
  assert.match(shell, /const projectlessTool = (?:route\.tool === "dossiers"|toolRequirement === "none")/);
  assert.match(shell, /projectlessTool \? "" : activeProjectId/);
  assert.match(shell, /projectlessTool \? undefined : activeProject/);
  assert.match(shell, /projectlessTool \? NO_PROJECTS : projects/);
});
