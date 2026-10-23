import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

const [manager, scriptManager, api, thunks] = await Promise.all([
  readFile(new URL("../app/components/studio-project-manager.tsx", import.meta.url), "utf8"),
  readFile(new URL("../app/components/agent-script-manager.tsx", import.meta.url), "utf8"),
  readFile(new URL("../app/store/api.ts", import.meta.url), "utf8"),
  readFile(new URL("../app/store/workspace-thunks.ts", import.meta.url), "utf8"),
]);

test("l’assistant présente les six étapes dans l’ordre et ne crée pas CapCut avant confirmation", () => {
  assert.match(manager, /const CREATE_STEPS = \["Titre", "Objectif", "Sources", "Opérations", "Sortie & plan", "CapCut"\]/);
  const advancesWithoutWriting = manager.indexOf("if (!replacementProjectId && creationStep < CREATE_STEPS.length - 1)");
  const validatesIntent = manager.indexOf("const confirmedIntent = replacement ? replacement.productionIntent : createProductionIntent(productionIntentDraft)");
  const createsCapCut = manager.indexOf("await createEmptyCapcutProject(");
  assert.ok(advancesWithoutWriting >= 0 && advancesWithoutWriting < validatesIntent);
  assert.ok(validatesIntent >= 0 && validatesIntent < createsCapCut);
  assert.match(manager, /aucun nouveau brouillon CapCut n’est créé et aucune liaison n’est enregistrée/);
  assert.match(manager, /onClick=\{cancelCreation\}/);
});

test("une confirmation rejouée reprend le même CapCut et le même projectId", () => {
  assert.match(manager, /creationAttemptRef\.current \|\| \{/);
  assert.match(manager, /projectId: replacement\?\.projectId \|\| `projet-\$\{crypto\.randomUUID\(\)\}`/);
  assert.match(manager, /capcutRequestId: `studio-create-\$\{crypto\.randomUUID\(\)\}`/);
  assert.match(manager, /capcutRequestTitle\?: string/);
  assert.match(manager, /attempt\.capcutRequestTitle = title/);
  assert.match(manager, /pendingCreatedCapcut \|\| await createEmptyCapcutProject/);
  assert.match(manager, /Le brouillon CapCut .* a déjà été créé/);
  assert.match(manager, /if \(creationBusyRef\.current\) return;/);
  assert.match(manager, /setCreationStep\(Math\.min\(CREATE_STEPS\.length - 1, creationStep \+ 1\)\)/);
});

test("une sauvegarde locale réussie ne relance pas une nouvelle création si la synchronisation échoue", () => {
  const localSave = manager.indexOf("await dispatch(upsertProject(project)).unwrap()");
  const deferredSync = manager.indexOf("catch (syncError)");
  const leaveWizard = manager.indexOf("setIsCreating(false)", deferredSync);
  assert.ok(localSave >= 0 && deferredSync > localSave && leaveWizard > deferredSync);
  assert.match(manager, /synchronisation en attente\. Il est déjà créé : ne relance pas l’assistant/);
  assert.match(manager, /catch \(syncError\)[\s\S]*onSelect\(project\.projectId, project\.capcutDrafts\[0\]/);
  assert.match(manager, /Fermer · conserver le résultat CapCut/);
  assert.match(manager, /if \(replacementProjectId && !replacement\)/);
});

test("la fermeture clavier ou par le fond ne coupe pas une confirmation CapCut/Studio en cours", () => {
  assert.match(manager, /if \(creationBusyRef\.current\) return;[\s\S]*onClose\(\);/);
  assert.match(manager, /event\.currentTarget === event\.target && !creationBusyRef\.current/);
  assert.match(manager, /Son résultat peut être incertain et un brouillon non lié peut exister/);
  assert.match(manager, /studio-project-manager-close" onClick=\{\(\) => isCreating \? cancelCreation\(\) : onClose\(\)\} disabled=\{creationBusy\}/);
});

test("les destinations CapCut gardent la comparaison exacte des titres et les intentions des remplacements", () => {
  assert.match(manager, /selected\.name !== replacement\.title/);
  assert.match(manager, /title !== title\.trim\(\)/);
  assert.match(manager, /label: selected\.name/);
  assert.match(manager, /label: capcut\.name/);
  assert.match(manager, /const confirmedIntent = replacement \? replacement\.productionIntent/);
  assert.match(manager, /\.\.\.replacement,[\s\S]*capcutDrafts: \[\]/);
});

test("le projet créé sauvegarde intention et champs de sortie existants via les thunks du workspace", () => {
  assert.match(manager, /productionIntent: confirmedIntent/);
  assert.match(manager, /format: newFormat/);
  assert.match(manager, /publicationChannel: newChannel\.trim\(\)/);
  assert.match(manager, /referenceUrl: newReferenceUrl\.trim\(\)/);
  assert.match(manager, /dispatch\(upsertProject\(project\)\)\.unwrap\(\)/);
  assert.match(manager, /flushWorkspaceDocument\(\{ kind: "project", id: project\.projectId \}\)/);
  assert.match(thunks, /export const upsertProject = createAsyncThunk/);
});

test("le plan et les scripts restent liés au projectId actif dans la surface /tools", async () => {
  const workspace = await readFile(new URL("../app/components/studio-tool-workspace.tsx", import.meta.url), "utf8");
  assert.match(workspace, /productionIntent=\{activeProject\?\.productionIntent\}/);
  assert.match(workspace, /projectId=\{activeProjectId\}/);
  assert.match(workspace, /format=\{activeProject\?\.format/);
  assert.match(scriptManager, /createProductionPlan\(/);
  assert.match(scriptManager, /useAgentScriptsQuery\(\{ projectId \}/);
  assert.match(scriptManager, /startScript\(\{ projectId, scriptId: selected\.id/);
});

test("les mutations de scripts invalident le cache propre au même projet", () => {
  assert.match(api, /providesTags: \(_result, _error, arg\) => \[\{ type: "AgentScripts", id: "LIST:" \+ arg\.projectId \}\]/);
  assert.match(api, /invalidatesTags: \(_result, _error, arg\) => \[\{ type: "AgentScripts", id: "LIST:" \+ arg\.projectId \}\]/);
});
