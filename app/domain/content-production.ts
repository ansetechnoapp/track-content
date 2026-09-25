import { RENOVATION_VIDEO_ASSETS } from "./renovation-video-prompts.ts";
import { emptyWorkflow, parseWorkflow, parseOrigin, type ProductionWorkflow, type ProjectOrigin } from "./production-workflow.ts";
import { parseVideoComparisonProject, type VideoComparisonProject } from "./video-comparison.ts";
import {
  computeProjectClassification,
  mergeProjectMediaCatalog,
  parseMediaList,
  type ContentMediaRecord,
  type ProjectClassificationSummary,
} from "./content-media.ts";
import { parseProductionIntent, type ProductionIntent } from "./production-intent.ts";

export type ProductionStageId =
  | "idea"
  | "niche"
  | "type"
  | "rights"
  | "brief"
  | "script"
  | "prompts"
  | "images"
  | "animation"
  | "voice"
  | "capcut"
  | "quality"
  | "publication";

export type ProductionStatus = "idee" | "brief" | "a-generer" | "genere" | "a-verifier" | "valide" | "monte" | "publie";
export type ProductionRole = "cœur" | "adjacent" | "expérimentation";
export type RightsChoice = "creation-originale" | "owned" | "licensed" | "public-domain" | "permission-pending" | "unknown";
export type AssetStatus = "à documenter" | "à vérifier" | "validée" | "rejetée";
/** Provenance opérationnelle du média, utilisée par les outils de variation visuelle. */
export type ContentOrigin = "original" | "reused" | "mixed" | "unclassified";

export const CONTENT_ORIGIN_OPTIONS: Array<{ value: Exclude<ContentOrigin, "unclassified">; label: string; detail: string }> = [
  { value: "original", label: "Contenu original", detail: "Aucun traitement miroir automatique." },
  { value: "reused", label: "Contenu réutilisé", detail: "Les vidéos visibles sont surveillées et retournées horizontalement." },
  { value: "mixed", label: "Projet mixte", detail: "Chaque média réutilisé sera marqué avant la surveillance." },
];

export type ProductionScene = {
  id: string;
  order: number;
  title: string;
  function: string;
  visual: string;
  duration: string;
};

export type ProductionAsset = {
  id: string;
  fileName: string;
  sceneId: string;
  generator: string;
  promptType: string;
  referenceAssetId: string;
  prompt: string;
  version: string;
  status: AssetStatus;
  src: string;
};

export type ProductionStage = {
  id: ProductionStageId;
  label: string;
  shortLabel: string;
  description: string;
  humanGate: boolean;
  status: ProductionStatus;
  done: boolean;
  humanValidated: boolean;
};

export type ProductionConnection = {
  id: string;
  sourceStageId: ProductionStageId;
  targetStageId: ProductionStageId;
};

/**
 * Liaison Studio ↔ projet Audacity (.aup3), versionnée et rétrocompatible :
 * un projet existant sans `audacityLink` reste valide. Un projet Audacity ne
 * peut être lié qu'à un seul projet Studio (unicité contrôlée côté domaine,
 * Redux, API et D1). Le titre doit être exactement identique au titre Studio.
 */
export type AudacityProjectLink = {
  projectPath: string;
  title: string;
  fingerprint: string;
  appVersion: string;
  linkedAt: string;
  lastSeenAt: string;
  selectedTrackId: string;
  selectedTrackName: string;
  watcherEnabled: boolean;
};

export type CapCutDraftLink = {
  draftId: string;
  /** Exact CapCut project title. It must equal the Studio project title. */
  label: string;
  linkedAt: string;
  relation: "created" | "linked";
};

/**
 * Return every CapCut draft id still referenced by a Studio project. The
 * comparison field is included for compatibility with projects created
 * before `capcutDrafts` became canonical.
 */
export function linkedCapCutDraftIds(project: Pick<ContentProductionProject, "capcutDrafts" | "comparison">): string[] {
  return [...new Set([
    ...(Array.isArray(project.capcutDrafts) ? project.capcutDrafts.map((draft) => String(draft.draftId || "").trim()) : []),
    String(project.comparison?.capcutDraftId || "").trim(),
  ].filter(Boolean))];
}

/**
 * Active Studio projects are usable only when their single canonical CapCut
 * relationship is present. Archived projects may temporarily have no link
 * when the linked CapCut draft disappeared outside Track Content.
 */
export function activeCapCutLinkRequirementError(
  project: Pick<ContentProductionProject, "archivedAt" | "title" | "capcutDrafts" | "comparison">,
): string | null {
  if (project.archivedAt) return null;
  const ids = linkedCapCutDraftIds(project);
  if (ids.length !== 1 || project.capcutDrafts.length !== 1) {
    return "Un projet Studio actif doit être lié à exactement un projet CapCut.";
  }
  if (project.capcutDrafts[0]?.draftId !== ids[0]) {
    return "La liaison CapCut canonique du projet Studio est invalide.";
  }
  if (project.capcutDrafts[0].label !== project.title) {
    return "Le titre du projet Studio doit être exactement identique au titre du projet CapCut lié.";
  }
  return null;
}

