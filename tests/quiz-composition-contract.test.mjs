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
        templateId: "africa-flags-scanner",
        countryId: "ghana",
        question: "Quel pays correspond à ce drapeau ?",
        options: ["Ghana", "Nigeria", "Sénégal"],
        correctIndex: 0,
        explanation: "Le motif correspond au drapeau ghanéen.",
      },
      subject: "DRAPEAUX D’AFRIQUE",
      backgroundColor: "#0b2030",
      accentColor: "#65e6cf",
      secondaryColor: "#ffd166",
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

test("HyperFrames preserves the native vertical Quiz canvas in landscape output", () => {
  const prepared = hyperFramesQuizFixture();
  const html = makeSceneHtml(prepared, assetUrl);
  assert.match(html, /"frameCount":150/u);
  const landscape = makeSceneHtml({ ...prepared, width: 1920, height: 1080, sourceWidth: 1920, sourceHeight: 1080 }, assetUrl);
  assert.match(landscape, /width:1080px;height:1920px;transform:translate\(-50%,-50%\) scale\(0\.5625\)/u);
  assert.doesNotMatch(landscape, /@media \(min-aspect-ratio:4\/3\)/u);
  assert.match(landscape, /timerFill\.style\.width=\(\(1-timerProgress\)\*100\)/u);
  assert.throws(() => makeSceneHtml({ ...prepared, width: 1080, height: 1080 }, assetUrl),
    /format exact 9:16 vertical ou 16:9 paysage/u);
});

test("HyperFrames Canvas Blur duplicates each visual as a cover backplate", () => {
  const quiz = hyperFramesQuizFixture();
  quiz.width = 1920;
  quiz.height = 1080;
  quiz.sourceWidth = 1920;
  quiz.sourceHeight = 1080;
  quiz.layers[0].canvasBackgroundMode = "blur";
  const quizHtml = makeSceneHtml(quiz, assetUrl);
  assert.match(quizHtml, /quiz-clip-canvas-background/u);
  assert.match(quizHtml, /filter:blur\(24px\) brightness\(\.7\)/u);
  assert.match(quizHtml, /scale\(1\.7777777777777777\)/u);
  assert.match(quizHtml, /scale\(0\.5625\)/u);

  const media = {
    ...quiz,
    layers: [
      { kind: "image", visible: true, clipId: "image-1", assetId: "image-asset", startUs: 0, endUs: 5_000_000, trackIndex: 0, order: 0, fitMode: "contain", canvasBackgroundMode: "blur" },
      { kind: "video", visible: true, clipId: "video-1", assetId: "video-asset", startUs: 0, endUs: 5_000_000, sourceInUs: 0, trackIndex: 1, order: 0, fitMode: "contain", canvasBackgroundMode: "blur" },
    ],
  };
  const mediaHtml = makeSceneHtml(media, assetUrl);
  assert.match(mediaHtml, /image-1-canvas-background/u);
  assert.match(mediaHtml, /video-1-canvas-background/u);
  assert.match(mediaHtml, /object-fit:cover;filter:blur\(24px\) brightness\(\.7\);opacity:\.6/u);
});

test("Pixi keeps the native vertical Quiz canvas inside the output frame", () => {
  const renderer = loadPixiRendererContract();
  const portraitCanvas = renderer.resolveQuizLayout(1080, 1920);
  assert.equal(portraitCanvas.orientation, "portrait");
  assert.equal(portraitCanvas.clue.width, 820);
  assert.match(pixiRendererSource, /const layout = resolveQuizLayout\(1080, 1920\)/u);
  assert.match(pixiRendererSource, /composition\.width \/ 1080,\s*composition\.height \/ 1920/u);
  assert.throws(() => renderer.resolveQuizLayout(1080, 1080), /9:16 vertical ou 16:9 paysage/u);
});

test("Pixi places the rounded clue mask before its procedural flag content", () => {
  const maskAssignment = pixiRendererSource.indexOf("flagContent.mask = clueMask;");
  const displayListOrder = pixiRendererSource.indexOf("clue.addChild(clueMask, flagContent);", maskAssignment);
  assert.ok(maskAssignment >= 0);
  assert.ok(displayListOrder > maskAssignment);
  assert.doesNotMatch(pixiRendererSource, /clueMask\.renderable\s*=\s*false/u);
});
