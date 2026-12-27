import test from "node:test";
import assert from "node:assert/strict";
import {
  blankVideoComparisonProject,
  comparisonTemplateLabel,
  comparisonTemplateSequenceLabel,
  comparisonTemplates,
  comparisonTimelineForSources,
  comparisonTimelineForTemplate,
  canonicalizeTikTokUrl,
  comparisonToCapCutMarkdown,
  defaultVideoComparisonProject,
  DEFAULT_COMPARISON_TEMPLATE_ID,
  detectComparisonTemplate,
  parseVideoComparisonProject,
  sourceKey,
} from "../backend/domain/video-comparison.ts";

test("le comparateur conserve les deux identifiants TikTok fournis", () => {
  const comparison = defaultVideoComparisonProject();
  assert.equal(comparison.sourceA.videoId, "7661333130875342102");
  assert.equal(comparison.sourceB.videoId, "7669927547811024141");
  assert.equal(comparison.sourceA.placement, "top");
  assert.equal(comparison.sourceB.placement, "bottom");
});

test("la timeline par défaut utilise le modèle plein écran puis comparaison", () => {
  const comparison = defaultVideoComparisonProject();
  assert.equal(comparison.comparisonTemplateId, DEFAULT_COMPARISON_TEMPLATE_ID);
  assert.equal(comparison.targetDurationSeconds, 61);
  assert.deepEqual(comparison.timeline.map((item) => [item.startSeconds, item.endSeconds, item.layout]), [
    [0, 5, "text-only"],
    [5, 8, "source-a-full"],
    [8, 11, "source-b-full"],
    [11, 14, "split"],
    [14, 17, "source-a-full"],
    [17, 20, "source-b-full"],
    [20, 23, "split"],
    [23, 26, "source-a-full"],
    [26, 29, "source-b-full"],
    [29, 32, "split"],
    [32, 35, "source-a-full"],
    [35, 38, "source-b-full"],
    [38, 41, "split"],
    [41, 44, "source-a-full"],
    [44, 47, "source-b-full"],
    [47, 50, "split"],
    [50, 53, "source-a-full"],
    [53, 61, "text-only"],
  ]);
  assert.deepEqual(comparison.timeline.slice(1, -1).map((item) => [item.sourceAStartSeconds, item.sourceBStartSeconds]), [
    [0, 0], [3, 0], [3, 3], [6, 6], [9, 6], [9, 9], [12, 12], [15, 12],
    [15, 15], [18, 18], [21, 18], [21, 21], [24, 24], [27, 24], [27, 27], [30, 30],
  ]);
});

test("la timeline alimente chaque source seulement lorsqu’elle est visible et ajoute le reste sans saut", () => {
  const timeline = comparisonTimelineForSources(DEFAULT_COMPARISON_TEMPLATE_ID, 60.07, 65.17);
  assert.equal(timeline[0].endSeconds, 5);
  assert.equal(timeline.at(-1)?.startSeconds, 100.24);
  assert.equal(timeline.at(-1)?.endSeconds, 108.24);
  assert.equal(timeline.filter((segment) => segment.layout !== "text-only").length, 33);

  let cursor = 0;
  for (const segment of timeline) {
    assert.equal(segment.startSeconds, cursor);
    cursor = segment.endSeconds;
  }
  assert.equal(cursor, 108.24);

  const videoTimeline = timeline.slice(1, -1);
  assert.deepEqual(videoTimeline.slice(0, 6).map((segment) => [segment.layout, segment.sourceAStartSeconds, segment.sourceBStartSeconds]), [
    ["source-a-full", 0, 0], ["source-b-full", 3, 0], ["split", 3, 3],
    ["source-a-full", 6, 6], ["source-b-full", 9, 6], ["split", 9, 9],
  ]);
  assert.equal(videoTimeline.at(-3)?.layout, "source-a-full");
  assert.equal(videoTimeline.at(-3)?.sourceAStartSeconds, 60);
  assert.equal(videoTimeline.at(-3)?.endSeconds, 95.07);
  assert.equal(videoTimeline.at(-2)?.layout, "source-b-full");
  assert.equal(videoTimeline.at(-2)?.sourceBStartSeconds, 60);
  assert.equal(videoTimeline.at(-1)?.layout, "source-b-full");
  assert.equal(videoTimeline.at(-1)?.sourceBStartSeconds, 63);
});

