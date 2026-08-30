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

export type ContentProductionProject = {
  projectId: string;
  title: string;
  updatedAt: string;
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
  { id: "animation", label: "Image → vidéo · Vibes", shortLabel: "Vibes", description: "Préparer manuellement les clips image-vers-vidéo.", humanGate: true },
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
    { id: "scene-01", order: 1, title: "Déblaiement", function: "accroche", visual: "La maison avant : murs fatigués, gravats et matériaux à retirer.", duration: "0–4 s" },
    { id: "scene-02", order: 2, title: "Toiture", function: "contexte", visual: "Réparer la couverture et sécuriser la silhouette de la maison.", duration: "4–9 s" },
    { id: "scene-03", order: 3, title: "Fenêtres", function: "progression", visual: "Poser les fenêtres et retrouver la lumière intérieure.", duration: "9–15 s" },
    { id: "scene-04", order: 4, title: "Porte", function: "action", visual: "Ajuster la porte d’entrée avec deux personnes au travail.", duration: "15–21 s" },
    { id: "scene-05", order: 5, title: "Façade", function: "transformation", visual: "Rejointoyer la pierre et faire apparaître la matière d’origine.", duration: "21–29 s" },
    { id: "scene-06", order: 6, title: "Jardin", function: "progression", visual: "Créer un chemin, une terrasse et un jardin autour de la maison.", duration: "29–38 s" },
    { id: "scene-07", order: 7, title: "Révélation finale", function: "révélation", visual: "La maison terminée au crépuscule, habitée et cohérente avec son paysage.", duration: "38–48 s" },
  ];

  const assets: ProductionAsset[] = [
    { id: "asset-07", fileName: "07_porte_entree.png", sceneId: "scene-04", generator: "imagegen", promptType: "génération d’image", referenceAssetId: "06_fenetre_rez_chaussee.png", prompt: "Prompt exact non enregistré au moment de la génération. À compléter avant de considérer la fiche comme traçable.", version: "v1", status: "à documenter", src: "/production/renovation/07_porte_entree.webp" },
    { id: "asset-08", fileName: "08_facade_chaux.png", sceneId: "scene-05", generator: "imagegen", promptType: "génération d’image", referenceAssetId: "07_porte_entree.png", prompt: "Prompt exact non enregistré au moment de la génération. À compléter avant de considérer la fiche comme traçable.", version: "v1", status: "à documenter", src: "/production/renovation/08_facade_chaux.webp" },
    { id: "asset-09", fileName: "09_interieur_parquet.png", sceneId: "scene-05", generator: "imagegen", promptType: "génération d’image", referenceAssetId: "08_facade_chaux.png", prompt: "Prompt exact non enregistré au moment de la génération. À compléter avant de considérer la fiche comme traçable.", version: "v1", status: "à documenter", src: "/production/renovation/09_interieur_parquet.webp" },
    { id: "asset-10", fileName: "10_escalier_pierre.png", sceneId: "scene-06", generator: "imagegen", promptType: "génération d’image", referenceAssetId: "09_interieur_parquet.png", prompt: "Prompt exact non enregistré au moment de la génération. À compléter avant de considérer la fiche comme traçable.", version: "v1", status: "à documenter", src: "/production/renovation/10_escalier_pierre.webp" },
    { id: "asset-11", fileName: "11_terrasse_jardin.png", sceneId: "scene-06", generator: "imagegen", promptType: "génération d’image", referenceAssetId: "10_escalier_pierre.png", prompt: "Prompt exact non enregistré au moment de la génération. À compléter avant de considérer la fiche comme traçable.", version: "v1", status: "à documenter", src: "/production/renovation/11_terrasse_jardin.webp" },
    { id: "asset-12", fileName: "12_revelation_finale.png", sceneId: "scene-07", generator: "imagegen", promptType: "génération d’image", referenceAssetId: "11_terrasse_jardin.png", prompt: "Prompt exact non enregistré au moment de la génération. À compléter avant de considérer la fiche comme traçable.", version: "v1", status: "à documenter", src: "/production/renovation/12_revelation_finale.webp" },
  ];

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

  return {
    projectId: "maison-renovee-verticale",
    title: "La maison oubliée reprend vie",
    updatedAt: new Date().toISOString(),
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
    rightsNote: "Images originales du projet. La fiche doit conserver le prompt exact de chaque génération.",
    script: "Une maison abandonnée ne se répare pas en un seul geste.\n\nOn commence par vider, sécuriser et comprendre ce qui peut être sauvé. Puis viennent la toiture, les fenêtres et la porte : chaque étape rend la maison un peu plus habitable.\n\nLa façade révèle enfin sa pierre, le jardin reprend sa place, et la maison retrouve une lumière qui était là depuis le début.",
    storyboardNote: "Déblaiement → toiture → fenêtres → porte → façade → jardin → révélation finale. Plans courts, raccords de matière et gestes humains visibles.",
    animationNote: "Exporter manuellement chaque image validée vers Vibes. Générer des clips de 4 à 6 secondes avec un mouvement de caméra lent et cohérent. Aucun clic automatisé.",
    voiceNote: "Voix off calme, phrases courtes, sous-titres relus dans CapCut. Utiliser uniquement une musique autorisée.",
    voiceChecks: Object.fromEntries(PRODUCTION_VOICE_CHECKS.map((label) => [label, false])),
    capcutNote: "Assembler les clips image-vers-vidéo dans CapCut en 9:16, ajouter voix, sous-titres et musique sous licence. Export manuel.",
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

function readSafeAssetSrc(value: unknown, fallback: string): string {
  return typeof value === "string" && value.startsWith("/") && !value.startsWith("//") ? value : fallback;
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

  const defaultAssets = new Map(defaults.assets.map((asset) => [asset.id, asset]));
  const seenAssetIds = new Set<string>();
  const assets = value.assets.filter(isRecord).flatMap((asset): ProductionAsset[] => {
    if (typeof asset.id !== "string" || !asset.id.trim() || typeof asset.fileName !== "string" || !asset.fileName.trim()) return [];
    if (seenAssetIds.has(asset.id)) return [];
    seenAssetIds.add(asset.id);
    const fallback = defaultAssets.get(asset.id);
    const status = typeof asset.status === "string" && ASSET_STATUSES.has(asset.status as AssetStatus) ? asset.status as AssetStatus : fallback?.status || "à documenter";
    return [{
      id: asset.id,
      fileName: asset.fileName,
      sceneId: readString(asset.sceneId, fallback?.sceneId || ""),
      generator: readString(asset.generator, fallback?.generator || "imagegen"),
      promptType: readString(asset.promptType, fallback?.promptType || "génération d’image"),
      referenceAssetId: readString(asset.referenceAssetId, fallback?.referenceAssetId || ""),
      prompt: readString(asset.prompt, fallback?.prompt || ""),
      version: readString(asset.version, fallback?.version || "v1"),
      status,
      src: readSafeAssetSrc(asset.src, fallback?.src || "/production/renovation/07_porte_entree.webp"),
    }];
  });

  return {
    ...defaults,
    ...Object.fromEntries([
      "niche", "editorialLine", "contentType", "format", "style", "audience", "promise",
      "referenceUrl", "rightsNote", "script", "storyboardNote", "animationNote", "voiceNote",
      "capcutNote", "publicationChannel", "publicationNote",
    ].map((key) => [key, readString(value[key], defaults[key as keyof ContentProductionProject] as string)])),
    projectId: value.projectId,
    title: value.title,
    updatedAt: readTimestamp(value.updatedAt, defaults.updatedAt),
    role: typeof value.role === "string" && PRODUCTION_ROLES.has(value.role as ProductionRole) ? value.role as ProductionRole : defaults.role,
    rights: typeof value.rights === "string" && RIGHTS_CHOICES.has(value.rights as RightsChoice) ? value.rights as RightsChoice : defaults.rights,
    qualityChecks: mergeBooleanRecord(defaults.qualityChecks, value.qualityChecks),
    voiceChecks: mergeBooleanRecord(defaults.voiceChecks, value.voiceChecks),
    scenes: scenes.length ? scenes : defaults.scenes,
    assets: assets.length ? assets : defaults.assets,
    stages,
    connections: parseConnections(value.connections, defaults.connections),
  };
}

export function isContentProductionProject(value: unknown): value is ContentProductionProject {
  return parseContentProductionProject(value) !== null;
}
