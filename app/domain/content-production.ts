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
  capcutNote: string;
  qualityChecks: Record<string, boolean>;
  publicationChannel: string;
  publicationNote: string;
  scenes: ProductionScene[];
  assets: ProductionAsset[];
  stages: ProductionStage[];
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
  };
}

export function cloneProductionProject(project: ContentProductionProject): ContentProductionProject {
  return JSON.parse(JSON.stringify(project)) as ContentProductionProject;
}
