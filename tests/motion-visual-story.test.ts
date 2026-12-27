import test from "node:test";
import assert from "node:assert/strict";
import {
  createTemplateVideoDraft,
  expectedImageCount,
  MOTION_TEMPLATE_CATALOG,
  TEMPLATE_EFFECTS,
  TEMPLATE_MOTIONS,
  TEMPLATE_TRANSITIONS,
  normalizeTemplateVideoDraft,
  resizeTemplateDraft,
  runTemplatePreflight,
  switchTemplateDraft,
  switchTemplateImageMode,
  templateVideoManifest,
  TEMPLATE_AUTOMATION_MODES,
} from "../backend/domain/motion-template-catalog.ts";

test("le catalogue fournit 123 recettes visuellement et temporellement distinctes", () => {
  assert.equal(MOTION_TEMPLATE_CATALOG.length, 123);
  assert.equal(new Set(MOTION_TEMPLATE_CATALOG.map((template) => template.id)).size, 123);
  assert.equal(new Set(MOTION_TEMPLATE_CATALOG.map((template) => `${template.motion}/${template.transition}/${template.effect}`)).size, 123);
  assert.equal(new Set(MOTION_TEMPLATE_CATALOG.map((template) => template.motionProfile.id)).size, 123);
  assert.equal(new Set(MOTION_TEMPLATE_CATALOG.map((template) => template.motionProfile.label)).size, 123);
  assert.equal(new Set(MOTION_TEMPLATE_CATALOG.map((template) => template.motionProfile.phase)).size, 123);
  assert.equal(MOTION_TEMPLATE_CATALOG.filter((template) => template.tags.includes("images manuelles")).length, 123);
  assert.equal(new Set(MOTION_TEMPLATE_CATALOG.map((template) => template.motion)).size, TEMPLATE_MOTIONS.length);
  assert.equal(new Set(MOTION_TEMPLATE_CATALOG.map((template) => template.transition)).size, TEMPLATE_TRANSITIONS.length);
  assert.equal(new Set(MOTION_TEMPLATE_CATALOG.map((template) => template.effect)).size, TEMPLATE_EFFECTS.length);
  assert.equal(MOTION_TEMPLATE_CATALOG.every((template) => template.tags.includes(template.motion) && template.tags.includes(template.transition) && template.tags.includes(template.effect)), true);
  assert.equal(MOTION_TEMPLATE_CATALOG.every((template) => template.tags.includes(template.motionProfile.id)), true);
});

test("le template explainer modulaire expose la chaîne complète et attend des images fournies", () => {
  const template = MOTION_TEMPLATE_CATALOG.find((item) => item.id === "explainer-vertical-modular");
  assert.ok(template);
  assert.equal(template?.categoryId, "multi-tool-pipeline");
  assert.equal(template?.categoryName, "Chaîne multi-outils");
  assert.equal(template?.defaultImageMode, "provided-images");
  assert.equal(template?.pipeline?.stages.length, 14);
  assert.deepEqual(template?.pipeline?.stages.map((stage) => stage.label), [
    "GIMP", "Krita", "Inkscape", "ImageMagick", "Blender", "Manim", "Motion Canvas",
    "Whisper.cpp", "Audacity", "FFsubsync", "Subtitle Edit", "HyperFrames", "FFmpeg", "FFprobe",
  ]);
  const draft = createTemplateVideoDraft("explainer-vertical-modular", 60);
  assert.equal(draft.imageMode, "provided-images");
  assert.equal(draft.slots.length, 1);
  assert.equal(switchTemplateDraft(createTemplateVideoDraft(undefined, 30), "explainer-vertical-modular").imageMode, "provided-images");
  const manifest = templateVideoManifest(draft) as Record<string, unknown>;
  assert.equal((manifest.pipeline as { id: string }).id, "vertical-explainer-chain");
  assert.doesNotThrow(() => JSON.stringify(manifest));
});

