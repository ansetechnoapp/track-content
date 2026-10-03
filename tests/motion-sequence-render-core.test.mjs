import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import test from "node:test";
import {
  assertMotionRequestFingerprint,
  buildMotionSequenceCompositionProps,
  motionSnapshotSha256,
  normalizeMotionSequenceRequest,
  validateMotionSequenceSnapshot,
} from "../tools/motion-sequence-render-core.mjs";

const catalog = JSON.parse(await readFile(new URL("../native/track-content-desktop/resources/motion-catalog.v1.json", import.meta.url), "utf8"));
const requestId = "b89c4c5e-4621-4f55-befc-6f5098b7efae";

function snapshot(overrides = {}) {
  return {
    schema_version: 1,
    project_id: "project-local",
    selected_key: "intro",
    montage: [],
    format: "9:16",
    active_view: "editor",
    drafts: {},
    ...overrides,
  };
}

function request(value = snapshot()) {
  return {
    format: "track-content-motion-sequence-render-v1",
    schema_version: 1,
    request_id: requestId,
    project_id: "project-local",
    expected_revision: 4,
    snapshot: value,
  };
}

test("Motion sequence request is versioned, project-bound, and closed", () => {
  const value = request();
  assert.equal(normalizeMotionSequenceRequest(value, "project-local").request_id, requestId);
  assert.throws(() => normalizeMotionSequenceRequest(value, "other-project"), /ne correspond pas/);
  assert.throws(() => normalizeMotionSequenceRequest({ ...value, unlisted: true }), /non autorisé/);
  assert.throws(() => normalizeMotionSequenceRequest({ ...value, request_id: "not-an-uuid" }), /UUID v4/);
});

test("snapshot fingerprint uses the exact JSON representation shared by preflight and render", () => {
  const value = snapshot({ selected_key: "quote", format: "1:1" });
  const expected = createHash("sha256").update(JSON.stringify(value)).digest("hex");
  assert.equal(motionSnapshotSha256(value), expected);
  assert.notEqual(motionSnapshotSha256({ ...value, format: "9:16" }), expected);
});

test("render refuses a missing or stale exact-file preflight fingerprint", () => {
  const fingerprint = "a".repeat(64);
  assert.doesNotThrow(() => assertMotionRequestFingerprint(fingerprint, fingerprint.toUpperCase()));
  assert.throws(() => assertMotionRequestFingerprint("", fingerprint), /SHA-256 complet/);
  assert.throws(() => assertMotionRequestFingerprint(fingerprint, "b".repeat(64)), /a changé depuis le précontrôle approuvé/);
});

test("montage uses each scene's text and duration and the selected scene's global visual controls", () => {
  const value = snapshot({
    selected_key: "intro",
    montage: ["quote", "intro"],
    active_view: "montage",
    format: "16:9",
    drafts: {
      intro: {
        values: { headline: "GLOBAL SELECTED" }, duration: 8, style_variant: 1, palette_index: 1,
        font: "Sora", background_mode: "solid", background_color: "#112233", accent_color: "#abcdef",
        secondary_color: "#fedcba", animation_mode: "spring", intensity: 84, transparent: false,
        image: null, video: null, audio: null,
      },
      quote: {
        values: { headline: "SCENE TEXT" }, duration: 2, style_variant: 2, palette_index: 0,
        font: "Space Grotesk", background_mode: "gradient", background_color: "#010203", accent_color: "#111111",
        secondary_color: "#222222", animation_mode: "snappy", intensity: 72, transparent: false,
        image: null, video: null, audio: null,
      },
    },
  });
  const result = buildMotionSequenceCompositionProps(request(value), catalog);
  assert.deepEqual(result.sceneKeys, ["quote", "intro"]);
  assert.deepEqual(result.props.entries.map((entry) => entry.values.headline), ["SCENE TEXT", "GLOBAL SELECTED"]);
  assert.deepEqual(result.props.entries.map((entry) => entry.durationSeconds), [2, 8]);
  assert.equal(result.width, 1280);
  assert.equal(result.height, 720);
  assert.equal(result.fps, 30);
  assert.equal(result.durationInFrames, 300);
  assert.equal(result.props.palette.background, catalog.palettes[1].background);
  assert.equal(result.props.accent, "#abcdef");
  assert.equal(result.props.font, "Sora");
  assert.equal(result.props.backgroundMode, "solid");
});

test("missing drafts use the same sequence defaults and clamp export durations to the web range", () => {
  const value = snapshot({ montage: ["quote"], active_view: "montage" });
  const result = buildMotionSequenceCompositionProps(request(value), catalog);
  assert.equal(result.props.entries[0].values.headline, "LE BON OUTIL CHANGE TOUT.");
  assert.equal(result.durationInFrames, Math.round(4.2 * 30));
  assert.equal(result.width, 720);
  assert.equal(result.height, 1280);
});

test("video and audio are included only for the selected editor draft", () => {
  const video = { storage_ref: "motion-media/0123456789abcdef/house.mp4", name: "house.mp4", sha256: "a".repeat(64), size_bytes: 128 };
  const audio = { storage_ref: "motion-media/0123456789abcdef/voice.mp3", name: "voice.mp3", sha256: "b".repeat(64), size_bytes: 96 };
  const draft = {
    values: { headline: "Maison" }, duration: 5, style_variant: 1, palette_index: 0,
    font: "Space Grotesk", background_mode: "gradient", background_color: "#080a12", accent_color: "#ff385c",
    secondary_color: "#00d4ff", animation_mode: "smooth", intensity: 72, transparent: false,
    image: null, video, audio,
  };
  const editorRequest = request(snapshot({ selected_key: "house-5s-pro", drafts: { "house-5s-pro": draft } }));
  const editor = buildMotionSequenceCompositionProps(editorRequest, catalog, { video: "http://127.0.0.1/video", audio: "http://127.0.0.1/audio" });
  assert.equal(editor.props.houseVideoUrl, "http://127.0.0.1/video");
  assert.equal(editor.props.audioUrl, "http://127.0.0.1/audio");
  assert.equal(editor.transparent, false);
  const montageRequest = request(snapshot({ selected_key: "house-5s-pro", montage: ["house-5s-pro"], active_view: "montage", drafts: { "house-5s-pro": draft } }));
  const montage = buildMotionSequenceCompositionProps(montageRequest, catalog, { video: "http://127.0.0.1/video", audio: "http://127.0.0.1/audio" });
  assert.equal(montage.props.houseVideoUrl, "");
  assert.equal(montage.props.audioUrl, "http://127.0.0.1/audio");
});

test("snapshot validation rejects stale project identity, empty montages and traversal media", () => {
  assert.throws(() => validateMotionSequenceSnapshot(snapshot(), "other-project", catalog), /projectId/);
  assert.throws(() => validateMotionSequenceSnapshot(snapshot({ active_view: "montage" }), "project-local", catalog), /au moins une séquence/);
  const badDraft = {
    values: {}, duration: 3.2, style_variant: 1, palette_index: 0, font: "Space Grotesk",
    background_mode: "gradient", background_color: "#080a12", accent_color: "#ff385c", secondary_color: "#00d4ff",
    animation_mode: "smooth", intensity: 72, transparent: false,
    image: { storage_ref: "motion-media/0123456789abcdef/../../outside.png", name: "outside.png", sha256: "c".repeat(64), size_bytes: 10 },
  };
  assert.throws(() => validateMotionSequenceSnapshot(snapshot({ drafts: { intro: badDraft } }), "project-local", catalog), /chemin interdit/);
});
