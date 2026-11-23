import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import { auditCapcutExportPlan, buildCapcutCaptionSrt, buildCapcutExportPlan, buildCapcutReuseManifest, repairCapcutExportPlan } from "../tools/capcut-export-service.mjs";
import { appendCapcutCaptionTrackData } from "../tools/capcut-caption-conversion-service.mjs";

test("CapCut caption conversion is embedded in native Studio with the local service retained", async () => {
  const [service, server, api, panel, shellModules, configuration, session, catalog] = await Promise.all([
    readFile(new URL("../tools/capcut-export-service.mjs", import.meta.url), "utf8"),
    readFile(new URL("../tools/speech-removal-server.mjs", import.meta.url), "utf8"),
    readFile(new URL("../app/store/api.ts", import.meta.url), "utf8"),
    readFile(new URL("../native/track-content-desktop/src/app/editing_studio_capcut_ui.rs", import.meta.url), "utf8"),
    readFile(new URL("../app/components/studio-shell-modules.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/studio-shell-configuration.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/features/studio/studio-session.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/domain/tool-catalog.ts", import.meta.url), "utf8"),
  ]);

  assert.match(service, /export function buildCapcutReuseManifest/);
  assert.match(service, /export async function preflightCapcutReuse/);
  assert.match(service, /export async function getCapcutReuseManifest/);
  assert.match(service, /metadata-only; original CapCut draft and local media are never modified or copied/);
  assert.match(server, /capcutReuseReportMatch/);
  assert.match(server, /capcutReuseManifestMatch/);
  assert.match(server, /capcutExportLegacyRoute/);
  assert.match(server, /CAPCUT_REUSE_REQUIRED/);
  assert.match(server, /capcutReuseCaptionsMatch/);
  assert.match(api, /useCapcutReuseReportQuery/);
  assert.match(api, /CapCutReuseReport/);
  assert.match(panel, /Légendes CapCut/);
  assert.match(panel, /Importer dans la timeline/);
  assert.match(panel, /capcut\.caption-conversion-preflight/);
  assert.match(panel, /Confirmer la conversion CapCut/);
  assert.doesNotMatch(shellModules, /CapCutReuseStudio|capcut-reuse-studio/);
  assert.doesNotMatch(configuration, /Convertir les légendes CapCut|reuse:/);
  assert.doesNotMatch(catalog, /"reuse"/);
  assert.match(session, /export type StudioTool = ToolId/);
  assert.doesNotMatch(session, /requestedTool === "export" \? "reuse"/);
});

test("caption insertion appends one standard text track and hides only duplicate source captions", () => {
  const source = {
    version: 360000,
    materials: {
      texts: [
        { id: "caption-1", type: "subtitle", recognize_task_id: "task-1", recognize_model: "model", content: "Bonjour", text_size: 30, text_color: "#fff" },
        { id: "caption-orphan", type: "subtitle", recognize_task_id: "task-2", content: "Orphelin" },
        { id: "ordinary-1", type: "text", content: "Titre" },
      ],
    },
    tracks: [{ type: "text", segments: [
      { material_id: "caption-1", target_timerange: { start: 100, duration: 900 }, clip: { transform: { x: 0, y: -0.7 } } },
      { material_id: "ordinary-1", target_timerange: { start: 1200, duration: 500 } },
    ] }],
  };
  const before = structuredClone(source);
  const result = appendCapcutCaptionTrackData(source, { draftId: "draft-1" });
  assert.notStrictEqual(result.data, source);
  assert.deepEqual(source, before);
  assert.equal(result.created, true);
  assert.equal(result.captionMaterialCount, 1);
  assert.equal(result.captionSegmentCount, 1);
  assert.equal(result.data.tracks.length, source.tracks.length + 1);
  assert.equal(result.data.tracks[0].segments[0].visible, false);
  assert.equal(result.data.tracks[0].segments[1].visible, undefined);
  assert.equal(result.data.tracks.at(-1).type, "text");
  assert.equal(result.data.tracks.at(-1).segments.length, 1);
  const newMaterialId = result.data.tracks.at(-1).segments[0].material_id;
  assert.notEqual(newMaterialId, "caption-1");
  assert.equal(result.data.materials.texts.at(-1).id, newMaterialId);
  assert.equal(result.data.materials.texts.at(-1).type, "text");
  assert.equal(result.data.materials.texts.at(-1).recognize_task_id, "");
  assert.equal(result.data.materials.texts.at(-1).recognize_text, "");
  assert.equal(result.data.materials.texts.at(-1).group_id, "");
  assert.equal(result.data.materials.texts.at(-1).language, "");
  assert.equal(result.data.materials.texts.at(-1).sub_type, 0);
  assert.equal(result.data.tracks.at(-1).segments[0].target_timerange.start, 100);
  assert.equal(result.data.tracks.at(-1).segments[0].target_timerange.duration, 900);
});

