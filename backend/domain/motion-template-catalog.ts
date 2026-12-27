export const MOTION_TEMPLATE_VERSION = 5 as const;
export const MOTION_TEMPLATE_FPS = 30;
export const MOTION_TEMPLATE_MIN_DURATION_SECONDS = 5;
export const MOTION_TEMPLATE_MAX_DURATION_SECONDS = 180;
export const MOTION_TEMPLATE_DEFAULT_DURATION_SECONDS = 30;
export const MOTION_TEMPLATE_IMAGES_PER_SECOND = 2;
export const MOTION_TEMPLATE_IMAGE_MODES = ["fixed-cadence", "provided-images"] as const;
export const MOTION_TEMPLATE_FORMATS = ["9:16", "16:9"] as const;
export const MOTION_TEMPLATE_BACKGROUND_MODES = ["image-series", "video"] as const;

export type MotionTemplateImageMode = (typeof MOTION_TEMPLATE_IMAGE_MODES)[number];
export type MotionTemplateFormat = (typeof MOTION_TEMPLATE_FORMATS)[number];
export type MotionTemplateBackgroundMode = (typeof MOTION_TEMPLATE_BACKGROUND_MODES)[number];

export const TEMPLATE_LAYOUTS = [
  "full-bleed",
  "detail-pair",
  "collage-three",
  "split-compare",
  "filmstrip",
  "annotated-card",
  "timeline",
  "proof-stats",
  "reveal-cta",
] as const;

export type MotionTemplateLayout = (typeof TEMPLATE_LAYOUTS)[number];

/** A motion is the choreography applied to the source image over time. */
export const TEMPLATE_MOTIONS = [
  "cinematic-push",
  "detail-drift",
  "mosaic-assemble",
  "split-swipe",
  "film-roll",
  "focus-orbit",
  "timeline-sweep",
  "stat-punch",
  "curtain-reveal",
  "chapter-cascade",
  "occlusion-track",
  "material-flow",
  "echo-trail",
  "autopsy-peel",
  "trajectory-draw",
  "mirror-drift",
  "causal-rewind",
  "surface-scan",
  "radial-orbit",
  "gravity-pivot",
  "witness-lock",
  "seam-stitch",
] as const;

export type MotionTemplateMotion = (typeof TEMPLATE_MOTIONS)[number];

/** A transition controls how one half-second scene hands over to the next. */
export const TEMPLATE_TRANSITIONS = [
  "soft-dissolve",
  "vertical-wipe",
  "grid-pop",
  "side-swipe",
  "frame-flash",
  "focus-iris",
  "progress-wipe",
  "number-punch",
  "curtain-open",
  "chapter-fade",
  "occlusion-cover",
  "material-bloom",
  "echo-offset",
  "layer-peel",
  "path-draw",
  "mirror-snap",
  "causal-rewind",
  "surface-wipe",
  "radial-collapse",
  "gravity-turn",
  "witness-swap",
  "seam-join",
] as const;

export type MotionTemplateTransition = (typeof TEMPLATE_TRANSITIONS)[number];

/** An effect is the visual treatment placed over the creator's own images. */
export const TEMPLATE_EFFECTS = [
  "story-contrast",
  "product-clean",
  "local-warm",
  "tutorial-blueprint",
  "transformation-flash",
  "data-grid",
  "testimonial-glow",
  "travel-film",
  "estate-editorial",
  "recipe-macro",
  "fitness-pulse",
  "launch-neon",
  "portal-depth",
  "material-ink",
  "temporal-echo",
  "xray-blueprint",
  "trajectory-ink",
  "mirror-ghost",
  "causal-pulse",
  "surface-light",
  "radial-shards",
  "gravity-field",
  "object-lock",
  "seam-glow",
] as const;

export type MotionTemplateEffect = (typeof TEMPLATE_EFFECTS)[number];

export const TEMPLATE_AUTOMATION_MODES = [
  "standard-story",
  "occlusion-portal",
  "material-reveal",
  "temporal-echo",
  "visual-autopsy",
  "trajectory-map",
  "mirror-future",
  "causal-loop",
  "surface-scan",
  "radial-recompose",
  "gravity-shift",
  "object-witness",
  "seam-stitch",
] as const;

export type MotionTemplateAutomationMode = (typeof TEMPLATE_AUTOMATION_MODES)[number];

export type MotionTemplateAutomation = {
  mode: MotionTemplateAutomationMode;
  label: string;
  shortDescription: string;
  level: "direct" | "guided" | "advanced";
  trigger: string;
  inputs: string[];
  parameters: string[];
  outputs: string[];
  batchable: boolean;
  estimatedManualActions: number;
};

/**
 * A per-template choreography profile. The family names above describe the
 * movement grammar; this profile makes its axis, energy and cadence concrete
 * for one specific recipe instead of reusing an identical animation.
 */
export type MotionTemplateMotionProfile = {
  id: string;
  label: string;
  x: number;
  y: number;
  intensity: number;
  tempo: number;
  phase: number;
};

export type MotionTemplateCategory = {
  id: string;
  name: string;
  description: string;
};

export type MotionTemplatePipelineToolId =
  | "gimp"
  | "krita"
  | "inkscape"
  | "imagemagick"
  | "blender"
  | "manim"
  | "motion-canvas"
  | "whisper-cpp"
  | "audacity"
  | "ffsubsync"
  | "subtitle-edit"
  | "hyperframes"
  | "ffmpeg"
  | "ffprobe";

export type MotionTemplatePipelineStage = {
  id: MotionTemplatePipelineToolId;
  label: string;
  role: string;
  output: string;
  activation: "toujours" | "si-module";
};

export type MotionTemplatePipeline = {
  id: string;
  label: string;
  description: string;
  stages: MotionTemplatePipelineStage[];
};

export type MotionTemplateDefinition = {
  id: string;
  name: string;
  categoryId: string;
  categoryName: string;
  layout: MotionTemplateLayout;
  motion: MotionTemplateMotion;
  motionProfile: MotionTemplateMotionProfile;
  transition: MotionTemplateTransition;
  effect: MotionTemplateEffect;
  description: string;
  imageRoles: string[];
  defaultAccent: string;
  defaultBackground: string;
  tags: string[];
  automation: MotionTemplateAutomation;
  /** The reusable production chain exposed by the template, when defined. */
  pipeline?: MotionTemplatePipeline;
  /** The mode the editor should suggest when the template is selected. */
  defaultImageMode?: MotionTemplateImageMode;
};

export type TemplateMediaSlot = {
  id: string;
  index: number;
  role: string;
  caption: string;
  mediaId: string;
  mediaName: string;
  width: number;
  height: number;
  aspectRatio: number;
  cropMode: "cover" | "contain";
};

export type TemplateVideoDraft = {
  version: typeof MOTION_TEMPLATE_VERSION;
  templateId: string;
  title: string;
  durationSeconds: number;
  format: MotionTemplateFormat;
  imageMode: MotionTemplateImageMode;
  backgroundMode: MotionTemplateBackgroundMode;
  backgroundVideoAssetId: string;
  backgroundVideoName: string;
  backgroundVideoDurationSeconds: number;
  showSubtitles: boolean;
  subtitle: string;
  accent: string;
  background: string;
  slots: TemplateMediaSlot[];
  voiceAssetId: string;
  voiceName: string;
  automationText: string;
  automationAnchor: string;
  automationVariant: number;
  updatedAt: string;
};

export type TemplatePreflight = {
  ready: boolean;
  blockers: string[];
  warnings: string[];
  imageCount: number;
  expectedImageCount: number;
  durationSeconds: number;
  checks: Array<{ label: string; ok: boolean; detail: string }>;
};

