import test from "node:test";
import assert from "node:assert/strict";
import {
  createProductionIntent,
  createProductionPlan,
  parseProductionIntent,
  PRODUCTION_OBJECTIVES,
  requiredOperationsForObjective,
} from "../backend/domain/production-intent.ts";
import { makeBlankProductionProject, parseContentProductionProject } from "../backend/domain/content-production.ts";
import { mergeDocuments } from "../app/features/production/merge-documents.ts";
import { listAgentScripts } from "../tools/agent-script-registry.mjs";

function intent(objective = "custom", overrides = {}) {
  return {
    version: 1,
    objective,
    customObjective: objective === "custom" ? "Raconter une fabrication en plusieurs étapes" : "",
    sources: { status: "unknown", existingDetails: [], aiDetails: [] },
    operations: [],
    targetDurationSeconds: null,
    ...overrides,
  };
}

function operation(treatment, id = "op-" + treatment, note = "") {
  return { id, treatment, note };
}

test("les objectifs ajoutent chacun leurs traitements de base sans doublons", () => {
  for (const objective of PRODUCTION_OBJECTIVES) {
    const normalized = createProductionIntent(intent(objective));
    const actual = normalized.operations.map((entry) => entry.treatment);
    for (const required of requiredOperationsForObjective(objective)) {
      assert.ok(actual.includes(required), objective + " doit inclure " + required);
    }
    assert.equal(new Set(actual).size, actual.length);
  }
});

test("un plan respecte l’ordre choisi des traitements, sans inventer de script de production", () => {
  const saved = createProductionIntent(intent("custom", {
    operations: [
      operation("mashup", "step-first"),
      operation("voiceover-addition", "step-second"),
      operation("before-after", "step-third"),
    ],
  }));
  const plan = createProductionPlan({
    intent: saved,
    format: "Vidéo verticale 9:16",
    channel: "TikTok",
    registeredScriptIds: [],
  });
  assert.deepEqual(plan.steps.slice(1, 4).map((step) => step.id), ["step-first", "step-second", "step-third"]);
  assert.ok(plan.steps.filter((step) => step.id.startsWith("step-")).every((step) => step.status === "manual"));
  assert.deepEqual(plan.availableScripts, []);
  assert.ok(plan.steps.some((step) => step.owner === "capcut" && step.status === "manual"));
});

test("un objectif personnalisé exige son libellé et permet ses propres opérations ordonnées", () => {
  assert.equal(parseProductionIntent(intent("custom", { customObjective: "   " })), null);
  const plan = createProductionPlan({
    intent: intent("custom", {
      customObjective: "Transformer un entretien en récit visuel",
      operations: [operation("narrative-adaptation"), operation("immersive-text")],
      targetDurationSeconds: 52,
    }),
    format: "Short 9:16",
    channel: "YouTube Shorts",
  });
  assert.equal(plan.objective, "Transformer un entretien en récit visuel");
  assert.deepEqual(plan.output, ["Short 9:16", "YouTube Shorts", "52 secondes"]);
  assert.deepEqual(plan.steps.slice(1, 3).map((step) => step.id), ["op-narrative-adaptation", "op-immersive-text"]);
});

test("un objectif personnalisé peut être enregistré sans opération facultative", () => {
  const plan = createProductionPlan({
    intent: intent("custom", { customObjective: "Présenter un lieu en trois séquences", operations: [] }),
    format: "Vidéo verticale 9:16",
    channel: "TikTok",
  });
  assert.equal(plan.missingInputs.some((item) => /opération/i.test(item)), false);
});

test("un objectif d’adaptation inclut l’étape narrative requise", () => {
  const normalized = createProductionIntent(intent("adapt-story"));
  assert.ok(normalized.operations.some((entry) => entry.treatment === "narrative-adaptation"));
  const restored = parseProductionIntent(intent("adapt-story"));
  assert.ok(restored?.operations.some((entry) => entry.treatment === "narrative-adaptation"), "la relecture v5 rétablit aussi l’étape requise");
});

test("l’objectif dérivé signale la référence manquante et réutilise le champ éditorial existant", () => {
  const saved = createProductionIntent(intent("derive-from-reference"));
  const missing = createProductionPlan({ intent: saved, format: "Vidéo verticale 9:16", channel: "TikTok" });
  assert.ok(missing.missingInputs.some((item) => /référence/i.test(item)));
  assert.equal(missing.steps.find((step) => step.id === "reference")?.status, "needs-input");
  const complete = createProductionPlan({ intent: saved, format: "Vidéo verticale 9:16", channel: "TikTok", referenceUrl: "https://example.invalid/reference" });
  assert.equal(complete.steps.find((step) => step.id === "reference")?.status, "ready");
  assert.equal(complete.steps.find((step) => step.id === "reference")?.detail.includes("https://example.invalid/reference"), true);
});

