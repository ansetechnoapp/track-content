import type { RightsStatus, StudioAutomationStep, StudioPlan, StudioStrategy, StudioStoryboardScene } from "../domain/studio";
import { fetchPublicVideo } from "../lib/youtube-video";
import { tokenize, topTerms } from "./public-analysis-service";

const CLEARED_RIGHTS: RightsStatus[] = ["owned", "licensed", "public-domain"];

export async function createStudioPlan(input: {
  rawUrl: string;
  rightsStatus: RightsStatus;
  rightsNote: string;
  niche?: string;
  audience?: string;
  ideaContext?: { title: string; angle: string; promise: string; format: string };
}): Promise<StudioPlan> {
  const video = await fetchPublicVideo(input.rawUrl);
  const terms = topTerms(tokenize(`${video.title} ${video.description} ${input.ideaContext?.title || ""} ${input.ideaContext?.angle || ""}`), 4).map((item) => item.term);
  const niche = input.niche?.trim() || inferNiche(terms);
  const audience = input.audience?.trim() || inferAudience(niche);
  const rightsNote = input.rightsNote.trim();
  const hasClearedStatus = CLEARED_RIGHTS.includes(input.rightsStatus);
  const sourceRightsCleared = hasClearedStatus && rightsNote.length > 0;
  const blockingReasons = sourceRightsCleared
    ? []
    : [
        hasClearedStatus ? "Le statut est sélectionné, mais aucune preuve ou note n’a été enregistrée." : "Les droits de la source ne sont pas confirmés.",
        "Ajoutez une preuve ou une note de licence avant toute utilisation de fichiers visuels ou audio.",
      ];
  const createdAt = new Date().toISOString();
  const projectId = `studio-${video.videoId}-${Date.now().toString(36)}`;

  return {
    projectId,
    status: sourceRightsCleared ? "ready_for_review" : "blocked",
    createdAt,
    rightsStatus: input.rightsStatus,
    rightsNote,
    blockingReasons,
    source: {
      videoId: video.videoId,
      url: video.url,
      title: video.title,
      channelName: video.channelName,
      publishedAt: video.publishedAt,
      durationSeconds: video.durationSeconds,
      thumbnail: video.thumbnail,
      descriptionExcerpt: video.description.slice(0, 320),
      captionsAvailable: video.captions.length > 0,
    },
    brief: {
      niche,
      audience,
      originalAngle: input.ideaContext?.angle || `Analyser ${niche} avec un exemple vérifiable, une explication simple et un point de vue propre à votre chaîne.`,
      promise: input.ideaContext?.promise || `En moins de 90 secondes, donner une idée utile sur ${niche} sans reprendre le script, la voix, le montage ou les images de la source.`,
      differentiator: input.ideaContext ? `Transformer l’idée « ${input.ideaContext.title} » en ${input.ideaContext.format.toLocaleLowerCase()} avec des preuves, une limite claire et une expression propre.` : "Ajouter une preuve vérifiée, une limite claire et une recommandation concrète que la source ne formule pas de la même manière.",
    },
    strategy: buildStrategy(niche, audience),
    script: buildScript(niche, audience, video.title, terms),
    storyboard: buildStoryboard(niche),
    assetChecklist: [
      "Remplacer les images source par des fichiers détenus, licenciés ou du domaine public.",
      "Créer vous-même les captures d’écran, graphiques et animations nécessaires.",
      "Utiliser une voix enregistrée localement ou une voix dont la licence autorise l’usage prévu.",
      "Remplacer la musique originale par une piste dont la licence est documentée.",
      "Conserver dans le projet la preuve de licence et la source de chaque asset.",
    ],
    checks: [
      { label: "Droits documentés", detail: sourceRightsCleared ? "Le statut déclaré permet de préparer un brouillon." : "Bloquant : confirmer les droits avant d’utiliser un fichier source.", required: true },
      { label: "Script original", detail: "Le texte proposé est une structure neuve et doit être relu avant enregistrement.", required: true },
      { label: "Faits vérifiés", detail: "Les chiffres, noms et promesses de la source restent à vérifier séparément.", required: true },
      { label: "Audio autorisé", detail: "Ne pas reprendre automatiquement la musique ou la voix de la source.", required: true },
      { label: "Relecture humaine", detail: "Valider le résultat avant export ou publication.", required: true },
    ],
    nextActions: sourceRightsCleared
      ? ["Rassembler les assets autorisés dans un dossier projet.", "Relire le script et remplacer les éléments entre crochets.", "Monter localement dans Kdenlive, puis contrôler les sous-titres.", "Exporter une version 9:16 et vérifier le rendu sur téléphone."]
      : ["Obtenir l’autorisation ou retrouver une alternative sous licence compatible.", "Renseigner la preuve dans le registre de sources.", "Relancer le plan seulement quand le statut des droits est confirmé."],
    sourcePolicy: "La source sert à comprendre un sujet et une structure. Le produit final doit utiliser des assets autorisés et une expression originale ; l’application ne télécharge ni ne republie automatiquement la vidéo source.",
  };
}

