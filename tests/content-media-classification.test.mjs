import test from "node:test";
import assert from "node:assert/strict";
import {
  capcutReportToMediaRecords,
  computeProjectClassification,
  deriveContentMedia,
  makeMediaOriginSegment,
  makeMediaTreatmentStep,
  mediaOriginSummary,
  mergeProjectMediaCatalog,
  mergeToolMediaCatalog,
  mergeCapcutMedia,
  parseContentMediaRecord,
  parseMediaList,
} from "../backend/domain/content-media.ts";
import {
  unionWorkflowRequirements,
  workflowRequirementsForTreatment,
  isAssemblyTreatment,
} from "../app/domain/production-workflow-rules.ts";
import {
  makeBlankProductionProject,
  parseContentProductionProject,
} from "../backend/domain/content-production.ts";

const now = "2026-09-20T12:00:00.000Z";

function iaSegment(detail = "creee-par-toi") {
  return makeMediaOriginSegment({ kind: "source-ia", detail }, now);
}
function existantSegment(detail = "brut") {
  return makeMediaOriginSegment({ kind: "source-existante", detail }, now);
}
function makeMedia(overrides = {}) {
  return {
    mediaId: "media-1",
    sourceRef: "C:\\capcut\\draft\\a.mp4",
    label: "a.mp4",
    kind: "video",
    surface: "capcut",
    lineage: null,
    classification: "unclassified",
    segments: [],
    treatments: [],
    addedAt: now,
    updatedAt: now,
    ...overrides,
  };
}

/* ------------------------------------------------------------------ */
/* Segments, résumé hybride et traitements ordonnés                    */
/* ------------------------------------------------------------------ */

test("un segment source-ia produit le résumé original, un segment existant le résumé reused", () => {
  assert.equal(mediaOriginSummary({ classification: "classified", segments: [iaSegment()] }), "original");
  assert.equal(mediaOriginSummary({ classification: "classified", segments: [existantSegment()] }), "reused");
});

test("une IA trouvée ailleurs est réutilisée, une IA créée par toi est originale", () => {
  const foundElsewhere = makeMedia({ classification: "classified", segments: [iaSegment("trouvee-ailleurs")] });
  const createdHere = makeMedia({ mediaId: "created", classification: "classified", segments: [iaSegment("creee-par-toi")] });
  assert.equal(mediaOriginSummary(foundElsewhere), "reused");
  assert.equal(mediaOriginSummary(createdHere), "original");
});

test("hybrid exige du contenu réutilisé et du contenu créé pour ce projet", () => {
  const hybrid = mediaOriginSummary({
    classification: "classified",
    segments: [iaSegment(), existantSegment()],
  });
  assert.equal(hybrid, "hybrid");
  // Plusieurs sources existantes restent réutilisées, quel que soit leur nombre.
  assert.equal(
    mediaOriginSummary({ classification: "classified", segments: [existantSegment(), existantSegment("histoire")] }),
    "reused",
  );
  // Une IA trouvée ailleurs est une source réutilisée, même avec plusieurs segments.
  assert.equal(
    mediaOriginSummary({ classification: "classified", segments: [iaSegment("trouvee-ailleurs"), existantSegment()] }),
    "reused",
  );
  // IA trouvée ailleurs + création pour ce projet est bien hybride.
  assert.equal(
    mediaOriginSummary({ classification: "classified", segments: [iaSegment("trouvee-ailleurs"), iaSegment("creee-par-toi")] }),
    "hybrid",
  );
  assert.equal(
    mediaOriginSummary({ classification: "classified", segments: [iaSegment(), iaSegment("creee-par-toi")] }),
    "original",
  );
});

test("un média sans segment reste unclassified quel que soit son champ de classification", () => {
  assert.equal(mediaOriginSummary({ classification: "classified", segments: [] }), "unclassified");
  assert.equal(mediaOriginSummary({ classification: "unclassified", segments: [] }), "unclassified");
});

test("la classification d'un média est recalculée depuis ses segments à la relecture", () => {
  const parsed = parseContentMediaRecord(
    { ...makeMedia({ classification: "classified" }), segments: [existantSegment()] },
    now,
  );
  assert.equal(parsed?.classification, "classified");
  // Un objet déclaré « classified » mais vidé de ses segments repasse unclassified.
  const emptied = parseContentMediaRecord({ ...makeMedia({ classification: "classified" }), segments: [] }, now);
  assert.equal(emptied?.classification, "unclassified");
});

