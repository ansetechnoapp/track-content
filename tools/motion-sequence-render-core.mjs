import { createHash } from "node:crypto";
import path from "node:path";

const PROJECT_ID = /^[A-Za-z0-9][A-Za-z0-9._-]{0,119}$/;
const REQUEST_ID = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i;
const SHA256 = /^[0-9a-f]{64}$/i;
const COLOR = /^#[0-9a-f]{6}$/i;
export function assertStrictObject(value, keys, label) {
  if (!value || typeof value !== "object" || Array.isArray(value)) throw new Error(`${label} doit être un objet JSON.`);
  const unknown = Object.keys(value).filter((key) => !keys.includes(key));
  if (unknown.length) throw new Error(`${label} contient un champ non autorisé : ${unknown.join(", ")}.`);
}

export function motionSnapshotSha256(snapshot) {
  return createHash("sha256").update(JSON.stringify(snapshot)).digest("hex");
}

export function assertMotionRequestFingerprint(expected, actual) {
  if (typeof expected !== "string" || !SHA256.test(expected) || typeof actual !== "string" || !SHA256.test(actual)) {
    throw new Error("Le précontrôle Motion doit fournir le SHA-256 complet du fichier de demande.");
  }
  if (expected.toLowerCase() !== actual.toLowerCase()) {
    throw new Error("Le fichier de demande Motion a changé depuis le précontrôle approuvé; relancez le précontrôle.");
  }
}

function safeColor(value, label) {
  if (typeof value !== "string" || !COLOR.test(value)) throw new Error(`${label} doit être une couleur hexadécimale #RRGGBB.`);
}

function defaultValues(sequence) {
  const key = sequence.key;
  const values = {
    eyebrow: sequence.family === "Intros" ? "HOOK D'OUVERTURE" : sequence.family.toUpperCase(),
    headline: key === "chapter" ? "CHAPITRE 01" : ["countdown", "suspense"].includes(key) ? "3" : "ATTENDS.",
    support: ["quiz", "audience-question"].includes(key) ? "Et toi, tu en penses quoi ?" : "Ce que tu vas voir change tout",
    label: "Nouveau projet",
    value: key === "goal" ? "72%" : key === "followers" ? "12 480" : "42%",
    items: "Idée\nCréation\nPublication",
    left: "OPTION A",
    right: "OPTION B",
    leftValue: "72%",
    rightValue: "28%",
    cta: "S'abonner",
    handle: "@trackcontent",
    author: "Kevin · créateur",
    character: "👩",
  };
  if (key === "house-5s-pro") Object.assign(values, {
    eyebrow: "PROJET MAISON · 5 S", headline: "UNE MAISON / QUI BOUGE.",
    support: "De l'idée à la visite, en un mouvement.", label: "TRAJECTOIRE 01",
  });
  if (key === "quote") values.headline = "LE BON OUTIL CHANGE TOUT.";
  if (["kinetic", "impact", "stacked"].includes(key)) values.headline = "MOTION DESIGN";
  if (key === "typewriter") values.headline = "Créer plus vite.";
  if (["quiz", "audience-question"].includes(key)) values.headline = "Quelle est ta réponse ?";
  if (key === "testimonial") values.headline = "Une expérience fluide.";
  if (key === "split-image-text") values.headline = "Avant de publier";
  return values;
}

function defaultDraft(sequence, catalog) {
  const palette = catalog.palettes[0];
  return {
    values: defaultValues(sequence), duration: sequence.duration, style_variant: 1, palette_index: 0,
    font: catalog.fonts[0], background_mode: "gradient", background_color: palette.background,
    accent_color: palette.colors[0], secondary_color: palette.colors[3], animation_mode: "smooth",
    intensity: 72, transparent: false, image: null, video: null, audio: null,
  };
}

