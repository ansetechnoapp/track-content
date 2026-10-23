import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

const thunksPath = new URL("../app/store/workspace-thunks.ts", import.meta.url);
const shellPath = new URL("../app/components/unified-studio-shell.tsx", import.meta.url);

test("la liaison CapCut valide titre et unicité dans l’état courant au moment de l’écriture", async () => {
  const [thunks, shell] = await Promise.all([
    readFile(thunksPath, "utf8"),
    readFile(shellPath, "utf8"),
  ]);

  assert.match(thunks, /linkCapcutDraftAtomically[\s\S]*?productionWorkspace\.setProjects\(\(projects\) => \{\s*const current = projects\.find/);
  assert.match(thunks, /current\.title !== payload\.expectedStudioTitle/);
  assert.match(thunks, /current\.title !== payload\.draft\.label/);
  assert.match(thunks, /const otherOwner = projects\.find\(\(project\) => project\.projectId !== current\.projectId[\s\S]*?linkedCapCutDraftIds\(project\)\.includes\(payload\.draft\.draftId\)/);
  assert.match(thunks, /media: mergeCapcutMedia\(current\.media, payload\.visibleMedia\)/);
  assert.match(shell, /targetTitle !== target\.title[\s\S]*?Aucun renommage automatique/);
  assert.match(shell, /dispatch\(linkCapcutDraftAtomically\(/);
  assert.doesNotMatch(shell, /const nextProject = \{[\s\S]*?title: targetTitle/);
});

test("le remplacement CapCut refuse une liaison source devenue obsolète", async () => {
  const thunks = await readFile(thunksPath, "utf8");

  assert.match(thunks, /replaceCapcutDraftAtomically[\s\S]*?productionWorkspace\.setProjects\(\(projects\) => \{\s*const current = projects\.find/);
  assert.match(thunks, /current\.title !== payload\.expectedStudioTitle \|\| current\.title !== payload\.nextLabel/);
  assert.match(thunks, /currentLinks\.length !== 1 \|\| currentLinks\[0\] !== payload\.previousDraftId/);
  assert.match(thunks, /oldLinkedAt !== payload\.expectedPreviousLinkedAt/);
  assert.match(thunks, /const otherOwner = projects\.find\(\(project\) => project\.projectId !== current\.projectId[\s\S]*?linkedCapCutDraftIds\(project\)\.includes\(payload\.nextDraftId\)/);
});

test("la synchronisation des médias fusionne l’état courant et le classement détecte les conflits de champs", async () => {
  const [thunks, shell, catalogSync] = await Promise.all([
    readFile(thunksPath, "utf8"),
    readFile(shellPath, "utf8"),
    readFile(new URL("../app/features/studio/use-tool-media-catalog-sync.ts", import.meta.url), "utf8"),
  ]);

  assert.match(thunks, /syncToolMediaCatalog[\s\S]*?mergeToolMediaCatalog\(current\.media, payload\.assets/);
  assert.match(thunks, /saveProjectMediaEdits[\s\S]*?mergeEditedMedia\(current\.media, payload\.baseMedia, payload\.editedMedia\)/);
  assert.match(thunks, /JSON\.stringify\(latest\[key\]\) !== JSON\.stringify\(before\[key\]\)[\s\S]*?Actualisez le catalogue avant de réessayer/);
  assert.match(shell, /baseMedia: activeProject\.media,[\s\S]*?editedMedia: nextMedia/);
  assert.match(shell, /useToolMediaCatalogSync\(/);
  assert.match(catalogSync, /dispatch\([\s\S]*?syncToolMediaCatalog\([\s\S]*?projectId: activeProject\.projectId/);
});

test("l’archivage CapCut revérifie le dernier inventaire avant de détacher le projet", async () => {
  const [thunks, reconciliation] = await Promise.all([
    readFile(thunksPath, "utf8"),
    readFile(new URL("../app/features/studio/use-capcut-project-reconciliation.ts", import.meta.url), "utf8"),
  ]);

  assert.match(thunks, /archiveCapcutDraftIfStillMissing[\s\S]*?payload\.availableDraftIds\.includes\(payload\.draftId\)/);
  assert.match(thunks, /createdTime > inventoryTime\) return projects/);
  assert.match(reconciliation, /availableDraftIds: \[\.\.\.availableDraftIds\],[\s\S]*?inventoryCheckedAt: inventory\.checkedAt/);
  assert.match(reconciliation, /dispatch\([\s\S]*?archiveCapcutDraftIfStillMissing\(/);
});
