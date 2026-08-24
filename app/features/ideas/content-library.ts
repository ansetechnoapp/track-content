import type { ContentIdea, ContentRole } from "../../domain/ideas";
import type { Platform } from "../../domain/platform";

export type LibraryChannel = {
  key: string;
  label: string;
  shortLabel: string;
  nicheId: string;
  promise: string;
  audience: string;
  coreContent: string;
  compatibleContent: string;
  avoidContent: string;
};

type LibraryDefinition = {
  key: string;
  channelKey: string;
  role: ContentRole;
  format: string;
  title: string;
  keywords: string[];
};

export const contentLibraryChannels: LibraryChannel[] = [
  {
    key: "code-lab",
    label: "Code & projets",
    shortLabel: "Coding",
    nicheId: "code-maths",
    promise: "Aider les débutants à apprendre le code et à terminer des projets concrets.",
    audience: "Débutants en programmation, étudiants et personnes en reconversion.",
    coreContent: "Développement par projets en vidéos longues : construire, expliquer et terminer des applications.",
    compatibleContent: "Astuces de code en Shorts et motivation centrée sur l’apprentissage, la discipline et les bugs.",
    avoidContent: "Motivation générale, argent, sport ou actualité sans lien clair avec la programmation.",
  },
  {
    key: "ia-atelier",
    label: "IA pratique & création",
    shortLabel: "IA",
    nicheId: "ia-creation",
    promise: "Montrer comment utiliser des outils et workflows IA gratuits pour créer plus vite.",
    audience: "Créateurs débutants, indépendants et curieux de l’IA.",
    coreContent: "Workflows et démonstrations concrètes pour créer avec des outils locaux ou gratuits.",
    compatibleContent: "Astuces rapides, coulisses de production et retours d’expérience liés à la création.",
    avoidContent: "Actualité IA généraliste ou tests d’outils sans problème concret à résoudre.",
  },
  {
    key: "tech-demystifiee",
    label: "Technologies de demain",
    shortLabel: "Tech",
    nicheId: "tech-future",
    promise: "Passer du buzz à une compréhension simple des usages et limites des nouvelles technologies.",
    audience: "Curieux de technologie, étudiants et professionnels non spécialistes.",
    coreContent: "Décryptages documentés sur les usages réels et les limites des technologies.",
    compatibleContent: "Shorts de vulgarisation, scénarios prospectifs et réponses à des questions technologiques.",
    avoidContent: "Rumeurs, buzz non vérifié ou sujets sans lien avec la compréhension de la technologie.",
  },
  {
    key: "projet-zero-euro",
    label: "Projet numérique & autonomie",
    shortLabel: "Projet",
    nicheId: "business-creator",
    promise: "Transformer une compétence numérique en projet concret sans promettre de résultat garanti.",
    audience: "Débutants, freelances et créateurs qui cherchent une voie pratique.",
    coreContent: "Construction transparente de projets numériques, méthodes et études de cas.",
    compatibleContent: "Conseils courts, bilans et coulisses directement reliés à la progression du projet.",
    avoidContent: "Promesses de richesse rapide, motivation générale ou conseils financiers hors contexte.",
  },
  {
    key: "culture-tech",
    label: "Enquête & culture expliquée",
    shortLabel: "Enquête",
    nicheId: "culture-enquete",
    promise: "Raconter des sujets de culture et de société avec une logique d’enquête vérifiable.",
    audience: "Spectateurs attirés par le récit, la curiosité et le décryptage.",
    coreContent: "Dossiers et enquêtes racontés avec une chronologie et des sources vérifiables.",
    compatibleContent: "Shorts narratifs, faits sourcés et réponses à des questions de la communauté.",
    avoidContent: "Réactions sans sources ou sujets choisis uniquement parce qu’ils sont à la mode.",
  },
];