test("la timeline alignée retombe sur le modèle fixe tant qu’une durée manque", () => {
  const timeline = comparisonTimelineForSources(DEFAULT_COMPARISON_TEMPLATE_ID, null, 65.17);
  assert.equal(timeline.at(-1)?.endSeconds, 61);
  assert.equal(timeline.length, 18);
});

test("les modèles prédéfinis génèrent chacun une timeline CapCut complète", () => {
  for (const template of comparisonTemplates) {
    const timeline = comparisonTimelineForTemplate(template.id);
    assert.equal(timeline.length, 18);
    assert.equal(timeline[0].startSeconds, 0);
    assert.equal(timeline[0].endSeconds, 5);
    assert.equal(timeline.at(-1)?.startSeconds, 53);
    assert.equal(timeline.at(-1)?.endSeconds, 61);
    assert.deepEqual(timeline.slice(1, -1).map((segment) => segment.layout), Array.from({ length: 16 }, (_, index) => template.sequence[index % template.sequence.length]));
    let sourceACursor = 0;
    let sourceBCursor = 0;
    const expectedSourceCursors = timeline.slice(1, -1).map((segment) => {
      const expected = [sourceACursor, sourceBCursor];
      if (segment.layout === "split" || segment.layout === "source-a-overlay-on-b-full" || segment.layout === "source-a-full") sourceACursor += 3;
      if (segment.layout === "split" || segment.layout === "source-a-overlay-on-b-full" || segment.layout === "source-b-full") sourceBCursor += 3;
      return expected;
    });
    assert.deepEqual(timeline.slice(1, -1).map((segment) => [segment.sourceAStartSeconds, segment.sourceBStartSeconds]), expectedSourceCursors);
    assert.equal(detectComparisonTemplate(timeline), template.id);
    assert.ok(comparisonTemplateLabel(template.id).length > 0);
    assert.ok(comparisonTemplateSequenceLabel(template.id).length > 0);
  }
});

test("les URLs TikTok sont canoniques et servent de clé de recherche", () => {
  const normalized = canonicalizeTikTokUrl("https://www.tiktok.com/@joeconstructlog/video/7661333130875342102?lang=fr");
  assert.equal(normalized.url, "https://www.tiktok.com/@joeconstructlog/video/7661333130875342102");
  assert.equal(normalized.videoId, "7661333130875342102");
  const comparison = defaultVideoComparisonProject();
  assert.equal(sourceKey(comparison.sourceA), "https://www.tiktok.com/@joeconstructlog/video/7661333130875342102");
});

test("la fiche est sérialisable et produit un plan CapCut copiable", () => {
  const original = defaultVideoComparisonProject();
  const parsed = parseVideoComparisonProject(JSON.parse(JSON.stringify(original)));
  assert.ok(parsed);
  const markdown = comparisonToCapCutMarkdown(parsed, "Comparatif test");
  assert.equal("rightsStatus" in parsed.sourceA, false);
  assert.equal("rightsStatus" in parsed.audio, false);
  assert.doesNotMatch(markdown, /Droits|licence/i);
  assert.match(markdown, /A en haut/);
  assert.match(markdown, /Modèle de montage/);
  assert.match(markdown, /Séquence répétée/);
  assert.match(markdown, /Contrôles après création automatique/);
  assert.match(markdown, /7669927547811024141/);
});

test("la fiche conserve une intro motion réelle sans l’activer par défaut", () => {
  const original = defaultVideoComparisonProject();
  assert.equal(original.introMotion.enabled, false);
  const parsed = parseVideoComparisonProject({
    ...original,
    introMotion: { ...original.introMotion, enabled: true, fileName: "intro-motion.webm", localPath: "C:\\media\\intro-motion.webm", durationSeconds: 4.98, width: 720, height: 1280 },
  });
  assert.ok(parsed);
  assert.equal(parsed.introMotion.enabled, true);
  assert.match(comparisonToCapCutMarkdown(parsed, "Comparatif test"), /intro-motion\.webm/);
  assert.match(comparisonToCapCutMarkdown(parsed, "Comparatif test"), /intro motion réelle sur la piste basse/);
});

