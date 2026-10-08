import {
  PRODUCTION_STAGE_DEFINITIONS,
  PRODUCTION_VOICE_CHECKS,
  type ContentProductionProject,
  type ProductionAsset,
  type ProductionScene,
  type ProductionStage,
} from "./content-production";
import { emptyWorkflow } from "./production-workflow";

export const LUXURY_HOUSE_PROJECT_ID = "maquette-maison-luxe-60s";
export const LUXURY_HOUSE_ASSET_ROOT = "/production/luxury-house-maquette";

const COMMON_VIDEO_RULES = `
Sujet constant : une seule architecte adulte, visible uniquement par ses mains et ses avant-bras. Elle porte toujours une chemise en lin charbon avec un petit revers ivoire, sans bijoux ni vernis. Son visage, ses yeux, ses cheveux et son corps ne doivent jamais entrer dans le cadre. Les mêmes mains, la même table de travail en noyer, le même socle et la même villa doivent rester cohérents d'un plan au suivant.
Cadre constant : vertical 9:16, rendu photoréaliste documentaire, profondeur de champ naturelle, lumière d'atelier chaude et contrôlée, aucune marque, aucun logo, aucun texte lisible dans l'image.
Règles physiques : chaque pièce doit être tenue par les doigts, toucher une surface ou rester posée par gravité ; aucun objet ne flotte, ne se téléporte, ne se liquéfie ou ne se transforme instantanément. Les doigts, ongles, bords du carton, verre acrylique, bois, colle, règle et outils restent nets et raccordés.
Interdictions générales : pas de morphing, pas de mains ou doigts déformés, pas de main supplémentaire, pas de nouveau personnage, pas de changement de vêtement, de décor, d'architecture, d'échelle, de météo ou de lumière, pas de mouvement brusque, pas de coupe interne, pas de time-lapse, pas de rénovation instantanée, pas de texte, sous-titres, watermark ou logo.`;

function makeVideoPrompt(input: {
  scene: string;
  reference: string;
  action: string;
  camera: string;
  continuity: string;
}): string {
  return `PROMPT IMAGE-VERS-VIDÉO — ${input.scene}
Générer un seul plan continu de 5 secondes en vertical 9:16 à partir de l'image de référence exacte associée à cette scène. Préserver la maquette, la table et la position initiale visibles dans l'image ; ne modifier que l'action décrite ci-dessous.

Image de référence : ${input.reference}

Chronologie précise : 0,0–0,6 s, immobiliser presque complètement la composition pour verrouiller le raccord et la position des mains ; 0,6–2,4 s, ${input.action} ; 2,4–3,5 s, ralentir naturellement le geste et laisser la pièce, l'outil et les doigts se stabiliser sous l'effet de la gravité ; 3,5–4,3 s, laisser l'architecte observer le résultat sans ajouter d'autre pièce ; 4,3–5,0 s, maintenir une image stable pour préparer le plan suivant.

Caméra : ${input.camera}
Continuité de sortie : ${input.continuity}
${COMMON_VIDEO_RULES}`;
}