export const MOTION_TEMPLATE_CATEGORIES: MotionTemplateCategory[] = [
  { id: "hooks-story", name: "Hooks & récit", description: "Accroches, progression et révélation finale." },
  { id: "product-ugc", name: "Produit & UGC", description: "Présentation, unboxing, bénéfice et preuve produit." },
  { id: "service-local", name: "Service & commerce", description: "Offres locales, métier, lieu et appel à l’action." },
  { id: "tutorial-demo", name: "Tutoriel & démonstration", description: "Étapes pédagogiques et démonstrations lisibles." },
  { id: "transformation", name: "Avant / après", description: "Progression, rénovation, glow-up et résultats." },
  { id: "comparison-data", name: "Comparaison & données", description: "Choix, chiffres, classement et preuves visuelles." },
  { id: "testimonial-proof", name: "Témoignage & preuve", description: "Avis, cas client, portfolio et confiance." },
  { id: "travel-discovery", name: "Voyage & découverte", description: "Récap, itinéraire, paysage et ambiance cinématique." },
  { id: "places-real-estate", name: "Lieux & immobilier", description: "Visite, pièce, architecture et annonce." },
  { id: "food-recipe", name: "Cuisine & recette", description: "Ingrédients, gestes, cuisson et résultat final." },
  { id: "fitness-wellness", name: "Fitness & bien-être", description: "Routine, évolution, conseil et motivation." },
  { id: "lifestyle-launch", name: "Lifestyle & annonce", description: "Événement, lancement, communauté et signature." },
  { id: "multi-tool-pipeline", name: "Chaîne multi-outils", description: "Templates de production qui coordonnent plusieurs outils spécialisés autour d’un même rendu." },
  { id: "audio-card-pipeline", name: "Audio & cartes animées", description: "Narration ou son fourni, texte découpé en cartes centrées et fond image ou vidéo assemblé automatiquement." },
  { id: "automation-effects", name: "Effets automatisés", description: "Mécaniques visuelles originales, paramètres et production en série." },
];

const LAYOUT_LABELS: Record<MotionTemplateLayout, string> = {
  "full-bleed": "Plein écran dynamique",
  "detail-pair": "Hero + détails",
  "collage-three": "Mosaïque trois visuels",
  "split-compare": "Écran partagé",
  filmstrip: "Bande film",
  "annotated-card": "Carte annotée",
  timeline: "Chronologie",
  "proof-stats": "Preuve chiffrée",
  "reveal-cta": "Révélation + CTA",
};

const LAYOUT_MOTIONS: Record<MotionTemplateLayout, MotionTemplateMotion> = {
  "full-bleed": "cinematic-push",
  "detail-pair": "detail-drift",
  "collage-three": "mosaic-assemble",
  "split-compare": "split-swipe",
  filmstrip: "film-roll",
  "annotated-card": "focus-orbit",
  timeline: "timeline-sweep",
  "proof-stats": "stat-punch",
  "reveal-cta": "curtain-reveal",
};

const LAYOUT_TRANSITIONS: Record<MotionTemplateLayout, MotionTemplateTransition> = {
  "full-bleed": "soft-dissolve",
  "detail-pair": "vertical-wipe",
  "collage-three": "grid-pop",
  "split-compare": "side-swipe",
  filmstrip: "frame-flash",
  "annotated-card": "focus-iris",
  timeline: "progress-wipe",
  "proof-stats": "number-punch",
  "reveal-cta": "curtain-open",
};

const CATEGORY_EFFECTS: Record<string, MotionTemplateEffect> = {
  "hooks-story": "story-contrast",
  "product-ugc": "product-clean",
  "service-local": "local-warm",
  "tutorial-demo": "tutorial-blueprint",
  transformation: "transformation-flash",
  "comparison-data": "data-grid",
  "testimonial-proof": "testimonial-glow",
  "travel-discovery": "travel-film",
  "places-real-estate": "estate-editorial",
  "food-recipe": "recipe-macro",
  "fitness-wellness": "fitness-pulse",
  "lifestyle-launch": "launch-neon",
};

const CATEGORY_RECIPES: Record<string, string> = {
  "hooks-story": "Tension, respiration et révélations pour retenir l’attention.",
  "product-ugc": "Détails nets et présentation propre centrée sur le produit.",
  "service-local": "Chaleur locale, gestes métier et appel à l’action lisible.",
  "tutorial-demo": "Repères techniques, lecture séquencée et progression pédagogique.",
  transformation: "Contraste visuel pour rendre la progression avant / après évidente.",
  "comparison-data": "Grille, comparaison et chiffres mis en évidence sans surcharge.",
  "testimonial-proof": "Mise en valeur douce des preuves, avis et cas clients.",
  "travel-discovery": "Grain filmique et dérive lente pour créer une impression de voyage.",
  "places-real-estate": "Traitement éditorial lumineux pour les lieux et l’architecture.",
  "food-recipe": "Couleurs chaudes et zooms matière pour les gestes de cuisine.",
  "fitness-wellness": "Impulsion rythmée pour une routine, un effort ou un résultat.",
  "lifestyle-launch": "Lumière néon et révélation énergique pour une annonce.",
};

const MOTION_LABELS: Record<MotionTemplateMotion, string> = {
  "cinematic-push": "Push cinématique",
  "detail-drift": "Dérive détail",
  "mosaic-assemble": "Mosaïque assemblée",
  "split-swipe": "Balayage comparatif",
  "film-roll": "Défilement film",
  "focus-orbit": "Orbite de focus",
  "timeline-sweep": "Balayage chronologique",
  "stat-punch": "Impact chiffré",
  "curtain-reveal": "Rideau de révélation",
  "chapter-cascade": "Cascade de chapitres",
  "occlusion-track": "Suivi d’occultation",
  "material-flow": "Flux de matière",
  "echo-trail": "Traînée d’échos",
  "autopsy-peel": "Pelage des couches",
  "trajectory-draw": "Trajectoire dessinée",
  "mirror-drift": "Dérive du reflet",
  "causal-rewind": "Retour causal",
  "surface-scan": "Balayage de surface",
  "radial-orbit": "Orbite radiale",
  "gravity-pivot": "Pivot gravitationnel",
  "witness-lock": "Verrouillage témoin",
  "seam-stitch": "Suture animée",
};

const TRANSITION_LABELS: Record<MotionTemplateTransition, string> = {
  "soft-dissolve": "Fondu doux",
  "vertical-wipe": "Volet vertical",
  "grid-pop": "Pop mosaïque",
  "side-swipe": "Glissement latéral",
  "frame-flash": "Flash de pellicule",
  "focus-iris": "Iris de focus",
  "progress-wipe": "Balayage de progression",
  "number-punch": "Impact numérique",
  "curtain-open": "Ouverture de rideau",
  "chapter-fade": "Fondu de chapitre",
  "occlusion-cover": "Couverture occultée",
  "material-bloom": "Éclosion de matière",
  "echo-offset": "Décalage d’écho",
  "layer-peel": "Décollement des couches",
  "path-draw": "Dessin de trajectoire",
  "mirror-snap": "Claquement du miroir",
  "causal-rewind": "Rembobinage causal",
  "surface-wipe": "Balayage de surface",
  "radial-collapse": "Contraction radiale",
  "gravity-turn": "Rotation de gravité",
  "witness-swap": "Échange témoin",
  "seam-join": "Jonction cousue",
};

const EFFECT_LABELS: Record<MotionTemplateEffect, string> = {
  "story-contrast": "Contraste narratif",
  "product-clean": "Produit net",
  "local-warm": "Lumière chaude",
  "tutorial-blueprint": "Grille technique",
  "transformation-flash": "Flash transformation",
  "data-grid": "Grille de données",
  "testimonial-glow": "Halo de preuve",
  "travel-film": "Grain voyage",
  "estate-editorial": "Éditorial lumineux",
  "recipe-macro": "Macro gourmande",
  "fitness-pulse": "Impulsion énergie",
  "launch-neon": "Néon lancement",
  "portal-depth": "Profondeur portail",
  "material-ink": "Encre matière",
  "temporal-echo": "Écho temporel",
  "xray-blueprint": "Radiographie blueprint",
  "trajectory-ink": "Trajectoire encre",
  "mirror-ghost": "Fantôme miroir",
  "causal-pulse": "Pulsation causale",
  "surface-light": "Lumière de surface",
  "radial-shards": "Fragments radiaux",
  "gravity-field": "Champ gravitationnel",
  "object-lock": "Objet témoin",
  "seam-glow": "Suture lumineuse",
};

