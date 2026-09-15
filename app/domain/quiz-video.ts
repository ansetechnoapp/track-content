export const QUIZ_VIDEO_VERSION = 1 as const;
export const QUIZ_VIDEO_FPS = 30;
export const QUIZ_VIDEO_DEFAULT_DURATION_SECONDS = 9;
export const QUIZ_VIDEO_MIN_DURATION_SECONDS = 5;
export const QUIZ_VIDEO_MAX_DURATION_SECONDS = 15;

export type QuizVideoSubject = "africa-flags";
export type QuizVideoAnimationVariant = "mosaic-pop" | "scanner-reveal" | "score-punch";
export type QuizVideoCountryId = "ghana" | "senegal" | "nigeria";
export type QuizVideoFlagPattern = "ghana" | "senegal" | "nigeria";

export type QuizVideoCountryPreset = {
  id: QuizVideoCountryId;
  name: string;
  flagPattern: QuizVideoFlagPattern;
  title: string;
  hook: string;
  question: string;
  options: [string, string, string];
  correctIndex: number;
  explanation: string;
};

export type QuizVideoTemplate = {
  id: string;
  version: typeof QUIZ_VIDEO_VERSION;
  subject: QuizVideoSubject;
  subjectLabel: string;
  name: string;
  description: string;
  animationVariant: QuizVideoAnimationVariant;
  backgroundColor: string;
  accentColor: string;
  secondaryColor: string;
  tags: string[];
};

export type QuizVideoDraft = {
  version: typeof QUIZ_VIDEO_VERSION;
  templateId: string;
  countryId: QuizVideoCountryId;
  title: string;
  hook: string;
  question: string;
  options: string[];
  correctIndex: number;
  explanation: string;
  durationSeconds: number;
  updatedAt: string;
};

export type QuizVideoKeyframe = {
  index: number;
  label: string;
  timing: string;
  purpose: string;
};

export type QuizVideoPreflight = {
  ready: boolean;
  blockers: string[];
  warnings: string[];
  checks: Array<{ label: string; ok: boolean; detail: string }>;
};

export const QUIZ_VIDEO_COUNTRIES: QuizVideoCountryPreset[] = [
  {
    id: "ghana",
    name: "Ghana",
    flagPattern: "ghana",
    title: "Quiz drapeaux d’Afrique · Ghana",
    hook: "Tu reconnais ce drapeau ?",
    question: "Quel pays correspond à ce drapeau ?",
    options: ["Ghana", "Éthiopie", "Sénégal"],
    correctIndex: 0,
    explanation: "Le Ghana se reconnaît à ses bandes rouge, jaune et verte, avec une étoile noire.",
  },
  {
    id: "senegal",
    name: "Sénégal",
    flagPattern: "senegal",
    title: "Quiz drapeaux d’Afrique · Sénégal",
    hook: "Ce drapeau te dit quelque chose ?",
    question: "Quel pays possède ce drapeau ?",
    options: ["Sénégal", "Mali", "Cameroun"],
    correctIndex: 0,
    explanation: "Le Sénégal possède trois bandes verticales verte, jaune et rouge, avec une étoile verte au centre.",
  },
  {
    id: "nigeria",
    name: "Nigeria",
    flagPattern: "nigeria",
    title: "Quiz drapeaux d’Afrique · Nigeria",
    hook: "À quel pays appartient ce drapeau ?",
    question: "Quel pays correspond à ce drapeau ?",
    options: ["Nigeria", "Niger", "Côte d’Ivoire"],
    correctIndex: 0,
    explanation: "Le drapeau du Nigeria alterne trois bandes verticales : vert, blanc, vert.",
  },
];

const COUNTRY_MAP = new Map(QUIZ_VIDEO_COUNTRIES.map((country) => [country.id, country]));

