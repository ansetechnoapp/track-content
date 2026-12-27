import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { Script } from "node:vm";
import {
  MOTION_TEMPLATE_CATALOG,
  MOTION_TEMPLATE_FPS,
  createTemplateVideoDraft,
  durationInFrames,
  expectedImageCount,
  getMotionTemplate,
  motionTemplateDimensions,
  type TemplateVideoDraft,
} from "../backend/domain/motion-template-catalog.ts";
import { buildMotionHyperFramesComponent } from "../backend/domain/motion-hyperframes/component.ts";
import { buildMotionHyperFramesSchedule, motionHyperFramesDuration } from "../backend/domain/motion-hyperframes/timing.ts";
import { escapeHtml } from "../backend/domain/motion-hyperframes/markup.ts";

/**
 * Oracle indépendant : formule temporelle Remotion figée avant suppression du
 * composant de production. Si HyperFrames dérive, ce test échoue sans dépendre
 * du code porté.
 */
function remotionActiveIndex(frame: number, slotCount: number, imageMode: TemplateVideoDraft["imageMode"], totalFrames: number): number {
  const isProvided = imageMode === "provided-images";
  const slotFrames = Math.max(1, Math.round(MOTION_TEMPLATE_FPS / 2));
  const sceneFrames = isProvided ? totalFrames / Math.max(1, slotCount) : slotFrames;
  const scenePosition = isProvided ? (frame / Math.max(1, totalFrames)) * slotCount : frame / slotFrames;
  void sceneFrames;
  return Math.min(Math.max(0, slotCount - 1), Math.floor(scenePosition));
}

function draftWithMedia(draft: TemplateVideoDraft, mediaCount: number): TemplateVideoDraft {
  return { ...draft, slots: draft.slots.map((slot, index) => (index < mediaCount ? { ...slot, mediaId: `media-${index}` } : slot)) };
}

function props(draft: TemplateVideoDraft) {
  const { width, height } = motionTemplateDimensions(draft.format);
  return {
    draft,
    template: getMotionTemplate(draft.templateId),
    mediaBaseUrl: "http://127.0.0.1:8788/api/motion/media?projectId=test",
    width,
    height,
    fps: MOTION_TEMPLATE_FPS,
    stylesheetHref: "vendor/tailwind.css",
    gsapHref: "vendor/gsap.min.js",
  };
}

test("la durée HyperFrames reprend l'arrondi image par image de Remotion", () => {
  for (const seconds of [5, 8, 17, 33, 180]) {
    const draft = createTemplateVideoDraft(MOTION_TEMPLATE_CATALOG[0].id, seconds, "fixed-cadence");
    assert.equal(motionHyperFramesDuration(props(draft)), durationInFrames(draft.durationSeconds) / MOTION_TEMPLATE_FPS);
  }
});

test("les fenêtres de scène reproduisent l'index actif de Remotion, image par image", () => {
  const cases: Array<[TemplateVideoDraft, number]> = [
    [createTemplateVideoDraft("explainer-vertical-modular", 8, "fixed-cadence"), expectedImageCount(8)],
    [draftWithMedia(createTemplateVideoDraft("explainer-vertical-modular", 6, "provided-images", 4), 4), 4],
    [draftWithMedia(createTemplateVideoDraft("audio-centered-cards", 7, "provided-images", 1), 1), 1],
    [createTemplateVideoDraft(MOTION_TEMPLATE_CATALOG[7].id, 11, "fixed-cadence"), expectedImageCount(11)],
  ];
  for (const [draft, slotCount] of cases) {
    const schedule = buildMotionHyperFramesSchedule(props(draft));
    const totalFrames = durationInFrames(draft.durationSeconds);
    for (let frame = 0; frame < totalFrames; frame += 1) {
      const time = frame / MOTION_TEMPLATE_FPS;
      const index = schedule.findIndex((scene) => time >= scene.start && time < scene.start + scene.duration);
      const resolved = index < 0 ? schedule.length - 1 : index;
      assert.equal(resolved, remotionActiveIndex(frame, slotCount, draft.imageMode, totalFrames), `${draft.templateId} · ${draft.imageMode} · frame ${frame}`);
    }
    const last = schedule[schedule.length - 1];
    assert.ok(Math.abs(last.start + last.duration - totalFrames / MOTION_TEMPLATE_FPS) < 1e-6, "la dernière scène tient jusqu'à la fin de la composition");
  }
});

test("la transition dure le même nombre d'images que Remotion", () => {
  for (const imageMode of ["fixed-cadence", "provided-images"] as const) {
    const draft = createTemplateVideoDraft("cinematic-landscape-reveal", 6, imageMode, imageMode === "provided-images" ? 3 : 1);
    const schedule = buildMotionHyperFramesSchedule(props(draft));
    const sceneFrames = imageMode === "provided-images"
      ? durationInFrames(6) / Math.max(1, schedule.length)
      : Math.max(1, Math.round(MOTION_TEMPLATE_FPS / 2));
    const expected = Math.min(9, Math.max(1, Math.round(sceneFrames * 0.55))) / MOTION_TEMPLATE_FPS;
    for (const scene of schedule) assert.ok(Math.abs(scene.transitionDuration - expected) < 1e-9, `${imageMode} : ${scene.transitionDuration} != ${expected}`);
  }
});