test("le parseur rejette les médias sans référence source stable et les segments inconnus", () => {
  assert.equal(parseContentMediaRecord({ ...makeMedia(), mediaId: "" }, now), null);
  assert.equal(parseContentMediaRecord({ ...makeMedia(), sourceRef: "   " }, now), null);
  const parsed = parseContentMediaRecord(
    { ...makeMedia(), segments: [existantSegment(), { kind: "source-mystere", detail: "brut" }] },
    now,
  );
  // Le segment invalide est abandonné, le média garde le segment valide.
  assert.equal(parsed?.segments.length, 1);
  assert.equal(parsed?.classification, "classified");
});

test("le pipeline de traitements conserve l'ordre déclaré et déduplique les identifiants", () => {
  const parsed = parseContentMediaRecord(
    {
      ...makeMedia(),
      segments: [existantSegment()],
      treatments: [
        { id: "t-montage", treatment: "montage-improvement", note: "", addedAt: now },
        { id: "t-boucle", treatment: "satisfying-loop", note: "", addedAt: now },
        { id: "t-montage", treatment: "immersive-text", note: "", addedAt: now },
        { id: "t-inconnu", treatment: "teleportation", note: "", addedAt: now },
      ],
    },
    now,
  );
  assert.deepEqual(parsed?.treatments.map((step) => step.treatment), ["montage-improvement", "satisfying-loop"]);
});

test("makeMediaTreatmentStep et makeMediaOriginSegment produisent des identifiants uniques", () => {
  const a = makeMediaTreatmentStep("montage-improvement", "note", now);
  const b = makeMediaTreatmentStep("montage-improvement", "note", now);
  assert.notEqual(a.id, b.id);
  assert.equal(a.treatment, "montage-improvement");
  const segA = iaSegment();
  const segB = iaSegment();
  assert.notEqual(segA.id, segB.id);
});

/* ------------------------------------------------------------------ */
/* Héritage des médias dérivés                                         */
/* ------------------------------------------------------------------ */

test("un média dérivé hérite de l'origine du parent et ajoute le traitement générateur", () => {
  const parent = makeMedia({
    classification: "classified",
    segments: [existantSegment("reposte")],
    treatments: [makeMediaTreatmentStep("montage-improvement", "", now)],
  });
  const derived = deriveContentMedia(
    parent,
    { mediaId: "media-derived", sourceRef: "C:\\out\\derived.mp4", label: "derived", surface: "tool", treatment: "satisfying-loop" },
    now,
  );
  // Héritage de l'origine (mêmes segments qu'objet distinct).
  assert.equal(derived.segments.length, 1);
  assert.deepEqual(derived.segments[0], parent.segments[0]);
  assert.notEqual(derived.segments, parent.segments);
  assert.equal(derived.classification, "classified");
  // Pipeline parent + traitement ayant produit le dérivé, dans l'ordre.
  assert.deepEqual(derived.treatments.map((step) => step.treatment), ["montage-improvement", "satisfying-loop"]);
  // Lignée technique vers le parent.
  assert.equal(derived.lineage?.parentMediaId, parent.mediaId);
  assert.equal(derived.lineage?.parentSourceRef, parent.sourceRef);
  assert.equal(derived.lineage?.treatment, "satisfying-loop");
});

test("un dérivé d'un média non classé reste non classé", () => {
  const parent = makeMedia({ classification: "unclassified", segments: [], treatments: [] });
  const derived = deriveContentMedia(
    parent,
    { mediaId: "m", sourceRef: "s", label: "l", surface: "tool", treatment: "template-reusable" },
    now,
  );
  assert.equal(derived.classification, "unclassified");
  assert.equal(derived.segments.length, 0);
  // Le traitement générateur est malgré tout enregistré.
  assert.deepEqual(derived.treatments.map((step) => step.treatment), ["template-reusable"]);
});

/* ------------------------------------------------------------------ */
/* Résumé de projet calculé                                            */
/* ------------------------------------------------------------------ */