export const QUIZ_VIDEO_KEYFRAMES: QuizVideoKeyframe[] = [
  { index: 1, label: "Fond sujet", timing: "0,00–0,35 s", purpose: "Installer la palette Afrique et le rythme." },
  { index: 2, label: "Badge quiz", timing: "0,35–0,70 s", purpose: "Identifier le format en un regard." },
  { index: 3, label: "Question unique", timing: "0,70–1,35 s", purpose: "Supprimer l’accroche redondante et poser une seule consigne." },
  { index: 4, label: "Indice drapeau", timing: "1,35–1,90 s", purpose: "Montrer l’indice visuel sans écrire le nom du pays." },
  { index: 5, label: "Option A", timing: "1,90–2,35 s", purpose: "Faire apparaître un premier choix neutre et lisible." },
  { index: 6, label: "Options B/C", timing: "2,35–2,85 s", purpose: "Compléter les choix sans marquer la réponse correcte." },
  { index: 7, label: "Temps de réflexion", timing: "2,85–3,85 s", purpose: "Maintenir les choix et afficher une progression claire." },
  { index: 8, label: "Révélation différée", timing: "3,85–4,55 s", purpose: "Révéler la bonne réponse seulement après l’attente." },
  { index: 9, label: "Explication + CTA", timing: "4,55–5,00 s", purpose: "Donner le fait à retenir puis inviter à commenter." },
];

export const QUIZ_VIDEO_TEMPLATES: QuizVideoTemplate[] = [
  {
    id: "africa-flags-mosaic",
    version: QUIZ_VIDEO_VERSION,
    subject: "africa-flags",
    subjectLabel: "DRAPEAUX D’AFRIQUE",
    name: "Mosaïque éclat",
    description: "Les couleurs du drapeau se construisent en tuiles, puis les réponses poppent une par une.",
    animationVariant: "mosaic-pop",
    backgroundColor: "#12182d",
    accentColor: "#f8c84e",
    secondaryColor: "#ee5b4d",
    tags: ["drapeaux", "Afrique", "mosaïque", "pop"],
  },
  {
    id: "africa-flags-scanner",
    version: QUIZ_VIDEO_VERSION,
    subject: "africa-flags",
    subjectLabel: "DRAPEAUX D’AFRIQUE",
    name: "Scanner national",
    description: "Une ligne de scan traverse l’indice et verrouille la bonne réponse à la fin.",
    animationVariant: "scanner-reveal",
    backgroundColor: "#0b2030",
    accentColor: "#65e6cf",
    secondaryColor: "#4e8cff",
    tags: ["drapeaux", "Afrique", "scanner", "pédagogie"],
  },
  {
    id: "africa-flags-scoreboard",
    version: QUIZ_VIDEO_VERSION,
    subject: "africa-flags",
    subjectLabel: "DRAPEAUX D’AFRIQUE",
    name: "Scoreboard express",
    description: "Un rendu plus compétitif : points, impact sonore suggéré et révélation punchy.",
    animationVariant: "score-punch",
    backgroundColor: "#24152b",
    accentColor: "#ff7b54",
    secondaryColor: "#9e7bff",
    tags: ["drapeaux", "Afrique", "score", "compétition"],
  },
];

const TEMPLATE_MAP = new Map(QUIZ_VIDEO_TEMPLATES.map((template) => [template.id, template]));

function safeText(value: unknown, fallback: string, max = 240): string {
  return typeof value === "string" ? value.replace(/\r\n/g, "\n").trim().slice(0, max) : fallback;
}

function clampDuration(value: unknown): number {
  const parsed = Math.round(Number(value));
  if (!Number.isFinite(parsed)) return QUIZ_VIDEO_DEFAULT_DURATION_SECONDS;
  return Math.min(QUIZ_VIDEO_MAX_DURATION_SECONDS, Math.max(QUIZ_VIDEO_MIN_DURATION_SECONDS, parsed));
}

export function getQuizVideoTemplate(templateId: string): QuizVideoTemplate {
  return TEMPLATE_MAP.get(templateId) || QUIZ_VIDEO_TEMPLATES[0];
}

export function getQuizVideoCountry(countryId: string): QuizVideoCountryPreset {
  return COUNTRY_MAP.get(countryId as QuizVideoCountryId) || QUIZ_VIDEO_COUNTRIES[0];
}

export function createQuizVideoDraft(templateId = QUIZ_VIDEO_TEMPLATES[0].id, countryId: QuizVideoCountryId = "ghana"): QuizVideoDraft {
  const template = getQuizVideoTemplate(templateId);
  const country = getQuizVideoCountry(countryId);
  return {
    version: QUIZ_VIDEO_VERSION,
    templateId: template.id,
    countryId: country.id,
    title: country.title,
    hook: country.hook,
    question: country.question,
    options: country.options.slice(),
    correctIndex: country.correctIndex,
    explanation: country.explanation,
    durationSeconds: QUIZ_VIDEO_DEFAULT_DURATION_SECONDS,
    updatedAt: new Date().toISOString(),
  };
}