test("caption insertion repairs Pro or bilingual markers on an existing generated track", () => {
  const source = {
    version: 360000,
    materials: { texts: [{ id: "caption-1", type: "subtitle", content: "Bonjour", group_id: "en-US_1", language: "en-US", recognize_text: "Bonjour", sub_type: 5 }] },
    tracks: [{ type: "text", segments: [{ material_id: "caption-1", target_timerange: { start: 0, duration: 1_000_000 } }] }],
  };
  const first = appendCapcutCaptionTrackData(source, { draftId: "draft-pro-markers" });
  const stale = structuredClone(first.data);
  const generatedId = stale.tracks.at(-1).segments[0].material_id;
  const generated = stale.materials.texts.find((material) => material.id === generatedId);
  generated.group_id = "en-US_1";
  generated.language = "en-US";
  generated.recognize_text = "Bonjour";
  generated.sub_type = 5;
  const repaired = appendCapcutCaptionTrackData(stale, { draftId: "draft-pro-markers" });
  assert.equal(repaired.created, false);
  assert.equal(repaired.simpleTextChanged, true);
  assert.equal(repaired.idempotent, false);
  assert.equal(repaired.data.materials.texts.find((material) => material.id === generatedId).group_id, "");
  assert.equal(repaired.data.materials.texts.find((material) => material.id === generatedId).language, "");
  assert.equal(repaired.data.materials.texts.find((material) => material.id === generatedId).recognize_text, "");
  assert.equal(repaired.data.materials.texts.find((material) => material.id === generatedId).sub_type, 0);
});

test("caption insertion freezes the source caption line width for simple text", () => {
  const source = {
    version: 360000,
    canvas_config: { width: 1080, height: 1920 },
    materials: { texts: [{ id: "caption-geometry", type: "subtitle", content: "Une légende assez longue pour vérifier le cadrage", line_max_width: 0.82, fixed_width: -1, fixed_height: -1 }] },
    tracks: [{ type: "text", segments: [{ material_id: "caption-geometry", clip: { transform: { x: 0.1, y: -0.56 } }, target_timerange: { start: 0, duration: 1_000_000 } }] }],
  };
  const result = appendCapcutCaptionTrackData(source, { draftId: "draft-geometry" });
  const generated = result.data.materials.texts.find((material) => material.id === result.data.tracks.at(-1).segments[0].material_id);
  assert.equal(generated.fixed_width, 885.6);
  assert.equal(generated.line_max_width, 0.82);
  assert.deepEqual(result.data.tracks.at(-1).segments[0].clip, source.tracks[0].segments[0].clip);
});

test("caption insertion is idempotent when the same draft is processed twice", () => {
  const source = {
    version: 360000,
    materials: { texts: [{ id: "caption-1", type: "subtitle", content: "Bonjour" }] },
    tracks: [{ type: "text", segments: [{ material_id: "caption-1", target_timerange: { start: 0, duration: 1_000_000 } }] }],
  };
  const first = appendCapcutCaptionTrackData(source, { draftId: "draft-idempotent" });
  const second = appendCapcutCaptionTrackData(first.data, { draftId: "draft-idempotent" });
  assert.equal(first.created, true);
  assert.equal(second.created, false);
  assert.equal(second.idempotent, true);
  assert.deepEqual(second.data, first.data);
});

