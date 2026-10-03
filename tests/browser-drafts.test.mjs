import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import { readDraftRecord } from "../app/features/production/browser-drafts.ts";

test("la sauvegarde locale échoue rapidement si IndexedDB est indisponible", async () => {
  await assert.rejects(
    readDraftRecord("workspace:test"),
    /IndexedDB est indisponible/,
  );
});

test("la migration IndexedDB signale un blocage et le workspace peut rester visible", async () => {
  const browserDrafts = await readFile(new URL("../app/features/production/browser-drafts.ts", import.meta.url), "utf8");
  const workspace = await readFile(new URL("../app/features/production/workspace-store.ts", import.meta.url), "utf8");

  assert.match(browserDrafts, /OPEN_TIMEOUT_MS/);
  assert.match(browserDrafts, /request\.onblocked/);
  assert.match(browserDrafts, /db\.onversionchange/);
  assert.match(browserDrafts, /resetDraftStorageConnection/);
  assert.match(workspace, /emit\(\{ hydrated: true, phase: "synced" \}\)/);
  assert.match(workspace, /Les données D1 restent accessibles/);
  assert.match(workspace, /hydrated: true,[\s\S]*phase: "offline"/);
  assert.match(workspace, /CACHE_REPAIR_DELAYS = \[2000, 7000, 20000\]/);
  assert.match(workspace, /if \(state\.cacheError\) void repairBrowserCache\(true\)/);
  assert.match(workspace, /cacheRepairing: true/);
});

test("l’Inbox absorbe les rejets de la copie locale sans promesse non gérée", async () => {
  const store = await readFile(new URL("../app/features/ideas/idea-draft-store.ts", import.meta.url), "utf8");
  const inbox = await readFile(new URL("../app/components/idea-drafts-inbox.tsx", import.meta.url), "utf8");

  assert.match(store, /\.catch\(\(error\) => \{\s*if \(state\.owner === owner\) markCacheFailure\(error\);\s*\}\)/);
  assert.match(store, /cacheError: string/);
  assert.match(store, /async retryLocalCache\(\)/);
  assert.match(store, /async readFile\([\s\S]*markCacheFailure\(error\)/);
  assert.match(store, /async snapshots\([\s\S]*markCacheFailure\(error\)/);
  assert.match(inbox, /store\.cacheError/);
  assert.match(inbox, /retryIdeaDraftCache\(\)/);
});

test("un cache de brouillon ne se rébase pas sur D1 quand sa révision observée diffère", async () => {
  const store = await readFile(new URL("../app/features/ideas/idea-draft-store.ts", import.meta.url), "utf8");
  const classifier = store.slice(store.indexOf("export function classifyCachedDraft"), store.indexOf("\nfunction emit"));
  const restoreBranch = store.slice(store.indexOf('case "restore":'), store.indexOf('case "conflict":'));
  const conflictBranch = store.slice(store.indexOf('case "conflict":'), store.indexOf('case "orphan":'));

  assert.match(classifier, /if \(local\.revision !== remote\.revision\) return "conflict"/);
  assert.match(classifier, /local\.updatedAt > remote\.updatedAt \? "restore" : "ignore"/);
  assert.match(restoreBranch, /base: remote!/);
  assert.match(conflictBranch, /conflicts\[local\.draftId\] = \{ local, remote \}/);
  assert.match(store, /Retain the exact base revision saved with this pending edit[\s\S]*pending\.set\(id, parsed\)/);
});

test("les réponses d'initialisation remplacées par refresh/focus/online ne publient plus leur état", async () => {
  const store = await readFile(new URL("../app/features/ideas/idea-draft-store.ts", import.meta.url), "utf8");
  const loader = store.slice(store.indexOf("function startInitialization"), store.indexOf("\nfunction initialize"));

  assert.match(store, /let initializationGeneration = 0/);
  assert.match(store, /function isCurrentInitialization\(generation: number, owner\?: string\)/);
  assert.match(loader, /const generation = \+\+initializationGeneration/);
  assert.match(loader, /await fetch\([\s\S]*?if \(!isCurrentInitialization\(generation\)\) return;\s*const body = \(await response\.json\(\)\)/);
  assert.match(loader, /await readDraftRecord<unknown>\(`idea-drafts:\$\{owner\}`\)[\s\S]*?if \(!isCurrentInitialization\(generation, owner\)\) return;/);
  assert.match(loader, /catch \(error\) \{\s*if \(!isCurrentInitialization\(generation\)\) return;/);
  assert.ok((store.match(/startInitialization\(true\)/g) || []).length >= 2);
});

test("la file de persistance des brouillons conserve et vérifie son propriétaire capturé", async () => {
  const store = await readFile(new URL("../app/features/ideas/idea-draft-store.ts", import.meta.url), "utf8");
  const cache = store.slice(store.indexOf("async function cache()"), store.indexOf("\nfunction isCurrentInitialization"));

  assert.match(cache, /const owner = state\.owner/);
  assert.match(cache, /structuredClone\(\{ owner, drafts: state\.drafts, pending: \[\.\.\.pending\.values\(\)\] \}\)/);
  assert.match(cache, /if \(state\.owner !== owner\) return;\s*await writeDraftRecord\(`idea-drafts:\$\{owner\}`, snapshot\)/);
  assert.match(cache, /catch\(\(error\) => \{\s*if \(state\.owner === owner\) markCacheFailure\(error\)/);
});

test("l’éditeur propose une vue Markdown rendue comme une note", async () => {
  const inbox = await readFile(new URL("../app/components/idea-drafts-inbox.tsx", import.meta.url), "utf8");
  const draftDomain = await readFile(new URL("../app/domain/idea-draft.ts", import.meta.url), "utf8");

  assert.match(inbox, /Vue note/);
  assert.match(inbox, /Vue réelle du Markdown dans une note/);
  assert.match(inbox, /FullscreenMarkdownNoteEditor/);
  assert.match(inbox, /contentEditable/);
  assert.match(inbox, /editableHtmlToMarkdown/);
  assert.match(inbox, /if \(editorMode === "note"\) setEditorMode\("write"\)/);
  assert.match(inbox, /onPaste={handlePaste}/);
  assert.match(inbox, /idea-draft-note-screen/);
  assert.match(inbox, /block === root && root\.childElementCount > 0/);
  assert.match(draftDomain, /md-spacer.*!element\.textContent\?\.trim\(\)/);
  assert.match(draftDomain, /export function editableHtmlToMarkdown/);
  assert.doesNotMatch(inbox, /rendu sécurisé · édition dans « Écrire »/);
});

test("la corbeille est visible, récupérable et ne filtre pas ses propres cartes par statut", async () => {
  const inbox = await readFile(new URL("../app/components/idea-drafts-inbox.tsx", import.meta.url), "utf8");

  assert.match(inbox, /if \(status === "trash"\) return true/);
  assert.match(inbox, /status-trash/);
  assert.match(inbox, /Dans la corbeille/);
  assert.match(inbox, /Placer dans la corbeille/);
  assert.match(inbox, /Carte placée dans la corbeille|a été placée dans la corbeille/);
  assert.match(inbox, /restoreDraft/);
  assert.doesNotMatch(inbox, /aria-label="Placer dans la corbeille">⋯/);
});