const MOTION_AUTOMATION_LABELS: Record<MotionTemplateAutomationMode, string> = {
  "standard-story": "Storyboard piloté",
  "occlusion-portal": "Portail par occultation",
  "material-reveal": "Mot-clé vers matière",
  "temporal-echo": "Écho causal",
  "visual-autopsy": "Autopsie visuelle",
  "trajectory-map": "Trajectoire intelligente",
  "mirror-future": "Reflet du futur",
  "causal-loop": "Boucle causale",
  "surface-scan": "Scan de surface",
  "radial-recompose": "Recomposition radiale",
  "gravity-shift": "Gravité variable",
  "object-witness": "Objet témoin",
  "seam-stitch": "Suture lumineuse",
};

const STANDARD_AUTOMATION: MotionTemplateAutomation = {
  mode: "standard-story",
  label: MOTION_AUTOMATION_LABELS["standard-story"],
  shortDescription: "Cadence, slots et mouvement calculés automatiquement à partir de la durée.",
  level: "direct",
  trigger: "Changement de slot",
  inputs: ["Images du storyboard"],
  parameters: ["Durée", "Cadence", "Accent"],
  outputs: ["Preview", "Manifeste", "MP4 prêt pour CapCut"],
  batchable: true,
  estimatedManualActions: 3,
};

export const MODULAR_EXPLAINER_PIPELINE: MotionTemplatePipeline = {
  id: "vertical-explainer-chain",
  label: "Chaîne vidéo verticale complète",
  description: "Les images fournies sont préparées, animées, sonorisées, sous-titrées puis assemblées dans le même template réutilisable.",
  stages: [
    { id: "gimp", label: "GIMP", role: "Retouche et préparation raster", output: "Visuels nettoyés", activation: "toujours" },
    { id: "krita", label: "Krita", role: "Illustration et peinture", output: "Illustrations prêtes", activation: "toujours" },
    { id: "inkscape", label: "Inkscape", role: "Icônes, formes et schémas vectoriels", output: "Éléments vectoriels", activation: "toujours" },
    { id: "imagemagick", label: "ImageMagick", role: "Variantes, recadrages et cadence", output: "Séquence d’images · jusqu’à 120/minute", activation: "toujours" },
    { id: "blender", label: "Blender", role: "Scène ou insert 3D", output: "Séquence 3D", activation: "si-module" },
    { id: "manim", label: "Manim", role: "Explication mathématique", output: "Animation mathématique", activation: "si-module" },
    { id: "motion-canvas", label: "Motion Canvas", role: "Schémas et transitions", output: "Overlays et transitions", activation: "toujours" },
    { id: "whisper-cpp", label: "Whisper.cpp", role: "Transcription locale de la narration", output: "Transcription horodatée", activation: "toujours" },
    { id: "audacity", label: "Audacity", role: "Nettoyage et contrôle audio", output: "Narration nettoyée", activation: "toujours" },
    { id: "ffsubsync", label: "FFsubsync", role: "Recalage automatique des sous-titres", output: "Sous-titres recalés", activation: "toujours" },
    { id: "subtitle-edit", label: "Subtitle Edit", role: "Correction visuelle et manuelle", output: "SRT vérifié", activation: "toujours" },
    { id: "hyperframes", label: "HyperFrames", role: "Assemblage HTML/CSS/GSAP et rendu", output: "Composition verticale", activation: "toujours" },
    { id: "ffmpeg", label: "FFmpeg", role: "Encodage H.264/AAC", output: "MP4 final", activation: "toujours" },
    { id: "ffprobe", label: "FFprobe", role: "Contrôle technique du fichier", output: "Rapport de validation", activation: "toujours" },
  ],
};

/**
 * Pipeline used by the centered-card proof: the creator supplies the sound,
 * copy and visual background; local tools prepare timing and the renderer
 * turns each beat into a distinct centered card.
 */
export const AUDIO_CENTERED_CARD_PIPELINE: MotionTemplatePipeline = {
  id: "audio-centered-card-chain",
  label: "Chaîne audio → cartes centrées",
  description: "Le son est intégré au rendu, les textes saisis deviennent des cartes centrales et le fond accepte une série d’images ou une vidéo fournie. Les repères Whisper.cpp peuvent enrichir le timing lorsqu’ils sont disponibles.",
  stages: [
    { id: "audacity", label: "Audacity", role: "Nettoyage et contrôle du son fourni", output: "Audio propre", activation: "si-module" },
    { id: "whisper-cpp", label: "Whisper.cpp", role: "Transcription locale et repères temporels", output: "Cues audio horodatés", activation: "si-module" },
    { id: "imagemagick", label: "ImageMagick", role: "Normalisation des images de fond", output: "Série d’images cadrée", activation: "si-module" },
    { id: "hyperframes", label: "HyperFrames", role: "Cartes centrées, entrées et variations par scène", output: "Composition 9:16 ou 16:9", activation: "toujours" },
    { id: "ffmpeg", label: "FFmpeg", role: "Fond vidéo, mixage et encodage H.264/AAC", output: "MP4 final", activation: "toujours" },
    { id: "ffprobe", label: "FFprobe", role: "Contrôle de durée, format et pistes", output: "Rapport technique", activation: "toujours" },
  ],
};

export function motionTemplateMotionLabel(motion: MotionTemplateMotion): string {
  return MOTION_LABELS[motion];
}

export function motionTemplateMotionProfileLabel(profile: MotionTemplateMotionProfile): string {
  return profile.label;
}

export function motionTemplateTransitionLabel(transition: MotionTemplateTransition): string {
  return TRANSITION_LABELS[transition];
}

export function motionTemplateEffectLabel(effect: MotionTemplateEffect): string {
  return EFFECT_LABELS[effect];
}

const ROLE_SETS: Record<MotionTemplateLayout, string[]> = {
  "full-bleed": ["accroche", "contexte", "détail", "action", "indice", "progression", "résultat", "respiration", "signature"],
  "detail-pair": ["hero", "matière", "détail 1", "détail 2", "usage", "preuve", "résultat", "ambiance", "CTA"],
  "collage-three": ["introduction", "visuel A", "visuel B", "visuel C", "composition", "zoom détail", "variation", "synthèse", "sortie"],
  "split-compare": ["question", "option A", "option B", "critère 1", "critère 2", "preuve A", "preuve B", "verdict", "CTA"],
  filmstrip: ["titre", "plan 1", "plan 2", "plan 3", "plan 4", "plan 5", "moment fort", "raccord", "fin"],
  "annotated-card": ["sujet", "repère 1", "repère 2", "repère 3", "fonction", "détail", "bénéfice", "preuve", "action"],
  timeline: ["départ", "étape 1", "étape 2", "étape 3", "obstacle", "avancée", "résultat", "leçon", "suite"],
  "proof-stats": ["promesse", "chiffre 1", "chiffre 2", "source", "démonstration", "comparatif", "résultat", "confiance", "CTA"],
  "reveal-cta": ["mystère", "indice 1", "indice 2", "indice 3", "tension", "révélation", "preuve", "bénéfice", "CTA"],
};

const ACCENTS = ["#ef476f", "#118ab2", "#06d6a0", "#f78c6b", "#7b61ff", "#f4b942"];
const BACKGROUNDS = ["#101828", "#16212b", "#1d1b2f", "#20251b", "#25191f", "#111827"];
const MOTION_AXES = [
  { label: "axe haut-droite", x: 1, y: -1 },
  { label: "axe bas-gauche", x: -1, y: 1 },
  { label: "axe vertical montant", x: 0, y: -1 },
  { label: "axe vertical descendant", x: 0, y: 1 },
  { label: "axe latéral droit", x: 1, y: 0 },
  { label: "axe latéral gauche", x: -1, y: 0 },
  { label: "axe haut-gauche", x: -1, y: -1 },
  { label: "axe bas-droite", x: 1, y: 1 },
] as const;
const MOTION_CADENCES = ["respiration lente", "cadence posée", "rythme éditorial", "impulsion vive", "impact rapide"] as const;