test("caption insertion rejects a tampered generated track instead of trusting its name", () => {
  const source = {
    version: 360000,
    materials: { texts: [{ id: "caption-1", type: "subtitle", content: "Bonjour" }] },
    tracks: [{ type: "text", segments: [{ material_id: "caption-1", target_timerange: { start: 0, duration: 1_000_000 } }] }],
  };
  const first = appendCapcutCaptionTrackData(source, { draftId: "draft-audit" });
  const tampered = structuredClone(first.data);
  tampered.tracks.at(-1).segments[0].target_timerange.duration += 1;
  assert.throws(() => appendCapcutCaptionTrackData(tampered, { draftId: "draft-audit" }), /texte ou le minutage source/i);
});

test("caption insertion accepts subtitle materials whose recognition marker was stripped", () => {
  const source = {
    version: 360000,
    materials: {
      texts: [
        { id: "caption-without-task", type: "subtitle", recognize_task_id: "", recognize_text: "Bonjour", content: JSON.stringify({ text: "Bonjour" }), text_size: 30 },
        { id: "ordinary-1", type: "text", content: JSON.stringify({ text: "Titre" }) },
      ],
    },
    tracks: [{ type: "text", segments: [
      { material_id: "caption-without-task", target_timerange: { start: 100, duration: 900 } },
      { material_id: "ordinary-1", target_timerange: { start: 1200, duration: 500 } },
    ] }],
  };
  const result = appendCapcutCaptionTrackData(source, { draftId: "draft-without-task" });
  assert.equal(result.captionMaterialCount, 1);
  assert.equal(result.captionSegmentCount, 1);
  assert.equal(result.data.tracks.length, 2);
  const generatedMaterial = result.data.materials.texts.find((material) => material.id === result.data.tracks.at(-1).segments[0].material_id);
  assert.equal(generatedMaterial.type, "text");
  assert.equal(generatedMaterial.recognize_task_id, "");
  assert.equal(generatedMaterial.content, source.materials.texts[0].content);
});

test("caption insertion recognizes Pro markers on text materials after CapCut strips the subtitle type", () => {
  const source = {
    version: 360000,
    materials: { texts: [
      { id: "pro-text", type: "text", recognize_task_id: "recognition-1", group_id: "fr_1", language: "fr", content: JSON.stringify({ text: "Légende Pro" }) },
      { id: "ordinary-text", type: "text", content: JSON.stringify({ text: "Titre écrit à la main" }) },
    ] },
    tracks: [{ type: "text", segments: [
      { material_id: "pro-text", target_timerange: { start: 0, duration: 1_000_000 } },
      { material_id: "ordinary-text", target_timerange: { start: 1_000_000, duration: 1_000_000 } },
    ] }],
  };
  const result = appendCapcutCaptionTrackData(source, { draftId: "draft-text-markers" });
  assert.equal(result.captionSegmentCount, 1);
  assert.equal(result.data.tracks.length, 2);
  assert.equal(result.data.tracks[0].segments[0].visible, false);
  assert.equal(result.data.tracks[0].segments[1].visible, undefined);
  assert.equal(result.data.tracks[1].segments.length, 1);
  assert.equal(result.data.tracks[1].segments[0].material_id !== "pro-text", true);
});

test("caption insertion reads subtitle content supplied as an object", () => {
  const source = {
    version: 360000,
    materials: { texts: [{ id: "caption-object", type: "subtitle", content: { text: "Objet lisible" } }] },
    tracks: [{ type: "text", segments: [{ material_id: "caption-object", target_timerange: { start: 0, duration: 1_000_000 } }] }],
  };
  const result = appendCapcutCaptionTrackData(source, { draftId: "draft-object-content" });
  assert.equal(result.captionSegmentCount, 1);
  assert.equal(result.data.tracks.at(-1).segments.length, 1);
});

