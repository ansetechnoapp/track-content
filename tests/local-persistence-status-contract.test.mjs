import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import {
  getLocalPersistenceRetryAction,
  LOCAL_PERSISTENCE_KEYS,
} from "../app/components/local-persistence-status-model.ts";
import { toolsStorageKey } from "../app/store/tools-slice.ts";

const failedWrite = { attemptId: 1, operation: "write", status: "failed", error: "quota dépassé" };
const baseState = {
  theme: "dark",
  customProductionNiches: ["Architecture"],
  customProductionTypes: ["Tutoriel"],
  capcutTemplates: [{ id: "transition", name: "Transition", steps: [] }],
  frameAnimationTemplates: [{ id: "frame", name: "Frame" }],
  compilationTemplates: [{ id: "compilation", name: "Compilation" }],
  preferencesByKey: {},
  ownerKey: "owner-a",
  ownerGeneration: 0,
  assets: [],
  runs: [],
  quizVideoByProjectId: { "project-a": { version: 1, draft: { title: "Quiz" } } },
  motionByProjectId: { "project-a": { version: 2, selectedKey: "intro" } },
  dynamicTextByProjectId: { "project-a": { version: 1, draft: { text: "Texte" } } },
  atlasByProjectId: { "project-a": { nodes: [], connections: [], history: [], undoStack: [], redoStack: [] } },
};
const toolsKey = toolsStorageKey(baseState.ownerKey);

test("les relances locales rejouent uniquement la valeur Redux courante des clés reconnues", () => {
  assert.deepEqual(getLocalPersistenceRetryAction(LOCAL_PERSISTENCE_KEYS.theme, failedWrite, baseState), { kind: "theme-write", value: "dark" });
  assert.deepEqual(getLocalPersistenceRetryAction(LOCAL_PERSISTENCE_KEYS.niches, failedWrite, baseState), { kind: "production-library-write", library: "niches", values: ["Architecture"] });
  assert.deepEqual(getLocalPersistenceRetryAction(LOCAL_PERSISTENCE_KEYS.types, failedWrite, baseState), { kind: "production-library-write", library: "types", values: ["Tutoriel"] });
  assert.deepEqual(getLocalPersistenceRetryAction(LOCAL_PERSISTENCE_KEYS.capcutTemplates, failedWrite, baseState), { kind: "template-write", library: "capcutTemplates", values: baseState.capcutTemplates });
  assert.deepEqual(getLocalPersistenceRetryAction(LOCAL_PERSISTENCE_KEYS.frameAnimationTemplates, failedWrite, baseState), { kind: "template-write", library: "frameAnimationTemplates", values: baseState.frameAnimationTemplates });
  assert.deepEqual(getLocalPersistenceRetryAction(LOCAL_PERSISTENCE_KEYS.compilationTemplates, failedWrite, baseState), { kind: "template-write", library: "compilationTemplates", values: baseState.compilationTemplates });

  assert.deepEqual(getLocalPersistenceRetryAction(toolsKey, failedWrite, baseState), { kind: "tools-snapshot-write", ownerKey: "owner-a", ownerGeneration: 0 });
  assert.deepEqual(getLocalPersistenceRetryAction(toolsKey, failedWrite, { ...baseState, runs: [], assets: [] }), { kind: "tools-snapshot-write", ownerKey: "owner-a", ownerGeneration: 0 });
  assert.equal(getLocalPersistenceRetryAction(toolsKey, failedWrite, { ...baseState, ownerKey: "owner-b" }), null);
  assert.equal(getLocalPersistenceRetryAction("track-content:tools-state:v1", failedWrite, baseState), null);
  assert.deepEqual(getLocalPersistenceRetryAction(`${LOCAL_PERSISTENCE_KEYS.quizVideo}:project-a`, failedWrite, baseState), { kind: "quiz-video-write", projectId: "project-a", snapshot: baseState.quizVideoByProjectId["project-a"] });
  assert.deepEqual(getLocalPersistenceRetryAction(`${LOCAL_PERSISTENCE_KEYS.motion}:project-a`, failedWrite, baseState), { kind: "motion-write", projectId: "project-a", snapshot: baseState.motionByProjectId["project-a"] });
  assert.deepEqual(getLocalPersistenceRetryAction(`${LOCAL_PERSISTENCE_KEYS.dynamicText}:project-a`, failedWrite, baseState), { kind: "dynamic-text-write", projectId: "project-a", snapshot: baseState.dynamicTextByProjectId["project-a"] });
  assert.deepEqual(getLocalPersistenceRetryAction(`${LOCAL_PERSISTENCE_KEYS.atlas}:project-a`, failedWrite, baseState), { kind: "atlas-write", projectId: "project-a", snapshot: baseState.atlasByProjectId["project-a"] });
});

