import test from "node:test";
import assert from "node:assert/strict";
import {
  canonicalizeTikTokUrl,
  comparisonToCapCutMarkdown,
  defaultVideoComparisonProject,
  parseVideoComparisonProject,
  sourceKey,
} from "../app/domain/video-comparison.ts";

test("le comparateur conserve les deux identifiants TikTok fournis", () => {
  const comparison = defaultVideoComparisonProject();
  assert.equal(comparison.sourceA.videoId, "7661333130875342102");
  assert.equal(comparison.sourceB.videoId, "7669927547811024141");
  assert.equal(comparison.sourceA.placement, "top");
  assert.equal(comparison.sourceB.placement, "bottom");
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
  assert.match(markdown, /A en haut/);
  assert.match(markdown, /Checklist manuelle/);
  assert.match(markdown, /7669927547811024141/);
});