test("caption insertion fails closed for orphan captions or future schemas", () => {
  const templateBacked = {
    version: 360000,
    materials: { texts: [{ id: "caption-1", type: "subtitle", recognize_task_id: "task-1", content: "Texte" }] },
    tracks: [{ type: "text", segments: [{ material_id: "template-1", target_timerange: { start: 0, duration: 1_000_000 } }] }],
  };
  const result = appendCapcutCaptionTrackData(templateBacked, { draftId: "template" });
  assert.equal(result.created, false);
  assert.equal(result.captionMaterialCount, 0);
  assert.equal(result.captionSegmentCount, 0);
  assert.deepEqual(result.data, templateBacked);
  assert.throws(() => appendCapcutCaptionTrackData({ version: 999999, materials: {}, tracks: [] }, { draftId: "future" }), /Schéma CapCut 999999 non pris en charge/i);
});

test("caption insertion keeps the linked draft exact and preserves source tracks", async () => {
  const [service, server, api, panel] = await Promise.all([
    readFile(new URL("../tools/capcut-caption-conversion-service.mjs", import.meta.url), "utf8"),
    readFile(new URL("../tools/speech-removal-server.mjs", import.meta.url), "utf8"),
    readFile(new URL("../app/store/api.ts", import.meta.url), "utf8"),
    readFile(new URL("../native/track-content-desktop/src/app/editing_studio_capcut_ui.rs", import.meta.url), "utf8"),
  ]);
  assert.match(service, /appendCapcutCaptionTrackData/);
  assert.match(service, /sourceCaptionSegmentsHidden: true/);
  assert.match(service, /existingTracksPreserved: true/);
  assert.match(service, /sourceCaptionsPreserved: true/);
  assert.doesNotMatch(service, /cloneSpeechCapcutProject/);
  assert.doesNotMatch(service, /safeCopy: true/);
  assert.match(service, /mirrorsInSync: true/);
  assert.match(service, /CONVERSION_FIELDS/);
  assert.match(service, /SUPPORTED_SCHEMA/);
  assert.match(server, /capcutCaptionConversionApplyMatch/);
  assert.match(server, /appendCapcutControlHistory/);
  assert.match(api, /convertCapcutCaptions: builder\.mutation/);
  assert.match(api, /capcutCaptionConversionPreflight: builder\.query/);
  assert.match(panel, /Légendes CapCut/);
  assert.match(panel, /draftId/);
  assert.match(panel, /linked_capcut_title/);
  assert.match(panel, /Importer dans la timeline/);
});

test("the native conversion panel keeps the legacy manifest API separate", async () => {
  const [service, server, panel] = await Promise.all([
    readFile(new URL("../tools/capcut-export-service.mjs", import.meta.url), "utf8"),
    readFile(new URL("../tools/speech-removal-server.mjs", import.meta.url), "utf8"),
    readFile(new URL("../native/track-content-desktop/src/app/editing_studio_capcut_ui.rs", import.meta.url), "utf8"),
  ]);
  assert.match(service, /buildCapcutReuseManifest/);
  assert.match(server, /serveCapcutReuseManifest/);
  assert.match(server, /capcutReuseCaptionsMatch/);
  assert.match(panel, /capcut\.caption-conversion-apply/);
  assert.doesNotMatch(panel, /manifestUrl|captionsUrl|startCapcutExport|downloadUrl/);
});