const scenes: ProductionScene[] = [
  { id: "scene-01", order: 1, title: "Croquis et implantation", function: "accroche", visual: "Les mains de l'architecte tracent l'implantation de la villa et vérifient les proportions sur le plan à l'échelle.", duration: "0–5 s" },
  { id: "scene-02", order: 2, title: "Découpe du socle", function: "préparation", visual: "Elle découpe proprement le socle en carton plume en suivant une ligne mesurée avec une équerre.", duration: "5–10 s" },
  { id: "scene-03", order: 3, title: "Fondation et premier mur", function: "progression", visual: "Elle pose le premier mur sur le socle et contrôle l'angle avant que la colle ne prenne.", duration: "10–15 s" },
  { id: "scene-04", order: 4, title: "Murs du rez-de-chaussée", function: "progression", visual: "Les murs blancs forment le plan en L et ouvrent un patio central.", duration: "15–20 s" },
  { id: "scene-05", order: 5, title: "Grande baie vitrée", function: "progression", visual: "Elle installe le panneau acrylique fumé de la baie vitrée du patio.", duration: "20–25 s" },
  { id: "scene-06", order: 6, title: "Étage en retrait", function: "volume", visual: "Elle dépose le volume du premier étage en retrait et vérifie le porte-à-faux.", duration: "25–30 s" },
  { id: "scene-07", order: 7, title: "Toiture et puits de lumière", function: "volume", visual: "Elle pose la toiture plate avec son ouverture carrée et contrôle son horizontalité.", duration: "30–35 s" },
  { id: "scene-08", order: 8, title: "Escalier intérieur", function: "détail", visual: "Elle place une marche en bois avec une pince fine et ajuste la circulation intérieure.", duration: "35–40 s" },
  { id: "scene-09", order: 9, title: "Terrasse en bois", function: "matière", visual: "Elle aligne une lame de terrasse en noyer le long du patio vitré.", duration: "40–45 s" },
  { id: "scene-10", order: 10, title: "Piscine et paysage", function: "paysage", visual: "Elle positionne le bassin bleu et prépare les cyprès miniatures autour de la villa.", duration: "45–50 s" },
  { id: "scene-11", order: 11, title: "Lumière et vérification", function: "contrôle", visual: "Elle place une fine lumière chaude et vérifie l'alignement général avant la révélation.", duration: "50–55 s" },
  { id: "scene-12", order: 12, title: "Révélation finale", function: "révélation", visual: "Les mains font pivoter légèrement la base pour révéler la maquette achevée, éclairée et paysagée.", duration: "55–60 s" },
];

