export type EvidenceStatus = "référence initiale" | "à vérifier";

export type ReferenceChannel = {
  id: string;
  name: string;
  handle: string;
  url: string;
  signal: string;
  status: EvidenceStatus;
};

export type ConfusionRisk = "faible" | "modéré" | "élevé";

export type CoexistenceOption = {
  nicheId: string;
  score: number;
  risk: ConfusionRisk;
  reason: string;
};

export type ContentMixRole = "cœur" | "adjacent" | "expérimentation";

export type ContentMix = {
  label: string;
  role: ContentMixRole;
  format: string;
  cadence: string;
  examples: string[];
  coherence: string;
};

export type NicheCandidate = {
  id: string;
  label: string;
  description: string;
  promise: string;
  audience: string;
  formats: string;
  pillars: string[];
  references: string[];
  editorialFit: number;
  evidence: EvidenceStatus;
  caution: string;
  coexistence: CoexistenceOption[];
  contentMix: ContentMix[];
};

/**
 * Première base de travail issue des références déposées dans
 * `New Document texte.md`. Les signaux sont volontairement déclarés comme
 * des hypothèses : ils doivent être confirmés par l'analyse des publications.
 */
export const referenceChannels: ReferenceChannel[] = [
  {
    id: "ai-flow",
    name: "AI Flow",
    handle: "@ai-flow-1",
    url: "https://www.youtube.com/@ai-flow-1",
    signal: "outils et workflows IA",
    status: "référence initiale",
  },
  {
    id: "ai-revolution",
    name: "AI Revolution X",
    handle: "@airevolutionx_fr",
    url: "https://youtube.com/@airevolutionx_fr",
    signal: "actualité et usages de l’IA",
    status: "référence initiale",
  },
  {
    id: "future-radar",
    name: "Future Radar",
    handle: "@future-radar",
    url: "https://www.youtube.com/@future-radar",
    signal: "technologies émergentes",
    status: "à vérifier",
  },
  {
    id: "sans-code-media",
    name: "Sans Code Media",
    handle: "@sanscodemedia",
    url: "https://youtube.com/@sanscodemedia",
    signal: "création et outils sans code",
    status: "à vérifier",
  },
  {
    id: "academie-fecond",
    name: "Académie Fécond 42",
    handle: "@academiefecond42",
    url: "https://www.youtube.com/@academiefecond42",
    signal: "éducation et apprentissage",
    status: "à vérifier",
  },
  {
    id: "astronogeek",
    name: "Astronogeek",
    handle: "@astronogeek",
    url: "https://www.youtube.com/@astronogeek",
    signal: "vulgarisation scientifique",
    status: "référence initiale",
  },
  {
    id: "french-startupper",
    name: "French Startupper",
    handle: "@frenchstartupper",
    url: "https://youtube.com/@frenchstartupper",
    signal: "entrepreneuriat et projets numériques",
    status: "à vérifier",
  },
  {
    id: "franck-affiliation",
    name: "Franck Affiliation",
    handle: "@franckaffiliation",
    url: "https://youtube.com/@franckaffiliation",
    signal: "monétisation et affiliation",
    status: "à vérifier",
  },
  {
    id: "chris-enquete",
    name: "Chris Enquête",
    handle: "@chris.enquete",
    url: "https://youtube.com/@chris.enquete",
    signal: "enquête et décryptage",
    status: "à vérifier",
  },
  {
    id: "neo-manga",
    name: "Neo Manga",
    handle: "@neo_manga",
    url: "https://youtube.com/@neo_manga",
    signal: "manga et culture populaire",
    status: "à vérifier",
  },
];