/**
 * Remove one external CapCut reference without changing the Studio content.
 * This is deliberately a pure operation so both the UI reconciliation and
 * tests use the same cleanup rules.
 */
export function detachCapCutDraft(project: ContentProductionProject, draftId: string): ContentProductionProject {
  const requested = String(draftId || "").trim();
  const comparison = project.comparison?.capcutDraftId === requested
    ? {
        ...project.comparison,
        planStatus: "brouillon" as const,
        capcutProjectPath: "",
        capcutDraftId: "",
        capcutCreatedAt: "",
        capcutTimelineProfile: undefined,
      }
    : project.comparison;
  return {
    ...project,
    capcutDrafts: project.capcutDrafts.filter((draft) => draft.draftId !== requested),
    comparison,
  };
}

/**
 * External deletion means the Studio dossier is no longer an active project,
 * but it remains recoverable from Archives. No new CapCut link is inferred.
 */
export function archiveAfterCapCutDeletion(project: ContentProductionProject, draftId: string, archivedAt: string): ContentProductionProject | null {
  if (!linkedCapCutDraftIds(project).includes(String(draftId || "").trim())) return null;
  const detached = detachCapCutDraft(project, draftId);
  // A valid project has one link, but clear the complete relationship on an
  // externally deleted project so malformed legacy metadata cannot survive in
  // Archives and later recreate a stale CapCut association.
  const comparison = detached.comparison?.capcutDraftId
    ? {
        ...detached.comparison,
        planStatus: "brouillon" as const,
        capcutProjectPath: "",
        capcutDraftId: "",
        capcutCreatedAt: "",
        capcutTimelineProfile: undefined,
      }
    : detached.comparison;
  return {
    ...detached,
    capcutDrafts: [],
    comparison,
    archivedAt,
    updatedAt: archivedAt,
  };
}

export type ContentProductionProject = {
  schemaVersion: 5;
  revision: number;
  origin: ProjectOrigin | null;
  /**
   * v4 : la classification du projet est calculée en lecture seule depuis ses
   * médias. Le champ `contentOrigin` v3 n'est plus écrit ; le parseur le
   * convertit en segments des médias existants à la restauration.
   */
  readonly classificationSummary: ProjectClassificationSummary;
  /** Catalogue de médias persistant du projet (autorité métier). */
  media: ContentMediaRecord[];
  /** Intention du parcours de création; distincte des classifications réelles du catalogue média. */
  productionIntent: ProductionIntent | null;
  workflow: ProductionWorkflow;
  publicationUrl: string;
  projectId: string;
  title: string;
  updatedAt: string;
  archivedAt: string | null;
  niche: string;
  editorialLine: string;
  role: ProductionRole;
  contentType: string;
  format: string;
  style: string;
  audience: string;
  promise: string;
  referenceUrl: string;
  rights: RightsChoice;
  rightsNote: string;
  script: string;
  storyboardNote: string;
  animationNote: string;
  voiceNote: string;
  voiceChecks: Record<string, boolean>;
  capcutNote: string;
  capcutDrafts: CapCutDraftLink[];
  /** Optional Audacity (.aup3) project link, versioned and backward compatible. */
  audacityLink: AudacityProjectLink | null;
  /** Optional preparation record for a two-video comparison edited manually in CapCut. */
  comparison: VideoComparisonProject | null;
  qualityChecks: Record<string, boolean>;
  publicationChannel: string;
  publicationNote: string;
  scenes: ProductionScene[];
  assets: ProductionAsset[];
  stages: ProductionStage[];
  connections: ProductionConnection[];
};

export const PRODUCTION_STAGE_DEFINITIONS: Array<Pick<ProductionStage, "id" | "label" | "shortLabel" | "description" | "humanGate">> = [
  { id: "idea", label: "Idée", shortLabel: "Idée", description: "Le point de départ éditorial.", humanGate: false },
  { id: "niche", label: "Niche + ligne éditoriale", shortLabel: "Niche", description: "Le sujet et la place de la vidéo dans la chaîne.", humanGate: false },
  { id: "type", label: "Type + format", shortLabel: "Format", description: "La promesse de visionnage et le support de diffusion.", humanGate: false },
  { id: "rights", label: "Référence + droits", shortLabel: "Droits", description: "La provenance et les limites d’utilisation.", humanGate: true },
  { id: "brief", label: "Brief + promesse", shortLabel: "Brief", description: "Le résultat attendu avant d’écrire.", humanGate: false },
  { id: "script", label: "Script + storyboard", shortLabel: "Écriture", description: "La narration et le découpage des plans.", humanGate: false },
  { id: "prompts", label: "Scènes + prompts", shortLabel: "Prompts", description: "Le registre qui relie chaque scène à son prompt.", humanGate: true },
  { id: "images", label: "Images générées", shortLabel: "Images", description: "Les assets produits, vérifiés et versionnés.", humanGate: true },
  { id: "animation", label: "Image → vidéo · Navigateur", shortLabel: "Vidéo IA", description: "Préparer manuellement les clips image-vers-vidéo dans le navigateur.", humanGate: true },
  { id: "voice", label: "Voix + sous-titres", shortLabel: "Voix", description: "La narration, le texte à l’écran et leur relecture.", humanGate: false },
  { id: "capcut", label: "Montage final · CapCut", shortLabel: "CapCut", description: "Le montage reste manuel dans CapCut.", humanGate: true },
  { id: "quality", label: "Contrôle qualité", shortLabel: "Qualité", description: "La vérification humaine avant export.", humanGate: true },
  { id: "publication", label: "Publication", shortLabel: "Publier", description: "Le passage final vers le canal choisi.", humanGate: true },
];