test("le template audio est classé par sa chaîne d’outils et accepte les deux formats", () => {
  const template = MOTION_TEMPLATE_CATALOG.find((item) => item.id === "audio-centered-cards");
  assert.ok(template);
  assert.equal(template?.categoryId, "audio-card-pipeline");
  assert.equal(template?.categoryName, "Audio & cartes animées");
  assert.equal(template?.pipeline?.id, "audio-centered-card-chain");
  assert.deepEqual(template?.pipeline?.stages.map((stage) => stage.label), ["Audacity", "Whisper.cpp", "ImageMagick", "HyperFrames", "FFmpeg", "FFprobe"]);
  const draft = createTemplateVideoDraft("audio-centered-cards", 10);
  assert.equal(draft.format, "9:16");
  assert.equal(draft.backgroundMode, "image-series");
  assert.match(runTemplatePreflight(draft).blockers.join(" "), /audio/i);
  const videoOnly = { ...draft, format: "16:9" as const, backgroundMode: "video" as const, backgroundVideoAssetId: "media-background-video", backgroundVideoDurationSeconds: 5, voiceAssetId: "media-audio", slots: [{ ...draft.slots[0], mediaId: "", caption: "Une carte audio" }] };
  assert.equal(runTemplatePreflight(videoOnly).ready, true);
  const landscape = normalizeTemplateVideoDraft({ ...draft, format: "16:9", backgroundMode: "video", backgroundVideoAssetId: "media-background-video" });
  assert.equal(landscape.format, "16:9");
  assert.equal(landscape.backgroundMode, "video");
  const manifest = templateVideoManifest(landscape) as Record<string, unknown>;
  assert.equal(manifest.format, "16:9");
  assert.deepEqual(manifest.dimensions, { width: 1920, height: 1080 });
});

test("le preflight mesure les sources selon le format paysage sélectionné", () => {
  const draft = createTemplateVideoDraft("audio-centered-cards", 5, "provided-images");
  const landscape = {
    ...draft,
    format: "16:9" as const,
    voiceAssetId: "media-audio",
    slots: [{ ...draft.slots[0], mediaId: "media-landscape", caption: "Texte paysage", width: 1280, height: 720 }],
  };
  const ready = runTemplatePreflight(landscape);
  assert.equal(ready.checks.find((check) => check.label === "Qualité source")?.ok, true);
  assert.equal(ready.checks.find((check) => check.label === "Recadrage 16:9")?.ok, true);
  const portraitSource = { ...landscape, slots: [{ ...landscape.slots[0], width: 720, height: 1280, aspectRatio: 720 / 1280 }] };
  const warning = runTemplatePreflight(portraitSource);
  assert.equal(warning.checks.find((check) => check.label === "Recadrage 16:9")?.ok, false);
  assert.match(warning.warnings.join(" "), /recadrées pour le format 16:9/);
});

test("les effets automatisés exposent une recette batchable et sérialisable", () => {
  const automated = MOTION_TEMPLATE_CATALOG.filter((template) => template.categoryId === "automation-effects");
  assert.equal(automated.length, 12);
  assert.equal(automated.every((template) => template.automation.mode !== "standard-story"), true);
  assert.equal(automated.every((template) => TEMPLATE_AUTOMATION_MODES.includes(template.automation.mode)), true);
  assert.equal(automated.every((template) => template.automation.inputs.length > 0 && template.automation.outputs.length > 0), true);
  assert.equal(new Set(automated.map((template) => template.automation.mode)).size, automated.length);
  const draft = createTemplateVideoDraft("automation-smart-trajectory", 5, "provided-images");
  const manifest = templateVideoManifest({ ...draft, automationText: "Le parcours réel", automationAnchor: "objet central", automationVariant: 2 });
  assert.equal((manifest as Record<string, unknown>).automationText, "Le parcours réel");
  assert.equal(((manifest as Record<string, unknown>).automation as { mode: string }).mode, "trajectory-map");
  assert.doesNotThrow(() => JSON.stringify(manifest));
});

test("la durée libre calcule exactement deux images par seconde", () => {
  assert.equal(expectedImageCount(5), 10);
  assert.equal(expectedImageCount(60), 120);
  assert.equal(createTemplateVideoDraft(undefined, 60).slots.length, 120);
});

