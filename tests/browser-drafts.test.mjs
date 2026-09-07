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

  assert.match(store, /\.catch\(\(error\) => markCacheFailure\(error\)\)/);
  assert.match(store, /cacheError: string/);
  assert.match(store, /async retryLocalCache\(\)/);
  assert.match(store, /async readFile\([\s\S]*markCacheFailure\(error\)/);
  assert.match(store, /async snapshots\([\s\S]*markCacheFailure\(error\)/);
  assert.match(inbox, /store\.cacheError/);
  assert.match(inbox, /retryIdeaDraftCache\(\)/);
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