export const PRODUCTION_NICHES = [
  "Rénovation et restauration",
  "IA pratique",
  "Code et projets numériques",
  "Enquête et décryptage",
  "Finance pédagogique",
];

export const PRODUCTION_CONTENT_TYPES = [
  "Tutoriel",
  "Démonstration",
  "Transformation avant / après",
  "Récit documentaire",
  "Test comparatif",
  "Réaction documentée",
];

export const PRODUCTION_FORMATS = ["Vidéo verticale 9:16", "Short 9:16", "Vidéo longue 16:9"];

export const PRODUCTION_VOICE_CHECKS = [
  "La narration suit la durée des scènes",
  "Les sous-titres sont lisibles en 9:16",
  "La musique a une licence autorisant la publication",
] as const;

export function makeDefaultProductionProject(): ContentProductionProject {
  const scenes: ProductionScene[] = [
    { id: "scene-01", order: 1, title: "Déblaiement", function: "accroche", visual: "Les ouvriers retirent les planches et les gravats devant la maison abandonnée.", duration: "0–4 s" },
    { id: "scene-02", order: 2, title: "Retrait du lierre", function: "contexte", visual: "Retirer le lierre et révéler la pierre ancienne de la façade.", duration: "4–8 s" },
    { id: "scene-03", order: 3, title: "Réparation de la toiture", function: "progression", visual: "Poser une tuile et sécuriser la couverture de la maison.", duration: "8–12 s" },
    { id: "scene-04", order: 4, title: "Encadrement de fenêtre", function: "progression", visual: "Fixer un nouvel encadrement dans l’ouverture de l’étage.", duration: "12–16 s" },
    { id: "scene-05", order: 5, title: "Volets verts", function: "progression", visual: "Ajuster les volets verts sur la fenêtre restaurée.", duration: "16–20 s" },
    { id: "scene-06", order: 6, title: "Fenêtre du rez-de-chaussée", function: "progression", visual: "Maintenir et visser le nouvel encadrement de la fenêtre basse.", duration: "20–24 s" },
    { id: "scene-07", order: 7, title: "Porte d’entrée", function: "action", visual: "Ajuster la porte d’entrée avec deux personnes au travail.", duration: "24–28 s" },
    { id: "scene-08", order: 8, title: "Façade à la chaux", function: "transformation", visual: "Réparer la façade et faire apparaître la matière d’origine.", duration: "28–32 s" },
    { id: "scene-09", order: 9, title: "Intérieur et parquet", function: "transformation", visual: "Réparer l’intérieur et poser un parquet en bois récupéré.", duration: "32–37 s" },
    { id: "scene-10", order: 10, title: "Escalier en pierre", function: "progression", visual: "Construire les marches en pierre entre la maison et le ruisseau.", duration: "37–42 s" },
    { id: "scene-11", order: 11, title: "Terrasse et jardin", function: "progression", visual: "Construire la terrasse et planter les premières fleurs.", duration: "42–47 s" },
    { id: "scene-12", order: 12, title: "Révélation finale", function: "révélation", visual: "La maison terminée au crépuscule, cohérente avec son paysage.", duration: "47–54 s" },
  ];

  const assets: ProductionAsset[] = RENOVATION_VIDEO_ASSETS.map((asset) => ({ ...asset }));

  const stages: ProductionStage[] = PRODUCTION_STAGE_DEFINITIONS.map((definition) => ({
    ...definition,
    status: definition.id === "idea" ? "idee" : definition.id === "brief" ? "brief" : definition.id === "images" ? "genere" : "a-verifier",
    done: false,
    humanValidated: false,
  }));

  const connections: ProductionConnection[] = [
    { id: "idea-niche", sourceStageId: "idea", targetStageId: "niche" },
    { id: "idea-rights", sourceStageId: "idea", targetStageId: "rights" },
    { id: "niche-type", sourceStageId: "niche", targetStageId: "type" },
    { id: "rights-brief", sourceStageId: "rights", targetStageId: "brief" },
    { id: "type-brief", sourceStageId: "type", targetStageId: "brief" },
    { id: "brief-script", sourceStageId: "brief", targetStageId: "script" },
    { id: "brief-prompts", sourceStageId: "brief", targetStageId: "prompts" },
    { id: "script-prompts", sourceStageId: "script", targetStageId: "prompts" },
    { id: "script-voice", sourceStageId: "script", targetStageId: "voice" },
    { id: "prompts-images", sourceStageId: "prompts", targetStageId: "images" },
    { id: "images-animation", sourceStageId: "images", targetStageId: "animation" },
    { id: "animation-capcut", sourceStageId: "animation", targetStageId: "capcut" },
    { id: "voice-capcut", sourceStageId: "voice", targetStageId: "capcut" },
    { id: "capcut-quality", sourceStageId: "capcut", targetStageId: "quality" },
    { id: "quality-publication", sourceStageId: "quality", targetStageId: "publication" },
  ];

  const media = mergeProjectMediaCatalog([], assets, [], new Date().toISOString());
  return {
    schemaVersion: 5,
    revision: 0,
    origin: null,
    media,
    productionIntent: null,
    classificationSummary: computeProjectClassification(media),
    workflow: emptyWorkflow(),
    publicationUrl: "",
    projectId: "maison-renovee-verticale",
    title: "La maison oubliée reprend vie",
    updatedAt: new Date().toISOString(),
    archivedAt: null,
    niche: "Rénovation et restauration",
    editorialLine: "Bricolage et artisanat",
    role: "cœur",
    contentType: "Transformation avant / après",
    format: "Vidéo verticale 9:16",
    style: "Documentaire réaliste avec humains au travail",
    audience: "Curieux de rénovation, débutants et amateurs de savoir-faire manuel.",
    promise: "Suivre une transformation lisible, étape par étape, jusqu’à la révélation finale.",
    referenceUrl: "Création originale / aucune référence externe",
    rights: "creation-originale",
    rightsNote: "Images originales du projet. La fiche conserve le prompt vidéo exact associé à chaque image.",
    script: "Une maison abandonnée ne se répare pas en un seul geste.\n\nOn commence par vider, sécuriser et comprendre ce qui peut être sauvé. Puis viennent la toiture, les fenêtres et la porte : chaque étape rend la maison un peu plus habitable.\n\nLa façade révèle enfin sa pierre, le jardin reprend sa place, et la maison retrouve une lumière qui était là depuis le début.",
    storyboardNote: "Déblaiement → lierre → toiture → fenêtres → porte → façade → intérieur → escalier → terrasse → révélation finale. Plans courts, raccords de matière et gestes humains visibles.",
    animationNote: "Chaque clip image-vers-vidéo utilise un prompt autonome très détaillé : scène de référence, identité et position des deux ouvriers, vêtements, objets, actions minutées, caméra, physique et contraintes. Chaque prompt contient aussi une transition sortante vers l’image suivante. Générer manuellement 4 à 6 secondes par image, puis contrôler le raccord dans CapCut. La transition entre deux états peut être un match cut motivé par le mouvement ou un fondu court ; ne jamais demander au générateur de rénover ou de métamorphoser la maison instantanément.",
    voiceNote: "Voix off calme, phrases courtes, sous-titres relus dans CapCut. Utiliser uniquement une musique autorisée.",
    voiceChecks: Object.fromEntries(PRODUCTION_VOICE_CHECKS.map((label) => [label, false])),
    capcutNote: "Assembler les clips image-vers-vidéo dans CapCut en 9:16, ajouter voix, sous-titres et musique sous licence. Export manuel.",
    capcutDrafts: [],
    audacityLink: null,
    comparison: null,
    qualityChecks: {
      "Format 9:16 et durée contrôlés": false,
      "Voix et sous-titres relus": false,
      "Images et prompts cohérents": false,
      "Musique autorisée et niveaux vérifiés": false,
    },
    publicationChannel: "TikTok + YouTube Shorts",
    publicationNote: "TikTok et YouTube Shorts · publication manuelle après contrôle du fichier exporté.",
    scenes,
    assets,
    stages,
    connections,
  };
}