test("le résumé de projet est vide et unclassified sans média", () => {
  const summary = computeProjectClassification([]);
  assert.equal(summary.classification, "unclassified");
  assert.equal(summary.mediaCount, 0);
  assert.equal(summary.classifiedCount, 0);
});

test("le résumé de projet mélange contenu créé ici et réutilisé pour devenir hybrid", () => {
  const original = makeMedia({ mediaId: "o", sourceRef: "o-ref", classification: "classified", segments: [iaSegment()] });
  const reused = makeMedia({ mediaId: "r", sourceRef: "r-ref", classification: "classified", segments: [existantSegment()] });
  const summary = computeProjectClassification([original, reused]);
  assert.equal(summary.classification, "hybrid");
  assert.equal(summary.originalCount, 1);
  assert.equal(summary.reusedCount, 1);
  assert.equal(summary.mediaCount, 2);
});

test("un projet entièrement original ou entièrement réutilisé conserve ce résumé", () => {
  const originals = [
    makeMedia({ mediaId: "o1", sourceRef: "o1", classification: "classified", segments: [iaSegment()] }),
    makeMedia({ mediaId: "o2", sourceRef: "o2", classification: "classified", segments: [iaSegment("creee-par-toi")] }),
  ];
  assert.equal(computeProjectClassification(originals).classification, "original");
  const reused = [makeMedia({ mediaId: "r1", sourceRef: "r1", classification: "classified", segments: [existantSegment("histoire")] })];
  assert.equal(computeProjectClassification(reused).classification, "reused");
});

test("les médias non classés sont comptés à part et n'empêchent pas un résumé calculé", () => {
  const classified = makeMedia({ mediaId: "c", sourceRef: "c", classification: "classified", segments: [iaSegment()] });
  const pending = makeMedia({ mediaId: "p", sourceRef: "p" });
  const summary = computeProjectClassification([classified, pending]);
  assert.equal(summary.classification, "original");
  assert.equal(summary.classifiedCount, 1);
  assert.equal(summary.unclassifiedCount, 1);
  assert.equal(summary.mediaCount, 2);
});

test("la liste de médias est dédupliquée par mediaId", () => {
  const dup = parseMediaList([makeMedia({ mediaId: "x", sourceRef: "x" }), makeMedia({ mediaId: "x", sourceRef: "other" })], now);
  assert.equal(dup.length, 1);
});

test("un média IA trouvé ailleurs contribue au résumé réutilisé du projet", () => {
  const found = makeMedia({ mediaId: "found-ai", sourceRef: "found-ai", classification: "classified", segments: [iaSegment("trouvee-ailleurs")] });
  assert.equal(computeProjectClassification([found]).classification, "reused");
});

test("le catalogue ajoute les assets et médias du workflow sans perdre une classification existante", () => {
  const existing = makeMedia({ mediaId: "asset:asset-1", classification: "classified", segments: [existantSegment("reposte")] });
  const catalog = mergeProjectMediaCatalog(
    [existing],
    [{ id: "asset-1", fileName: "source.png", sceneId: "scene-1", generator: "test", promptType: "image", referenceAssetId: "", prompt: "", version: "v1", status: "à vérifier", src: "" }],
    [{ id: "clip-1", kind: "clip", attemptId: null, fileName: "clip.mp4", mimeType: "video/mp4", size: 1, sha256: "hash", width: 100, height: 100, durationMs: 1000, createdAt: now }],
    now,
  );
  assert.equal(catalog.length, 2);
  assert.equal(catalog.find((media) => media.mediaId === "asset:asset-1")?.classification, "classified");
  assert.equal(catalog.find((media) => media.mediaId === "workflow:clip-1")?.kind, "video");
});