function createMotionProfile(seed: number): MotionTemplateMotionProfile {
  const axis = MOTION_AXES[seed % MOTION_AXES.length];
  const cadence = seed % MOTION_CADENCES.length;
  const intensity = Number((.84 + (seed % 7) * .055).toFixed(3));
  return {
    id: `choreography-${String(seed + 1).padStart(3, "0")}`,
    label: `${axis.label} · ${MOTION_CADENCES[cadence]} · énergie ${Math.round(intensity * 100)} %`,
    x: axis.x,
    y: axis.y,
    intensity,
    tempo: Number((.8 + cadence * .1).toFixed(2)),
    phase: Number(((seed + 1) / 110).toFixed(4)),
  };
}

const BASE_TEMPLATE: MotionTemplateDefinition = {
  id: "visual-story-chronological",
  name: "Récit chronologique · images manuelles",
  categoryId: "hooks-story",
  categoryName: "Hooks & récit",
  layout: "timeline",
  motion: "chapter-cascade",
  motionProfile: createMotionProfile(0),
  transition: "chapter-fade",
  effect: "story-contrast",
  description: "Le template de départ pour raconter une histoire image par image avec une progression claire.",
  imageRoles: ROLE_SETS.timeline,
  defaultAccent: "#ff426d",
  defaultBackground: "#101828",
  tags: ["récit", "chronologie", "chapter-cascade", "chapter-fade", "story-contrast", createMotionProfile(0).id, "cascade de chapitres", "fondu de chapitre", "contraste narratif", "vertical", "images manuelles"],
  automation: STANDARD_AUTOMATION,
};

const MODULAR_EXPLAINER_TEMPLATE: MotionTemplateDefinition = {
  id: "explainer-vertical-modular",
  name: "Explainer vertical modulaire",
  categoryId: "multi-tool-pipeline",
  categoryName: "Chaîne multi-outils",
  layout: "annotated-card",
  motion: "chapter-cascade",
  motionProfile: createMotionProfile(121),
  transition: "chapter-fade",
  effect: "tutorial-blueprint",
  description: "Template maître 9:16 pour expliquer un objet, une idée, une formule ou un mécanisme à partir de vos images.",
  imageRoles: ["accroche", "contexte", "fonctionnement", "détail", "exemple", "résultat"],
  defaultAccent: "#58d5ff",
  defaultBackground: "#0b2038",
  tags: ["explainer", "éducation", "science", "technologie", "mathématiques", "IA", "images fournies", "images manuelles", "chaîne complète", "vertical", "réutilisable", "chapter-cascade", "chapter-fade", "tutorial-blueprint", createMotionProfile(121).id],
  automation: {
    mode: "standard-story",
    label: "Images fournies · structure réutilisable",
    shortDescription: "Le template répartit vos images dans une progression pédagogique et applique automatiquement le mouvement, les transitions et le format vertical.",
    level: "direct",
    trigger: "Images fournies dans l’ordre",
    inputs: ["Images du sujet", "Narration facultative", "Texte facultatif"],
    parameters: ["Durée", "Cadence", "Accent visuel"],
    outputs: ["Prévisualisation", "Manifeste de chaîne", "MP4 prêt pour CapCut"],
    batchable: true,
    estimatedManualActions: 2,
  },
  pipeline: MODULAR_EXPLAINER_PIPELINE,
  defaultImageMode: "provided-images",
};

const AUDIO_CENTERED_CARD_TEMPLATE: MotionTemplateDefinition = {
  id: "audio-centered-cards",
  name: "Audio → cartes centrées",
  categoryId: "audio-card-pipeline",
  categoryName: "Audio & cartes animées",
  layout: "annotated-card",
  motion: "film-roll",
  motionProfile: createMotionProfile(122),
  transition: "frame-flash",
  effect: "portal-depth",
  description: "Les textes saisis sur chaque carte apparaissent dans l’ordre défini, avec un fond composé de vos images ou de votre vidéo.",
  imageRoles: ["accroche", "idée", "preuve", "rythme", "conclusion", "appel à l’action"],
  defaultAccent: "#ff6b6b",
  defaultBackground: "#120f1b",
  tags: ["audio", "texte", "cartes centrées", "fond vidéo", "série d’images", "audio-driven", "9:16", "16:9", "images fournies", "images manuelles", "chaîne audio", "film-roll", "frame-flash", "portal-depth", createMotionProfile(122).id],
  automation: {
    mode: "standard-story",
    label: "Audio et texte · cartes séquencées",
    shortDescription: "Le son est intégré au MP4 ; les textes saisis sont répartis sur la durée et chaque scène garde une animation différente.",
    level: "direct",
    trigger: "Audio et textes fournis",
    inputs: ["Audio ou narration", "Textes par carte", "Images de fond ou vidéo"],
    parameters: ["Format 9:16 / 16:9", "Durée", "Accent", "Style d’entrée"],
    outputs: ["Prévisualisation", "Manifeste de chaîne", "MP4 prêt pour CapCut"],
    batchable: true,
    estimatedManualActions: 2,
  },
  pipeline: AUDIO_CENTERED_CARD_PIPELINE,
  defaultImageMode: "provided-images",
};