const promptInputs = [
  {
    reference: "01_croquis_implantation.png",
    action: "la main gauche maintient la règle métallique parfaitement parallèle au trait principal pendant que la main droite trace une seule ligne de fondation au crayon mécanique, puis soulève le crayon de quelques millimètres",
    camera: "vue trois-quarts plongeante, très léger travelling vers le plan, sans zoom numérique ; garder les deux mains, la règle, le plan et les échantillons dans le cadre",
    continuity: "terminer sur la pointe du crayon près de l'angle du futur socle ; le plan et la règle doivent rester au même endroit pour raccorder avec la découpe",
  },
  {
    reference: "02_decoupe_du_socle.png",
    action: "la main gauche plaque l'équerre transparente contre le bord du carton plume tandis que la main droite fait glisser le cutter de précision une seule fois le long du trait, avec une pression régulière et contrôlée ; la lame s'arrête avant les doigts",
    camera: "petit mouvement latéral de moins de dix centimètres suivant la ligne de coupe, hauteur au-dessus de la table, aucun changement d'objectif",
    continuity: "finir sur l'arête fraîche du socle et la lame immobile ; ne pas détacher ni faire apparaître une nouvelle pièce avant le raccord suivant",
  },
  {
    reference: "03_fondation_et_socle.png",
    action: "la main droite dépose une fine ligne de colle sur le chant intérieur du petit mur blanc, puis les deux mains poussent ce même mur contre l'angle du socle jusqu'à ce que l'équerre confirme un angle droit",
    camera: "travelling avant très lent vers l'angle du socle, à hauteur de la maquette, en gardant les points de contact colle-carton et doigts-mur lisibles",
    continuity: "finir sur le mur posé mais encore humide et sur l'équerre en contact ; aucune autre paroi ne doit se construire spontanément",
  },
  {
    reference: "04_murs_du_rez_de_chaussee.png",
    action: "la main gauche maintient le panneau d'angle vertical tandis que la main droite applique une ligne très fine d'adhésif avec l'applicateur blanc, puis les doigts pressent le panneau contre le mur existant ; l'ouverture du patio reste vide",
    camera: "arc horizontal très doux autour de l'angle avant, inférieur à quinze degrés, sans zoom ni accélération, avec les lignes verticales toujours droites",
    continuity: "terminer sur le plan en L fermé et le patio central ouvert ; le bord avant du mur devient l'axe visuel de raccord vers la baie vitrée",
  },
  {
    reference: "05_baies_vitrees.png",
    action: "la main gauche tient le panneau acrylique fumé exactement vertical tandis que la main droite maintient la petite équerre et fait descendre le bord inférieur de quelques millimètres dans son rail ; l'acrylique s'arrête sans vibrer",
    camera: "léger travelling latéral au niveau de la baie, avec une profondeur de champ suffisante pour voir les deux mains, l'épaisseur de l'acrylique et le patio",
    continuity: "finir avec le panneau droit et aligné ; la caméra se rapproche de sa ligne supérieure pour préparer la pose du volume d'étage, sans créer de mur supplémentaire",
  },
  {
    reference: "06_etage_en_retrait.png",
    action: "la main gauche descend le volume blanc du premier étage en le tenant par ses deux coins tandis que la main droite mesure le retrait au-dessus du vitrage avec la règle en acier ; les doigts relâchent progressivement quand le porte-à-faux est stable",
    camera: "mouvement vertical ascendant très lent de quelques centimètres, angle trois-quarts à hauteur de la maquette, en conservant le vitrage du rez-de-chaussée dans le bas de l'image",
    continuity: "finir sur le volume supérieur posé en retrait et sur sa ligne de toiture vide ; aucun toit ne doit apparaître avant la scène suivante",
  },
  {
    reference: "07_toiture_plate_et_puits_de_lumiere.png",
    action: "la main gauche abaisse la dalle de toiture plate par ses deux bords et la main droite fait glisser le petit niveau à bulle sur sa surface jusqu'à ce que la bulle se centre ; elle retire ensuite le niveau sans déplacer la dalle",
    camera: "petit travelling avant depuis l'ouverture du puits de lumière vers le niveau, sans rotation forte, en gardant le rez-de-chaussée et l'étage dans le même axe",
    continuity: "finir sur la dalle horizontale et l'ouverture carrée du puits de lumière ; la caméra doit pouvoir descendre vers le patio et l'escalier intérieur",
  },
  {
    reference: "08_escalier_et_interieur.png",
    action: "la main gauche place une seule marche en chêne avec la pince fine, au bout de la volée existante, pendant que la main droite maintient la règle sous le limon ; la pince se retire lentement après l'alignement de la marche",
    camera: "macro très stable à travers le patio vitré, légère descente vers la marche, sans masquer le contact pince-bois ni inventer de mobilier",
    continuity: "finir sur l'escalier continu et sur l'ouverture du patio ; la ligne de la règle doit guider le regard vers le bord de la terrasse",
  },
  {
    reference: "09_terrasse_en_bois.png",
    action: "la main gauche pousse une seule lame de bois chaud contre la rive du patio tandis que la main droite serre le petit clamp de quelques tours ; la lame reste parallèle au bâtiment et ne s'allonge pas",
    camera: "travelling latéral de moins de vingt centimètres au ras de la terrasse, avec un reflet doux sur le vitrage et les deux mains dans la zone inférieure du cadre",
    continuity: "finir sur la lame alignée mais sans ajouter de terrasse entière ; son bord long devient l'axe de raccord vers le bassin extérieur",
  },
  {
    reference: "10_piscine_et_paysage.png",
    action: "la main gauche fait glisser le rectangle d'acrylique bleu jusqu'à sa position finale et la main droite vérifie son parallélisme avec la petite règle ; les deux cyprès restent posés à côté, prêts à être ajoutés mais immobiles",
    camera: "recul très lent et légèrement surélevé pour révéler la relation entre villa, terrasse et bassin, sans orbitale rapide ni changement de focale",
    continuity: "finir sur le bassin parfaitement plat, les cyprès encore séparés et le patio lisible ; ne pas faire pousser de végétation ni remplir tout le paysage",
  },
  {
    reference: "11_eclairage_et_verification.png",
    action: "la main gauche place la fine bande LED chaude dans le patio sans faire passer de câble visible sur la façade tandis que la main droite maintient l'équerre contre le volume avant ; la lumière s'allume doucement et révèle seulement l'intérieur déjà construit",
    camera: "petit mouvement de grue vers le bas et l'avant, très stable, pour faire entrer simultanément la lumière chaude, l'escalier, la piscine et l'équerre dans le cadre",
    continuity: "finir sur la villa presque achevée et éclairée ; la main droite retire l'équerre vers le bas du cadre pour laisser un espace propre à la révélation finale",
  },
  {
    reference: "12_revelation_maquette_finale.png",
    action: "la main gauche fait pivoter la base de présentation de quelques degrés, avec une force régulière, tandis que la main droite accompagne le bord sans toucher la villa ; le mouvement s'arrête naturellement sur la vue trois-quarts la plus lisible",
    camera: "recul cinématique très lent depuis la maquette vers une vue trois-quarts plus large, sans zoom artificiel, en gardant les mains dans le premier plan et toute la villa centrée",
    continuity: "c'est le dernier plan : maintenir la révélation finale sur la dernière seconde, avec le modèle stable, la lumière intérieure discrète et aucun fondu vers une autre scène",
  },
];