export const nicheCandidates: NicheCandidate[] = [
  {
    id: "ia-creation",
    label: "IA pratique & création",
    description: "Montrer comment utiliser l’IA pour créer plus vite et mieux.",
    promise: "Un outil ou un workflow concret à essayer immédiatement.",
    audience: "Créateurs débutants, indépendants et curieux de l’IA.",
    formats: "Démonstration courte, avant/après, test comparatif, workflow étape par étape.",
    pillars: ["outils IA vidéo", "automatisation", "workflows de création"],
    references: ["ai-flow", "ai-revolution", "sans-code-media"],
    editorialFit: 88,
    evidence: "référence initiale",
    caution: "Ne pas devenir un catalogue d’outils : chaque vidéo doit résoudre un problème précis.",
    coexistence: [
      { nicheId: "tech-future", score: 86, risk: "faible", reason: "Même curiosité technologique, avec une promesse centrée sur les usages." },
      { nicheId: "business-creator", score: 72, risk: "modéré", reason: "Le lien est naturel si l’IA sert à lancer ou développer un projet." },
      { nicheId: "code-maths", score: 64, risk: "modéré", reason: "Possible avec un axe commun : apprendre et produire avec la technologie." },
    ],
    contentMix: [
      { label: "Workflows IA concrets", role: "cœur", format: "Vidéo longue ou tutoriel", cadence: "1 / semaine", examples: ["Automatiser une tâche répétitive", "Créer un workflow vidéo local"], coherence: "C’est la promesse principale : aider le public à produire quelque chose d’utile." },
      { label: "Astuces IA rapides", role: "adjacent", format: "Short vertical", cadence: "2 / semaine", examples: ["Une fonction en 30 secondes", "Avant / après d’un workflow"], coherence: "Le format change, mais le problème résolu et le public restent les mêmes." },
      { label: "Coulisses de création", role: "expérimentation", format: "Short ou journal de projet", cadence: "1 / mois", examples: ["Ce qui a raté dans un test", "Construire un outil sans abonnement"], coherence: "Le récit humanise la chaîne sans remplacer son sujet principal." },
    ],
  },
  {
    id: "code-maths",
    label: "Code, logique & maths utiles",
    description: "Rendre les notions abstraites compréhensibles par des exemples concrets.",
    promise: "Comprendre à quoi sert une notion pour mieux l’utiliser dans un métier réel.",
    audience: "Étudiants, débutants en code et personnes en reconversion.",
    formats: "Mini-expérience, animation, problème du quotidien, défi progressif, récit de projet.",
    pillars: ["logique", "mathématiques appliquées", "programmation"],
    references: ["academie-fecond", "sans-code-media"],
    editorialFit: 84,
    evidence: "à vérifier",
    caution: "Le niveau et la langue doivent rester constants pour ne pas perdre les débutants.",
    coexistence: [
      { nicheId: "tech-future", score: 78, risk: "faible", reason: "La science et les technologies donnent des cas concrets aux notions enseignées." },
      { nicheId: "ia-creation", score: 64, risk: "modéré", reason: "Compatible si l’IA est traitée comme un outil pédagogique ou professionnel." },
    ],
    contentMix: [
      { label: "Développement par projets", role: "cœur", format: "Vidéo longue (8–20 min)", cadence: "1 / semaine", examples: ["Construire une petite application", "Expliquer une notion avec un projet réel"], coherence: "Le public vient apprendre à coder et retrouve une progression claire d’une vidéo à l’autre." },
      { label: "Astuces de code", role: "adjacent", format: "Short pédagogique (30–60 s)", cadence: "2 / semaine", examples: ["Une erreur JavaScript expliquée", "Une commande utile en 45 secondes"], coherence: "Le short est une porte d’entrée vers le même apprentissage, pas un sujet différent." },
      { label: "Motivation du développeur", role: "adjacent", format: "Short texte, voix ou face caméra", cadence: "1 / semaine", examples: ["Comment reprendre le code après une pause", "Pourquoi finir un petit projet", "Leçon après un bug difficile"], coherence: "Compatible si la motivation parle d’apprentissage, de discipline et de construction en code ; la motivation générale sans lien serait contradictoire." },
    ],
  },
  {
    id: "tech-future",
    label: "Technologies de demain",
    description: "Expliquer ce que les nouvelles technologies changent réellement.",
    promise: "Passer du buzz à une compréhension simple des usages et des limites.",
    audience: "Curieux de technologie, étudiants et professionnels non spécialistes.",
    formats: "Décryptage, test, scénario prospectif, comparaison et vulgarisation visuelle.",
    pillars: ["IA", "sciences", "innovations"],
    references: ["future-radar", "ai-revolution", "astronogeek"],
    editorialFit: 76,
    evidence: "à vérifier",
    caution: "L’angle doit rester concret ; une simple reprise de l’actualité ne suffit pas à différencier la chaîne.",
    coexistence: [
      { nicheId: "ia-creation", score: 86, risk: "faible", reason: "Les outils IA deviennent des cas d’usage d’une promesse technologique plus large." },
      { nicheId: "code-maths", score: 78, risk: "faible", reason: "Les concepts peuvent être expliqués par les technologies et les sciences qui les utilisent." },
      { nicheId: "culture-enquete", score: 58, risk: "modéré", reason: "Le décryptage commun aide, mais les attentes de visionnage sont différentes." },
    ],
    contentMix: [
      { label: "Décryptages technologiques", role: "cœur", format: "Vidéo longue ou dossier", cadence: "1 / semaine", examples: ["Ce que change une nouvelle technologie", "Test avec limites et preuves"], coherence: "Chaque sujet répond à la même question : comprendre l’impact réel d’une technologie." },
      { label: "Faits et explications express", role: "adjacent", format: "Short vertical", cadence: "2 / semaine", examples: ["Un concept expliqué en 45 secondes", "Un chiffre remis en contexte"], coherence: "Le short résume une idée du même univers et peut renvoyer vers un dossier long." },
      { label: "Scénarios prospectifs", role: "expérimentation", format: "Vidéo narrative", cadence: "1 / mois", examples: ["Une journée avec cette technologie", "Ce qui pourrait mal tourner"], coherence: "La fiction sert à rendre l’explication mémorable, sans abandonner la vérification." },
    ],
  },
  {
    id: "business-creator",
    label: "Projet numérique & autonomie",
    description: "Aider à transformer une compétence numérique en projet concret.",
    promise: "Une méthode réaliste pour construire, tester et améliorer une activité en ligne.",
    audience: "Débutants, freelances et créateurs qui cherchent une voie pratique.",
    formats: "Étude de cas, journal de construction, tutoriel, analyse d’outils et retour d’expérience.",
    pillars: ["entrepreneuriat", "affiliation", "outils de productivité"],
    references: ["french-startupper", "franck-affiliation"],
    editorialFit: 68,
    evidence: "à vérifier",
    caution: "Éviter les promesses de revenus rapides : la confiance est le principal actif de cette niche.",
    coexistence: [
      { nicheId: "ia-creation", score: 72, risk: "modéré", reason: "L’IA peut être présentée comme un levier de production, pas comme le sujet unique." },
      { nicheId: "code-maths", score: 61, risk: "modéré", reason: "Le lien existe autour des compétences professionnelles, mais l’intention de visionnage diverge." },
    ],
    contentMix: [
      { label: "Construire un projet", role: "cœur", format: "Étude de cas ou vidéo longue", cadence: "1 / semaine", examples: ["Lancer un projet avec 0 €", "Retour transparent sur une expérimentation"], coherence: "La chaîne aide à passer d’une compétence à une réalisation concrète." },
      { label: "Méthodes actionnables", role: "adjacent", format: "Short conseil", cadence: "2 / semaine", examples: ["Tester une idée en une journée", "Une erreur à éviter au début"], coherence: "Les conseils courts prolongent la méthode sans promettre de résultat garanti." },
      { label: "Journal de progression", role: "expérimentation", format: "Coulisses ou bilan", cadence: "1 / mois", examples: ["Ce que les chiffres disent vraiment", "Ce que je changerais aujourd’hui"], coherence: "Le récit apporte de la confiance tant qu’il reste relié au projet numérique." },
    ],
  },
  {
    id: "culture-enquete",
    label: "Enquête & culture expliquée",
    description: "Raconter des sujets de culture ou de société avec une logique d’enquête.",
    promise: "Comprendre l’histoire derrière un sujet que l’on croyait connaître.",
    audience: "Spectateurs attirés par le récit, la curiosité et le décryptage.",
    formats: "Enquête, narration, chronologie, dossier en plusieurs épisodes.",
    pillars: ["enquête", "culture populaire", "récit documentaire"],
    references: ["chris-enquete", "neo-manga"],
    editorialFit: 47,
    evidence: "à vérifier",
    caution: "Cette piste peut fonctionner, mais elle demande une identité narrative plus forte que les autres pistes.",
    coexistence: [
      { nicheId: "tech-future", score: 58, risk: "modéré", reason: "Le décryptage peut relier les sujets, à condition de garder un ton documentaire." },
      { nicheId: "ia-creation", score: 34, risk: "élevé", reason: "Les motivations de visionnage et les formats attendus sont trop éloignés." },
    ],
    contentMix: [
      { label: "Dossiers racontés", role: "cœur", format: "Vidéo longue documentaire", cadence: "2 / mois", examples: ["L’histoire méconnue d’un sujet", "Enquête en plusieurs actes"], coherence: "Le récit et le décryptage sont la promesse constante de la chaîne." },
      { label: "Un fait, une histoire", role: "adjacent", format: "Short narratif", cadence: "2 / semaine", examples: ["Un détail qui change le récit", "Une chronologie en 45 secondes"], coherence: "Le format court donne envie de découvrir le dossier complet." },
      { label: "Réactions documentées", role: "expérimentation", format: "Décryptage court ou direct", cadence: "1 / mois", examples: ["Vérifier une affirmation populaire", "Ce que les sources permettent de dire"], coherence: "La réaction reste dans la ligne si elle s’appuie sur le même travail d’enquête." },
    ],
  },
];

export function getNicheById(id: string) {
  return nicheCandidates.find((niche) => niche.id === id) ?? nicheCandidates[0];
}

export function getReferencesForNiche(niche: NicheCandidate) {
  return niche.references
    .map((referenceId) => referenceChannels.find((reference) => reference.id === referenceId))
    .filter((reference): reference is ReferenceChannel => Boolean(reference));
}