const AUTOMATION_TEMPLATE_SPECS: Array<Omit<MotionTemplateDefinition, "motionProfile" | "automation"> & { automation: MotionTemplateAutomation }> = [
  {
    id: "automation-occlusion-portal",
    name: "Portail universel · occultation",
    categoryId: "automation-effects",
    categoryName: "Effets automatisés",
    layout: "full-bleed",
    motion: "occlusion-track",
    transition: "occlusion-cover",
    effect: "portal-depth",
    description: "Un objet couvre l’objectif, change le monde, puis restitue le mouvement sans coupe visible.",
    imageRoles: ["plan de départ", "plan d’arrivée", "objet occultant"],
    defaultAccent: "#5eead4",
    defaultBackground: "#082f35",
    tags: ["occultation", "portail", "raccord", "transition narrative", "batch", "capcut"],
    automation: {
      mode: "occlusion-portal",
      label: MOTION_AUTOMATION_LABELS["occlusion-portal"],
      shortDescription: "Raccord par objet qui masque l’objectif puis révèle le plan suivant.",
      level: "guided",
      trigger: "Objet couvrant 60–100 % du cadre",
      inputs: ["Plan A", "Plan B", "Objet ou geste d’occultation"],
      parameters: ["Direction", "Durée du masquage", "Souplesse du raccord"],
      outputs: ["Preview", "Recette CapCut", "Manifeste", "MP4 de démonstration"],
      batchable: true,
      estimatedManualActions: 5,
    },
  },
  {
    id: "automation-material-text",
    name: "Mot-clé · matière vivante",
    categoryId: "automation-effects",
    categoryName: "Effets automatisés",
    layout: "reveal-cta",
    motion: "material-flow",
    transition: "material-bloom",
    effect: "material-ink",
    description: "Un mot-clé se transforme en matière et devient le pont visuel vers la scène suivante.",
    imageRoles: ["mot-clé", "texture", "résultat"],
    defaultAccent: "#fbbf24",
    defaultBackground: "#3b2412",
    tags: ["mot-clé", "matière", "encre", "fumée", "batch", "overlay"],
    automation: {
      mode: "material-reveal",
      label: MOTION_AUTOMATION_LABELS["material-reveal"],
      shortDescription: "Transforme une donnée textuelle en texture animée réutilisable.",
      level: "direct",
      trigger: "Mot-clé saisi dans le formulaire",
      inputs: ["Mot ou phrase courte", "Image de texture", "Plan cible"],
      parameters: ["Matière", "Couleur", "Énergie", "Durée"],
      outputs: ["Overlay animé", "3 variantes", "Recette CapCut", "Preview"],
      batchable: true,
      estimatedManualActions: 3,
    },
  },
  {
    id: "automation-temporal-echo",
    name: "Écho temporel · geste causal",
    categoryId: "automation-effects",
    categoryName: "Effets automatisés",
    layout: "detail-pair",
    motion: "echo-trail",
    transition: "echo-offset",
    effect: "temporal-echo",
    description: "Chaque geste laisse des états fantômes qui expliquent l’avant, l’action et la conséquence.",
    imageRoles: ["avant", "geste", "conséquence", "détail"],
    defaultAccent: "#c4b5fd",
    defaultBackground: "#211a3f",
    tags: ["écho", "geste", "causalité", "processus", "batch"],
    automation: {
      mode: "temporal-echo",
      label: MOTION_AUTOMATION_LABELS["temporal-echo"],
      shortDescription: "Duplique et décale visuellement les étapes d’une action.",
      level: "direct",
      trigger: "Marqueur d’action ou beat audio",
      inputs: ["Plan principal", "Libellés optionnels"],
      parameters: ["Nombre d’échos", "Retard", "Opacité", "Couleur"],
      outputs: ["Overlay d’échos", "Version douce", "Version forte", "Manifest"],
      batchable: true,
      estimatedManualActions: 4,
    },
  },
  {
    id: "automation-visual-autopsy",
    name: "Autopsie visuelle · couches révélées",
    categoryId: "automation-effects",
    categoryName: "Effets automatisés",
    layout: "annotated-card",
    motion: "autopsy-peel",
    transition: "layer-peel",
    effect: "xray-blueprint",
    description: "La scène se fige et expose ses composants, ses repères et ses relations avant de se reconstruire.",
    imageRoles: ["scène", "élément 1", "élément 2", "élément 3", "recomposition"],
    defaultAccent: "#7dd3fc",
    defaultBackground: "#0c2942",
    tags: ["autopsie", "radiographie", "schéma", "preuve", "éducation", "batch"],
    automation: {
      mode: "visual-autopsy",
      label: MOTION_AUTOMATION_LABELS["visual-autopsy"],
      shortDescription: "Expose automatiquement les couches importantes d’une image ou d’un plan.",
      level: "guided",
      trigger: "Image figée ou changement de chapitre",
      inputs: ["Image principale", "Jusqu’à 3 éléments nommés"],
      parameters: ["Profondeur", "Ordre des couches", "Labels", "Couleur blueprint"],
      outputs: ["Schéma animé", "Overlay de repères", "Recette CapCut"],
      batchable: true,
      estimatedManualActions: 6,
    },
  },
  {
    id: "automation-smart-trajectory",
    name: "Trajectoire intelligente · chemin animé",
    categoryId: "automation-effects",
    categoryName: "Effets automatisés",
    layout: "timeline",
    motion: "trajectory-draw",
    transition: "path-draw",
    effect: "trajectory-ink",
    description: "Un chemin suit le sujet, devient une carte ou un diagramme, puis revient au point d’intérêt.",
    imageRoles: ["départ", "repère 1", "repère 2", "arrivée"],
    defaultAccent: "#fb7185",
    defaultBackground: "#351925",
    tags: ["trajectoire", "carte", "diagramme", "parcours", "batch"],
    automation: {
      mode: "trajectory-map",
      label: MOTION_AUTOMATION_LABELS["trajectory-map"],
      shortDescription: "Génère une trajectoire, ses points et ses labels depuis quelques ancres.",
      level: "direct",
      trigger: "Deux ou trois points d’ancrage",
      inputs: ["Plan ou image", "Points de départ et d’arrivée", "Labels facultatifs"],
      parameters: ["Courbure", "Épaisseur", "Couleur", "Cadence"],
      outputs: ["Ligne animée", "Repères", "Preview", "Manifeste"],
      batchable: true,
      estimatedManualActions: 4,
    },
  },
  {
    id: "automation-mirror-future",
    name: "Miroir du futur · reflet divergent",
    categoryId: "automation-effects",
    categoryName: "Effets automatisés",
    layout: "split-compare",
    motion: "mirror-drift",
    transition: "mirror-snap",
    effect: "mirror-ghost",
    description: "Le reflet révèle une action future ou une décision différente avant de se recaler sur la réalité.",
    imageRoles: ["réalité", "reflet", "indice", "retour"],
    defaultAccent: "#f0abfc",
    defaultBackground: "#32163c",
    tags: ["miroir", "futur", "reflet", "divergence", "batch"],
    automation: {
      mode: "mirror-future",
      label: MOTION_AUTOMATION_LABELS["mirror-future"],
      shortDescription: "Décale et transforme le reflet pour créer une contradiction narrative.",
      level: "guided",
      trigger: "Zone rectangulaire ou ligne de séparation",
      inputs: ["Plan principal", "Plan du reflet ou image secondaire"],
      parameters: ["Décalage temporel", "Angle", "Intensité du fantôme"],
      outputs: ["Plan miroir", "Version anticipation", "Recette CapCut"],
      batchable: true,
      estimatedManualActions: 5,
    },
  },
  {
    id: "automation-causal-loop",
    name: "Boucle causale · raccord infini",
    categoryId: "automation-effects",
    categoryName: "Effets automatisés",
    layout: "full-bleed",
    motion: "causal-rewind",
    transition: "causal-rewind",
    effect: "causal-pulse",
    description: "La conséquence ramène au geste initial pour créer une boucle naturelle et répétable.",
    imageRoles: ["déclencheur", "action", "résultat", "retour"],
    defaultAccent: "#a3e635",
    defaultBackground: "#1d3218",
    tags: ["boucle", "loop", "raccord", "rétention", "batch"],
    automation: {
      mode: "causal-loop",
      label: MOTION_AUTOMATION_LABELS["causal-loop"],
      shortDescription: "Construit une fin raccordée au début pour rendre la vidéo bouclable.",
      level: "direct",
      trigger: "Geste identique au début et à la fin",
      inputs: ["Plan de départ", "Plan de résultat"],
      parameters: ["Durée du retour", "Force du raccord", "Pulse sonore"],
      outputs: ["Loop preview", "Raccord final", "Recette CapCut"],
      batchable: true,
      estimatedManualActions: 3,
    },
  },
  {
    id: "automation-surface-scan",
    name: "Scan de surface · information incrustée",
    categoryId: "automation-effects",
    categoryName: "Effets automatisés",
    layout: "annotated-card",
    motion: "surface-scan",
    transition: "surface-wipe",
    effect: "surface-light",
    description: "Une lumière parcourt une surface réelle et révèle uniquement l’information attachée à cette surface.",
    imageRoles: ["surface", "zone active", "information", "résultat"],
    defaultAccent: "#67e8f9",
    defaultBackground: "#102d38",
    tags: ["scan", "surface", "tracking", "annotation", "batch"],
    automation: {
      mode: "surface-scan",
      label: MOTION_AUTOMATION_LABELS["surface-scan"],
      shortDescription: "Anime une ligne de scan et révèle des informations par zone.",
      level: "guided",
      trigger: "Zone ou surface sélectionnée",
      inputs: ["Plan principal", "Texte ou image à révéler"],
      parameters: ["Direction", "Vitesse", "Zone", "Lueur"],
      outputs: ["Scan animé", "Overlay information", "Preview"],
      batchable: true,
      estimatedManualActions: 5,
    },
  },
  {
    id: "automation-radial-recompose",
    name: "Recomposition radiale · fragments en orbite",
    categoryId: "automation-effects",
    categoryName: "Effets automatisés",
    layout: "collage-three",
    motion: "radial-orbit",
    transition: "radial-collapse",
    effect: "radial-shards",
    description: "Les fragments d’une image orbitent autour du sujet et forment une nouvelle composition.",
    imageRoles: ["image source", "fragment 1", "fragment 2", "fragment 3", "image finale"],
    defaultAccent: "#fda4af",
    defaultBackground: "#3c1b28",
    tags: ["fragments", "radial", "orbite", "recomposition", "batch"],
    automation: {
      mode: "radial-recompose",
      label: MOTION_AUTOMATION_LABELS["radial-recompose"],
      shortDescription: "Découpe visuellement une composition en fragments et les réassemble.",
      level: "direct",
      trigger: "Changement de chapitre",
      inputs: ["Une à cinq images"],
      parameters: ["Nombre de fragments", "Rayon", "Rotation", "Vitesse"],
      outputs: ["Animation radiale", "3 intensités", "Manifest", "Preview"],
      batchable: true,
      estimatedManualActions: 4,
    },
  },
  {
    id: "automation-gravity-shift",
    name: "Gravité variable · axe impossible",
    categoryId: "automation-effects",
    categoryName: "Effets automatisés",
    layout: "full-bleed",
    motion: "gravity-pivot",
    transition: "gravity-turn",
    effect: "gravity-field",
    description: "L’axe du monde pivote tandis que le sujet reste verrouillé dans sa propre gravité.",
    imageRoles: ["monde initial", "pivot", "objet verrouillé", "monde final"],
    defaultAccent: "#f9a8d4",
    defaultBackground: "#33152c",
    tags: ["gravité", "pivot", "rotation", "impossible", "batch"],
    automation: {
      mode: "gravity-shift",
      label: MOTION_AUTOMATION_LABELS["gravity-shift"],
      shortDescription: "Anime un changement d’axe et maintient le sujet sur un pivot contrôlé.",
      level: "advanced",
      trigger: "Impact ou marqueur de pivot",
      inputs: ["Plan principal", "Sujet ou objet à verrouiller"],
      parameters: ["Angle", "Axe", "Vitesse", "Intensité"],
      outputs: ["Version gauche", "Version droite", "Recette CapCut"],
      batchable: false,
      estimatedManualActions: 8,
    },
  },
  {
    id: "automation-object-witness",
    name: "Objet témoin · décor métamorphe",
    categoryId: "automation-effects",
    categoryName: "Effets automatisés",
    layout: "detail-pair",
    motion: "witness-lock",
    transition: "witness-swap",
    effect: "object-lock",
    description: "Un objet reste le même pendant que les lieux, les époques ou les situations changent autour de lui.",
    imageRoles: ["objet témoin", "lieu 1", "lieu 2", "lieu 3"],
    defaultAccent: "#fde68a",
    defaultBackground: "#302513",
    tags: ["objet", "continuité", "décor", "série", "batch"],
    automation: {
      mode: "object-witness",
      label: MOTION_AUTOMATION_LABELS["object-witness"],
      shortDescription: "Conserve un objet-repère pour relier automatiquement plusieurs scènes.",
      level: "guided",
      trigger: "Objet identique dans plusieurs plans",
      inputs: ["Objet de référence", "Deux à quatre décors"],
      parameters: ["Taille du témoin", "Ordre des lieux", "Durée par lieu"],
      outputs: ["Montage de continuité", "Cartes de lieu", "Manifest"],
      batchable: true,
      estimatedManualActions: 6,
    },
  },
  {
    id: "automation-seam-stitch",
    name: "Suture lumineuse · raccord d’arête",
    categoryId: "automation-effects",
    categoryName: "Effets automatisés",
    layout: "reveal-cta",
    motion: "seam-stitch",
    transition: "seam-join",
    effect: "seam-glow",
    description: "Une couture lumineuse suit une arête réelle et relie deux plans sans flash générique.",
    imageRoles: ["arête de départ", "ligne de suture", "plan relié", "signature"],
    defaultAccent: "#38bdf8",
    defaultBackground: "#11243b",
    tags: ["suture", "ligne", "arête", "raccord", "signature", "batch"],
    automation: {
      mode: "seam-stitch",
      label: MOTION_AUTOMATION_LABELS["seam-stitch"],
      shortDescription: "Dessine une ligne de raccord avec un point d’ancrage et une direction.",
      level: "direct",
      trigger: "Arête ou ligne choisie",
      inputs: ["Plan A", "Plan B", "Point d’ancrage"],
      parameters: ["Épaisseur", "Lueur", "Direction", "Cadence"],
      outputs: ["Overlay de suture", "3 couleurs", "Recette CapCut", "Preview"],
      batchable: true,
      estimatedManualActions: 4,
    },
  },
];