test("the reuse manifest keeps portable text while leaving proprietary templates intact", () => {
  const plan = {
    project: { draftId: "reuse", name: "reuse", appVersion: "", schemaVersion: 360000 },
    duration: 2,
    width: 1080,
    height: 1920,
    fps: 30,
    videoSegments: [],
    audioSegments: [],
    textSegments: [
      { trackIndex: 0, segmentIndex: 0, targetStart: 0, targetDuration: 1, value: "Normal", templateId: "", proprietary: false, automaticCaption: false, fontSize: 32, color: "#fff", textAlpha: 1, backgroundColor: "#000", backgroundAlpha: 0, borderColor: "#000", borderWidth: 0, x: 540, y: 960 },
      { trackIndex: 0, segmentIndex: 1, targetStart: 1, targetDuration: 1, value: "Template", templateId: "template-1", proprietary: true, automaticCaption: false, fontSize: 32, color: "#fff", textAlpha: 1, backgroundColor: "#000", backgroundAlpha: 0, borderColor: "#000", borderWidth: 0, x: 540, y: 960 },
    ],
    automaticCaptionCount: 0,
    sourcePaths: [],
    missingSources: [],
    blockers: ["Un modèle CapCut propriétaire est actif."],
    warnings: [],
    nonPortableElements: [{ kind: "text-template", group: "text_templates", id: "template-1", name: "Template", status: "left-intact", reason: "CapCut" }],
    unknownElements: [],
  };
  const manifest = buildCapcutReuseManifest(plan);
  assert.equal(manifest.counts.portable, 1);
  assert.equal(manifest.portable[0].value, "Normal");
  assert.equal(manifest.nonPortable[0].status, "left-intact");
  assert.match(manifest.policy, /never modified/);
});

test("the reuse manifest fails closed for a future schema or material group", () => {
  const plan = buildCapcutExportPlan({ version: 999999, duration: 1_000_000, materials: { future_magic: [{ id: "future-1" }] }, tracks: [] }, { draftId: "future", name: "future" });
  const manifest = buildCapcutReuseManifest(plan);
  assert.equal(manifest.status, "unknown");
  assert.ok(manifest.unknown.some((entry) => entry.kind === "schema"));
  assert.ok(manifest.unknown.some((entry) => entry.group === "future_magic"));
  assert.equal(manifest.portable.length, 0);
});

test("the reuse manifest flags an unresolved timeline material instead of treating it as portable", () => {
  const plan = buildCapcutExportPlan({
    version: 360000,
    duration: 1_000_000,
    fps: 30,
    canvas_config: { width: 1080, height: 1920 },
    materials: { texts: [] },
    tracks: [{ type: "text", segments: [{ material_id: "missing-text", target_timerange: { start: 0, duration: 1_000_000 } }] }],
  }, { draftId: "missing", name: "missing" });
  const manifest = buildCapcutReuseManifest(plan);
  assert.equal(manifest.portable.length, 0);
  assert.equal(manifest.status, "unknown");
  assert.ok(manifest.unknown.some((entry) => entry.kind === "material-reference" && entry.group === "texts"));
});

test("the reuse manifest leaves known unsupported track types intact", () => {
  const plan = buildCapcutExportPlan({
    version: 360000,
    duration: 1_000_000,
    fps: 30,
    canvas_config: { width: 1080, height: 1920 },
    materials: {},
    tracks: [{ type: "filter", segments: [{ target_timerange: { start: 0, duration: 1_000_000 } }] }],
  }, { draftId: "filter", name: "filter" });
  const manifest = buildCapcutReuseManifest(plan);
  assert.equal(manifest.unknown.length, 0);
  assert.ok(manifest.nonPortable.some((entry) => entry.kind === "track" && entry.group === "filter"));
  assert.ok(manifest.warnings.some((warning) => /piste/i.test(warning)));
});

