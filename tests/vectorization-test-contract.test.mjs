import test from "node:test";
import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { readFile } from "node:fs/promises";

const root = new URL("../", import.meta.url);
const read = (file) => readFile(new URL(file, root), "utf8");

test("la chaîne de vectorisation produit un SVG groupé avec identifiants animables", async () => {
  const svg = await read("backend/desktop/resources/demos/vectorization-test/optimized.svg");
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

test("la composition HyperFrames garde les props, le markup SVG et le timing modulaires", async () => {
  const [component, renderer, animation, timing, types] = await Promise.all([
    read("backend/domain/vectorization-hyperframes/component.ts"),
    read("backend/domain/vectorization-hyperframes/markup.ts"),
    read("backend/domain/vectorization-hyperframes/animation.ts"),
    read("backend/domain/vectorization-hyperframes/timing.ts"),
    read("backend/domain/vectorization-hyperframes/types.ts"),
  ]);
  assert.match(component, /buildVectorizationTestHyperFramesComponent/);
  assert.match(component, /data-composition-id=/);
  assert.match(renderer, /export function buildSvgMarkup/);
  assert.match(renderer, /data-motion-group/);
  assert.match(timing, /character-head-group/);
  assert.match(timing, /character-right-arm/);
  assert.match(timing, /prop-phone/);
  assert.match(animation, /window\.__timelines\[config\.compositionId\]/);
  assert.match(timing, /export function vectorizationTestTransforms/);
  assert.match(timing, /export function vectorizeTransforms/);
  assert.match(types, /HyperFramesCompositionOptions/);
  const removedRemotionFiles = [
    "remotion/VectorizationTestComposition.tsx",
    "remotion/VectorizationTestSvg.tsx",
    "remotion/vectorization-test-animation.ts",
    "remotion/vectorization-test-index.tsx",
    "remotion/VectorizeComposition.tsx",
    "remotion/vectorize-animation.ts",
    "remotion/vectorize-index.tsx",
    "remotion/data/vectorize-job-svg.ts",
  ];
  const { access } = await import("node:fs/promises");
  for (const file of removedRemotionFiles) await assert.rejects(access(new URL(`../${file}`, import.meta.url)));
});

test("le script HyperFrames contrôle la sortie avec FFprobe et écrit un rapport", async () => {
  const script = await read("tools/render-vectorization-test.mjs");
  assert.match(script, /createHyperFramesCompositionRender/);
  assert.match(script, /vectorization-test/);
  assert.match(script, /libopenh264|libx264/);
  assert.match(script, /ffprobe/);
  assert.match(script, /animation_report\.json/);
});

test("les artefacts du test sont publiés pour l'interface (règle d'interface du projet)", async () => {
  const [svg, report, source, compare] = await Promise.all([
    read("backend/desktop/resources/demos/vectorization-test/optimized.svg"),
    read("backend/desktop/resources/demos/vectorization-test/report.json"),
    read("backend/desktop/resources/demos/vectorization-test/image-source.png"),
    read("backend/desktop/resources/demos/vectorization-test/comparaison-original-svg.png"),
  ]);
  assert.ok(svg.includes('id="character-head-group"'));
  const reportData = JSON.parse(report);
  assert.equal(reportData.etapes["4_animation_5s"].sortie.width, 1080);
  assert.equal(reportData.etapes["4_animation_5s"].sortie.height, 1920);
  assert.equal(reportData.etapes["4_animation_5s"].sortie.duration_seconds, 5);
  assert.ok(source.length > 5_000, "image source absente");
  assert.ok(compare.length > 10_000, "comparaison absente");
});

// Git ignore les MP4 : une copie neuve du dépôt (CI) n’a pas la vidéo de démonstration.
const demoVideo = new URL("backend/desktop/resources/demos/vectorization-test/vectorization-test-1080x1920.mp4", root);
test("la vidéo de démonstration publiée est complète", { skip: !existsSync(demoVideo) && "vidéo de démonstration absente de ce poste" }, async () => {
  assert.ok((await readFile(demoVideo)).length > 500_000, "MP4 final trop petit");
});