export function normalizeQuizVideoDraft(value: Partial<QuizVideoDraft>): QuizVideoDraft {
  const country = getQuizVideoCountry(typeof value.countryId === "string" ? value.countryId : "ghana");
  const base = createQuizVideoDraft(typeof value.templateId === "string" ? value.templateId : undefined, country.id);
  const options = Array.isArray(value.options)
    ? value.options.slice(0, 3).map((option, index) => safeText(option, base.options[index] || `Option ${index + 1}`, 80))
    : base.options;
  while (options.length < 3) options.push(base.options[options.length]);
  const correctIndex = Math.min(2, Math.max(0, Math.round(Number(value.correctIndex)) || 0));
  return {
    version: QUIZ_VIDEO_VERSION,
    templateId: getQuizVideoTemplate(base.templateId).id,
    countryId: country.id,
    title: safeText(value.title, base.title, 160),
    hook: safeText(value.hook, base.hook, 120),
    question: safeText(value.question, base.question, 220),
    options,
    correctIndex,
    explanation: safeText(value.explanation, base.explanation, 320),
    durationSeconds: clampDuration(value.durationSeconds),
    updatedAt: safeText(value.updatedAt, new Date().toISOString(), 40),
  };
}

export function switchQuizVideoTemplate(draft: QuizVideoDraft, templateId: string): QuizVideoDraft {
  return normalizeQuizVideoDraft({ ...draft, templateId, updatedAt: new Date().toISOString() });
}

export function switchQuizVideoCountry(draft: QuizVideoDraft, countryId: string): QuizVideoDraft {
  const country = getQuizVideoCountry(countryId);
  return normalizeQuizVideoDraft({
    ...draft,
    countryId: country.id,
    title: country.title,
    hook: country.hook,
    question: country.question,
    options: country.options.slice(),
    correctIndex: country.correctIndex,
    explanation: country.explanation,
    updatedAt: new Date().toISOString(),
  });
}

export function runQuizVideoPreflight(draft: QuizVideoDraft): QuizVideoPreflight {
  const blockers: string[] = [];
  const checks: QuizVideoPreflight["checks"] = [];
  const hasQuestion = draft.question.trim().length >= 8;
  const optionsReady = draft.options.length === 3 && draft.options.every((option) => option.trim().length >= 2);
  const answerReady = draft.correctIndex >= 0 && draft.correctIndex < draft.options.length;
  const explanationReady = draft.explanation.trim().length >= 12;
  if (!hasQuestion) blockers.push("La question doit contenir au moins 8 caractères.");
  if (!optionsReady) blockers.push("Renseignez exactement 3 réponses courtes.");
  if (!answerReady) blockers.push("Choisissez une réponse correcte parmi les 3 options.");
  if (!explanationReady) blockers.push("Ajoutez une explication pour la révélation finale.");
  checks.push({ label: "Question lisible", ok: hasQuestion, detail: hasQuestion ? "La zone centrale peut tenir sur deux lignes." : "Question trop courte pour le format vertical." });
  checks.push({ label: "3 options", ok: optionsReady, detail: optionsReady ? "Les cartes A, B et C sont prêtes." : "Le quiz doit rester limité à trois cartes." });
  checks.push({ label: "Réponse verrouillée", ok: answerReady, detail: answerReady ? `Réponse : ${draft.options[draft.correctIndex]}.` : "Aucune réponse valide sélectionnée." });
  checks.push({ label: "Explication finale", ok: explanationReady, detail: explanationReady ? "La carte de révélation pourra expliquer le choix." : "Ajoutez le fait pédagogique à retenir." });
  const warnings: string[] = [];
  if (draft.options.some((option) => option.length > 18)) warnings.push("Une option est longue : elle risque de passer sur deux lignes.");
  if (draft.explanation.length > 145) warnings.push("L’explication sera condensée dans le rendu de 5 secondes.");
  if (draft.durationSeconds < 8) warnings.push("La réflexion est très courte sous 8 secondes ; 9 secondes est la durée recommandée pour ce format.");
  return { ready: blockers.length === 0, blockers, warnings, checks };
}

