export const TAXONOMY_VERSION = 1;

export const NARRATIVE_ROLES = Object.freeze([
  "hook",
  "setup",
  "proof",
  "metric",
  "comparison",
  "diagram",
  "quote",
  "outro",
  "cta",
]);

export const MOTION_ENERGIES = Object.freeze([
  "kinetic",
  "snappy",
  "calm",
  "editorial",
  "cinematic",
]);

export const MEDIA_MODES = Object.freeze([
  "text-only",
  "graphic-only",
  "needs-image",
  "needs-broll",
  "hybrid",
]);

const NARRATIVE_ALIASES = Object.freeze({
  accroche: "hook",
  introduction: "setup",
  preuve: "proof",
  chiffre: "metric",
  comparaison: "comparison",
  diagramme: "diagram",
  citation: "quote",
  conclusion: "outro",
  "call-to-action": "cta",
});

const MOTION_ALIASES = Object.freeze({
  rapide: "snappy",
  dynamique: "kinetic",
  calme: "calm",
  éditorial: "editorial",
  cinematique: "cinematic",
});

const MEDIA_ALIASES = Object.freeze({
  texte: "text-only",
  graphique: "graphic-only",
  image: "needs-image",
  broll: "needs-broll",
  hybride: "hybrid",
});

function normalizeToken(value) {
  return String(value || "")
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/gu, "")
    .toLowerCase()
    .trim()
    .replace(/_/gu, "-")
    .replace(/\s+/gu, "-");
}

function normalizeOne(value, allowed, aliases, label) {
  const token = normalizeToken(value);
  const normalized = aliases[token] || token;
  if (!allowed.includes(normalized)) {
    throw new Error(`${label} inconnu : ${value}. Valeurs autorisées : ${allowed.join(", ")}.`);
  }
  return normalized;
}

export function normalizeNarrativeRole(value) {
  return normalizeOne(value, NARRATIVE_ROLES, NARRATIVE_ALIASES, "Rôle narratif");
}

export function normalizeMotionEnergy(value) {
  return normalizeOne(value, MOTION_ENERGIES, MOTION_ALIASES, "Énergie motion");
}

export function normalizeMediaMode(value) {
  return normalizeOne(value, MEDIA_MODES, MEDIA_ALIASES, "Mode média");
}

export function templateTaxonomy({ narrativeRole = "hook", motionEnergy = "kinetic", mediaMode = "graphic-only" } = {}) {
  return Object.freeze({
    taxonomyVersion: TAXONOMY_VERSION,
    narrativeRole: normalizeNarrativeRole(narrativeRole),
    motionEnergy: normalizeMotionEnergy(motionEnergy),
    mediaMode: normalizeMediaMode(mediaMode),
  });
}
