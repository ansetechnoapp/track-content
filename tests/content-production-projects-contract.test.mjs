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
  const [service, schema, component, manager, restore, restoreText, mediaService, shell, workspaceStore, comparisonBuilder] = await Promise.all([
    readFile(new URL("../app/server/content-production-project-service.ts", import.meta.url), "utf8"),
    readFile(new URL("../db/schema.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/components/content-production-studio.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/studio-project-manager.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/api/content-production/restore/route.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/api/content-production/restore-text/route.ts", import.meta.url), "utf8"),
    readFile(new URL("../tools/production-media-service.mjs", import.meta.url), "utf8"),
    readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/features/production/workspace-store.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/components/video-comparison-builder.tsx", import.meta.url), "utf8"),
  ]);
  assert.match(service, /content_production_projects/);
  assert.match(service, /JSON\.stringify\(next\)/);
  assert.doesNotMatch(service, /memoryProjects/);
  assert.match(service, /RevisionConflict/);
  assert.match(service, /requestAlreadyApplied/);
  assert.match(service, /json_extract\(project_json/);
  assert.match(service, /capCutDraftLinkInvariantError/);
  assert.match(service, /reconcileProduction/);
  assert.match(schema, /contentProductionProjects/);
  assert.match(component, /useAppSelector|useProductionWorkspace/);
  assert.match(component, /D1 SYNCHRONISÉ/);
  assert.match(component, /Sauvegarder/);
  assert.match(component, /Titre non modifié : détache d’abord le projet CapCut lié/);
  assert.match(component, /currentProject\.capcutDrafts\.length > 0 \|\| Boolean\(currentProject\.comparison\?\.capcutDraftId\)/);
  assert.match(restore, /capCutDraftLinkInvariantError/);
  assert.match(restoreText, /capCutDraftLinkInvariantError/);
  assert.match(restoreText, /capcutDrafts: \[\]/);
  assert.match(restoreText, /sans fichiers, sans validations actives ni liaison CapCut/);
  assert.match(mediaService, /function capcutLinkInvariantError/);
  assert.match(mediaService, /const invariantError = capcutLinkInvariantError\(project\)/);
  assert.match(mediaService, /project\.capcutDrafts = \[\]/);
  assert.match(mediaService, /liaison CapCut non reprise/);
  assert.match(workspaceStore, /capcutDrafts: \[\]/);
  assert.match(workspaceStore, /This is a new Studio identity with a new title/);
  assert.match(workspaceStore, /capcutDraftId: ""/);
  assert.match(shell, /linkedCapcutDraftId/);
  assert.match(shell, /capcutDraftId: linkedCapcutDraftId/);
  assert.match(shell, /function selectProject\(projectId: string, explicitCapcutDraftId = ""\)/);
  assert.match(shell, /explicitCapcutDraftId\s*\|\|\s*project\?\.capcutDrafts\?\.\[0\]\?\.draftId\s*\|\|\s*project\?\.comparison\?\.capcutDraftId/);
  assert.match(manager, /onSelect\(project\.projectId, project\.capcutDrafts\[0\]\?\.draftId/);
  assert.match(component, /const hasCapCutLink\s*=[\s\S]*?currentProject\.capcutDrafts\.length > 0 \|\| Boolean\(currentProject\.comparison\?\.capcutDraftId\)/);
  assert.match(component, /if \(titleChanged && hasCapCutLink\)/);
  assert.match(comparisonBuilder, /onCreateStudioProject/);
  assert.doesNotMatch(comparisonBuilder, /quickProject|Mode rapide|mode rapide/);
  assert.match(comparisonBuilder, /Le projet Studio « \$\{projectId\} » est introuvable/);
  assert.doesNotMatch(component, /production-project-library|toggleProjectArchive/);
  assert.match(manager, /toggleArchive/);
  assert.match(manager, /Archives/);
});

