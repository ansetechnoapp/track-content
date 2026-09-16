import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

const root = new URL("../", import.meta.url);
const read = (file) => readFile(new URL(file, root), "utf8");

test("la chaîne de vectorisation produit un SVG groupé avec identifiants animables", async () => {
  const svg = await read("work/vectorization-test/optimized.svg");
  const expectedGroups = [
    "background",
    "character",
    "character-head-group",
    "character-body",
    "character-left-arm",
    "character-right-arm",
    "character-eyes",
    "character-mouth",
    "character-left-hand",
    "character-right-hand",
    "character-shoes",
    "prop",
    "prop-phone",
  ];
  for (const group of expectedGroups) {
    assert.ok(svg.includes(`id="${group}"`), `groupe manquant : ${group}`);
  }
  // ids de chemins préservés par SVGO (contrat GSAP)
  assert.match(svg, /id="character-body-1"/);
  assert.match(svg, /id="prop-phone-1"/);
  // rien ne doit renommer les ids en ids générés
  assert.doesNotMatch(svg, /id="a" |id="b" /);
});

test("la composition Remotion rend l'arbre SVG et anime par identifiants", async () => {
  const [composition, renderer, animation, index] = await Promise.all([
    read("remotion/VectorizationTestComposition.tsx"),
    read("remotion/VectorizationTestSvg.tsx"),
    read("remotion/vectorization-test-animation.ts"),
    read("remotion/vectorization-test-index.tsx"),
  ]);
  assert.match(composition, /renderSvgTree\(SVG_TREE, transforms\)/);
  assert.match(composition, /viewBox="0 0 1080 1920"/);
  assert.match(renderer, /export function renderSvgTree/);
  assert.match(renderer, /toSvgTransform/);
  assert.match(animation, /character-head-group/);
  assert.match(animation, /character-right-arm/);
  assert.match(animation, /prop-phone/);
  assert.match(index, /id="VectorizationTest5s"/);
  assert.match(index, /durationInFrames=\{150\}/);
  assert.match(index, /fps=\{30\}/);
});

test("le script de rendu contrôle la sortie avec FFprobe et écrit un rapport", async () => {
  const script = await read("tools/render-vectorization-test.mjs");
  assert.match(script, /selectComposition/);
  assert.match(script, /scale: 0\.5/);
  assert.match(script, /libopenh264|libx264|h264_qsv|h264_mf/);
  assert.match(script, /ffprobe/);
  assert.match(script, /animation_report\.json/);
});

test("les artefacts du test sont publiés pour l'interface (règle d'interface du projet)", async () => {
  const [svg, report, mp4, source, compare] = await Promise.all([
    read("public/demos/vectorization-test/optimized.svg"),
    read("public/demos/vectorization-test/report.json"),
    read("public/demos/vectorization-test/vectorization-test-1080x1920.mp4"),
    read("public/demos/vectorization-test/image-source.png"),
    read("public/demos/vectorization-test/comparaison-original-svg.png"),
  ]);
  assert.ok(svg.includes('id="character-head-group"'));
  const reportData = JSON.parse(report);
  assert.equal(reportData.etapes["4_animation_5s"].sortie.width, 1080);
  assert.equal(reportData.etapes["4_animation_5s"].sortie.height, 1920);
  assert.equal(reportData.etapes["4_animation_5s"].sortie.duration_seconds, 5);
  assert.ok(mp4.length > 500_000, "MP4 final trop petit");
  assert.ok(source.length > 5_000, "image source absente");
  assert.ok(compare.length > 10_000, "comparaison absente");
});