/**
 * Convertit l'ancienne classification globale v3 en segments des médias
 * existants, uniquement en restauration ou import explicite. Aucune nouvelle
 * donnée n'est écrite en v3. `legacyOrigin` provient du document brut relu,
 * car le type v4 ne porte plus ce champ.
 */
function mediaFromLegacyContentOrigin(value: ContentProductionProject, legacyOrigin: ContentOrigin): ContentMediaRecord[] {
  // `mixed` never stored the list of reused media in the v3 project JSON.
  // Do not invent a provenance for every record: leave those media pending so
  // the v4 classifier can establish the truth one record at a time.
  if (!value.media.length || legacyOrigin === "unclassified" || legacyOrigin === "mixed") return value.media;
  const origin = legacyOrigin;
  const now = new Date().toISOString();
  return value.media.map((media) => {
    if (media.classification === "classified") return media;
    const segments = origin === "reused"
        ? [{ id: `segment-${media.mediaId.slice(0, 8)}-a`, kind: "source-existante" as const, detail: "brut" as const, note: "Segment migré depuis l'ancienne origine réutilisée.", addedAt: now }]
        : [{ id: `segment-${media.mediaId.slice(0, 8)}-a`, kind: "source-ia" as const, detail: "creee-par-toi" as const, note: "Segment migré depuis l'ancienne origine originale.", addedAt: now }];
    return { ...media, classification: "classified" as const, segments };
  });
}