export function quizVideoTimeline(durationSeconds: number): string {
  if (durationSeconds >= 8) {
    return "Déroulé étendu : 0–0,8 s badge; 0,8–1,35 s question unique; 1,35–2,25 s indice visuel sans nom de pays; 2,25–5,8 s trois choix neutres maintenus avec progression; 5,8–6,65 s révélation différée; 6,45–7,35 s explication courte; fin CTA. Pour une durée supérieure, prolonger le temps de réflexion et l’explication sans ajouter de coupe.";
  }
  return "Déroulé standard compressé : 0–0,7 s badge; 0,7–1,9 s question unique et indice sans nom de pays; 1,9–2,85 s apparition des trois cartes neutres; 2,85–3,45 s compte à rebours; après l’attente seulement, révélation de la réponse correcte puis explication et CTA. Préférer 9 secondes pour une lecture confortable.";
}

export function quizVideoPrompt(draft: QuizVideoDraft, template: QuizVideoTemplate): string {
  const country = getQuizVideoCountry(draft.countryId);
  const correctLetter = String.fromCharCode(65 + draft.correctIndex);
  return [
    `Créer un quiz vertical 9:16 de ${draft.durationSeconds} secondes, 30 fps, sujet « ${template.subjectLabel} », variante « ${template.name} ».`,
    `Pays cible : « ${country.name} ». Rendre le drapeau avec le motif « ${country.flagPattern} » et ne jamais le remplacer par un autre pays. Afficher une seule question principale, exactement « ${draft.question} ». Ne pas afficher séparément l’accroche éditoriale « ${draft.hook} » si elle répète la question.`,
    `Afficher trois cartes-réponses dans cet ordre : A « ${draft.options[0]} », B « ${draft.options[1]} », C « ${draft.options[2]} ». La bonne réponse est ${correctLetter}, « ${draft.options[draft.correctIndex]} ».`,
    quizVideoTimeline(draft.durationSeconds),
    `La direction « ${template.name} » utilise ${template.animationVariant === "mosaic-pop" ? "une construction en tuiles et des pop-in décalés" : template.animationVariant === "scanner-reveal" ? "une ligne de scan, une grille fine et une révélation par balayage" : "un impact scoreboard, des numéros qui punchent et une révélation compétitive"}.`,
    `Conserver exactement la position, la palette ${template.backgroundColor}/${template.accentColor}, une typographie lisible sur mobile, des marges de sécurité hautes et basses, et la continuité entre chaque étape. Physique souple, mouvements courts et synchronisés. Les réponses doivent rester visuellement équivalentes et neutres jusqu’à la fin du compte à rebours.`,
    `Interdit : nom du pays écrit dans l’indice, question répétée, réponse correcte pré-sélectionnée, symbole de correction avant la révélation, morphing, mains ou visages déformés, nouveaux personnages ou objets, changement de drapeau, changement de couleurs, déplacement brusque, coupe, texte supplémentaire, logo, watermark ou rénovation instantanée.`,
    `Explication à afficher après la réponse : « ${draft.explanation} ».`,
  ].join("\n");
}

export function quizVideoManifest(draft: QuizVideoDraft): Record<string, unknown> {
  const template = getQuizVideoTemplate(draft.templateId);
  const country = getQuizVideoCountry(draft.countryId);
  return {
    version: QUIZ_VIDEO_VERSION,
    tool: "quiz-video",
    title: draft.title,
    subject: template.subject,
    templateId: template.id,
    templateName: template.name,
    animationVariant: template.animationVariant,
    countryId: country.id,
    countryName: country.name,
    flagPattern: country.flagPattern,
    format: "9:16",
    fps: QUIZ_VIDEO_FPS,
    durationSeconds: draft.durationSeconds,
    keyframes: QUIZ_VIDEO_KEYFRAMES,
    hook: draft.hook,
    question: draft.question,
    options: draft.options.map((label, index) => ({ label, letter: String.fromCharCode(65 + index), correct: index === draft.correctIndex })),
    explanation: draft.explanation,
    prompt: quizVideoPrompt(draft, template),
  };
}