test("le preflight bloque un montage incomplet et accepte un montage rempli", () => {
  const draft = createTemplateVideoDraft(undefined, 5);
  const blocked = runTemplatePreflight(draft);
  assert.equal(blocked.ready, false);
  assert.match(blocked.blockers[0] || "", /10 image/);
  assert.match(blocked.checks.find((check) => check.label === "Durée finale")?.detail || "", /frames vidéo/);
  const filled = { ...draft, slots: draft.slots.map((slot, index) => ({ ...slot, mediaId: `media-${index}`, width: 1080, height: 1920, aspectRatio: 9 / 16 })) };
  const ready = runTemplatePreflight(filled);
  assert.equal(ready.ready, true);
  assert.equal(ready.imageCount, 10);
  const unknownDimensions = { ...draft, slots: draft.slots.map((slot) => ({ ...slot, mediaId: "media-unknown" })) };
  const unknownQuality = runTemplatePreflight(unknownDimensions);
  assert.equal(unknownQuality.checks.find((check) => check.label === "Qualité source")?.ok, false);
  assert.match(unknownQuality.warnings.join(" "), /dimensions non vérifiées/);
});

test("le mode images fournies accepte une seule image et répartit la durée", () => {
  const draft = createTemplateVideoDraft(undefined, 30, "provided-images");
  const empty = runTemplatePreflight(draft);
  assert.equal(empty.ready, false);
  assert.match(empty.blockers[0] || "", /au moins une image/i);
  const oneImage = {
    ...draft,
    slots: [{ ...draft.slots[0], mediaId: "media-one", width: 1080, height: 1920, aspectRatio: 9 / 16 }],
  };
  const ready = runTemplatePreflight(oneImage);
  assert.equal(ready.ready, true);
  assert.equal(ready.imageCount, 1);
  assert.equal(ready.expectedImageCount, 1);
  assert.match(ready.checks.find((check) => check.label === "Images manuelles")?.detail || "", /durée répartie/);
  const manifest = templateVideoManifest(oneImage);
  assert.equal((manifest as Record<string, unknown>).imageMode, "provided-images");
  assert.equal((manifest as Record<string, unknown>).expectedImageCount, 1);
});

test("le changement de mode garde les images mais ne change pas le mode fixe existant", () => {
  const fixed = createTemplateVideoDraft(undefined, 30);
  fixed.slots[0] = { ...fixed.slots[0], mediaId: "media-one", width: 1080, height: 1920 };
  const provided = switchTemplateImageMode(fixed, "provided-images");
  assert.equal(provided.imageMode, "provided-images");
  assert.equal(provided.slots.length, 1);
  assert.equal(provided.slots[0].mediaId, "media-one");
  const restored = switchTemplateImageMode(provided, "fixed-cadence");
  assert.equal(restored.imageMode, "fixed-cadence");
  assert.equal(restored.slots.length, 60);
  assert.equal(restored.slots[0].mediaId, "media-one");
});

test("la normalisation conserve uniquement les métadonnées d'images et retire les prompts", () => {
  const normalized = normalizeTemplateVideoDraft({ version: 1, durationSeconds: 5, prompt: "ne doit pas être conservé", slots: [{ mediaId: "media-1", width: 1080, height: 1920 }] });
  assert.equal(normalized.slots.length, 10);
  assert.equal((normalized as unknown as Record<string, unknown>).prompt, undefined);
  const manifest = templateVideoManifest(normalized);
  assert.equal((manifest as Record<string, unknown>).prompt, undefined);
  assert.doesNotThrow(() => JSON.stringify(manifest));
});

test("le redimensionnement garde les médias déjà importés", () => {
  const draft = createTemplateVideoDraft(undefined, 5);
  draft.slots[0] = { ...draft.slots[0], mediaId: "media-keep", mediaName: "hero.jpg", width: 1080, height: 1920 };
  const resized = resizeTemplateDraft(draft, 60);
  assert.equal(resized.slots.length, 120);
  assert.equal(resized.slots[0].mediaId, "media-keep");
  assert.equal(resized.slots[0].mediaName, "hero.jpg");
});

test("le changement de template garde les médias et recalcule les rôles", () => {
  const draft = createTemplateVideoDraft(undefined, 5);
  draft.slots[0] = {
    ...draft.slots[0],
    mediaId: "media-keep",
    mediaName: "hero.jpg",
    width: 1080,
    height: 1920,
    aspectRatio: 9 / 16,
  };
  const switched = switchTemplateDraft(draft, "product-ugc-full-bleed");
  assert.equal(switched.templateId, "product-ugc-full-bleed");
  assert.equal(switched.slots[0].mediaId, "media-keep");
  assert.equal(switched.slots[0].mediaName, "hero.jpg");
  assert.equal(switched.slots[0].role, "accroche");
});