test("les sources inconnues restent enregistrables et apparaissent comme entrée à compléter", () => {
  const plan = createProductionPlan({
    intent: createProductionIntent(intent("create-with-ai")),
    format: "Vidéo verticale 9:16",
    channel: "",
    media: [],
    registeredScriptIds: [],
  });
  assert.ok(plan.missingInputs.some((item) => /sources prévues/i.test(item)));
  assert.ok(plan.missingInputs.some((item) => /canal/i.test(item)));
  assert.equal(plan.steps[0].status, "needs-input");
  assert.ok(plan.steps.some((step) => step.title.includes("Génération dérivée")));
  const mediaKnown = createProductionPlan({
    intent: createProductionIntent(intent("create-with-ai")),
    format: "Vidéo verticale 9:16",
    channel: "TikTok",
    media: [{ classification: "classified", segments: [{}], label: "rush déjà classé" }],
    registeredScriptIds: [],
  });
  assert.match(mediaKnown.steps[0].detail, /rush déjà classé/);
  assert.ok(mediaKnown.missingInputs.some((item) => /Confirmer les sources prévues/.test(item)));
});

test("les champs de sortie absents sont signalés comme incomplets jusque dans l’étape correspondante", () => {
  const missing = createProductionPlan({
    intent: createProductionIntent(intent("custom")),
    format: "Vidéo verticale 9:16",
    channel: "",
  });
  assert.equal(missing.steps.find((step) => step.id === "output")?.status, "needs-input");
  const ready = createProductionPlan({
    intent: createProductionIntent(intent("custom")),
    format: "Vidéo verticale 9:16",
    channel: "TikTok",
  });
  assert.equal(ready.steps.find((step) => step.id === "output")?.status, "ready");
});

test("les sources planifiées explicites sont descriptives et ne deviennent pas des classifications média", () => {
  const planned = intent("assemble-multiple", {
    sources: { status: "specified", existingDetails: ["brut", "compilation"], aiDetails: ["trouvee-ailleurs"] },
  });
  const parsed = parseProductionIntent(createProductionIntent(planned));
  assert.deepEqual(parsed?.sources.existingDetails, ["brut", "compilation"]);
  assert.deepEqual(parsed?.sources.aiDetails, ["trouvee-ailleurs"]);
  assert.equal("media" in (parsed ?? {}), false);
});

test("les capacités du registre sont bornées au préflight et au blueprint sans montage automatique", () => {
  const plan = createProductionPlan({
    intent: createProductionIntent(intent("create-with-ai")),
    format: "Vidéo verticale 9:16",
    channel: "TikTok",
    registeredScriptIds: ["video.preflight", "video.vertical-baseline"],
  });
  assert.deepEqual(plan.availableScripts.map((script) => script.id), ["video.preflight", "video.vertical-baseline"]);
  assert.equal(plan.availableScripts.find((script) => script.id === "video.preflight")?.role, "diagnostic");
  assert.equal(plan.availableScripts.find((script) => script.id === "video.vertical-baseline")?.role, "plan-only");
  assert.ok(plan.steps.filter((step) => step.id !== "sources" && step.id !== "output" && step.id !== "capcut-final").every((step) => step.status === "manual"));
});

test("les capacités de plan affichées existent vraiment dans le registre agent du dépôt", () => {
  const registeredIds = new Set(listAgentScripts().map((script) => script.id));
  const plan = createProductionPlan({
    intent: createProductionIntent(intent("create-with-ai")),
    format: "Vidéo verticale 9:16",
    channel: "TikTok",
  });
  assert.ok(plan.availableScripts.every((script) => registeredIds.has(script.id)));
});

test("un format non vertical ne propose pas le template vertical", () => {
  const plan = createProductionPlan({
    intent: createProductionIntent(intent("adapt-story")),
    format: "Vidéo longue 16:9",
    channel: "YouTube",
    registeredScriptIds: ["video.preflight", "video.vertical-baseline"],
  });
  assert.deepEqual(plan.availableScripts.map((script) => script.id), ["video.preflight"]);
});

test("le traitement Autre exige une description; identifiants, opérations et durée invalides sont rejetés", () => {
  assert.equal(parseProductionIntent(intent("custom", { operations: [operation("other", "op-other")] })), null);
  assert.equal(parseProductionIntent(intent("custom", { objective: "impossible" })), null);
  assert.equal(parseProductionIntent(intent("custom", { sources: { status: "specified", existingDetails: [], aiDetails: [] } })), null);
  assert.equal(parseProductionIntent(intent("custom", { sources: { status: "unknown", existingDetails: ["brut"], aiDetails: [] } })), null);
  assert.equal(parseProductionIntent(intent("custom", { operations: [operation("teleportation")] })), null);
  assert.equal(parseProductionIntent(intent("custom", { operations: [operation("other", "op-other", "Action manuelle"), operation("other", "op-other-2", "Encore une action")] })), null);
  assert.equal(parseProductionIntent(intent("custom", { targetDurationSeconds: 0 })), null);
  assert.equal(parseProductionIntent(intent("custom", { targetDurationSeconds: 1.5 })), null);
  assert.equal(parseProductionIntent(intent("custom", { targetDurationSeconds: 86_401 })), null);
});

