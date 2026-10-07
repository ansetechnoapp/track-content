import test from "node:test";
import assert from "node:assert/strict";
import { access, readFile } from "node:fs/promises";

const root = new URL("../", import.meta.url);
const read = (file) => readFile(new URL(file, root), "utf8");

test("Motion, Texte dynamique et Quiz utilisent les compositions HyperFrames modulaires", async () => {
  const [motion, workspace, route, service, mediaService, server, catalog, styles, markup, animation,
    dynamicComponent, dynamicAnimation, quizComponent, quizAnimation, sequenceComponent, sequenceAnimation] = await Promise.all([
    read("app/components/motion-studio.tsx"),
    read("app/components/motion-template-workspace.tsx"),
    read("app/api/hyperframes/motion-template/render/route.ts"),
    read("tools/hyperframes-render-service.mjs"),
    read("tools/motion-media-service.mjs"),
    read("tools/video-render-server.mjs"),
    read("app/domain/motion-template-catalog.ts"),
    read("app/domain/motion-hyperframes/styles.ts"),
    read("app/domain/motion-hyperframes/markup.ts"),
    read("app/domain/motion-hyperframes/animation.ts"),
    read("app/domain/dynamic-text-hyperframes/component.ts"),
    read("app/domain/dynamic-text-hyperframes/animation.ts"),
    read("app/domain/quiz-video-hyperframes/component.ts"),
    read("app/domain/quiz-video-hyperframes/animation.ts"),
    read("app/domain/motion-sequence-hyperframes/component.ts"),
    read("app/domain/motion-sequence-hyperframes/animation.ts"),
  ]);
  assert.match(motion, /MotionTemplateWorkspace/);
  assert.match(workspace, /Templates vidéo/);
  assert.match(workspace, /Éditeur du template/);
  assert.match(workspace, /Templates Motion classiques/);
  assert.match(workspace, /Chaînes multi-outils/);
  assert.match(workspace, /toolId: "motion-hyperframes"/);
  assert.match(workspace, /Aperçu HyperFrames seekable/);
  assert.doesNotMatch(workspace, /Remotion/i);
  assert.equal((catalog.match(/MOTION_TEMPLATE_CATALOG/g) || []).length > 0, true);
  assert.match(catalog, /export const MOTION_TEMPLATE_CATALOG/);
  assert.match(route, /requireRequestUser/);
  assert.match(route, /buildMotionHyperFramesComponent/);
  assert.match(route, /createHyperFramesMotionRender/);
  assert.match(service, /export async function createHyperFramesCompositionRender/);
  assert.match(service, /job\.checkContrast === false \? \["--no-contrast"\]/);
  assert.match(service, /window\.__timelines/); // Composition contract is validated before enqueue.
  assert.match(mediaService, /export async function createMotionMediaRequest/);
  assert.match(mediaService, /export async function serveMotionMedia/);
  assert.match(mediaService, /Projet Studio obligatoire pour accéder au média/);
  assert.match(server, /handleMotionMedia/);
  assert.doesNotMatch(server, /api\/motion\/render|api\/dynamic-text\/render|api\/quiz-video\/render/);
  assert.match(markup, /class="clip motion-scene/);
  assert.match(markup, /data-start=/);
  assert.match(markup, /data-duration=/);
  assert.match(animation, /motion-hyperframes-seek/);
  assert.match(styles, /motion-template-brand/);
  for (const component of [dynamicComponent, quizComponent, sequenceComponent]) {
    assert.match(component, /build.*Markup/);
    assert.match(component, /build.*Animation/);
  }
  assert.match(dynamicAnimation, /window\.__timelines/);
  assert.match(quizAnimation, /window\.__timelines/);
  assert.match(sequenceAnimation, /window\.__timelines/);
  assert.match(sequenceAnimation, /drawExportFrame/);
  assert.doesNotMatch(sequenceAnimation, /Remotion/i);
  const sequenceMarkup = await read("app/domain/motion-sequence-hyperframes/markup.ts");
  assert.match(sequenceMarkup, /id="motion-sequence-root"/);
  assert.match(sequenceComponent, /id="root" data-composition-id="motion-sequence"/);
  assert.match(sequenceComponent, /data-width="\$\{props\.width\}" data-height="\$\{props\.height\}"/);
  assert.match(await read("app/domain/motion-sequence-hyperframes/styles.ts"), /@font-face\{font-family:"Apple Color Emoji"/);
  const sequenceRunner = await read("tools/motion-sequence-desktop-runner.mjs");
  assert.match(sequenceRunner, /checkContrast: false/);
  for (const file of [
    "remotion/TemplateVideoComposition.tsx",
    "remotion/DynamicTextComposition.tsx",
    "remotion/QuizVideoComposition.tsx",
    "remotion/MotionSequenceComposition.tsx",
    "remotion/Root.tsx",
    "remotion/index.ts",
  ]) {
    await assert.rejects(access(new URL(file, root)), { code: "ENOENT" });
  }
  await assert.rejects(access(new URL("tools/remotion-render-service.mjs", root)), { code: "ENOENT" });
});

test("le bootstrap local ne double pas un service dont le port est déjà occupé", async () => {
  const devLocal = await read("tools/dev-local.mjs");
  assert.match(devLocal, /createConnection/);
  assert.match(devLocal, /rendererPortOccupied/);
  assert.match(devLocal, /speechPortOccupied/);
  assert.match(devLocal, /renderer \|\| rendererPortOccupied/);
  assert.match(devLocal, /speech \|\| speechPortOccupied/);
});