const AUTOMATION_TEMPLATES: MotionTemplateDefinition[] = AUTOMATION_TEMPLATE_SPECS.map((spec, index) => {
  const motionProfile = createMotionProfile(109 + index);
  return {
    ...spec,
    motionProfile,
    tags: [...spec.tags, spec.motion, spec.transition, spec.effect, motionProfile.id, spec.automation.mode, spec.automation.label, "effet automatisé", "vertical", "images manuelles"],
  };
});

export const MOTION_TEMPLATE_CATALOG: MotionTemplateDefinition[] = [BASE_TEMPLATE, MODULAR_EXPLAINER_TEMPLATE, AUDIO_CENTERED_CARD_TEMPLATE, ...MOTION_TEMPLATE_CATEGORIES.filter((category) => category.id !== "automation-effects" && category.id !== "multi-tool-pipeline" && category.id !== "audio-card-pipeline").flatMap((category, categoryIndex) =>
  TEMPLATE_LAYOUTS.map((layout, layoutIndex) => {
    const motion = LAYOUT_MOTIONS[layout];
    const transition = LAYOUT_TRANSITIONS[layout];
    const effect = CATEGORY_EFFECTS[category.id];
    const motionProfile = createMotionProfile(categoryIndex * TEMPLATE_LAYOUTS.length + layoutIndex + 1);
    return {
      id: `${category.id}-${layout}`,
      name: `${category.name} · ${LAYOUT_LABELS[layout]}`,
      categoryId: category.id,
      categoryName: category.name,
      layout,
      motion,
      motionProfile,
      transition,
      effect,
      description: `${CATEGORY_RECIPES[category.id]} Mouvement : ${MOTION_LABELS[motion]} (${motionProfile.label}). Transition : ${TRANSITION_LABELS[transition]}.`,
      imageRoles: ROLE_SETS[layout],
      defaultAccent: ACCENTS[(categoryIndex + layoutIndex) % ACCENTS.length],
      defaultBackground: BACKGROUNDS[(categoryIndex * 2 + layoutIndex) % BACKGROUNDS.length],
      tags: [category.id, layout, motion, motionProfile.id, motionProfile.label, transition, effect, MOTION_LABELS[motion], TRANSITION_LABELS[transition], EFFECT_LABELS[effect], "vertical", "images manuelles"],
      automation: STANDARD_AUTOMATION,
    };
  }),
 ), ...AUTOMATION_TEMPLATES];

export const MOTION_TEMPLATE_COUNT = MOTION_TEMPLATE_CATALOG.length;

export function getMotionTemplate(templateId: string): MotionTemplateDefinition {
  return MOTION_TEMPLATE_CATALOG.find((template) => template.id === templateId) || MOTION_TEMPLATE_CATALOG[0];
}

export function expectedImageCount(durationSeconds: number): number {
  return Math.max(1, Math.round(durationSeconds * MOTION_TEMPLATE_IMAGES_PER_SECOND));
}

export function durationInFrames(durationSeconds: number): number {
  return Math.max(1, Math.round(durationSeconds * MOTION_TEMPLATE_FPS));
}

export function motionTemplateImageModeLabel(mode: MotionTemplateImageMode): string {
  return mode === "provided-images" ? "Images fournies · durée répartie" : "Storyboard fixe · 2 images/s";
}

export function motionTemplateFormatLabel(format: MotionTemplateFormat): string {
  return format === "16:9" ? "Paysage · 16:9" : "Vertical · 9:16";
}

export function motionTemplateDimensions(format: MotionTemplateFormat, scale = 1): { width: number; height: number } {
  return format === "16:9"
    ? { width: Math.round(1920 * scale), height: Math.round(1080 * scale) }
    : { width: Math.round(1080 * scale), height: Math.round(1920 * scale) };
}

function clampDuration(value: unknown): number {
  const parsed = Math.round(Number(value));
  if (!Number.isFinite(parsed)) return MOTION_TEMPLATE_DEFAULT_DURATION_SECONDS;
  return Math.min(MOTION_TEMPLATE_MAX_DURATION_SECONDS, Math.max(MOTION_TEMPLATE_MIN_DURATION_SECONDS, parsed));
}

function safeText(value: unknown, fallback: string, max = 240): string {
  return typeof value === "string" ? value.trim().slice(0, max) : fallback;
}