export function makeBlankProductionProject(projectId: string, title: string): ContentProductionProject {
  const defaults = makeDefaultProductionProject();
  return {
    ...defaults,
    projectId: projectId.trim() || "projet-video",
    title: title.trim() || "Nouveau projet vidéo",
    updatedAt: new Date().toISOString(),
    niche: "",
    editorialLine: "",
    contentType: "",
    format: PRODUCTION_FORMATS[0],
    style: "",
    audience: "",
    promise: "",
    referenceUrl: "",
    rights: "unknown",
    rightsNote: "",
    script: "",
    storyboardNote: "",
    animationNote: "",
    voiceNote: "",
    voiceChecks: Object.fromEntries(PRODUCTION_VOICE_CHECKS.map((label) => [label, false])),
    capcutNote: "",
    capcutDrafts: [],
    comparison: null,
    qualityChecks: Object.fromEntries(Object.keys(defaults.qualityChecks).map((label) => [label, false])),
    publicationChannel: "",
    publicationNote: "",
    scenes: [],
    assets: [],
    media: [],
    classificationSummary: computeProjectClassification([]),
    stages: defaults.stages.map((stage) => ({
      ...stage,
      status: stage.id === "idea" ? "idee" : stage.id === "brief" ? "brief" : "a-verifier",
      done: false,
      humanValidated: false,
    })),
    connections: defaults.connections,
  };
}

/**
 * Classification globale calculée du projet, en lecture seule depuis ses médias.
 */
export function projectClassificationSummary(project: Pick<ContentProductionProject, "media">): ProjectClassificationSummary {
  return computeProjectClassification(project.media);
}

export function cloneProductionProject(project: ContentProductionProject): ContentProductionProject {
  return JSON.parse(JSON.stringify(project)) as ContentProductionProject;
}

const PRODUCTION_STAGE_IDS = new Set(PRODUCTION_STAGE_DEFINITIONS.map((stage) => stage.id));
const PRODUCTION_STATUSES = new Set<ProductionStatus>(["idee", "brief", "a-generer", "genere", "a-verifier", "valide", "monte", "publie"]);
const ASSET_STATUSES = new Set<AssetStatus>(["à documenter", "à vérifier", "validée", "rejetée"]);
const RIGHTS_CHOICES = new Set<RightsChoice>(["creation-originale", "owned", "licensed", "public-domain", "permission-pending", "unknown"]);
const PRODUCTION_ROLES = new Set<ProductionRole>(["cœur", "adjacent", "expérimentation"]);

function isRecord(value: unknown): value is Record<string, unknown> {
  return Boolean(value) && typeof value === "object" && !Array.isArray(value);
}

function readString(value: unknown, fallback: string): string {
  return typeof value === "string" ? value : fallback;
}

function readBoolean(value: unknown, fallback: boolean): boolean {
  return typeof value === "boolean" ? value : fallback;
}

function readTimestamp(value: unknown, fallback: string): string {
  if (typeof value !== "string" || !Number.isFinite(Date.parse(value))) return fallback;
  return value;
}

function readNullableTimestamp(value: unknown): string | null {
  return typeof value === "string" && Number.isFinite(Date.parse(value)) ? value : null;
}

function readSafeAssetSrc(value: unknown, fallback: string): string {
  return typeof value === "string" && value.startsWith("/") && !value.startsWith("//") && !value.includes("\\") ? value : fallback;
}

/**
 * Validate a write before the defensive parser can repair a legacy payload.
 * The persisted array remains for compatibility, but it represents at most
 * one Studio ↔ CapCut relationship. `label` is the CapCut project title, not
 * a free-form alias.
 */
export function capCutDraftLinkInvariantError(value: unknown): string | null {
  if (!isRecord(value)) return null;
  const links = value.capcutDrafts;
  if (links !== undefined && !Array.isArray(links)) return "Les liaisons CapCut doivent être une liste.";
  if (Array.isArray(links) && links.length > 1) return "Un projet Studio ne peut être lié qu’à un seul projet CapCut.";
  const link = Array.isArray(links) && links.length ? links[0] : null;
  if (link !== null) {
    if (!isRecord(link)) return "La liaison CapCut est invalide.";
    const draftId = readString(link.draftId, "").trim();
    const label = readString(link.label, "");
    if (!draftId) return "Une liaison CapCut doit contenir un draftId.";
    if (!label) return "Une liaison CapCut doit contenir le titre exact du projet CapCut.";
    if (typeof value.title !== "string" || label !== value.title) return "Le titre du projet Studio doit être exactement identique au titre du projet CapCut lié.";
  }
  const comparison = isRecord(value.comparison) ? value.comparison : null;
  const comparisonDraftId = readString(comparison?.capcutDraftId, "").trim();
  const explicitDraftId = isRecord(link) ? readString(link.draftId, "").trim() : "";
  if (comparisonDraftId && explicitDraftId && comparisonDraftId !== explicitDraftId) {
    return "Un projet Studio ne peut pas référencer deux projets CapCut différents.";
  }
  return null;
}

/**
 * Invariant de la liaison Studio ↔ Audacity : titre exact obligatoire et
 * structure complète. Appelée en même temps que l'invariant CapCut avant
 * chaque écriture ; les projets sans liaison Audacity restent valides.
 */
