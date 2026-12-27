import type { CodexTrainingScene } from "./types.ts";

export const CODEX_TRAINING_SCENES: readonly CodexTrainingScene[] = Object.freeze([
  { title: "Un projet\nqui bloque ?", kicker: "DÉMARRE AVEC UN OBJECTIF", caption: "Une tâche bloque ton projet ? Codex explore le code, propose des changements concrets et t’aide à avancer.", accent: "#55E6D2", kind: "hook" },
  { title: "Ouvre le bon projet", kicker: "DONNE LE BON CONTEXTE", caption: "Ouvre d’abord le bon projet ou dossier. Ajoute le contexte utile et indique où Codex doit concentrer ses recherches.", accent: "#A792FF", kind: "context" },
  { title: "Explique ce que tu veux", kicker: "OBJECTIF · CONTEXTE · LIMITES", caption: "Décris le résultat attendu, le problème rencontré et les limites à respecter. Ajoute un exemple ou le fichier utile.", accent: "#D8FF5C", kind: "prompt" },
  { title: "Planifie avant d’agir", kicker: "POUR LES TÂCHES COMPLEXES", caption: "Pour une tâche complexe, demande un plan. Relis les étapes, ajuste le périmètre, puis lance le travail.", accent: "#55E6D2", kind: "plan" },
  { title: "Examine, puis avance", kicker: "UN OBJECTIF À LA FOIS", caption: "Codex examine les fichiers concernés et prépare les changements selon tes consignes. Tu peux demander une proposition sans modification.", accent: "#FF9777", kind: "work" },
  { title: "Ajuste avec précision", kicker: "GUIDE LA PROCHAINE ÉTAPE", caption: "Pour corriger le résultat, précise quoi changer, quoi conserver et ce qu’il faut ignorer. Une correction ciblée suffit.", accent: "#A792FF", kind: "adjust" },
  { title: "Relis les changements", kicker: "GARDE UN ŒIL SUR LE RÉSULTAT", caption: "Parcours le résumé et le diff. Vérifie les fichiers modifiés, puis demande une explication sur les points importants.", accent: "#D8FF5C", kind: "review" },
  { title: "Tu gardes la main", kicker: "VÉRIFIE · DÉCIDE · AJUSTE", caption: "Vérifie, décide, ajuste. Tu gardes la main.", accent: "#55E6D2", kind: "close" },
]);

export const CODEX_TRAINING_COLORS = Object.freeze({
  ink: "#0A1020", card: "#111A2D", card2: "#17233A", white: "#F4F6FC", soft: "#9EABC4",
  line: "rgba(222,232,255,0.14)", green: "#73E5A3", red: "#FF7F8C",
});

export const CODEX_HOOK_FILES = Object.freeze([
  { name: "src/app.tsx", x: 77, y: 123, delay: 8, tint: "#A792FF" },
  { name: "tests/ui.test.ts", x: 586, y: 88, delay: 18, tint: "#D8FF5C" },
  { name: "README.md", x: 110, y: 526, delay: 28, tint: "#FF9777" },
  { name: "styles.css", x: 630, y: 486, delay: 37, tint: "#55E6D2" },
]);