export function createTemplateVideoDraft(
  templateId = MOTION_TEMPLATE_CATALOG[0].id,
  duration = MOTION_TEMPLATE_DEFAULT_DURATION_SECONDS,
  imageMode?: MotionTemplateImageMode,
  providedSlotCount = 1,
): TemplateVideoDraft {
  const template = getMotionTemplate(templateId);
  const durationSeconds = clampDuration(duration);
  const resolvedImageMode = imageMode || template.defaultImageMode || "fixed-cadence";
  const count = resolvedImageMode === "provided-images" ? Math.max(1, Math.round(providedSlotCount)) : expectedImageCount(durationSeconds);
  return {
    version: MOTION_TEMPLATE_VERSION,
    templateId: template.id,
    title: template.name,
    durationSeconds,
    format: "9:16",
    imageMode: resolvedImageMode,
    backgroundMode: "image-series",
    backgroundVideoAssetId: "",
    backgroundVideoName: "",
    backgroundVideoDurationSeconds: 0,
    showSubtitles: true,
    subtitle: "",
    accent: template.defaultAccent,
    background: template.defaultBackground,
    slots: Array.from({ length: count }, (_, index) => ({
      id: `${template.id}-slot-${String(index + 1).padStart(3, "0")}`,
      index: index + 1,
      role: template.imageRoles[index % template.imageRoles.length],
      caption: "",
      mediaId: "",
      mediaName: "",
      width: 0,
      height: 0,
      aspectRatio: 0,
      cropMode: "cover" as const,
    })),
    voiceAssetId: "",
    voiceName: "",
    automationText: "",
    automationAnchor: "",
    automationVariant: 1,
    updatedAt: new Date().toISOString(),
  };
}

export function normalizeTemplateVideoDraft(value: unknown): TemplateVideoDraft {
  const input = value && typeof value === "object" && !Array.isArray(value) ? value as Record<string, unknown> : {};
  const template = getMotionTemplate(safeText(input.templateId, MOTION_TEMPLATE_CATALOG[0].id, 120));
  const durationSeconds = clampDuration(input.durationSeconds);
  const rawSlots = Array.isArray(input.slots) ? input.slots : [];
  const imageMode: MotionTemplateImageMode = input.imageMode === "provided-images"
    ? "provided-images"
    : input.imageMode === "fixed-cadence"
      ? "fixed-cadence"
      : template.defaultImageMode || "fixed-cadence";
  const format: MotionTemplateFormat = input.format === "16:9" ? "16:9" : "9:16";
  const backgroundMode: MotionTemplateBackgroundMode = input.backgroundMode === "video" ? "video" : "image-series";
  const fallback = createTemplateVideoDraft(template.id, durationSeconds, imageMode, Math.max(1, rawSlots.length));
  return {
    ...fallback,
    title: safeText(input.title, fallback.title, 160),
    showSubtitles: typeof input.showSubtitles === "boolean" ? input.showSubtitles : true,
    format,
    imageMode,
    backgroundMode,
    backgroundVideoAssetId: safeText(input.backgroundVideoAssetId, "", 180),
    backgroundVideoName: safeText(input.backgroundVideoName, "", 180),
    backgroundVideoDurationSeconds: Math.min(180, Math.max(0, Number(input.backgroundVideoDurationSeconds) || 0)),
    subtitle: safeText(input.subtitle, "", 600),
    accent: /^#[0-9a-f]{6}$/i.test(String(input.accent || "")) ? String(input.accent) : fallback.accent,
    background: /^#[0-9a-f]{6}$/i.test(String(input.background || "")) ? String(input.background) : fallback.background,
    slots: fallback.slots.map((slot, index) => {
      const raw = rawSlots[index] && typeof rawSlots[index] === "object" ? rawSlots[index] as Record<string, unknown> : {};
      const width = Math.max(0, Math.round(Number(raw.width) || 0));
      const height = Math.max(0, Math.round(Number(raw.height) || 0));
      return {
        ...slot,
        caption: safeText(raw.caption, "", 240),
        mediaId: safeText(raw.mediaId, "", 180),
        mediaName: safeText(raw.mediaName, "", 180),
        width,
        height,
        aspectRatio: width && height ? Number((width / height).toFixed(4)) : 0,
        cropMode: raw.cropMode === "contain" ? "contain" : "cover",
      };
    }),
    voiceAssetId: safeText(input.voiceAssetId, "", 180),
    voiceName: safeText(input.voiceName, "", 180),
    automationText: safeText(input.automationText, "", 180),
    automationAnchor: safeText(input.automationAnchor, "", 180),
    automationVariant: Math.min(3, Math.max(1, Math.round(Number(input.automationVariant) || 1))),
    updatedAt: safeText(input.updatedAt, new Date().toISOString(), 80),
  };
}

export function resizeTemplateDraft(draft: TemplateVideoDraft, durationSeconds: number): TemplateVideoDraft {
  const normalized = normalizeTemplateVideoDraft(draft);
  const template = getMotionTemplate(normalized.templateId);
  const next = createTemplateVideoDraft(template.id, durationSeconds, normalized.imageMode, normalized.slots.length);
  return {
    ...next,
    title: normalized.title,
    format: normalized.format,
    imageMode: normalized.imageMode,
    backgroundMode: normalized.backgroundMode,
    backgroundVideoAssetId: normalized.backgroundVideoAssetId,
    backgroundVideoName: normalized.backgroundVideoName,
    backgroundVideoDurationSeconds: normalized.backgroundVideoDurationSeconds,
    showSubtitles: normalized.showSubtitles,
    subtitle: normalized.subtitle,
    accent: normalized.accent,
    background: normalized.background,
    voiceAssetId: normalized.voiceAssetId,
    voiceName: normalized.voiceName,
    automationText: normalized.automationText,
    automationAnchor: normalized.automationAnchor,
    automationVariant: normalized.automationVariant,
    slots: next.slots.map((slot, index) => normalized.slots[index] ? { ...slot, ...normalized.slots[index], index: index + 1, id: slot.id, role: template.imageRoles[index % template.imageRoles.length] } : slot),
    updatedAt: new Date().toISOString(),
  };
}

/** Change the visual template without forcing the creator to re-import existing images. */
export function switchTemplateDraft(draft: TemplateVideoDraft, templateId: string): TemplateVideoDraft {
  const normalized = normalizeTemplateVideoDraft(draft);
  const previousTemplate = getMotionTemplate(normalized.templateId);
  const nextTemplate = getMotionTemplate(templateId);
  const hasSuppliedMedia = normalized.slots.some((slot) => Boolean(slot.mediaId));
  const nextImageMode = nextTemplate.defaultImageMode && !hasSuppliedMedia ? nextTemplate.defaultImageMode : normalized.imageMode;
  const sourceSlots = nextImageMode === "provided-images"
    ? normalized.slots.filter((slot) => Boolean(slot.mediaId))
    : normalized.slots;
  const next = createTemplateVideoDraft(nextTemplate.id, normalized.durationSeconds, nextImageMode, Math.max(1, sourceSlots.length));
  return {
    ...next,
    title: normalized.title === previousTemplate.name ? nextTemplate.name : normalized.title,
    format: normalized.format,
    imageMode: nextImageMode,
    backgroundMode: normalized.backgroundMode,
    backgroundVideoAssetId: normalized.backgroundVideoAssetId,
    backgroundVideoName: normalized.backgroundVideoName,
    backgroundVideoDurationSeconds: normalized.backgroundVideoDurationSeconds,
    showSubtitles: normalized.showSubtitles,
    subtitle: normalized.subtitle,
    accent: normalized.accent,
    background: normalized.background,
    voiceAssetId: normalized.voiceAssetId,
    voiceName: normalized.voiceName,
    automationText: normalized.automationText,
    automationAnchor: normalized.automationAnchor,
    automationVariant: normalized.automationVariant,
    slots: next.slots.map((slot, index) => sourceSlots[index]
      ? { ...slot, ...sourceSlots[index], id: slot.id, index: index + 1, role: nextTemplate.imageRoles[index % nextTemplate.imageRoles.length] }
      : slot),
    updatedAt: new Date().toISOString(),
  };
}