export function audacityLinkInvariantError(value: unknown): string | null {
  if (!isRecord(value)) return null;
  if (value.audacityLink === undefined || value.audacityLink === null) return null;
  const link = value.audacityLink;
  if (!isRecord(link)) return "La liaison Audacity est invalide.";
  const projectPath = readString(link.projectPath, "").trim();
  const title = readString(link.title, "").trim();
  if (!projectPath) return "Une liaison Audacity doit contenir le chemin du projet .aup3.";
  if (!projectPath.toLowerCase().endsWith(".aup3")) return "La liaison Audacity doit pointer vers un fichier .aup3.";
  if (!title) return "Une liaison Audacity doit contenir le titre exact du projet Audacity.";
  if (typeof value.title !== "string" || title !== value.title) return "Le titre du projet Studio doit être exactement identique au titre du projet Audacity lié.";
  if (!readString(link.fingerprint, "").trim()) return "Une liaison Audacity doit contenir l'empreinte du fichier .aup3.";
  if (!readString(link.appVersion, "").trim()) return "Une liaison Audacity doit contenir la version d'Audacity détectée.";
  return null;
}

function mergeBooleanRecord(defaults: Record<string, boolean>, value: unknown): Record<string, boolean> {
  if (!isRecord(value)) return { ...defaults };
  return Object.fromEntries(Object.keys(defaults).map((key) => [key, readBoolean(value[key], defaults[key])]));
}

function parseConnections(value: unknown, fallback: ProductionConnection[]): ProductionConnection[] {
  if (!Array.isArray(value)) return fallback;
  const validStageIds = new Set(PRODUCTION_STAGE_DEFINITIONS.map((stage) => stage.id));
  const seenPairs = new Set<string>();
  const seenIds = new Set<string>();
  return value.flatMap((connection): ProductionConnection[] => {
    if (!isRecord(connection)) return [];
    const sourceStageId = connection.sourceStageId;
    const targetStageId = connection.targetStageId;
    if (typeof sourceStageId !== "string" || typeof targetStageId !== "string") return [];
    if (!validStageIds.has(sourceStageId as ProductionStageId) || !validStageIds.has(targetStageId as ProductionStageId) || sourceStageId === targetStageId) return [];
    const pair = `${sourceStageId}->${targetStageId}`;
    if (seenPairs.has(pair)) return [];
    seenPairs.add(pair);
    const baseId = readString(connection.id, `connection-${sourceStageId}-${targetStageId}`);
    let id = baseId;
    let suffix = 2;
    while (seenIds.has(id)) id = `${baseId}-${suffix++}`;
    seenIds.add(id);
    return [{
      id,
      sourceStageId: sourceStageId as ProductionStageId,
      targetStageId: targetStageId as ProductionStageId,
    }];
  });
}

/**
 * Parse persisted data defensively so a stale localStorage/D1 payload cannot
 * crash the canvas. Missing fields from older versions are filled from the
 * current project model; unknown stages are ignored and the canonical stages
 * are restored in the saved order.
 */
