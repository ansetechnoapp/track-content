import type { StickmanDemoScene } from "./types.ts";

/** Editorial scene data, kept independent from the HTML layout. */
export const STICKMAN_DEMO_SCENES: readonly StickmanDemoScene[] = Object.freeze([
  { start: 0, end: 6, label: "OBJECTIF DU JOUR", title: "Je deviens productif.", detail: "Enfin… aujourd’hui, c’est sûr.", accent: "#ffcf5c", bg: "#17152b" },
  { start: 6, end: 14, label: "ÉTAPE 01 · PLANIFIER", title: "D’abord, une petite liste.", detail: "Une toute petite liste de 47 tâches.", accent: "#6ee7b7", bg: "#102b2a" },
  { start: 14, end: 23, label: "ÉTAPE 02 · OPTIMISER", title: "Je vais optimiser mon temps.", detail: "Après cette vidéo sur l’optimisation du temps.", accent: "#8ab4ff", bg: "#12223b" },
  { start: 23, end: 32, label: "PAUSE STRATÉGIQUE", title: "Juste cinq minutes…", detail: "Le cerveau aussi a besoin d’une réunion.", accent: "#f9a8d4", bg: "#321b35" },
  { start: 32, end: 41, label: "DANS SA TÊTE", title: "Pendant ce temps, dans son imagination…", detail: "Il a déjà créé trois entreprises.", accent: "#fda4af", bg: "#321927" },
  { start: 41, end: 49, label: "RETOUR À LA RÉALITÉ", title: "17 h 03.", detail: "La productivité vient de changer de fuseau horaire.", accent: "#fbbf24", bg: "#34250f" },
  { start: 49, end: 57, label: "DERNIÈRE TENTATIVE", title: "Au moins, je range le bureau.", detail: "Le tiroir avait d’autres projets.", accent: "#67e8f9", bg: "#102c37" },
  { start: 57, end: 60, label: "BILAN", title: "Demain, je commence.", detail: "Promis. Enfin… probablement.", accent: "#c4b5fd", bg: "#211a3d" },
]);

export const STICKMAN_DEMO_PARTICLES = Object.freeze(Array.from({ length: 34 }, (_, index) => ({
  x: (index * 137 + 43) % 1080,
  y: 120 + ((index * 197 + 71) % 1560),
  size: 3 + (index % 4) * 2,
  phase: (index * 0.37) % 1,
  color: index % 3 === 0 ? "#ffffff" : index % 3 === 1 ? "#8ab4ff" : "#6ee7b7",
})));
