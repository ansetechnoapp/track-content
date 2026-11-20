import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import {
  aspectRatioFor,
  buildBlueprint,
  buildTemplateDraft,
  keyFrameTimestamps,
  paletteFromRawRgb,
  parseArgs,
  readableTextColor,
  sceneTimestampsFromLog,
  toHexColor,
} from "./motion-style-extractor.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const manifestSchema = JSON.parse(
  await readFile(path.join(ROOT, "native/track-content-desktop/resources/editing-studio/template-manifest.v1.schema.json"), "utf8"),
);

function resolveNode(node) {
  if (!node || !node.$ref) return node;
  return node.$ref.split("/").slice(1).reduce((current, segment) => current[segment], manifestSchema);
}

// Le schéma partagé est la seule autorité du contrat : on vérifie ici les clés autorisées et requises.
function assertManifestShape(value, node = manifestSchema, trail = "manifeste") {
  const target = resolveNode(node);
  if (!target || target.type !== "object" || value === null || typeof value !== "object" || Array.isArray(value)) return;
  const allowed = new Set(Object.keys(target.properties || {}));
  for (const required of target.required || []) {
    assert.ok(Object.hasOwn(value, required), `${trail} doit déclarer « ${required} ».`);
  }
  for (const key of Object.keys(value)) {
    assert.ok(allowed.has(key), `${trail} déclare une clé inconnue « ${key} ».`);
    assertManifestShape(value[key], target.properties[key], `${trail}.${key}`);
  }
  if (target.items && Array.isArray(value)) {
    value.forEach((item, index) => assertManifestShape(item, target.items, `${trail}[${index}]`));
  }
}

const syntheticBlueprint = () => buildBlueprint({
  source: "https://exemple.test/referance.mp4",
  localPath: "C:/tmp/reference.mp4",
  outDir: "C:/tmp/sortie",
  frames: [
    { at: 0.5, path: "C:/tmp/sortie/frames/reference-01.jpg", palette: { background: [20, 38, 58], accents: [[72, 213, 151]] } },
    { at: 4.5, path: "C:/tmp/sortie/frames/reference-02.jpg", palette: { background: [22, 40, 60], accents: [[255, 209, 102]] } },
  ],
  tools: { sceneThreshold: 0.28 },
  probe: { width: 1080, height: 1920, fps: 30, durationSeconds: 42.5, hasAudio: true },
  sceneTimes: [0.5, 4.5, 9.25],
  palette: { background: [21, 39, 59], accents: [[72, 213, 151], [255, 209, 102]] },
  windowSeconds: 30,
});

test("L’extracteur n’accepte que des bornes exploitables", () => {
  const options = parseArgs(["https://exemple.test/ref.mp4", "--out", "output/tmp/ref", "--max-seconds", "20"]);
  assert.equal(options.isUrl, true);
  assert.equal(options.maxSeconds, 20);
  assert.match(options.outDir, /output[/\\]tmp[/\\]ref$/u);
  assert.throws(() => parseArgs([]), /Utilisation : node tools\/motion-style-extractor\.mjs/u);
  assert.throws(() => parseArgs(["ref.mp4", "--max-seconds", "120"]), /entre 5 et 30 secondes/u);
  assert.throws(() => parseArgs(["ref.mp4", "--inconnu", "1"]), /Option inconnue/u);
  assert.throws(() => parseArgs(["ref.mp4", "ref2.mp4"]), /Une seule vidéo/u);
});

test("Les battements détectés restent triés, bornés et espacés", () => {
  const log = "frame=1 pts_time:0.04\nframe=2 pts_time:3.21\nframe=3 pts_time:3.29\nframe=4 pts_time:8.75\nframe=5 pts_time:44\n";
  const times = sceneTimestampsFromLog(log, 30, 24);
  assert.deepEqual(times, [0.04, 3.21, 8.75]);
  assert.deepEqual(keyFrameTimestamps(times, 30, 6), [0.04, 3.21, 7.5, 12.5, 17.5, 22.5]);
  const fallback = keyFrameTimestamps([], 4, 4);
  assert.equal(fallback.length, 4);
  assert.ok(fallback.every((value) => value > 0 && value < 4));
  const dense = keyFrameTimestamps([1.2, 6.4, 9.9, 14.1, 18.2, 21.5, 25, 28.3], 30, 6);
  assert.deepEqual(dense, [1.2, 6.4, 9.9, 12.5, 17.5, 21.5]);
  assert.ok(
    dense.every((value, index) => index === 0 || value - dense[index - 1] >= 1),
    "Les plans d’échantillonnage doivent rester espacés pour couvrir le rythme.",
  );
});

test("La palette trie le fond dominant avant les accents saturés", () => {
  const buffer = Buffer.alloc(3 * 16);
  for (let index = 0; index < 12; index += 1) buffer.set([16, 32, 48], index * 3);
  for (let index = 12; index < 16; index += 1) buffer.set([230, 90, 40], index * 3);
  const palette = paletteFromRawRgb(buffer);
  assert.equal(toHexColor(palette.background), "#202040");
  assert.ok(palette.accents.some((rgb) => toHexColor(rgb) === "#e06020"));
  assert.equal(readableTextColor("#14263a"), "#f7fbff");
  assert.equal(readableTextColor("#f3c84b"), "#0a0c10");
});

test("L’empreinte décrit le canevas, les plans et la palette repérés", () => {
  const blueprint = syntheticBlueprint();
  assert.equal(blueprint.canvas.aspectRatio, "9:16");
  assert.equal(aspectRatioFor(1920, 1080), "16:9");
  assert.equal(blueprint.duration.analysedSeconds, 30);
  assert.equal(blueprint.beats.shotCount, 4);
  assert.deepEqual(blueprint.palette.accents, ["#48d597", "#ffd166"]);
  assert.deepEqual(blueprint.keyFrames.map((frame) => frame.timestampSeconds), [0.5, 4.5]);
  assert.deepEqual(blueprint.motionHints.suggestedRecipes, ["angled_neon_badge", "odometer_counter", "tilt_3d_card"]);
});

test("Le squelette de gabarit partagé reste conforme au contrat des manifests motion", () => {
  const draft = buildTemplateDraft(syntheticBlueprint());
  assertManifestShape(draft);
  assert.equal(draft.category, "motion");
  assert.deepEqual(draft.durationSecondsRange, [5, 30]);
  assert.deepEqual(draft.supportedAspectRatios, ["16:9", "9:16"]);
  assert.ok(draft.durationSecondsDefault >= 5 && draft.durationSecondsDefault <= 30);
  assert.match(draft.id, /^[a-z0-9][a-z0-9-]*$/u);

  const trackNames = draft.timelineRecipe.tracks.map((track) => track.name);
  assert.equal(trackNames[0], "V_Fond");
  assert.ok(trackNames.length <= 5);
  const roles = new Set();
  for (const clip of draft.timelineRecipe.clips) {
    assert.ok(trackNames.includes(clip.track));
    assert.ok(!roles.has(clip.role), "Les rôles doivent rester uniques.");
    roles.add(clip.role);
    assert.ok(clip.offsetUs >= 0 && clip.durationUs > 0);
    assert.ok(clip.offsetUs + clip.durationUs <= draft.durationSecondsDefault * 1_000_000);
    if (clip.textTemplate) assert.match(clip.textTemplate, /^\{\{[a-zA-Z][a-zA-Z0-9]*\}\}$/u);
  }
  assert.equal(draft.timelineRecipe.clips[0].style.boxStyle.proceduralPattern, "paper_grain_backdrop");
});