function validateAsset(asset, label) {
  if (asset === null || asset === undefined) return;
  assertStrictObject(asset, ["storage_ref", "name", "sha256", "size_bytes"], label);
  if (typeof asset.storage_ref !== "string" || !asset.storage_ref.replaceAll("\\", "/").startsWith("motion-media/")) throw new Error(`${label}.storage_ref sort du dossier médias Motion.`);
  const components = asset.storage_ref.replaceAll("\\", "/").split("/");
  if (components.some((part) => !part || part === "." || part === "..") || path.posix.isAbsolute(asset.storage_ref.replaceAll("\\", "/")) || asset.storage_ref.includes(":")) {
    throw new Error(`${label}.storage_ref contient un chemin interdit.`);
  }
  if (typeof asset.name !== "string" || !asset.name || asset.name.length > 240 || /[\\/:]/.test(asset.name)) throw new Error(`${label}.name invalide.`);
  if (typeof asset.sha256 !== "string" || !SHA256.test(asset.sha256)) throw new Error(`${label}.sha256 invalide.`);
  if (!Number.isSafeInteger(asset.size_bytes) || asset.size_bytes < 1) throw new Error(`${label}.size_bytes invalide.`);
}

export function normalizeMotionSequenceRequest(request, expectedProjectId = "") {
  assertStrictObject(request, ["format", "schema_version", "request_id", "project_id", "expected_revision", "snapshot"], "request");
  if (request.format !== "track-content-motion-sequence-render-v1" || request.schema_version !== 1) throw new Error("Format de demande de rendu Motion inconnu.");
  if (typeof request.request_id !== "string" || !REQUEST_ID.test(request.request_id)) throw new Error("request_id doit être un UUID v4.");
  if (typeof request.project_id !== "string" || !PROJECT_ID.test(request.project_id)) throw new Error("project_id natif invalide.");
  if (expectedProjectId && expectedProjectId !== request.project_id) throw new Error("project_id ne correspond pas au projet approuvé par Desktop.");
  if (!Number.isSafeInteger(request.expected_revision) || request.expected_revision < 0) throw new Error("expected_revision doit être un entier positif ou nul.");
  return request;
}

export function validateMotionSequenceSnapshot(snapshot, projectId, catalog) {
  assertStrictObject(snapshot, ["schema_version", "project_id", "selected_key", "montage", "format", "active_view", "drafts"], "snapshot");
  if (snapshot.schema_version !== 1 || snapshot.project_id !== projectId) throw new Error("La version ou le projectId du brouillon Motion ne correspond pas à la demande.");
  const sequenceByKey = new Map(catalog.sequences.map((sequence) => [sequence.key, sequence]));
  if (typeof snapshot.selected_key !== "string" || !sequenceByKey.has(snapshot.selected_key)) throw new Error("Choisissez une séquence Motion présente dans le catalogue.");
  if (!catalog.formats.includes(snapshot.format)) throw new Error("Le format Motion n’existe pas dans le catalogue livré.");
  if (!["editor", "montage"].includes(snapshot.active_view)) throw new Error("La vue Motion doit être editor ou montage.");
  if (!Array.isArray(snapshot.montage) || snapshot.montage.length > 100 || snapshot.montage.some((key) => typeof key !== "string" || !sequenceByKey.has(key))) throw new Error("Le montage contient une séquence inconnue ou dépasse 100 scènes.");
  if (!snapshot.drafts || typeof snapshot.drafts !== "object" || Array.isArray(snapshot.drafts)) throw new Error("drafts Motion doit être un objet indexé par séquence.");
  if (snapshot.active_view === "montage" && snapshot.montage.length === 0) throw new Error("Ajoutez au moins une séquence au montage avant le rendu.");
  for (const [key, draft] of Object.entries(snapshot.drafts)) {
    const sequence = sequenceByKey.get(key);
    if (!sequence) throw new Error(`Le brouillon ${key} n’existe pas dans le catalogue Motion.`);
    assertStrictObject(draft, ["values", "duration", "style_variant", "palette_index", "font", "background_mode", "background_color", "accent_color", "secondary_color", "animation_mode", "intensity", "transparent", "image", "video", "audio"], `drafts.${key}`);
    if (!Number.isFinite(draft.duration) || draft.duration < 1 || draft.duration > 8) throw new Error(`La durée Motion ${key} est invalide.`);
    if (!Number.isInteger(draft.style_variant) || draft.style_variant < 1 || draft.style_variant > 6) throw new Error(`La variante de style ${key} est invalide.`);
    if (!Number.isInteger(draft.palette_index) || draft.palette_index < 0 || draft.palette_index >= catalog.palettes.length) throw new Error(`La palette ${key} est invalide.`);
    if (!catalog.fonts.includes(draft.font) || !catalog.background_modes.includes(draft.background_mode) || !catalog.animation_modes.includes(draft.animation_mode)) throw new Error(`La police, le fond ou l’animation de ${key} ne figure pas dans le catalogue.`);
    if (!Number.isInteger(draft.intensity) || draft.intensity < 10 || draft.intensity > 100 || typeof draft.transparent !== "boolean") throw new Error(`Les réglages Motion de ${key} sont invalides.`);
    for (const [field, color] of [["background_color", draft.background_color], ["accent_color", draft.accent_color], ["secondary_color", draft.secondary_color]]) safeColor(color, `drafts.${key}.${field}`);
    if (!draft.values || typeof draft.values !== "object" || Array.isArray(draft.values) || Object.values(draft.values).some((value) => typeof value !== "string" || value.length > 2000)) throw new Error(`Les valeurs de texte ${key} sont invalides.`);
    validateAsset(draft.image, `drafts.${key}.image`);
    validateAsset(draft.video, `drafts.${key}.video`);
    validateAsset(draft.audio, `drafts.${key}.audio`);
  }
  return { sequenceByKey };
}