const libraryDefinitions: LibraryDefinition[] = [
  // Code & projets — 4 cœur, 4 adjacent, 4 expérimentation.
  { key: "code-app-js", channelKey: "code-lab", role: "cœur", format: "Vidéo longue (10–20 min)", title: "Construire une petite application JavaScript sans framework", keywords: ["JavaScript", "projet", "débutant"] },
  { key: "code-api-node", channelKey: "code-lab", role: "cœur", format: "Vidéo longue (10–20 min)", title: "Créer une API REST locale avec Node.js", keywords: ["Node.js", "API", "backend"] },
  { key: "code-git-projet", channelKey: "code-lab", role: "cœur", format: "Tutoriel projet (8–15 min)", title: "Comprendre Git en construisant un vrai projet", keywords: ["Git", "workflow", "projet"] },
  { key: "code-portfolio", channelKey: "code-lab", role: "cœur", format: "Vidéo longue (8–15 min)", title: "Publier un portfolio technique gratuitement", keywords: ["portfolio", "déploiement", "gratuit"] },
  { key: "code-undefined", channelKey: "code-lab", role: "adjacent", format: "Short pédagogique (30–60 s)", title: "Pourquoi ton code renvoie undefined", keywords: ["JavaScript", "debug", "undefined"] },
  { key: "code-flexbox", channelKey: "code-lab", role: "adjacent", format: "Short pédagogique (30–60 s)", title: "Comprendre Flexbox avec un seul exemple", keywords: ["CSS", "Flexbox", "frontend"] },
  { key: "code-sql-join", channelKey: "code-lab", role: "adjacent", format: "Short pédagogique (30–60 s)", title: "SQL JOIN expliqué sans jargon", keywords: ["SQL", "base de données", "débutant"] },
  { key: "code-git-commit", channelKey: "code-lab", role: "adjacent", format: "Short astuce (30–45 s)", title: "Faire un commit Git que l’on comprend six mois plus tard", keywords: ["Git", "commit", "organisation"] },
  { key: "code-reprendre", channelKey: "code-lab", role: "expérimentation", format: "Short motivation (30–60 s)", title: "Reprendre le code après trente jours sans pratiquer", keywords: ["motivation", "discipline", "apprentissage"] },
  { key: "code-finir", channelKey: "code-lab", role: "expérimentation", format: "Short motivation (30–60 s)", title: "Pourquoi finir un petit projet imparfait", keywords: ["projet", "motivation", "progression"] },
  { key: "code-bug-lecon", channelKey: "code-lab", role: "expérimentation", format: "Journal de projet (5–10 min)", title: "Ce qu’un bug difficile m’a appris sur ma façon de coder", keywords: ["bug", "retour d’expérience", "développement"] },
  { key: "code-sept-jours", channelKey: "code-lab", role: "expérimentation", format: "Série de Shorts", title: "Défi : coder un peu chaque jour pendant sept jours", keywords: ["défi", "habitude", "code"] },

  // IA pratique & création — 4 cœur, 4 adjacent, 4 expérimentation.
  { key: "ia-workflow-video", channelKey: "ia-atelier", role: "cœur", format: "Tutoriel (10–20 min)", title: "Créer un workflow vidéo local sans abonnement", keywords: ["IA", "vidéo", "workflow local"] },
  { key: "ia-sous-titres", channelKey: "ia-atelier", role: "cœur", format: "Démonstration (8–15 min)", title: "Transcrire et corriger des sous-titres avec des outils locaux", keywords: ["transcription", "sous-titres", "whisper.cpp"] },
  { key: "ia-rss-idees", channelKey: "ia-atelier", role: "cœur", format: "Workflow étape par étape", title: "Passer d’un flux RSS à une liste d’idées originales", keywords: ["RSS", "veille", "idées"] },
  { key: "ia-assets-libres", channelKey: "ia-atelier", role: "cœur", format: "Guide pratique (8–15 min)", title: "Organiser ses images, musiques et voix avec leurs licences", keywords: ["licence", "assets", "production"] },
  { key: "ia-ffmpeg-short", channelKey: "ia-atelier", role: "adjacent", format: "Short astuce (30–60 s)", title: "La commande FFmpeg qui convertit une vidéo en format vertical", keywords: ["FFmpeg", "Short", "vertical"] },
  { key: "ia-automatisation-fichier", channelKey: "ia-atelier", role: "adjacent", format: "Short démonstration (30–60 s)", title: "Automatiser le rangement de ses exports vidéo", keywords: ["automatisation", "fichiers", "création"] },
  { key: "ia-prompt-verifiable", channelKey: "ia-atelier", role: "adjacent", format: "Short pédagogique (30–60 s)", title: "Écrire une demande IA qui force la vérification des faits", keywords: ["prompt", "vérification", "IA"] },
  { key: "ia-avant-apres", channelKey: "ia-atelier", role: "adjacent", format: "Short avant / après", title: "Avant et après : nettoyer une voix avec un outil local", keywords: ["audio", "Audacity", "avant après"] },
  { key: "ia-zero-budget", channelKey: "ia-atelier", role: "expérimentation", format: "Journal de construction", title: "Construire une petite chaîne vidéo avec zéro euro", keywords: ["zéro euro", "production", "coulisses"] },
  { key: "ia-test-outil", channelKey: "ia-atelier", role: "expérimentation", format: "Test comparatif", title: "Ce que ce nouvel outil IA fait vraiment sur une machine modeste", keywords: ["test", "performance", "IA"] },
  { key: "ia-echec-workflow", channelKey: "ia-atelier", role: "expérimentation", format: "Retour d’expérience", title: "Le workflow IA qui m’a fait perdre du temps", keywords: ["erreur", "workflow", "retour"] },
  { key: "ia-une-minute", channelKey: "ia-atelier", role: "expérimentation", format: "Série de Shorts", title: "Une amélioration de production en une minute par jour", keywords: ["habitude", "production", "Short"] },

  // Technologies de demain — 4 cœur, 4 adjacent, 4 expérimentation.
  { key: "tech-ia-travail", channelKey: "tech-demystifiee", role: "cœur", format: "Dossier (10–20 min)", title: "Ce que l’IA change réellement dans le travail quotidien", keywords: ["IA", "travail", "usages"] },
  { key: "tech-modeles-locaux", channelKey: "tech-demystifiee", role: "cœur", format: "Décryptage (8–15 min)", title: "Modèles locaux : promesses, limites et cas d’usage", keywords: ["modèles locaux", "IA", "limites"] },
  { key: "tech-robotique", channelKey: "tech-demystifiee", role: "cœur", format: "Vulgarisation (10–18 min)", title: "Pourquoi la robotique progresse maintenant", keywords: ["robotique", "innovation", "science"] },
  { key: "tech-donnees", channelKey: "tech-demystifiee", role: "cœur", format: "Explication visuelle (8–15 min)", title: "Que deviennent réellement nos données dans une application", keywords: ["données", "vie privée", "technologie"] },
  { key: "tech-concept-45", channelKey: "tech-demystifiee", role: "adjacent", format: "Short explicatif (30–45 s)", title: "Un concept technologique expliqué en 45 secondes", keywords: ["vulgarisation", "concept", "Short"] },
  { key: "tech-chiffre-contexte", channelKey: "tech-demystifiee", role: "adjacent", format: "Short fact-check", title: "Un chiffre sur la tech remis dans son contexte", keywords: ["chiffres", "contexte", "vérification"] },
  { key: "tech-buzz-limite", channelKey: "tech-demystifiee", role: "adjacent", format: "Short décryptage (45–60 s)", title: "Ce que le dernier buzz technologique ne dit pas", keywords: ["buzz", "limites", "actualité"] },
  { key: "tech-metier", channelKey: "tech-demystifiee", role: "adjacent", format: "Short scénario", title: "Une journée dans un métier transformé par la technologie", keywords: ["métier", "futur", "scénario"] },
  { key: "tech-prospective", channelKey: "tech-demystifiee", role: "expérimentation", format: "Vidéo narrative mensuelle", title: "Une journée ordinaire dans un futur proche", keywords: ["prospective", "récit", "futur"] },
  { key: "tech-pire-scenario", channelKey: "tech-demystifiee", role: "expérimentation", format: "Scénario critique", title: "Ce qui pourrait mal tourner avec cette innovation", keywords: ["risque", "innovation", "débat"] },
  { key: "tech-test-public", channelKey: "tech-demystifiee", role: "expérimentation", format: "Test terrain", title: "Tester une technologie avec un problème du quotidien", keywords: ["test", "usage", "quotidien"] },
  { key: "tech-question-abonne", channelKey: "tech-demystifiee", role: "expérimentation", format: "Réponse courte", title: "Répondre à une question d’abonné avec une preuve", keywords: ["question", "preuve", "communauté"] },

  // Projet numérique & autonomie — 4 cœur, 4 adjacent, 4 expérimentation.
  { key: "projet-zero-euro", channelKey: "projet-zero-euro", role: "cœur", format: "Étude de cas (10–20 min)", title: "Lancer un petit projet numérique avec zéro euro", keywords: ["projet", "zéro euro", "autonomie"] },
  { key: "projet-idee-test", channelKey: "projet-zero-euro", role: "cœur", format: "Méthode (8–15 min)", title: "Tester une idée avant de passer des semaines à la construire", keywords: ["validation", "idée", "méthode"] },
  { key: "projet-page-simple", channelKey: "projet-zero-euro", role: "cœur", format: "Construction guidée", title: "Créer une première page utile pour son projet", keywords: ["page web", "projet", "débutant"] },
  { key: "projet-organisation", channelKey: "projet-zero-euro", role: "cœur", format: "Retour de construction", title: "Organiser un projet numérique quand on travaille seul", keywords: ["organisation", "indépendant", "workflow"] },
  { key: "projet-test-journee", channelKey: "projet-zero-euro", role: "adjacent", format: "Short méthode (30–60 s)", title: "Tester une idée en une journée au lieu de la laisser dans un carnet", keywords: ["test", "action", "idée"] },
  { key: "projet-erreur-debut", channelKey: "projet-zero-euro", role: "adjacent", format: "Short conseil (30–45 s)", title: "Une erreur à éviter quand on commence un projet numérique", keywords: ["erreur", "débutant", "projet"] },
  { key: "projet-tache-unique", channelKey: "projet-zero-euro", role: "adjacent", format: "Short productivité", title: "Choisir la seule tâche qui fait avancer le projet aujourd’hui", keywords: ["productivité", "priorité", "action"] },
  { key: "projet-revenu-realiste", channelKey: "projet-zero-euro", role: "adjacent", format: "Short décryptage", title: "Ce qu’un premier projet peut vraiment apprendre, sans promesse de revenu", keywords: ["réalisme", "compétence", "projet"] },
  { key: "projet-chiffres", channelKey: "projet-zero-euro", role: "expérimentation", format: "Bilan mensuel", title: "Ce que les chiffres de mon projet disent vraiment", keywords: ["bilan", "mesure", "transparence"] },
  { key: "projet-30-jours", channelKey: "projet-zero-euro", role: "expérimentation", format: "Série documentaire", title: "Construire et améliorer un projet numérique pendant trente jours", keywords: ["défi", "construction", "progression"] },
  { key: "projet-changement", channelKey: "projet-zero-euro", role: "expérimentation", format: "Avant / après", title: "Ce que je changerais dans mon premier projet", keywords: ["retour", "amélioration", "apprentissage"] },
  { key: "projet-question-public", channelKey: "projet-zero-euro", role: "expérimentation", format: "Réponse communauté", title: "Construire une fonctionnalité demandée par le public", keywords: ["communauté", "fonctionnalité", "projet"] },

  // Enquête & culture expliquée — 4 cœur, 4 adjacent, 4 expérimentation.
  { key: "culture-histoire-oubliee", channelKey: "culture-tech", role: "cœur", format: "Dossier documentaire (12–25 min)", title: "L’histoire méconnue derrière un sujet que tout le monde croit connaître", keywords: ["histoire", "enquête", "culture"] },
  { key: "culture-chronologie", channelKey: "culture-tech", role: "cœur", format: "Chronologie racontée", title: "Comprendre un événement en remontant toute sa chronologie", keywords: ["chronologie", "événement", "récit"] },
  { key: "culture-sources", channelKey: "culture-tech", role: "cœur", format: "Enquête vérifiée", title: "Ce que les sources permettent vraiment d’affirmer", keywords: ["sources", "vérification", "enquête"] },
  { key: "culture-objet-pop", channelKey: "culture-tech", role: "cœur", format: "Décryptage culturel", title: "Comment un objet de la culture populaire est devenu un phénomène", keywords: ["culture populaire", "décryptage", "société"] },
  { key: "culture-detail", channelKey: "culture-tech", role: "adjacent", format: "Short narratif (30–60 s)", title: "Le détail qui change toute l’histoire", keywords: ["détail", "récit", "Short"] },
  { key: "culture-fait-minute", channelKey: "culture-tech", role: "adjacent", format: "Short documentaire", title: "Un fait, une source et une histoire en une minute", keywords: ["fait", "source", "histoire"] },
  { key: "culture-affirmation", channelKey: "culture-tech", role: "adjacent", format: "Short vérification", title: "Cette affirmation populaire est-elle vraie ?", keywords: ["fact-check", "affirmation", "preuve"] },
  { key: "culture-chronologie-short", channelKey: "culture-tech", role: "adjacent", format: "Short chronologie", title: "Une chronologie complexe en cinq dates", keywords: ["dates", "chronologie", "pédagogie"] },
  { key: "culture-reaction-source", channelKey: "culture-tech", role: "expérimentation", format: "Décryptage court", title: "Réagir à une affirmation en montrant les sources", keywords: ["réaction", "sources", "décryptage"] },
  { key: "culture-dossier-public", channelKey: "culture-tech", role: "expérimentation", format: "Question de communauté", title: "Enquêter sur le sujet proposé par un abonné", keywords: ["communauté", "enquête", "question"] },
  { key: "culture-comparer-recits", channelKey: "culture-tech", role: "expérimentation", format: "Comparaison documentaire", title: "Comparer deux récits d’un même événement", keywords: ["comparaison", "récit", "histoire"] },
  { key: "culture-coulisses", channelKey: "culture-tech", role: "expérimentation", format: "Coulisses mensuelles", title: "Comment vérifier un dossier avant de le raconter", keywords: ["coulisses", "méthode", "vérification"] },
];