test("le catalogue ajoute les médias des outils du projet et retire les références d'outil disparues", () => {
  const existing = makeMedia({ mediaId: "tool:asset-1", surface: "tool", classification: "classified", segments: [iaSegment()] });
  const catalog = mergeToolMediaCatalog(
    [existing, makeMedia({ mediaId: "tool:gone", surface: "tool" })],
    [{ assetId: "asset-1", projectId: "project-1", name: "capture.mp4", kind: "video", fingerprint: "hash", metadata: {}, storageRef: "C:\\work\\capture.mp4", derivedAssetIds: [], createdAt: now, updatedAt: now }],
    "project-1",
    now,
  );
  assert.equal(catalog.length, 1);
  assert.equal(catalog[0].mediaId, "tool:asset-1");
  assert.equal(catalog[0].kind, "video");
  assert.equal(catalog[0].classification, "classified");

  const withArtifact = mergeToolMediaCatalog(
    catalog,
    undefined,
    "project-1",
    now,
    [{ artifactId: "artifact-1", projectId: "project-1", toolId: "motion", name: "rendu.mp4", kind: "video", mimeType: "video/mp4", data: {}, metadata: {}, createdAt: now, updatedAt: now }],
  );
  assert.equal(withArtifact.find((media) => media.mediaId === "tool-artifact:artifact-1")?.kind, "video");
});

/* ------------------------------------------------------------------ */
/* Règles de workflow adaptatives                                      */
/* ------------------------------------------------------------------ */

test("les traitements d'assemblage priviligient CapCut et masquent la génération", () => {
  for (const treatment of ["montage-improvement", "compilation", "mashup", "template-reusable", "satisfying-loop", "before-after"]) {
    assert.equal(isAssemblyTreatment(treatment), true, `${treatment} doit être un assemblage`);
    const rule = workflowRequirementsForTreatment(treatment);
    assert.equal(rule.stages.capcut, true);
    assert.equal(rule.stages.quality, true);
    assert.equal(rule.stages.publication, true);
    assert.equal(rule.stages.prompts, false);
    assert.equal(rule.stages.images, false);
    assert.equal(rule.stages.animation, false);
    assert.equal(rule.stages.script, false);
    assert.equal(rule.voice, "hidden");
  }
});

test("derivative-generation active prompts, images et animation", () => {
  const rule = workflowRequirementsForTreatment("derivative-generation");
  assert.equal(rule.stages.prompts, true);
  assert.equal(rule.stages.images, true);
  assert.equal(rule.stages.animation, true);
  assert.equal(rule.stages.capcut, true);
  assert.equal(rule.stages.publication, true);
  assert.equal(rule.voice, "optional");
});

test("les traitements narratifs activent le script avec voix optionnelle", () => {
  for (const treatment of ["reuse-adaptation", "narrative-adaptation", "reaction", "listicle", "quote-cards"]) {
    const rule = workflowRequirementsForTreatment(treatment);
    assert.equal(rule.stages.script, true, `${treatment} doit exiger le script`);
    assert.equal(rule.stages.voice, true);
    assert.equal(rule.voice, "optional");
    assert.equal(rule.stages.prompts, false);
  }
});

test("la voix est requise pour voiceover-addition et ai-voicing", () => {
  for (const treatment of ["voiceover-addition", "ai-voicing"]) {
    const rule = workflowRequirementsForTreatment(treatment);
    assert.equal(rule.voice, "required", `${treatment} doit exiger la voix`);
    assert.equal(rule.stages.voice, true);
    assert.equal(rule.stages.script, true);
    assert.equal(rule.stages.capcut, true);
  }
});

test("le traitement other conserve le workflow conservateur complet", () => {
  const rule = workflowRequirementsForTreatment("other");
  assert.equal(Object.values(rule.stages).every(Boolean), true);
  assert.equal(rule.voice, "optional");
});

test("les médias non classés conservent le workflow conservateur complet", () => {
  const conservative = unionWorkflowRequirements(["montage-improvement"], false);
  assert.equal(Object.values(conservative.stages).every(Boolean), true);
  // Aucun traitement déclaré mais projet classé => conservateur par prudence.
  const empty = unionWorkflowRequirements([], true);
  assert.equal(Object.values(empty.stages).every(Boolean), true);
});

test("un seul média non classé conserve le workflow conservateur du projet", () => {
  const conservative = unionWorkflowRequirements(["montage-improvement"], false);
  assert.equal(Object.values(conservative.stages).every(Boolean), true);
  assert.equal(conservative.voice, "optional");
});

test("le workflow global est l'union des besoins de tous les médias", () => {
  const union = unionWorkflowRequirements(["montage-improvement", "ai-voicing"], true);
  // ai-voicing impose script + voix requise ; montage ajoute CapCut/qualité/publication.
  assert.equal(union.stages.script, true);
  assert.equal(union.stages.voice, true);
  assert.equal(union.voice, "required");
  assert.equal(union.stages.capcut, true);
  assert.equal(union.stages.publication, true);
  // Aucun des deux traitements n'active la génération : elle reste masquée.
  assert.equal(union.stages.prompts, false);
  assert.equal(union.stages.images, false);
  assert.equal(union.stages.animation, false);
});