export function parseContentProductionProject(value: unknown): ContentProductionProject | null {
  if (!isRecord(value)) return null;
  if (value.schemaVersion !== undefined && value.schemaVersion !== 1 && value.schemaVersion !== 2 && value.schemaVersion !== 3 && value.schemaVersion !== 4 && value.schemaVersion !== 5) return null;
  if (typeof value.projectId !== "string" || !value.projectId.trim() || typeof value.title !== "string") return null;
  if (!Array.isArray(value.stages) || !Array.isArray(value.scenes) || !Array.isArray(value.assets)) return null;

  const defaults = makeDefaultProductionProject();
  const defaultStages = new Map(defaults.stages.map((stage) => [stage.id, stage]));
  const inputStages = value.stages.filter(isRecord);
  const seenStageIds = new Set<ProductionStageId>();
  const stages: ProductionStage[] = [];
  for (const input of inputStages) {
    const id = input.id;
    if (typeof id !== "string" || !PRODUCTION_STAGE_IDS.has(id as ProductionStageId) || seenStageIds.has(id as ProductionStageId)) continue;
    const fallback = defaultStages.get(id as ProductionStageId);
    if (!fallback) continue;
    const stageId = id as ProductionStageId;
    stages.push({
      ...fallback,
      status: typeof input.status === "string" && PRODUCTION_STATUSES.has(input.status as ProductionStatus) ? input.status as ProductionStatus : fallback.status,
      done: readBoolean(input.done, fallback.done),
      humanValidated: readBoolean(input.humanValidated, fallback.humanValidated),
    });
    seenStageIds.add(stageId);
  }
  for (const fallback of defaults.stages) {
    if (!seenStageIds.has(fallback.id)) stages.push(fallback);
  }

  const seenSceneIds = new Set<string>();
  const scenes = value.scenes.filter(isRecord).flatMap((scene, index): ProductionScene[] => {
    if (typeof scene.id !== "string" || !scene.id.trim()) return [];
    if (seenSceneIds.has(scene.id)) return [];
    seenSceneIds.add(scene.id);
    return [{
      id: scene.id,
      order: typeof scene.order === "number" && Number.isFinite(scene.order) ? scene.order : index + 1,
      title: readString(scene.title, `Scène ${index + 1}`),
      function: readString(scene.function, "progression"),
      visual: readString(scene.visual, ""),
      duration: readString(scene.duration, ""),
    }];
  });

  const defaultAssets = new Map((value.schemaVersion === undefined && value.projectId === "maison-renovee-verticale" ? defaults.assets : []).map((asset) => [asset.id, asset]));
  const seenAssetIds = new Set<string>();
  const parsedAssets = value.assets.filter(isRecord).flatMap((asset): ProductionAsset[] => {
    if (typeof asset.id !== "string" || !asset.id.trim() || typeof asset.fileName !== "string" || !asset.fileName.trim()) return [];
    if (seenAssetIds.has(asset.id)) return [];
    seenAssetIds.add(asset.id);
    const fallback = defaultAssets.get(asset.id);
    const isDefaultProjectAsset = false;
    const storedPrompt = typeof asset.prompt === "string" ? asset.prompt : "";
    const shouldUseDefaultTraceability = Boolean(fallback && (!storedPrompt.trim() || storedPrompt.toLocaleLowerCase().includes("prompt exact non enregistré")));
    const status = typeof asset.status === "string" && ASSET_STATUSES.has(asset.status as AssetStatus) ? asset.status as AssetStatus : fallback?.status || "à documenter";
    return [{
      id: asset.id,
      fileName: isDefaultProjectAsset ? fallback?.fileName || asset.fileName : asset.fileName,
      sceneId: readString(asset.sceneId, fallback?.sceneId || ""),
      generator: readString(asset.generator, fallback?.generator || "imagegen"),
      promptType: shouldUseDefaultTraceability ? fallback?.promptType || "prompt vidéo" : readString(asset.promptType, fallback?.promptType || "prompt vidéo"),
      referenceAssetId: shouldUseDefaultTraceability ? fallback?.referenceAssetId || "" : readString(asset.referenceAssetId, fallback?.referenceAssetId || ""),
      prompt: shouldUseDefaultTraceability ? fallback?.prompt || "" : storedPrompt,
      version: shouldUseDefaultTraceability ? fallback?.version || "video-v1" : readString(asset.version, fallback?.version || "video-v1"),
      status: shouldUseDefaultTraceability ? fallback?.status || status : status,
      src: isDefaultProjectAsset ? fallback?.src || "" : readSafeAssetSrc(asset.src, fallback?.src || ""),
    }];
  });
  const assets = value.schemaVersion === undefined && value.projectId === "maison-renovee-verticale"
    ? [...parsedAssets, ...defaults.assets.filter((asset) => !seenAssetIds.has(asset.id))]
    : parsedAssets;
  if (value.projectId === "maison-renovee-verticale") {
    const assetOrder = new Map(defaults.assets.map((asset, index) => [asset.id, index]));
    assets.sort((left, right) => (assetOrder.get(left.id) ?? Number.MAX_SAFE_INTEGER) - (assetOrder.get(right.id) ?? Number.MAX_SAFE_INTEGER));
  }

  const seenCapCutDraftIds = new Set<string>();
  const parsedCapcutDrafts: CapCutDraftLink[] = Array.isArray(value.capcutDrafts)
    ? value.capcutDrafts.filter(isRecord).flatMap((link): CapCutDraftLink[] => {
        const draftId = readString(link.draftId, "").trim();
        if (!draftId || seenCapCutDraftIds.has(draftId)) return [];
        seenCapCutDraftIds.add(draftId);
        return [{
          draftId,
          label: readString(link.label, ""),
          linkedAt: readTimestamp(link.linkedAt, new Date(0).toISOString()),
          relation: link.relation === "created" ? "created" : "linked",
        }];
      })
    : [];
  // Liaison Audacity optionnelle : absente ou null dans les projets plus
  // anciens, elle reste rétrocompatible. Un enregistrement partiellement
  // corrompu est déchargé (null) plutôt que réparé en silence.
  let audacityLink: AudacityProjectLink | null = null;
  if (isRecord(value.audacityLink)) {
    const rawLink = value.audacityLink;
    const projectPath = readString(rawLink.projectPath, "").trim();
    const linkTitle = readString(rawLink.title, "").trim();
    const fingerprint = readString(rawLink.fingerprint, "").trim();
    const appVersion = readString(rawLink.appVersion, "").trim();
    if (projectPath && linkTitle && fingerprint && appVersion && linkTitle === value.title) {
      audacityLink = {
        projectPath,
        title: linkTitle,
        fingerprint,
        appVersion,
        linkedAt: readTimestamp(rawLink.linkedAt, readTimestamp(value.updatedAt, new Date(0).toISOString())),
        lastSeenAt: readTimestamp(rawLink.lastSeenAt, readTimestamp(rawLink.linkedAt, new Date(0).toISOString())),
        selectedTrackId: readString(rawLink.selectedTrackId, ""),
        selectedTrackName: readString(rawLink.selectedTrackName, ""),
        watcherEnabled: readBoolean(rawLink.watcherEnabled, true),
      };
    }
  }
  const comparison = parseVideoComparisonProject(value.comparison);
  const exactTitleCapcutDrafts = parsedCapcutDrafts.filter((link) => link.label === value.title);
  const comparisonDraftId = readString(comparison?.capcutDraftId, "").trim();
  const canMigrateComparisonOnly = value.capcutDrafts === undefined || (Array.isArray(value.capcutDrafts) && value.capcutDrafts.length === 0);
  const explicitCapcutEntryCount = Array.isArray(value.capcutDrafts) ? value.capcutDrafts.length : 0;
  const hasInvalidExplicitCapcutLink = !canMigrateComparisonOnly && (
    parsedCapcutDrafts.length !== explicitCapcutEntryCount
    || parsedCapcutDrafts.some((link) => link.label !== value.title)
  );
  // A comparison-only reference can be migrated because older records did
  // not have `capcutDrafts`. Once an explicit link exists, however, a wrong
  // label is evidence of an invalid relationship and must not be repaired by
  // silently trusting the comparison id.
  const comparisonLink: CapCutDraftLink | null = comparisonDraftId && canMigrateComparisonOnly && !exactTitleCapcutDrafts.length && !parsedCapcutDrafts.length
    ? {
        draftId: comparisonDraftId,
        label: value.title,
        linkedAt: readTimestamp(comparison?.capcutCreatedAt, readTimestamp(value.updatedAt, new Date(0).toISOString())),
        relation: "created",
      }
    : null;
  // The persisted array is kept for backward compatibility, but the domain
  // now exposes at most one canonical CapCut link per Studio project.
  const capcutDrafts: CapCutDraftLink[] = (exactTitleCapcutDrafts[0] ? [exactTitleCapcutDrafts[0]] : comparisonLink ? [comparisonLink] : []);
  const comparisonMustBeDetached = Boolean(
    comparison?.capcutDraftId && (
      (capcutDrafts.length && comparison.capcutDraftId !== capcutDrafts[0].draftId)
      || (!capcutDrafts.length && hasInvalidExplicitCapcutLink)
    ),
  );
  const normalizedComparison = comparison && comparisonMustBeDetached
    ? {
        ...comparison,
        planStatus: "brouillon" as const,
        capcutProjectPath: "",
        capcutDraftId: "",
        capcutCreatedAt: "",
        capcutTimelineProfile: undefined,
      }
    : comparison;

  const parsedNow = readTimestamp(value.updatedAt, defaults.updatedAt);
  const parsedWorkflow = parseWorkflow(value.workflow);
  const parsedMedia = mergeProjectMediaCatalog(
    parseMediaList(value.media, parsedNow),
    assets,
    parsedWorkflow.media,
    parsedNow,
  );
  const legacyContentOrigin = value.contentOrigin === "original" || value.contentOrigin === "reused" || value.contentOrigin === "mixed"
    ? value.contentOrigin
    : "unclassified";
  const draft = {
    ...defaults,
    schemaVersion: 5 as const,
    revision: Number.isSafeInteger(value.revision) && Number(value.revision) >= 0 ? Number(value.revision) : 0,
    origin: parseOrigin(value.origin),
    media: parsedMedia,
    // v1-v4 did not define productionIntent; never import an incidental field
    // from a stale/unversioned payload as if it had the v5 contract.
    productionIntent: value.schemaVersion === 5 ? parseProductionIntent(value.productionIntent) : null,
    workflow: parsedWorkflow,
    publicationUrl: typeof value.publicationUrl === "string" && /^https:\/\//.test(value.publicationUrl) ? value.publicationUrl : "",
    ...Object.fromEntries([
      "niche", "editorialLine", "contentType", "format", "style", "audience", "promise",
      "referenceUrl", "rightsNote", "script", "storyboardNote", "animationNote", "voiceNote",
      "capcutNote", "publicationChannel", "publicationNote",
    ].map((key) => [key, readString(value[key], defaults[key as keyof ContentProductionProject] as string)])),
    projectId: value.projectId,
    title: value.title,
    updatedAt: readTimestamp(value.updatedAt, defaults.updatedAt),
    archivedAt: readNullableTimestamp(value.archivedAt),
    role: typeof value.role === "string" && PRODUCTION_ROLES.has(value.role as ProductionRole) ? value.role as ProductionRole : defaults.role,
    rights: typeof value.rights === "string" && RIGHTS_CHOICES.has(value.rights as RightsChoice) ? value.rights as RightsChoice : defaults.rights,
    qualityChecks: mergeBooleanRecord(defaults.qualityChecks, value.qualityChecks),
    voiceChecks: mergeBooleanRecord(defaults.voiceChecks, value.voiceChecks),
    comparison: normalizedComparison,
    capcutDrafts,
    audacityLink,
    scenes,
    assets,
    stages,
    connections: parseConnections(value.connections, defaults.connections),
  };
  // Restauration/import explicite : l'ancienne classification globale v3 est
  // convertie en segments des médias existants, jamais réécrite telle quelle.
  const withLegacyOrigin = mediaFromLegacyContentOrigin(draft as ContentProductionProject, legacyContentOrigin);
  const media = withLegacyOrigin;
  return {
    ...draft,
    media,
    classificationSummary: computeProjectClassification(media),
  } as ContentProductionProject;
}

export function isContentProductionProject(value: unknown): value is ContentProductionProject {
  return parseContentProductionProject(value) !== null;
}
