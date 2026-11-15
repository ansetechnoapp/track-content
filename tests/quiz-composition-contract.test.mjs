import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import vm from "node:vm";
import test from "node:test";
import { makeSceneHtml } from "../tools/studio-hyperframes-scene.mjs";
import { validateCompositionReadiness } from "../tools/studio-composition-render.mjs";

const assetUrl = (assetId) => `http://127.0.0.1:8899/asset/${assetId}`;
const pixiRendererSource = await readFile(
  new URL("../native/track-content-desktop/src/editing_studio/composition-renderer.js", import.meta.url),
  "utf8",
);

function loadPixiRendererContract() {
  const window = {};
  vm.runInNewContext(pixiRendererSource, { window });
  return window.TCCompositionRenderer;
}

function hyperFramesQuizFixture() {
  return {
    compositionId: "quiz-composition-test",
    width: 1080,
    height: 1920,
    sourceWidth: 1080,
    sourceHeight: 1920,
    renderScale: 1,
    durationSeconds: 5,
    fps: 29.88,
    costProfile: "light",
    range: { startUs: 0, endUs: 5_000_000 },
    layers: [{
      kind: "quiz",
      visible: true,
      clipId: "quiz-clip",
      startUs: 0,
      endUs: 5_000_000,
      trackIndex: 0,
      order: 0,
      draft: {
        durationSeconds: 5,
        templateId: "africa-flags-mosaic",
        countryId: "ghana",
        question: "Quel pays correspond à ce drapeau ?",
        options: ["Ghana", "Nigeria", "Sénégal"],
        correctIndex: 0,
        explanation: "Le motif correspond au drapeau ghanéen.",
      },
      subject: "DRAPEAUX D’AFRIQUE",
      backgroundColor: "#12182D",
      accentColor: "#F8C84E",
      secondaryColor: "#EE5B4D",
      ctaText: "Commente ta réponse",
      clueAssetId: null,
      keyframes: [],
      animations: [],
    }],
  };
}

test("Quiz composition render readiness accepts exact 9:16 and 16:9 formats", () => {
  const base = {
    schema_version: 10,
    render_engine: "pixi_webcodecs",
    width: 1080,
    height: 1920,
    quiz_clips: [{}],
  };
  assert.doesNotThrow(() => validateCompositionReadiness(base));
  assert.doesNotThrow(() => validateCompositionReadiness({ ...base, width: 1920, height: 1080 }));
  for (const [width, height] of [[1080, 1350], [1080, 1080]]) {
    assert.throws(
      () => validateCompositionReadiness({ ...base, width, height }),
      /format exact 9:16 vertical ou 16:9 paysage/u,
    );
  }
});

test("HyperFrames emits a landscape split screen and keeps every rational-FPS frame", () => {
  const prepared = hyperFramesQuizFixture();
  const html = makeSceneHtml(prepared, assetUrl);
  assert.match(html, /"frameCount":150/u);
  const landscape = makeSceneHtml({ ...prepared, width: 1920, height: 1080 }, assetUrl);
  assert.match(landscape, /@media \(min-aspect-ratio:4\/3\)/u);
  assert.match(landscape, /\.qvh-clue\{left:0;top:20%;width:44%;height:58%/u);
  assert.throws(() => makeSceneHtml({ ...prepared, width: 1080, height: 1080 }, assetUrl),
    /format exact 9:16 vertical ou 16:9 paysage/u);
});

test("Pixi quiz layout keeps the clue and response column inside a 16:9 frame", () => {
  const renderer = loadPixiRendererContract();
  const landscape = renderer.resolveQuizLayout(1920, 1080);
  const closeTo = (actual, expected) => assert.ok(Math.abs(actual - expected) < 1e-9);
  assert.equal(landscape.orientation, "landscape");
  closeTo(landscape.clue.x, 115.2);
  assert.equal(landscape.clue.y, 216);
  closeTo(landscape.clue.x + landscape.clue.width, 883.2);
  closeTo(landscape.mapX(76), 998.4);
  assert.equal(landscape.mapX(1004), 1824);
  assert.equal(landscape.choiceY(2) + landscape.choiceHeight < landscape.timerY, true);
  assert.equal(landscape.bottomCardY + landscape.bottomCardHeight < landscape.ctaY, true);

  const portrait = renderer.resolveQuizLayout(1080, 1920);
  assert.equal(portrait.orientation, "portrait");
  assert.equal(portrait.clue.width, 820);
  assert.throws(() => renderer.resolveQuizLayout(1080, 1080), /9:16 vertical ou 16:9 paysage/u);
});

test("Pixi places the rounded clue mask before its procedural flag content", () => {
  const maskAssignment = pixiRendererSource.indexOf("flagContent.mask = clueMask;");
  const displayListOrder = pixiRendererSource.indexOf("clue.addChild(clueMask, flagContent);", maskAssignment);
  assert.ok(maskAssignment >= 0);
  assert.ok(displayListOrder > maskAssignment);
  assert.doesNotMatch(pixiRendererSource, /clueMask\.renderable\s*=\s*false/u);
});