test("un nouveau comparatif ne réutilise pas accidentellement les sources précédentes", () => {
  const comparison = blankVideoComparisonProject();
  assert.equal(comparison.comparisonTemplateId, DEFAULT_COMPARISON_TEMPLATE_ID);
  assert.equal(comparison.sourceA.canonicalUrl, "");
  assert.equal(comparison.sourceB.canonicalUrl, "");
  assert.equal(comparison.sourceA.placement, "top");
  assert.equal(comparison.sourceB.placement, "bottom");
  assert.equal(comparison.timeline.length, defaultVideoComparisonProject().timeline.length);
});

test("les anciennes timelines de référence sont migrées sans toucher aux timelines personnalisées", () => {
  const legacy = defaultVideoComparisonProject();
  legacy.targetDurationSeconds = 40;
  legacy.planStatus = "monté dans CapCut";
  legacy.capcutProjectPath = "C:\\ancien-brouillon";
  legacy.capcutDraftId = "ancien-draft";
  legacy.capcutCreatedAt = "2026-09-02T00:00:00.000Z";
  legacy.timeline = [
    { id: "comparison-segment-01", startSeconds: 0, endSeconds: 5, layout: "split", caption: "Accroche · choisir avant la révélation", sourceAStartSeconds: 0, sourceBStartSeconds: 0, note: "" },
    { id: "comparison-segment-02", startSeconds: 5, endSeconds: 18, layout: "split", caption: "Comparer les gestes et les contraintes", sourceAStartSeconds: 8, sourceBStartSeconds: 8, note: "" },
    { id: "comparison-segment-03", startSeconds: 18, endSeconds: 25, layout: "source-a-full", caption: "Plan fort maison A", sourceAStartSeconds: 36, sourceBStartSeconds: 0, note: "" },
    { id: "comparison-segment-04", startSeconds: 25, endSeconds: 32, layout: "source-b-full", caption: "Plan fort maison B", sourceAStartSeconds: 0, sourceBStartSeconds: 51, note: "" },
    { id: "comparison-segment-05", startSeconds: 32, endSeconds: 40, layout: "split", caption: "Révélation des estimations", sourceAStartSeconds: 46, sourceBStartSeconds: 66, note: "" },
  ];
  const migrated = parseVideoComparisonProject(JSON.parse(JSON.stringify(legacy)));
  assert.ok(migrated);
  assert.equal(migrated.targetDurationSeconds, 61);
  assert.equal(migrated.timeline[0].layout, "text-only");
  assert.equal(migrated.planStatus, "brouillon");
  assert.equal(migrated.capcutProjectPath, "");
  assert.equal(migrated.capcutDraftId, "");
  assert.equal(migrated.capcutCreatedAt, "");

  legacy.timeline[0].caption = "Personnalisé";
  const preserved = parseVideoComparisonProject(JSON.parse(JSON.stringify(legacy)));
  assert.ok(preserved);
  assert.equal(preserved.targetDurationSeconds, 40);
  assert.equal(preserved.timeline[0].caption, "Personnalisé");

  const previous = defaultVideoComparisonProject();
  previous.targetDurationSeconds = 50.833333;
  previous.timeline = [
    { id: "comparison-segment-01", startSeconds: 0, endSeconds: 5, layout: "text-only", caption: "Accroche · choisir avant la révélation", sourceAStartSeconds: 0, sourceBStartSeconds: 0, note: "" },
    { id: "comparison-segment-02", startSeconds: 5, endSeconds: 10, layout: "split", caption: "Première comparaison", sourceAStartSeconds: 0, sourceBStartSeconds: 0, note: "" },
    { id: "comparison-segment-03", startSeconds: 10, endSeconds: 23, layout: "split", caption: "Comparer les gestes et les contraintes", sourceAStartSeconds: 8, sourceBStartSeconds: 8, note: "" },
    { id: "comparison-segment-04", startSeconds: 23, endSeconds: 30, layout: "source-a-full", caption: "Plan fort maison A", sourceAStartSeconds: 36, sourceBStartSeconds: 0, note: "" },
    { id: "comparison-segment-05", startSeconds: 30, endSeconds: 37, layout: "source-a-overlay-on-b-full", caption: "A incrustée sur B plein écran", sourceAStartSeconds: 46, sourceBStartSeconds: 51, note: "" },
    { id: "comparison-segment-06", startSeconds: 37, endSeconds: 38, layout: "source-a-full", caption: "Dernier détail maison A", sourceAStartSeconds: 53, sourceBStartSeconds: 0, note: "" },
    { id: "comparison-segment-07", startSeconds: 38, endSeconds: 46, layout: "source-b-full", caption: "Dernier détail maison B", sourceAStartSeconds: 0, sourceBStartSeconds: 66, note: "" },
    { id: "comparison-segment-08", startSeconds: 46, endSeconds: 50.833333, layout: "text-only", caption: "Révélation et appel à l’action", sourceAStartSeconds: 0, sourceBStartSeconds: 0, note: "" },
  ];
  const migratedPrevious = parseVideoComparisonProject(JSON.parse(JSON.stringify(previous)));
  assert.ok(migratedPrevious);
  assert.equal(migratedPrevious.targetDurationSeconds, 61);
  assert.deepEqual(migratedPrevious.timeline.slice(1, 5).map((item) => item.layout), ["source-a-full", "source-b-full", "split", "source-a-full"]);
});