test("les 123 recettes produisent un script GSAP compilable et identique à elles-mêmes", () => {
  for (const template of MOTION_TEMPLATE_CATALOG) {
    for (const imageMode of ["fixed-cadence", "provided-images"] as const) {
      const draft = draftWithMedia(createTemplateVideoDraft(template.id, 5, imageMode), imageMode === "provided-images" ? 2 : 0);
      const first = buildMotionHyperFramesComponent(props(draft));
      const second = buildMotionHyperFramesComponent(props(draft));
      // L'incident du 7 octobre : des littéraux imbriqués cassaient la sérialisation du script.
      const script = first.slice(first.lastIndexOf("<script>") + 8, first.lastIndexOf("</script>"));
      assert.doesNotThrow(() => new Script(script), `${template.id} · ${imageMode} : script GSAP non compilable`);
      assert.match(script, /window\.__timelines/, `${template.id} : le timeline doit être exposé au runtime HyperFrames`);
      // Aucune horloge ni aléa : deux constructions identiques rendent une chaîne identique.
      assert.equal(first, second, `${template.id} · ${imageMode} : la composition doit être déterministe`);
    }
  }
});

test("chaque scène est un clip HyperFrames séquentiel sans chevauchement", () => {
  const draft = createTemplateVideoDraft(MOTION_TEMPLATE_CATALOG[3].id, 6, "fixed-cadence");
  const html = buildMotionHyperFramesComponent(props(draft));
  const schedule = buildMotionHyperFramesSchedule(props(draft));
  assert.equal((html.match(/class="clip motion-scene/gu) || []).length, schedule.length);
  let previousEnd = 0;
  for (const scene of schedule) {
    assert.ok(scene.start >= previousEnd - 1e-9, "les fenêtres ne se recouvrent pas");
    assert.ok(scene.duration > 0 && scene.duration <= 60, "durée de scène bornée");
    previousEnd = scene.start + scene.duration;
  }
  assert.ok(!/undefined|NaN|\[object Object\]/u.test(html), "aucun computed non résolu dans le markup");
});

test("les textes saisis par l'utilisateur restent échappés dans le markup", () => {
  const injection = `</section><img src=x onerror="alert(1)"><script>alert(2)</script>${String.fromCharCode(8228)}`;
  const draft = { ...createTemplateVideoDraft("brand-neon-launch", 5, "fixed-cadence"), subtitle: injection, automationText: injection };
  draft.slots = draft.slots.map((slot) => ({ ...slot, caption: injection }));
  const html = buildMotionHyperFramesComponent(props(draft));
  assert.ok(!html.includes('<img src=x onerror="alert(1)">'), "le markup injecté ne doit pas traverser");
  assert.ok(!html.includes("<script>alert(2)</script>"), "un script utilisateur ne doit pas être exécutable");
  assert.equal(escapeHtml("<a>&'\""), "&lt;a&gt;&amp;&#39;&quot;");
});

test("toute utilitaire Tailwind du markup existe dans le CSS compilé", async () => {
  const css = await readFile(new URL("../native/track-content-desktop/resources/demos/motion-hyperframes/tailwind.css", import.meta.url), "utf8");
  const generated = new Set<string>();
  for (const match of css.matchAll(/\.((?:\\.|[-\w])+)/g)) generated.add(match[1].replace(/\\/g, ""));
  const tokens = new Set<string>();
  for (const template of MOTION_TEMPLATE_CATALOG) {
    const draft = { ...createTemplateVideoDraft(template.id, 5, "fixed-cadence"), showSubtitles: true, automationText: "ANCRE" };
    const html = buildMotionHyperFramesComponent(props(draft));
    for (const match of html.matchAll(/class="([^"]*)"/gu)) {
      for (const token of match[1].split(/\s+/u)) if (/[[\]%/.]/u.test(token)) tokens.add(token);
    }
  }
  assert.ok(tokens.size > 40, `le balayage doit couvrir les utilitaires arbitraires (${tokens.size})`);
  const missing = [...tokens].filter((token) => !generated.has(token));
  assert.deepEqual(missing, [], "relancez `pnpm run hyperframes:motion-css` après avoir modifié markup.ts");
});

test("la séparation props / markup / styles / animation est respectée", async () => {
  const [timing, markup, styles, animation] = await Promise.all([
    readFile(new URL("../backend/domain/motion-hyperframes/timing.ts", import.meta.url), "utf8"),
    readFile(new URL("../backend/domain/motion-hyperframes/markup.ts", import.meta.url), "utf8"),
    readFile(new URL("../backend/domain/motion-hyperframes/styles.ts", import.meta.url), "utf8"),
    readFile(new URL("../backend/domain/motion-hyperframes/animation.ts", import.meta.url), "utf8"),
  ]);
  assert.ok(!/<div|<section/u.test(timing), "le planning ne produit pas de HTML");
  assert.ok(!/gsap|timeline\(/u.test(markup), "le markup ne pilote pas la timeline");
  assert.ok(!/document|querySelector/u.test(styles), "les styles restent declaratifs");
  assert.ok(/gsap\.timeline/u.test(animation), "l'animation est le seul module qui construit le timeline");
});