function buildStrategy(niche: string, audience: string): StudioStrategy {
  const steps: StudioAutomationStep[] = [
    {
      id: "source",
      label: "Référence et registre",
      owner: "automatique",
      action: "Lire les métadonnées publiques, normaliser l’URL et créer une fiche de source.",
      output: "Fiche source + statut des droits",
      gate: "Bloquer si la licence, l’autorisation ou le domaine public ne sont pas documentés.",
    },
    {
      id: "angle",
      label: "Angle original",
      owner: "automatique",
      action: `Proposer un angle propre pour ${niche}, adapté à ${audience.toLocaleLowerCase()}.`,
      output: "Brief, promesse et différenciation",
      gate: "Le créateur choisit l’angle et refuse toute imitation du script ou du montage source.",
    },
    {
      id: "evidence",
      label: "Faits et preuves",
      owner: "humain",
      action: "Vérifier les chiffres, noms, citations, dates et promesses avant narration.",
      output: "Fiche de faits vérifiés",
      gate: "Aucun chiffre non confirmé ne passe dans le script final.",
    },
    {
      id: "assets",
      label: "Pack d’assets",
      owner: "local",
      action: "Rassembler des visuels détenus, licenciés ou créés par l’équipe ; produire les graphiques et captures nécessaires.",
      output: "Dossier assets + preuves de licence",
      gate: "Ne pas retirer de filigrane, logo ou attribution pour faire passer un asset tiers pour le nôtre.",
    },
    {
      id: "production",
      label: "Script, voix et montage",
      owner: "local",
      action: "Générer le brouillon, enregistrer une voix autorisée et monter une version verticale avec les outils locaux.",
      output: "Rough cut 9:16 + sous-titres",
      gate: "Remplacer la voix, la musique, les images et le montage de la référence.",
    },
    {
      id: "quality",
      label: "Contrôle avant export",
      owner: "humain",
      action: "Relire le contenu, contrôler les droits, les faits, le rendu et la promesse éditoriale.",
      output: "Version exportable + journal de validation",
      gate: "La publication reste manuelle tant que tous les contrôles ne sont pas validés.",
    },
  ];

  return {
    methodName: "Source → preuve → transformation → contrôle",
    objective: `Produire régulièrement du contenu original sur ${niche} pour ${audience.toLocaleLowerCase()}, sans confondre inspiration et republication.`,
    cadence: "Commencer par 3 contenus testés par semaine, mesurer la rétention et les retours, puis augmenter seulement si la qualité reste stable.",
    pillars: [
      `Éducation utile sur ${niche}`,
      "Démonstrations et comparaisons créées localement",
      "Décryptage de promesses et vérification des faits",
    ],
    steps,
    nonNegotiables: [
      "Droits documentés avant toute utilisation d’un asset tiers.",
      "Expression, narration et montage originaux.",
      "Validation humaine avant export et publication.",
      "Aucun abonnement ou outil payant obligatoire.",
    ],
  };
}

function inferNiche(terms: string[]): string {
  if (!terms.length) return "votre sujet";
  const joined = terms.join(" ").toLocaleLowerCase();
  if (/(tiktok|monétisation|revenus?|résultats?)/u.test(joined)) return "création de contenu et monétisation TikTok";
  if (/(youtube|vidéo|automatisation)/u.test(joined)) return "création vidéo et automatisation";
  return terms.slice(0, 2).join(" et ");
}

function inferAudience(niche: string): string {
  if (/(tiktok|contenu|vidéo)/iu.test(niche)) return "Créateurs débutants qui veulent produire des vidéos verticales sans montrer leur visage";
  return "Personnes intéressées par cette niche, avec un niveau débutant à intermédiaire";
}

function buildScript(niche: string, audience: string, sourceTitle: string, terms: string[]): string {
  const keywords = terms.length ? terms.join(", ") : "les éléments à vérifier";
  return [
    `ACCROCHE — Vous cherchez à comprendre ${niche} sans vous perdre dans les promesses ?`,
    `CONTEXTE — Cette vidéo s’adresse à ${audience.toLocaleLowerCase()}. Nous partons d’un exemple public, mais nous allons le vérifier et l’expliquer avec nos propres mots.`,
    `IDÉE 1 — Définir le problème en une phrase et montrer pourquoi il intéresse réellement cette audience.`,
    `IDÉE 2 — Ajouter une démonstration créée par nous : capture, graphique, test ou comparaison. Les éléments suivants sont seulement des pistes à vérifier : ${keywords}.`,
    `LIMITE — Ne pas présenter comme certain un chiffre ou un résultat issu de la source « ${sourceTitle.slice(0, 90)} » tant qu’il n’a pas été confirmé.`,
    `CONCLUSION — Résumer l’action que le spectateur peut tester aujourd’hui, puis annoncer clairement ce qui sera traité dans la prochaine vidéo.`,
  ].join("\n\n");
}

function buildStoryboard(niche: string): StudioStoryboardScene[] {
  const scenes: StudioStoryboardScene[] = [
    { timecode: "00:00–00:05", purpose: "Accroche", visual: `Plan ou animation originale liée à ${niche}.`, narration: `Une question concrète qui annonce le bénéfice sans promettre un revenu ou un résultat garanti.` },
    { timecode: "00:05–00:20", purpose: "Contexte", visual: "Titre, schéma ou capture créée par l’équipe.", narration: "Expliquer le problème et le public concerné avec des mots propres à la chaîne." },
    { timecode: "00:20–00:55", purpose: "Démonstration", visual: "Capture, test, graphique ou animation produite à partir d’assets autorisés.", narration: "Présenter deux ou trois faits vérifiés et expliquer le raisonnement." },
    { timecode: "00:55–01:10", purpose: "Limite", visual: "Carton clair : ce qui est certain, probable ou à vérifier.", narration: "Nommer les limites, droits, hypothèses et conditions de réussite." },
    { timecode: "01:10–01:20", purpose: "Conclusion", visual: "Résumé en trois points et appel à une action éditoriale simple.", narration: "Donner une prochaine étape réaliste, sans reprendre l’appel à l’action de la source." },
  ];
  return scenes;
}