test("Studio and CapCut links are one-to-one and require an exact title", async () => {
  const [service, domain, request, shell, speechStudio, comparison, speechServer, thunks] = await Promise.all([
    readFile(new URL("../app/server/content-production-project-service.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/domain/content-production.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/server/content-production-project-request.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/capcut-speech-studio.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/video-comparison-builder.tsx", import.meta.url), "utf8"),
    readFile(new URL("../tools/speech-removal-server.mjs", import.meta.url), "utf8"),
    readFile(new URL("../app/store/workspace-thunks.ts", import.meta.url), "utf8"),
  ]);
  assert.match(service, /CREATE UNIQUE INDEX IF NOT EXISTS idx_content_production_capcut_draft_owner/);
  assert.match(service, /Un projet Studio ne peut être lié qu’à un seul projet CapCut/);
  assert.match(service, /Le titre du projet CapCut doit être exactement identique/);
  assert.match(service, /Le titre Studio ne peut pas changer tant qu’un projet CapCut est lié/);
  assert.match(service, /capCutDraftLinkInvariantError/);
  assert.match(service, /reconcileProduction/);
  assert.match(service, /idx_content_production_capcut_draft_owner/);
  assert.match(domain, /exactTitleCapcutDrafts/);
  assert.match(request, /capCutDraftLinkInvariantError/);
  assert.match(thunks, /linkCapcutDraftAtomically[\s\S]*?const otherOwner = projects\.find/);
  assert.match(shell, /project\.comparison\?\.capcutDraftId === nextDraftId/);
  assert.match(shell, /capcutProject\.name !== targetTitle/);
  assert.match(thunks, /targetLinks\.length === 1 && targetLinks\[0\] !== payload\.draft\.draftId/);
  assert.match(shell, /function replaceCapcutDraft/);
  assert.match(shell, /target\.comparison\?\.capcutDraftId === previousDraftId/);
  assert.match(speechStudio, /onReplaceCapcutDraft/);
  assert.match(speechStudio, /previousDraftId/);
  assert.match(speechStudio, /project\.name !== studioProjectTitle/);
  assert.match(speechStudio, /linkedTitleMismatch/);
  assert.match(speechStudio, /const requestedTitle = studioProjectId/);
  assert.match(speechStudio, /lockToLinkedDraft\?: boolean/);
  assert.match(speechStudio, /const selectionLocked = Boolean\(lockToLinkedDraft && linkedDraftId\)/);
  assert.match(speechStudio, /Import externe désactivé dans cet outil/);
  assert.match(speechStudio, /Cible verrouillée par la liaison du projet Studio actif/);
  assert.match(comparison, /capcutDrafts: \[capcutLink\]/);
  assert.match(comparison, /project\?\.comparison\?\.capcutDraftId/);
  assert.match(comparison, /capcutCreationInFlight/);
  assert.match(speechServer, /const rawTitle = String\(payload\?\.title/);
  assert.match(speechServer, /const rawTitle = typeof payload\.title === "string"/);
  assert.match(speechServer, /title !== rawTitle/);
  assert.match(speechServer, /title\.length > 120/);
  assert.match(speechServer, /const requestId = typeof payload\.requestId === "string"/);
  assert.match(speechServer, /POST \/api\/capcut\/comparison\/create start requestId=/);
  assert.match(speechServer, /clé de création CapCut.*409/);
});

test("CapCut reconciliation does not treat a link newer than its inventory snapshot as deleted", async () => {
  const reconciliation = await readFile(new URL("../app/features/studio/use-capcut-project-reconciliation.ts", import.meta.url), "utf8");
  assert.match(reconciliation, /function capcutLinkIsNewerThanInventory/);
  assert.match(reconciliation, /Date\.parse\(checkedAt\)/);
  assert.match(reconciliation, /!capcutLinkIsNewerThanInventory\([\s\S]*?project,[\s\S]*?draftId,[\s\S]*?inventory\.checkedAt/);
});