test("les projets sans modèle sont détectés sans écraser un plan manuel", () => {
  const standard = defaultVideoComparisonProject();
  const withoutTemplate = JSON.parse(JSON.stringify(standard)) as Record<string, unknown>;
  delete withoutTemplate.comparisonTemplateId;
  const parsedStandard = parseVideoComparisonProject(withoutTemplate);
  assert.ok(parsedStandard);
  assert.equal(parsedStandard.comparisonTemplateId, DEFAULT_COMPARISON_TEMPLATE_ID);

  const manual = JSON.parse(JSON.stringify(standard)) as typeof standard;
  delete (manual as Partial<typeof manual>).comparisonTemplateId;
  manual.timeline[2].layout = "source-a-overlay-on-b-full";
  const parsedManual = parseVideoComparisonProject(manual);
  assert.ok(parsedManual);
  assert.equal(parsedManual.comparisonTemplateId, "custom");
  assert.equal(parsedManual.timeline[2].layout, "source-a-overlay-on-b-full");

  const relabeled = JSON.parse(JSON.stringify(standard)) as typeof standard;
  delete (relabeled as Partial<typeof relabeled>).comparisonTemplateId;
  relabeled.timeline[2].caption = "Plan choisi manuellement";
  const parsedRelabeled = parseVideoComparisonProject(relabeled);
  assert.ok(parsedRelabeled);
  assert.equal(parsedRelabeled.comparisonTemplateId, "custom");
  assert.equal(parsedRelabeled.timeline[2].caption, "Plan choisi manuellement");

  const explicitlyCustom = JSON.parse(JSON.stringify(standard)) as typeof standard;
  explicitlyCustom.comparisonTemplateId = "custom";
  const parsedExplicitlyCustom = parseVideoComparisonProject(explicitlyCustom);
  assert.ok(parsedExplicitlyCustom);
  assert.equal(parsedExplicitlyCustom.comparisonTemplateId, "custom");
});

test("le mode de couverture alignée conserve le modèle choisi malgré une timeline variable", () => {
  const original = defaultVideoComparisonProject();
  const aligned = {
    ...original,
    comparisonTemplateId: DEFAULT_COMPARISON_TEMPLATE_ID,
    timelineMode: "full-sources-aligned-v1" as const,
    timeline: comparisonTimelineForSources(DEFAULT_COMPARISON_TEMPLATE_ID, 12.4, 15.2),
    targetDurationSeconds: 23.2,
  };
  const parsed = parseVideoComparisonProject(JSON.parse(JSON.stringify(aligned)));
  assert.ok(parsed);
  assert.equal(parsed.comparisonTemplateId, DEFAULT_COMPARISON_TEMPLATE_ID);
  assert.equal(parsed.timelineMode, "full-sources-aligned-v1");
  assert.equal(parsed.targetDurationSeconds, 23.2);
});