test("les reprises de lecture relisent la bonne clé et celles des préférences refusent d’écraser une écriture échouée", () => {
  const failedRead = { ...failedWrite, operation: "read" };
  assert.deepEqual(getLocalPersistenceRetryAction(LOCAL_PERSISTENCE_KEYS.theme, failedRead, baseState), { kind: "theme-read" });
  assert.deepEqual(getLocalPersistenceRetryAction(toolsKey, failedRead, baseState), { kind: "tools-read", ownerKey: "owner-a" });
  assert.deepEqual(getLocalPersistenceRetryAction(`${LOCAL_PERSISTENCE_KEYS.quizVideo}:project-a`, failedRead, baseState), { kind: "quiz-video-read", projectId: "project-a" });
  assert.deepEqual(getLocalPersistenceRetryAction(`${LOCAL_PERSISTENCE_KEYS.motion}:project-a`, failedRead, baseState), { kind: "motion-read", projectId: "project-a" });
  assert.deepEqual(getLocalPersistenceRetryAction(`${LOCAL_PERSISTENCE_KEYS.dynamicText}:project-a`, failedRead, baseState), { kind: "dynamic-text-read", projectId: "project-a" });
  assert.deepEqual(getLocalPersistenceRetryAction(`${LOCAL_PERSISTENCE_KEYS.atlas}:project-a`, failedRead, baseState), { kind: "atlas-read", projectId: "project-a" });
  assert.deepEqual(getLocalPersistenceRetryAction(LOCAL_PERSISTENCE_KEYS.capcutTemplates, failedRead, baseState), { kind: "preferences-read" });
  const unsafeState = { ...baseState, preferencesByKey: { [LOCAL_PERSISTENCE_KEYS.niches]: { ...failedWrite } } };
  assert.equal(getLocalPersistenceRetryAction(LOCAL_PERSISTENCE_KEYS.capcutTemplates, failedRead, unsafeState), null);
});

test("les suppressions projet-spécifiques peuvent être rejouées idempotemment; les autres refusent toute action", () => {
  const failedRemove = { ...failedWrite, operation: "remove" };
  assert.deepEqual(getLocalPersistenceRetryAction(`${LOCAL_PERSISTENCE_KEYS.quizVideo}:project-a`, failedRemove, baseState), { kind: "quiz-video-remove", projectId: "project-a" });
  assert.deepEqual(getLocalPersistenceRetryAction(`${LOCAL_PERSISTENCE_KEYS.motion}:project-a`, failedRemove, baseState), { kind: "motion-remove", projectId: "project-a" });
  assert.deepEqual(getLocalPersistenceRetryAction(`${LOCAL_PERSISTENCE_KEYS.dynamicText}:project-a`, failedRemove, baseState), { kind: "dynamic-text-remove", projectId: "project-a" });
  assert.deepEqual(getLocalPersistenceRetryAction(`${LOCAL_PERSISTENCE_KEYS.atlas}:project-a`, failedRemove, baseState), { kind: "atlas-remove", projectId: "project-a" });
  assert.deepEqual(getLocalPersistenceRetryAction(toolsKey, failedRemove, baseState), { kind: "tools-snapshot-remove", ownerKey: "owner-a", ownerGeneration: 0 });
});

test("les opérations en attente et une clé inconnue n’offrent pas de reprise", () => {
  assert.equal(getLocalPersistenceRetryAction(LOCAL_PERSISTENCE_KEYS.theme, { ...failedWrite, status: "pending" }, baseState), null);
  assert.equal(getLocalPersistenceRetryAction("track-content:unknown:project-a", failedWrite, baseState), null);
});

test("l’interface rend les erreurs localStorage et le rejet de synchronisation visibles avec reprise explicite", async () => {
  const component = await readFile(new URL("../app/components/local-persistence-status.tsx", import.meta.url), "utf8");
  const shell = await readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8");
  const mediaCatalogSync = await readFile(new URL("../app/features/studio/use-tool-media-catalog-sync.ts", import.meta.url), "utf8");

  assert.match(component, /state\.localPersistence\.byKey/);
  assert.match(component, /function LocalPersistenceStatus\(\{ ownerKey \}: \{ ownerKey: string \}\)/);
  assert.match(component, /aria-live="polite"/);
  assert.match(component, /record\.error/);
  assert.match(component, /getLocalPersistenceRetryAction/);
  assert.match(component, /toolsSnapshotWriteRequested/);
  assert.match(component, /toolsSnapshotRemoveRequested/);
  assert.match(component, /Réessayer l’enregistrement/);
  assert.match(component, /des données persistées d’être chargées/);
  assert.match(component, /peut réapparaître au prochain chargement/);
  assert.match(shell, /<LocalPersistenceStatus ownerKey=\{ownerKey\}\s*\/>/);
  assert.match(mediaCatalogSync, /syncToolMediaCatalog[\s\S]*?\.catch\(\(error: unknown\) => \{/);
  assert.match(mediaCatalogSync, /setFailure\(/);
  assert.match(shell, /toolCatalogSyncFailure\.projectId === activeProject\?\.projectId/);
  assert.match(shell, /role="alert"[\s\S]*?Réessayer la synchronisation/);
});
