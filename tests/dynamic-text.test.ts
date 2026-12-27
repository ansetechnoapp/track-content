import assert from "node:assert/strict";
import test from "node:test";
import { configureStore } from "@reduxjs/toolkit";
import {
  buildDynamicTextSrt,
  createDynamicTextCues,
  createDynamicTextDraft,
  dynamicTextManifest,
  DYNAMIC_TEXT_MAX_DURATION_SECONDS,
  DYNAMIC_TEXT_MIN_DURATION_SECONDS,
  DYNAMIC_TEXT_TEMPLATES,
  normalizeDynamicTextDraft,
  runDynamicTextPreflight,
  switchDynamicTextTemplate,
  updateDynamicTextDuration,
} from "../backend/domain/dynamic-text.ts";
import { dynamicTextReducer, dynamicTextSnapshotHydrated, dynamicTextSnapshotHydrateRequested, dynamicTextSnapshotLoaded, selectDynamicTextHydrated, selectDynamicTextSnapshot } from "../app/store/dynamic-text-slice.ts";

test("le texte dynamique crée des cues déterministes et couvre toute la durée", () => {
  const cues = createDynamicTextCues("Voici 3 repères et une méthode simple", 6);
  assert.equal(cues.length, 7);
  assert.deepEqual(cues.map((cue) => cue.id), ["cue-0001", "cue-0002", "cue-0003", "cue-0004", "cue-0005", "cue-0006", "cue-0007"]);
  assert.equal(cues[0]?.startUs, 0);
  assert.equal((cues.at(-1)?.startUs || 0) + (cues.at(-1)?.durationUs || 0), 6_000_000);
  assert.equal(cues[1]?.role, "number");
  const longCues = createDynamicTextCues(Array.from({ length: 500 }, (_, index) => "mot" + index).join(" "), 6);
  assert.equal(longCues.length, 400);
  assert.equal((longCues.at(-1)?.startUs || 0) + (longCues.at(-1)?.durationUs || 0), 6_000_000);
});

test("la normalisation borne le draft sans introduire de données non sérialisables", () => {
  const normalized = normalizeDynamicTextDraft({ templateId: "inconnu", text: "  Bonjour\r\nmonde  ", durationSeconds: 999, showProgress: false });
  assert.equal(normalized.templateId, DYNAMIC_TEXT_TEMPLATES[0]?.id);
  assert.equal(normalized.text, "Bonjour\nmonde");
  assert.equal(normalized.durationSeconds, DYNAMIC_TEXT_MAX_DURATION_SECONDS);
  assert.equal(normalized.showProgress, false);
  assert.doesNotThrow(() => JSON.stringify(normalized));
});

test("la persistance Redux distingue l’hydratation et reste isolée par projet", () => {
  const store = configureStore({ reducer: { dynamicText: dynamicTextReducer } });
  const draft = createDynamicTextDraft(undefined, "Projet A");
  store.dispatch(dynamicTextSnapshotHydrateRequested({ projectId: "project-a" }));
  assert.equal(selectDynamicTextHydrated(store.getState(), "project-a"), false);
  store.dispatch(dynamicTextSnapshotLoaded({ projectId: "project-a", snapshot: { version: 1, draft } }));
  store.dispatch(dynamicTextSnapshotHydrateRequested({ projectId: "project-b" }));
  store.dispatch(dynamicTextSnapshotHydrated({ projectId: "project-b" }));
  assert.equal(selectDynamicTextHydrated(store.getState(), "project-a"), true);
  assert.equal(selectDynamicTextHydrated(store.getState(), "project-b"), true);
  assert.equal(selectDynamicTextSnapshot(store.getState(), "project-a")?.draft.text, "Projet A");
  assert.notEqual(selectDynamicTextSnapshot(store.getState(), "project-b"), undefined);
  assert.notEqual(selectDynamicTextSnapshot(store.getState(), "project-b")?.draft.text, "Projet A");
  assert.doesNotThrow(() => JSON.stringify(store.getState()));
});

test("le preflight bloque le vide et accepte le draft par défaut", () => {
  const empty = createDynamicTextDraft(undefined, "", DYNAMIC_TEXT_MIN_DURATION_SECONDS);
  assert.equal(runDynamicTextPreflight(empty).ready, false);
  const ready = runDynamicTextPreflight(createDynamicTextDraft());
  assert.equal(ready.ready, true);
  assert.equal(ready.wordCount, 6);
  const crowded = runDynamicTextPreflight(createDynamicTextDraft("hook-impact", "mot extrêmement long mot extrêmement long mot extrêmement long mot extrêmement long"));
  assert.equal(crowded.ready, false);
  assert.match(crowded.blockers.join(" "), /ligne/);
});

test("le changement de template conserve le texte et met à jour le style", () => {
  const draft = createDynamicTextDraft("clean-captions", "Une phrase importante");
  const switched = switchDynamicTextTemplate(draft, "cta-final");
  assert.equal(switched.templateId, "cta-final");
  assert.equal(switched.text, draft.text);
  assert.equal(switched.cues.length, draft.cues.length);
  assert.equal(switched.title, "CTA final");
});

test("la durée recalcule les cues et les exports SRT/JSON restent exploitables", () => {
  const draft = updateDynamicTextDuration(createDynamicTextDraft(undefined, "Un deux trois"), 12);
  const srt = buildDynamicTextSrt(draft);
  const manifest = dynamicTextManifest(draft);
  assert.match(srt, /00:00:00,000 -->/);
  assert.match(srt, /Un\n/);
  assert.equal(manifest.tool, "dynamic-text");
  assert.equal(manifest.durationSeconds, 12);
  assert.equal(Array.isArray(manifest.cues), true);
  assert.equal("exportedAt" in manifest, false);
  assert.doesNotThrow(() => JSON.stringify(manifest));
});