test("l'union combinant génération et assemblage active la génération sans forcer la voix", () => {
  const union = unionWorkflowRequirements(["derivative-generation", "narrative-adaptation"], true);
  assert.equal(union.stages.prompts, true);
  assert.equal(union.stages.animation, true);
  assert.equal(union.stages.script, true);
  assert.equal(union.stages.capcut, true);
  assert.equal(union.voice, "optional");
});

/* ------------------------------------------------------------------ */
/* Médias CapCut visibles : conversion et fusion                       */
/* ------------------------------------------------------------------ */

test("capcutReportToMediaRecords convertit les vidéos visibles en médias classifiables", () => {
  const records = capcutReportToMediaRecords(
    {
      media: [
        { mediaId: "m1", path: "C:\\capcut\\v1.mp4", name: "Plan 1" },
        { mediaId: "m2", path: "C:\\capcut\\v2.mp4", fileName: "Plan2" },
        { mediaId: "m1", path: "C:\\capcut\\dup.mp4", name: "doublon" },
        { mediaId: "", path: "C:\\capcut\\vident.mp4" },
      ],
    },
    now,
  );
  assert.equal(records.length, 2);
  assert.equal(records[0].surface, "capcut");
  assert.equal(records[0].kind, "video");
  assert.equal(records[0].classification, "unclassified");
  assert.equal(records[0].label, "Plan 1");
  assert.equal(records[1].label, "Plan2");
  assert.equal(records[0].sourceRef, "C:\\capcut\\v1.mp4");
});

test("mergeCapcutMedia ajoute les nouveaux médias, conserve les classifications et retire les disparus", () => {
  const existingUnclassified = makeMedia({ mediaId: "m1", sourceRef: "C:\\capcut\\v1.mp4", surface: "capcut" });
  const classifiedM1 = { ...existingUnclassified, classification: "classified", segments: [existantSegment("reposte")] };
  const projectAsset = makeMedia({ mediaId: "asset-1", sourceRef: "asset", surface: "asset", classification: "classified", segments: [iaSegment()] });
  const stale = makeMedia({ mediaId: "gone", sourceRef: "gone", surface: "capcut" });

  const visible = capcutReportToMediaRecords(
    { media: [{ mediaId: "m1", path: "C:\\capcut\\v1.mp4", name: "Plan 1" }, { mediaId: "m2", path: "C:\\capcut\\v2.mp4", name: "Plan 2" }] },
    now,
  );
  const merged = mergeCapcutMedia([classifiedM1, projectAsset, stale], visible);
  const byId = new Map(merged.map((media) => [media.mediaId, media]));
  // m1 : conservé avec sa classification éditée (segments préservés).
  assert.equal(byId.get("m1")?.classification, "classified");
  assert.equal(byId.get("m1")?.segments.length, 1);
  // m2 : nouveau média CapCut ajouté, non classé.
  assert.equal(byId.has("m2"), true);
  assert.equal(byId.get("m2")?.classification, "unclassified");
  // asset-1 : média hors CapCut intact, même absent de la timeline visible.
  assert.equal(byId.has("asset-1"), true);
  // gone : média CapCut disparu de la timeline visible retiré.
  assert.equal(byId.has("gone"), false);
});

/* ------------------------------------------------------------------ */
/* Restauration v3 et contrat projet v5                                 */
/* ------------------------------------------------------------------ */

test("le document v5 expose un résumé calculé et ne conserve pas d'origine globale", () => {
  const project = makeBlankProductionProject("v4", "Projet v4");
  project.media = [makeMedia({ mediaId: "m1", sourceRef: "m1", classification: "classified", segments: [iaSegment(), existantSegment()] })];
  const parsed = parseContentProductionProject(project);
  assert.equal(parsed?.schemaVersion, 5);
  assert.equal(parsed?.classificationSummary.classification, "hybrid");
  assert.equal("contentOrigin" in (parsed ?? {}), false);
});