/** Preserve the existing cadence mode while allowing a compact, source-driven mode. */
export function switchTemplateImageMode(draft: TemplateVideoDraft, imageMode: MotionTemplateImageMode): TemplateVideoDraft {
  const normalized = normalizeTemplateVideoDraft(draft);
  const sourceSlots = imageMode === "provided-images"
    ? normalized.slots.filter((slot) => Boolean(slot.mediaId))
    : normalized.slots;
  const next = createTemplateVideoDraft(normalized.templateId, normalized.durationSeconds, imageMode, Math.max(1, sourceSlots.length));
  return {
    ...next,
    title: normalized.title,
    format: normalized.format,
    showSubtitles: normalized.showSubtitles,
    backgroundMode: normalized.backgroundMode,
    backgroundVideoAssetId: normalized.backgroundVideoAssetId,
    backgroundVideoName: normalized.backgroundVideoName,
    backgroundVideoDurationSeconds: normalized.backgroundVideoDurationSeconds,
    subtitle: normalized.subtitle,
    accent: normalized.accent,
    background: normalized.background,
    voiceAssetId: normalized.voiceAssetId,
    voiceName: normalized.voiceName,
    automationText: normalized.automationText,
    automationAnchor: normalized.automationAnchor,
    automationVariant: normalized.automationVariant,
    slots: next.slots.map((slot, index) => sourceSlots[index]
      ? { ...slot, ...sourceSlots[index], id: slot.id, index: index + 1, role: getMotionTemplate(normalized.templateId).imageRoles[index % getMotionTemplate(normalized.templateId).imageRoles.length] }
      : slot),
    updatedAt: new Date().toISOString(),
  };
}

export function ensureTemplateDraftSlotCount(draft: TemplateVideoDraft, minimumCount: number): TemplateVideoDraft {
  const normalized = normalizeTemplateVideoDraft(draft);
  if (normalized.slots.length >= minimumCount || normalized.imageMode !== "provided-images") return normalized;
  const template = getMotionTemplate(normalized.templateId);
  const extraSlots = createTemplateVideoDraft(template.id, normalized.durationSeconds, "provided-images", minimumCount).slots.slice(normalized.slots.length);
  return { ...normalized, slots: [...normalized.slots, ...extraSlots], updatedAt: new Date().toISOString() };
}

export function runTemplatePreflight(draft: TemplateVideoDraft): TemplatePreflight {
  const normalized = normalizeTemplateVideoDraft(draft);
  const filled = normalized.slots.filter((slot) => Boolean(slot.mediaId)).length;
  const videoOnly = normalized.backgroundMode === "video" && Boolean(normalized.backgroundVideoAssetId);
  const videoReady = videoOnly && normalized.backgroundVideoDurationSeconds > 0;
  const targetDimensions = motionTemplateDimensions(normalized.format);
  const minimumSourceDimensions = motionTemplateDimensions(normalized.format, 2 / 3);
  const targetAspectRatio = targetDimensions.width / targetDimensions.height;
  const expected = videoReady ? 0 : normalized.imageMode === "provided-images" ? filled : expectedImageCount(normalized.durationSeconds);
  const unknownDimensions = normalized.slots.filter((slot) => slot.mediaId && (slot.width <= 0 || slot.height <= 0)).length;
  const lowResolution = normalized.slots.filter((slot) => slot.mediaId && (slot.width > 0 && slot.height > 0) && (slot.width < minimumSourceDimensions.width || slot.height < minimumSourceDimensions.height)).length;
  const cropped = normalized.slots.filter((slot) => slot.mediaId && slot.aspectRatio > 0 && Math.abs(slot.aspectRatio - targetAspectRatio) > 0.08).length;
  const cardTextCount = normalized.slots.filter((slot) => Boolean(slot.caption.trim())).length;
  const blockers = normalized.backgroundMode === "video" && !normalized.backgroundVideoAssetId
    ? ["Fournissez une vidéo pour le fond sélectionné."]
    : normalized.backgroundMode === "video" && !videoReady
      ? ["Réimportez la vidéo de fond pour vérifier sa durée et pouvoir la boucler."]
    : normalized.imageMode === "provided-images"
      ? (filled < 1 && !videoReady ? ["Fournissez au moins une image pour le rendu final."] : [])
      : (filled < expected && !videoReady ? [`${expected - filled} image(s) manquante(s) pour cette durée.`] : []);
  if (normalized.templateId === "audio-centered-cards" && !normalized.voiceAssetId) blockers.unshift("Fournissez un audio ou une narration pour ce template.");
  if (normalized.templateId === "audio-centered-cards" && cardTextCount === 0) blockers.unshift("Ajoutez au moins un texte sur une carte avant le rendu.");
  const warnings = [
    ...(lowResolution ? [`${lowResolution} image(s) ont une résolution inférieure à ${minimumSourceDimensions.width}×${minimumSourceDimensions.height}.`] : []),
    ...(unknownDimensions ? [`${unknownDimensions} image(s) ont des dimensions non vérifiées.`] : []),
    ...(cropped ? [`${cropped} image(s) seront recadrées pour le format ${normalized.format}.`] : []),
    ...(normalized.templateId === "audio-centered-cards" && cardTextCount > 0 && cardTextCount < normalized.slots.length ? [`${normalized.slots.length - cardTextCount} carte(s) utilisent encore leur libellé par défaut faute de texte.`] : []),
    ...(normalized.showSubtitles && !normalized.subtitle ? ["Le sous-titre est activé mais aucun texte n’est renseigné."] : []),
  ];
  return {
    ready: blockers.length === 0,
    blockers,
    warnings,
    imageCount: filled,
    expectedImageCount: expected,
    durationSeconds: normalized.durationSeconds,
    checks: [
      { label: "Format de sortie", ok: true, detail: `${targetDimensions.width} × ${targetDimensions.height} · 30 fps` },
      { label: "Durée finale", ok: true, detail: `${normalized.durationSeconds} s · ${durationInFrames(normalized.durationSeconds)} frames vidéo` },
      { label: "Images manuelles", ok: normalized.imageMode === "provided-images" ? (filled > 0 || videoReady) : filled === expected || videoReady, detail: videoReady ? "Fond vidéo fourni · images facultatives" : normalized.imageMode === "provided-images" ? `${filled} image(s) fournies · durée répartie automatiquement` : `${filled}/${expected} images affectées` },
      { label: "Qualité source", ok: lowResolution === 0 && unknownDimensions === 0, detail: lowResolution ? `${lowResolution} source(s) à vérifier` : unknownDimensions ? `${unknownDimensions} source(s) sans dimensions` : `Minimum ${minimumSourceDimensions.width}×${minimumSourceDimensions.height} respecté` },
      { label: `Recadrage ${normalized.format}`, ok: cropped === 0, detail: cropped ? `${cropped} recadrage(s) à contrôler` : "Aucun recadrage important" },
      ...(normalized.templateId === "audio-centered-cards" ? [{ label: "Texte des cartes", ok: cardTextCount > 0, detail: cardTextCount ? `${cardTextCount} carte(s) avec texte fourni` : "Au moins un texte est requis" }] : []),
    ],
  };
}

export function templateVideoManifest(draft: TemplateVideoDraft): Record<string, unknown> {
  const normalized = normalizeTemplateVideoDraft(draft);
  return {
    version: MOTION_TEMPLATE_VERSION,
    templateId: normalized.templateId,
    templateName: getMotionTemplate(normalized.templateId).name,
    format: normalized.format,
    dimensions: motionTemplateDimensions(normalized.format),
    fps: MOTION_TEMPLATE_FPS,
    imageMode: normalized.imageMode,
    durationSeconds: normalized.durationSeconds,
    expectedImageCount: normalized.imageMode === "provided-images" ? normalized.slots.filter((slot) => Boolean(slot.mediaId)).length : expectedImageCount(normalized.durationSeconds),
    title: normalized.title,
    showSubtitles: normalized.showSubtitles,
    subtitle: normalized.subtitle,
    accent: normalized.accent,
    background: normalized.background,
    backgroundMode: normalized.backgroundMode,
    backgroundVideoAssetId: normalized.backgroundVideoAssetId,
    backgroundVideoName: normalized.backgroundVideoName,
    backgroundVideoDurationSeconds: normalized.backgroundVideoDurationSeconds,
    slots: normalized.slots.map((slot) => ({ ...slot })),
    voiceName: normalized.voiceName,
    automationText: normalized.automationText,
    automationAnchor: normalized.automationAnchor,
    automationVariant: normalized.automationVariant,
    automation: getMotionTemplate(normalized.templateId).automation,
    pipeline: getMotionTemplate(normalized.templateId).pipeline || null,
    exportedAt: new Date().toISOString(),
  };
}