test("les projets v1 à v4 migrent en v5 sans intention et sans altérer les segments média", () => {
  const base = makeBlankProductionProject("legacy-intent", "Projet historique");
  const media = [{
    mediaId: "legacy-video",
    sourceRef: "C:\\media\\legacy.mp4",
    label: "legacy.mp4",
    kind: "video",
    surface: "capcut",
    lineage: null,
    classification: "classified",
    segments: [{ id: "source-a", kind: "source-existante", detail: "histoire", note: "story", addedAt: base.updatedAt }],
    treatments: [{ id: "operation-a", treatment: "narrative-adaptation", note: "preserved", addedAt: base.updatedAt }],
    addedAt: base.updatedAt,
    updatedAt: base.updatedAt,
  }];
  for (const schemaVersion of [1, 2, 3, 4]) {
    const migrated = parseContentProductionProject({ ...base, schemaVersion, media, productionIntent: createProductionIntent(intent("adapt-story")) });
    assert.equal(migrated?.schemaVersion, 5);
    assert.equal(migrated?.productionIntent, null);
    assert.deepEqual(migrated?.media, media);
  }
});

test("une intention invalide est neutralisée sans supprimer les médias du projet", () => {
  const base = makeBlankProductionProject("bad-intent", "Projet avec intention corrompue");
  const media = [{ mediaId: "safe", sourceRef: "safe", label: "safe", kind: "video", surface: "capcut", lineage: null, classification: "unclassified", segments: [], treatments: [], addedAt: base.updatedAt, updatedAt: base.updatedAt }];
  const parsed = parseContentProductionProject({ ...base, productionIntent: { version: 9, objective: "unknown" }, media });
  assert.equal(parsed?.productionIntent, null);
  assert.deepEqual(parsed?.media, media);
});

test("le contrat v5 est sérialisable et conserve l’intention lors du remplacement d’un lien", () => {
  const savedIntent = createProductionIntent(intent("adapt-story", {
    sources: { status: "unknown", existingDetails: [], aiDetails: [] },
    targetDurationSeconds: 45,
  }));
  const base = makeBlankProductionProject("replacement-intent", "Même titre exact");
  const project = { ...base, productionIntent: savedIntent, capcutDrafts: [{ draftId: "old", label: base.title, linkedAt: base.updatedAt, relation: "linked" }] };
  const replacement = { ...project, capcutDrafts: [{ draftId: "new", label: base.title, linkedAt: base.updatedAt, relation: "created" }] };
  const restored = parseContentProductionProject(JSON.parse(JSON.stringify(replacement)));
  assert.deepEqual(restored?.productionIntent, savedIntent);
  assert.equal(restored?.capcutDrafts[0]?.draftId, "new");
});

test("l’intention survit à une fusion hors ligne avec une modification éditoriale indépendante", () => {
  const base = makeBlankProductionProject("offline-intent", "Projet hors ligne");
  const savedIntent = createProductionIntent(intent("adapt-story", { targetDurationSeconds: 45 }));
  const local = { ...base, productionIntent: savedIntent };
  const remote = { ...base, publicationChannel: "YouTube Shorts" };
  const merged = mergeDocuments(base, local, remote);
  assert.deepEqual(merged.conflicts, []);
  const restored = parseContentProductionProject(merged.merged);
  assert.deepEqual(restored?.productionIntent, savedIntent);
  assert.equal(restored?.publicationChannel, "YouTube Shorts");
});

test("deux modifications concurrentes de l’intention produisent un conflit explicite", () => {
  const base = makeBlankProductionProject("intent-conflict", "Projet en conflit");
  const original = createProductionIntent(intent("adapt-story", { targetDurationSeconds: 40 }));
  const localIntent = { ...original, targetDurationSeconds: 45 };
  const remoteIntent = { ...original, targetDurationSeconds: 60 };
  const merged = mergeDocuments(
    { ...base, productionIntent: original },
    { ...base, productionIntent: localIntent },
    { ...base, productionIntent: remoteIntent },
  );
  assert.ok(merged.conflicts.some((conflict) => conflict.path === "productionIntent.targetDurationSeconds"));
  assert.equal(merged.merged.productionIntent.targetDurationSeconds, 45);
});