const imageNames = [
  "01_croquis_implantation.png",
  "02_decoupe_du_socle.png",
  "03_fondation_et_socle.png",
  "04_murs_du_rez_de_chaussee.png",
  "05_baies_vitrees.png",
  "06_etage_en_retrait.png",
  "07_toiture_plate_et_puits_de_lumiere.png",
  "08_escalier_et_interieur.png",
  "09_terrasse_en_bois.png",
  "10_piscine_et_paysage.png",
  "11_eclairage_et_verification.png",
  "12_revelation_maquette_finale.png",
];

const assets: ProductionAsset[] = scenes.map((scene, index) => ({
  id: `luxury-asset-${String(index + 1).padStart(2, "0")}`,
  fileName: imageNames[index],
  sceneId: scene.id,
  generator: "imagegen · image originale du projet",
  promptType: "prompt vidéo · image-vers-vidéo",
  referenceAssetId: index === 0 ? "plan de départ" : imageNames[index - 1],
  prompt: makeVideoPrompt({ scene: `${scene.order.toString().padStart(2, "0")} · ${scene.title.toUpperCase()}`, ...promptInputs[index] }),
  version: "luxury-maquette-video-v1",
  status: "à vérifier",
  src: `${LUXURY_HOUSE_ASSET_ROOT}/${imageNames[index]}`,
}));

const stages: ProductionStage[] = PRODUCTION_STAGE_DEFINITIONS.map((definition) => ({
  ...definition,
  status: definition.id === "idea" ? "idee" : definition.id === "brief" ? "brief" : definition.id === "images" ? "genere" : "a-verifier",
  done: false,
  humanValidated: false,
}));