test("the exporter refuses approximation modes instead of replacing CapCut elements", () => {
  const sourcePath = `${process.cwd()}\\package.json`;
  const data = {
    version: 360000,
    duration: 1_000_000,
    fps: 30,
    canvas_config: { width: 1080, height: 1920 },
    materials: {
      videos: [{ id: "video-1", path: sourcePath }],
      texts: [{ id: "text-1", content: JSON.stringify({ text: "LUCK" }), text_size: 30 }],
      text_templates: [{
        id: "template-1",
        name: "Blue glow",
        text_info_resources: [{
          text_material_id: "text-1",
          attach_info: { clip: { scale: { x: 3, y: 3 }, transform: { x: 0, y: 0 } } },
          extra_material_refs: ["effect-1", "animation-1"],
        }],
      }],
      effects: [{ id: "effect-1" }],
      material_animations: [{ id: "animation-1", animations: [{ type: "in", duration: 1_000_000 }] }],
    },
    tracks: [
      { type: "video", segments: [{ material_id: "video-1", target_timerange: { start: 0, duration: 1_000_000 }, source_timerange: { start: 0, duration: 1_000_000 } }] },
      { type: "text", segments: [{ material_id: "template-1", target_timerange: { start: 0, duration: 1_000_000 }, extra_material_refs: ["effect-1", "animation-1"] }] },
    ],
  };
  const strict = buildCapcutExportPlan(data, { draftId: "strict", name: "strict" }, { resolution: "720p", quality: "standard" });
  assert.equal(strict.textSegments.length, 1);
  assert.equal(strict.textSegments[0].value, "LUCK");
  assert.equal(strict.textSegments[0].templateId, "template-1");
  assert.equal(strict.textSegments[0].textMaterialId, "text-1");
  assert.doesNotMatch(strict.warnings.join("\n"), /Texte 2\.1 est vide/i);
  assert.ok(strict.blockers.some((message) => /propriétaire|effets visuels/i.test(message)));
  assert.throws(
    () => buildCapcutExportPlan(data, { draftId: "recovery", name: "recovery" }, { resolution: "720p", quality: "standard", mode: "recovery" }),
    /mode de récupération approximatif est désactivé/i,
  );
});

test("the plan identifies recognition-backed automatic captions as native-entitlement signals", () => {
  const sourcePath = `${process.cwd()}\\package.json`;
  const data = {
    version: 360000,
    duration: 1_000_000,
    fps: 30,
    canvas_config: { width: 1080, height: 1920 },
    materials: {
      videos: [{ id: "video-1", path: sourcePath }],
      texts: [{ id: "caption-1", type: "subtitle", recognize_task_id: "recognition-task", content: JSON.stringify({ text: "salut" }) }],
    },
    tracks: [
      { type: "video", segments: [{ material_id: "video-1", target_timerange: { start: 0, duration: 1_000_000 }, source_timerange: { start: 0, duration: 1_000_000 } }] },
      { type: "text", segments: [{ material_id: "caption-1", target_timerange: { start: 0, duration: 1_000_000 } }] },
    ],
  };
  const plan = buildCapcutExportPlan(data, { draftId: "captions", name: "captions" }, { resolution: "720p", quality: "standard" });
  assert.equal(plan.automaticCaptionCount, 1);
  assert.ok(plan.blockers.some((message) => /légende.*automatique.*reconnaissance/i.test(message)));
});

test("the reuse plan detects referenced subtitle text after CapCut strips recognition metadata", () => {
  const data = {
    version: 360000,
    duration: 2_000_000,
    fps: 30,
    canvas_config: { width: 1080, height: 1920 },
    materials: {
      texts: [{ id: "caption-1", type: "subtitle", recognize_task_id: "", recognize_text: "salut", content: JSON.stringify({ text: "salut" }) }],
    },
    tracks: [{ type: "text", segments: [{ material_id: "caption-1", target_timerange: { start: 250_000, duration: 1_250_000 } }] }],
  };
  const plan = buildCapcutExportPlan(data, { draftId: "captions-without-task", name: "captions-without-task" }, { resolution: "720p", quality: "standard" });
  assert.equal(plan.automaticCaptionCount, 1);
  assert.equal(plan.textSegments[0].automaticCaption, true);
  assert.equal(plan.textSegments[0].targetStart, 0.25);
  assert.equal(plan.textSegments[0].targetDuration, 1.25);
  assert.doesNotMatch(plan.blockers.join("\n"), /issues de la reconnaissance CapCut/i);
});

test("the free handoff keeps automatic-caption text and timing in a standard SRT", () => {
  const srt = buildCapcutCaptionSrt({ textSegments: [
    { value: "Bonjour", targetStart: 0.125, targetDuration: 0.875, automaticCaption: true, trackIndex: 1, segmentIndex: 0 },
    { value: "Titre à exclure", targetStart: 1, targetDuration: 1, automaticCaption: false, trackIndex: 2, segmentIndex: 0 },
    { value: "le monde", targetStart: 1.2, targetDuration: 0.8, automaticCaption: true, trackIndex: 1, segmentIndex: 1 },
  ] });
  assert.match(srt, /00:00:00,125 --> 00:00:01,000\nBonjour/);
  assert.match(srt, /00:00:01,200 --> 00:00:02,000\nle monde/);
  assert.doesNotMatch(srt, /Titre à exclure/);
});