function renderFrames(durationSeconds) {
  return Math.max(1, Math.round(Math.max(1.5, Math.min(8, durationSeconds)) * 30));
}

export function buildMotionSequenceCompositionProps(request, catalog, mediaUrls = {}) {
  const { snapshot } = request;
  validateMotionSequenceSnapshot(snapshot, request.project_id, catalog);
  const selectedSequence = catalog.sequences.find((sequence) => sequence.key === snapshot.selected_key);
  const selectedDraft = snapshot.drafts[snapshot.selected_key] || defaultDraft(selectedSequence, catalog);
  const sceneKeys = snapshot.active_view === "montage" ? snapshot.montage : [snapshot.selected_key];
  const entries = sceneKeys.map((key) => {
    const sequence = catalog.sequences.find((item) => item.key === key);
    const draft = snapshot.drafts[key] || defaultDraft(sequence, catalog);
    return { sequence, values: draft.values, durationSeconds: draft.duration };
  });
  const palette = catalog.palettes[selectedDraft.palette_index];
  const houseVideo = snapshot.active_view === "editor" && snapshot.selected_key === "house-5s-pro" && selectedDraft.video ? mediaUrls.video || "" : "";
  const transparent = !houseVideo && (selectedDraft.background_mode === "transparent" || selectedDraft.transparent);
  const durationInFrames = entries.reduce((sum, entry) => sum + renderFrames(entry.durationSeconds), 0);
  const [width, height] = snapshot.format === "16:9" ? [1280, 720] : snapshot.format === "1:1" ? [720, 720] : [720, 1280];
  return {
    props: {
      format: snapshot.format, entries, palette: { background: palette.background },
      accent: selectedDraft.accent_color, secondary: selectedDraft.secondary_color,
      font: selectedDraft.font, backgroundMode: selectedDraft.background_mode,
      backgroundColor: selectedDraft.background_color, animationMode: selectedDraft.animation_mode,
      intensity: selectedDraft.intensity, transparent,
      audioUrl: selectedDraft.audio ? mediaUrls.audio || "" : "",
      houseVideoUrl: houseVideo,
    },
    sceneKeys,
    width,
    height,
    fps: 30,
    durationInFrames,
    durationSeconds: durationInFrames / 30,
    transparent,
  };
}