export function makeLuxuryHouseMaquetteProject(): ContentProductionProject {
  return {
    schemaVersion: 5,
    revision: 0,
    origin: null,
    media: [],
    productionIntent: null,
    classificationSummary: { classification: "unclassified", mediaCount: 0, classifiedCount: 0, unclassifiedCount: 0, originalCount: 0, reusedCount: 0, hybridCount: 0 },
    workflow: emptyWorkflow(),
    publicationUrl: "",
    projectId: LUXURY_HOUSE_PROJECT_ID,
    title: "Maquette d'une maison de luxe · 60 secondes",
    updatedAt: new Date().toISOString(),
    archivedAt: null,
    niche: "Architecture, maquettes et savoir-faire créatif",
    editorialLine: "Montrer la réflexion de l'architecte par les gestes, les proportions et les matières.",
    role: "cœur",
    contentType: "Démonstration",
    format: "Vidéo verticale 9:16",
    style: "Documentaire réaliste, mains visibles, visage hors champ, esthétique architecturale premium",
    audience: "Curieux d'architecture, de design, de bricolage minutieux et de fabrication de maquettes.",
    promise: "Voir une villa contemporaine miniature naître étape par étape en une minute, avec des gestes précis et crédibles.",
    referenceUrl: "Création originale / aucune vidéo externe utilisée",
    rights: "creation-originale",
    rightsNote: "Les 12 images sont originales et générées pour ce projet. Aucun visage n'est utilisé. Chaque image est reliée ci-dessous à son prompt vidéo exact.",
    script: "Une maison de luxe commence par une idée précise.\n\nOn trace d'abord les proportions, puis on découpe le socle et on pose les premiers murs. Chaque angle est vérifié avant de continuer.\n\nLa lumière, le bois et l'eau arrivent ensuite : une maison élégante ne tient pas seulement à sa forme, mais à la façon dont elle organise les usages.\n\nEn une minute, la maquette devient une vision complète — pensée, construite et contrôlée par les mains de son architecte.",
    storyboardNote: "12 plans de 5 secondes, exactement 60 secondes. Pour chaque plan image-vers-vidéo, préparer 9 images cohérentes de référence qui détaillent le geste, l'objet manipulé, la position des mains, la caméra et l'état de la maquette. Les 12 images affichées ici sont les images maîtresses de chaque plan ; les 9 vues de mouvement sont à produire dans le fournisseur gratuit choisi avant animation. Mention ajoutée le 2026-10-08 : ces nombres suivent la convention en vigueur à la production de ce projet (9 repères pour un clip de 5 s), pas la convention actuelle. L'autorité « Densité d'images » de memory/agents/03-video-capcut-medias.md impose 12 repères pour un clip image-vers-vidéo de 8 s et ne s'applique pas rétroactivement ici : les douze images maîtresses sont déjà livrées sous public/production/luxury-house-maquette et le script annonce exactement une minute.",
    animationNote: "Générer 12 clips image-vers-vidéo de 5 secondes, soit 60 secondes au total. Pour chaque clip, utiliser l'image maîtresse affichée et un jeu de 9 images de mouvement cohérentes ; ne jamais demander au générateur de construire plusieurs étapes dans un même plan. Tester d'abord Pika avec l'offre gratuite affichée, sans carte bancaire ni abonnement ; arrêter si un paiement est demandé. Contrôler chaque raccord dans CapCut, en 9:16, avec des fondus courts ou des raccords motivés par la règle, le bord du socle, le vitrage ou la terrasse. Le nom de fournisseur et l'offre gratuite cités sont un fait daté du 20 août 2026, conservé comme historique de production ; ils ne sont ni une consigne ni une vérification actuelle (voir memory/2026-10-07/agents-section-4-dated-facts.md).",
    voiceNote: "Voix off calme et courte, enregistrée ou générée localement sans abonnement. Sous-titres relus dans CapCut. Si la vidéo est publiée sans narration, conserver les sons de papier, carton, bois et outils à niveau discret.",
    voiceChecks: Object.fromEntries(PRODUCTION_VOICE_CHECKS.map((label) => [label, false])),
    capcutNote: "Montage final exclusivement dans CapCut : importer les 12 clips, régler la durée totale à 60,0 secondes, ajouter la voix et une musique dont la licence autorise TikTok et YouTube Shorts, puis exporter en 1080×1920 à 30 fps.",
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
    publicationNote: "Publication manuelle après contrôle du fichier exporté, sans réutiliser la vidéo d'un autre créateur.",
    scenes,
    assets,
    stages,
    connections: [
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
    ],
  };
}