export const contentLibrarySeedCount = libraryDefinitions.length;

export function getLibrarySeeds(platform: Platform = "youtube"): ContentIdea[] {
  if (platform !== "youtube") return [];
  const now = new Date().toISOString();
  return libraryDefinitions.map((definition) => buildLibraryIdea(definition, now));
}

export function getLibraryChannel(channelKey: string): LibraryChannel | undefined {
  return contentLibraryChannels.find((channel) => channel.key === channelKey);
}

function buildLibraryIdea(definition: LibraryDefinition, now: string): ContentIdea {
  const channel = getLibraryChannel(definition.channelKey);
  const audience = channel?.audience || "Public intéressé par le sujet";
  const promise = channel?.promise || "Apporter une explication concrète et vérifiable.";
  const direction = definition.role === "cœur"
    ? "développer la promesse principale"
    : definition.role === "adjacent"
      ? "faire entrer le public dans le même univers avec un format plus court"
      : "tester un angle complémentaire sans changer de public";

  return {
    id: null,
    platform: "youtube",
    channelKey: definition.channelKey,
    nicheId: channel?.nicheId,
    contentRole: definition.role,
    libraryKey: definition.key,
    title: definition.title,
    angle: `Traiter « ${definition.title} » avec un exemple créé localement, une limite claire et une conclusion actionnable.`,
    audience,
    promise,
    format: definition.format,
    hook: `Vous voulez ${definition.title.toLocaleLowerCase()} sans vous perdre dans les promesses ?`,
    structure: ["Question concrète", "Contexte et public", "Démonstration ou récit", "Limite à connaître", "Prochaine action"],
    reason: `Idée de bibliothèque pour ${channel?.label || "la chaîne"} : elle sert à ${direction}.`,
    sourceProfileIds: [],
    sourceVideoIds: [],
    keywords: definition.keywords,
    competition: "inconnue",
    originalityRisk: "à vérifier",
    status: "new",
    createdAt: now,
    updatedAt: now,
  };
}