test("the senior plan audit rejects overlaps and missing media before FFmpeg", () => {
  const plan = {
    duration: 4,
    width: 720,
    height: 1280,
    fps: 30,
    sourcePaths: ["C:/definitely-missing-capcut-source.mp4"],
    videoSegments: [{ sourcePath: "C:/definitely-missing-capcut-source.mp4", speed: 1 }],
    audioSegments: [],
    blockers: [],
    timeline: [
      { kind: "video", targetStart: 0, targetDuration: 3, sourcePath: "C:/definitely-missing-capcut-source.mp4", speed: 1 },
      { kind: "video", targetStart: 2, targetDuration: 2, sourcePath: "C:/definitely-missing-capcut-source.mp4", speed: 1 },
    ],
  };
  const audit = auditCapcutExportPlan(plan);
  assert.equal(audit.status, "failed");
  assert.ok(audit.errors.some((message) => /manquant|introuvable/i.test(message)));
  assert.ok(audit.checks.some((check) => check.name === "timeline-coverage" && check.status === "failed"));
});

test("the exporter records automatic-repair and output-audit contracts", async () => {
  const service = await readFile(new URL("../tools/capcut-export-service.mjs", import.meta.url), "utf8");
  assert.match(service, /MAX_AUTO_REPAIRS/);
  assert.match(service, /auditCapcutExportPlan/);
  assert.match(service, /auditCapcutExportOutput/);
  assert.match(service, /Correction automatique/);
  assert.match(service, /attemptCount/);
  assert.match(service, /full-decode/);
  assert.match(service, /sourceFingerprint/);
  assert.match(service, /hydratePersistedJob/);
});

test("the deep audit separates safe numeric repairs from creative blockers", () => {
  const sourcePath = `${process.cwd()}\\package.json`;
  const plan = {
    duration: 2,
    width: 720,
    height: 1280,
    fps: 30,
    sourcePaths: [sourcePath],
    videoSegments: [{ sourcePath, targetStart: -0.01, targetDuration: 1, sourceStart: -0.01, sourceDuration: 1.01, speed: 1 }],
    audioSegments: [],
    textSegments: [],
    blockers: [],
    timeline: [{ kind: "video", sourcePath, targetStart: -0.01, targetDuration: 1, sourceStart: -0.01, sourceDuration: 1.01, speed: 1 }, { kind: "gap", targetStart: 1, targetDuration: 1 }],
  };
  const sourceMetadata = new Map([[sourcePath, { readable: true, hasVideo: true, hasAudio: false, duration: 1, width: 720, height: 1280 }]]);
  const audit = auditCapcutExportPlan(plan, sourceMetadata);
  assert.equal(audit.status, "failed");
  assert.equal(audit.autoRepairable, true);
  const repaired = repairCapcutExportPlan(plan, sourceMetadata);
  assert.equal(repaired.unresolved.length, 0);
  assert.ok(repaired.corrections.length >= 2);
  assert.equal(auditCapcutExportPlan(repaired.plan, sourceMetadata).status, "passed");
});

test("the deep audit never marks a proprietary CapCut feature as automatically repairable", () => {
  const plan = {
    duration: 1,
    width: 720,
    height: 1280,
    fps: 30,
    sourcePaths: [],
    videoSegments: [],
    audioSegments: [],
    textSegments: [],
    timeline: [{ kind: "gap", targetStart: 0, targetDuration: 1 }],
    blockers: ["Un effet CapCut propriétaire est actif."],
  };
  const audit = auditCapcutExportPlan(plan);
  assert.equal(audit.status, "failed");
  assert.equal(audit.autoRepairable, false);
  assert.ok(audit.errors.some((message) => /propriétaire/i.test(message)));
});
