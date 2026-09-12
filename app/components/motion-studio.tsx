"use client";

import Link from "next/link";
import { useEffect, useMemo, useRef, useState, type ChangeEvent, type CSSProperties, type ReactNode } from "react";
import { createToolRun } from "../domain/tools-workspace";
import { useCreateToolsArtifactMutation } from "../store/api";
import { StudioContextBarSurface } from "./studio-context-bar";
import { useAppDispatch, useAppSelector } from "../store/hooks";
import { motionSnapshotChanged, motionSnapshotHydrateRequested, selectMotionSnapshot } from "../store/motion-slice";
import { toolRunUpserted } from "../store/tools-slice";
import type {
  MotionAnimationMode,
  MotionBackgroundMode,
  MotionCanvasFormat,
  MotionDraftSnapshot,
  MotionProjectSnapshot,
} from "../store/motion-slice";

type CanvasFormat = MotionCanvasFormat;
type BackgroundMode = MotionBackgroundMode;
type AnimationMode = MotionAnimationMode;
type StudioTab = "editor" | "montage";

type Sequence = {
  key: string;
  title: string;
  family: string;
  duration: number;
  description: string;
};

type Palette = {
  name: string;
  background: string;
  colors: string[];
};

type FieldConfig = {
  key: string;
  label: string;
  multiline?: boolean;
  placeholder?: string;
};

type MotionDraft = MotionDraftSnapshot;

type MotionMediaDraft = {
  imageFile?: File;
  videoFile?: File;
  audioFile?: File;
  imageName?: string;
  videoName?: string;
  audioName?: string;
};

type HouseBeat = {
  label: string;
  detail: string;
  start: string;
  end: string;
  width: string;
  tone: "pink" | "cyan" | "lime" | "violet" | "white";
};


const PALETTES: Palette[] = [
  { name: "Spectrum", background: "#080a12", colors: ["#ff385c", "#ff8a00", "#ffd166", "#00d4ff", "#7b61ff"] },
  { name: "Aurora", background: "#071315", colors: ["#c9f467", "#19d3ae", "#2f80ed", "#c084fc", "#f9a8d4"] },
  { name: "Midnight", background: "#080b18", colors: ["#6d5dfc", "#3897ff", "#57d9ff", "#f472b6", "#f8fafc"] },
  { name: "Ember", background: "#160b08", colors: ["#ff4d6d", "#ff7a00", "#ffb703", "#f8e16c", "#f8fafc"] },
  { name: "Mono", background: "#0a0a0a", colors: ["#f8fafc", "#cbd5e1", "#94a3b8", "#475569", "#1e293b"] },
];

const FONTS = ["Space Grotesk", "Sora", "Manrope", "Archivo", "Anton", "Bricolage Grotesque"];
const FORMATS: Array<{ value: CanvasFormat; label: string; note: string }> = [
  { value: "16:9", label: "16:9", note: "YouTube" },
  { value: "1:1", label: "1:1", note: "Carré" },
  { value: "9:16", label: "9:16", note: "Shorts / Reels" },
];

const SEQUENCES: Sequence[] = [
  { key: "house-5s-pro", title: "Maison · 5 s pro", family: "Templates pro", duration: 5, description: "Maison, personnage et texte cinétique sur une trajectoire de 5 secondes." },
  { key: "intro", title: "Intro titre", family: "Intros", duration: 3.2, description: "Faire apparaître un titre fort." },
  { key: "logo-sting", title: "Logo sting", family: "Intros", duration: 2.8, description: "Révéler un logo avec impact." },
  { key: "hook", title: "Hook d'ouverture", family: "Intros", duration: 3.5, description: "Accroche courte pour les premières secondes." },
  { key: "credits", title: "Générique", family: "Intros", duration: 4.2, description: "Une signature de fin personnalisable." },
  { key: "countdown", title: "Compteur 3-2-1", family: "Structure", duration: 3.2, description: "Créer une attente avant la révélation." },
  { key: "chapter", title: "Chapitre", family: "Structure", duration: 3.8, description: "Présenter un nouveau chapitre." },
  { key: "animated-stat", title: "Stat animée", family: "Structure", duration: 3.5, description: "Mettre un chiffre en mouvement." },
  { key: "separator", title: "Séparateur animé", family: "Structure", duration: 2.2, description: "Respirer entre deux séquences." },
  { key: "journey", title: "Le parcours", family: "Structure", duration: 4.5, description: "Montrer les étapes d'une progression." },
  { key: "kinetic", title: "Texte cinétique", family: "Texte", duration: 3.5, description: "Donner du rythme à une phrase." },
  { key: "quote", title: "Citation", family: "Texte", duration: 4.2, description: "Mettre une phrase en scène." },
  { key: "highlight", title: "Mots surlignés", family: "Texte", duration: 3.2, description: "Accentuer les mots importants." },
  { key: "typewriter", title: "Machine à écrire", family: "Texte", duration: 4.8, description: "Révéler le texte caractère par caractère." },
  { key: "impact", title: "Mots percutants", family: "Texte", duration: 2.8, description: "Une suite de mots qui frappe." },
  { key: "stacked", title: "Mots empilés", family: "Texte", duration: 3.8, description: "Composer un bloc typographique." },
  { key: "rotating", title: "Mot rotatif", family: "Texte", duration: 3.2, description: "Faire pivoter un mot-clé." },
  { key: "lower-third", title: "Lower third", family: "Overlays", duration: 3.8, description: "Identifier une personne ou une source." },
  { key: "subscribe", title: "CTA abonnement", family: "Overlays", duration: 3.6, description: "Ajouter un appel à l'action." },
  { key: "wipe", title: "Wipe", family: "Transitions", duration: 1.2, description: "Balayer l'écran avec une couleur." },
  { key: "zoom-punch", title: "Zoom punch", family: "Transitions", duration: 1.5, description: "Une transition courte et énergique." },
  { key: "glitch-cut", title: "Glitch cut", family: "Transitions", duration: 1.4, description: "Couper avec une distorsion numérique." },
  { key: "circle-wipe", title: "Cercle wipe", family: "Transitions", duration: 1.5, description: "Ouvrir la scène depuis un cercle." },
  { key: "vertical-blinds", title: "Stores verticaux", family: "Transitions", duration: 1.8, description: "Découper l'entrée en bandes." },
  { key: "card-neon", title: "Carte animée · néon", family: "Cartes", duration: 4.1, description: "Une carte avec profondeur et lueur." },
  { key: "card-soft", title: "Carte animée · soft", family: "Cartes", duration: 4.1, description: "Une carte claire et lisible." },
  { key: "steps", title: "Étapes / Process", family: "Explications", duration: 4.5, description: "Expliquer un processus en étapes." },
  { key: "steps-timeline", title: "Étapes / Process · timeline", family: "Explications", duration: 4.8, description: "Relier des étapes sur une ligne." },
  { key: "revealed-list", title: "Liste révélée", family: "Explications", duration: 4.2, description: "Révéler chaque élément l'un après l'autre." },
  { key: "checklist", title: "Checklist", family: "Explications", duration: 4.4, description: "Valider visuellement une liste." },
  { key: "quiz", title: "Quiz", family: "Explications", duration: 4.2, description: "Poser une question au spectateur." },
  { key: "callout", title: "Flèche / Callout", family: "Explications", duration: 3.8, description: "Pointer un élément important." },
  { key: "image-markers", title: "Image avec repères", family: "Explications", duration: 4.8, description: "Annoter une image avec plusieurs repères." },
  { key: "before-after", title: "Avant / Après image", family: "Explications", duration: 4.8, description: "Comparer deux états d'une image." },
  { key: "versus", title: "Versus A / B", family: "Data", duration: 4.2, description: "Comparer deux options." },
  { key: "versus-split", title: "Versus A / B · split", family: "Data", duration: 4.2, description: "Comparer deux options en écran partagé." },
  { key: "bar-chart", title: "Graphique en barres", family: "Data", duration: 4.8, description: "Faire monter des barres de données." },
  { key: "line-chart", title: "Courbe animée", family: "Data", duration: 4.8, description: "Dessiner une tendance dans le temps." },
  { key: "stats-chain", title: "Stats enchaînées", family: "Data", duration: 4.5, description: "Enchaîner plusieurs chiffres clés." },
  { key: "agenda", title: "Sommaire animé", family: "Outils créateur", duration: 4.5, description: "Présenter le plan de la vidéo." },
  { key: "retention", title: "Barre de rétention", family: "Outils créateur", duration: 4.2, description: "Montrer un objectif de rétention." },
  { key: "subscribe-reminder", title: "Rappel d'abonnement", family: "Outils créateur", duration: 3.6, description: "Rappeler l'abonnement sans casser le rythme." },
  { key: "drumroll", title: "Drumroll / Révélation", family: "Outils créateur", duration: 4.2, description: "Installer un suspense avant un résultat." },
  { key: "suspense", title: "Compte à rebours suspense", family: "Outils créateur", duration: 4.2, description: "Faire patienter jusqu'à la révélation." },
  { key: "notification-youtube", title: "Notification · YouTube", family: "Outils créateur", duration: 3.2, description: "Créer une notification de chaîne." },
  { key: "notification-instagram", title: "Notification · Instagram", family: "Outils créateur", duration: 3.2, description: "Créer une notification sociale." },
  { key: "notification-tiktok", title: "Notification · TikTok", family: "Outils créateur", duration: 3.2, description: "Créer une notification verticale." },
  { key: "notification-x", title: "Notification · X", family: "Outils créateur", duration: 3.2, description: "Créer une notification de post." },
  { key: "followers", title: "Compteur abonnés", family: "Outils créateur", duration: 4.5, description: "Faire progresser un compteur d'abonnés." },
  { key: "goal", title: "Jauge objectif", family: "Outils créateur", duration: 4.5, description: "Visualiser la progression vers un objectif." },
  { key: "audience-question", title: "Question à l'audience", family: "Outils créateur", duration: 4.1, description: "Inviter les spectateurs à répondre." },
  { key: "testimonial", title: "Carte témoignage · étoiles", family: "Bonus", duration: 4.8, description: "Présenter un témoignage et sa note." },
  { key: "split-image-text", title: "Split image / texte", family: "Bonus", duration: 5.2, description: "Associer une image à un texte avec zoom lent." },
];

const FAMILY_ORDER = ["Templates pro", "Intros", "Structure", "Texte", "Overlays", "Transitions", "Cartes", "Explications", "Data", "Outils créateur", "Bonus"];
const SEQUENCE_MAP = new Map(SEQUENCES.map((sequence) => [sequence.key, sequence]));

const HOUSE_BEATS: HouseBeat[] = [
  { label: "Accroche", detail: "Texte + flash d'entrée", start: "00.0", end: "00.8", width: "16%", tone: "pink" },
  { label: "Maison", detail: "Icône sur trajectoire", start: "00.8", end: "01.8", width: "20%", tone: "cyan" },
  { label: "Personnage", detail: "Arrivée + pas", start: "01.8", end: "03.0", width: "24%", tone: "lime" },
  { label: "Message", detail: "Typo cinétique", start: "03.0", end: "04.2", width: "24%", tone: "violet" },
  { label: "Sortie", detail: "Accent + respiration", start: "04.2", end: "05.0", width: "16%", tone: "white" },
];

const HOUSE_MOTION_PROMPT = `Vidéo verticale 9:16, durée exacte 5 secondes, 30 fps, motion graphics 2D premium sur fond sombre bleu nuit avec grille discrète et halos cyan / rose. Un pictogramme de maison minimaliste blanc, dans un carré arrondi rose, démarre à gauche à 00:00.00 et se déplace régulièrement vers le centre entre 00:00.80 et 00:01.80 avec une légère inertie réaliste, sans tremblement. À 00:01.80, un pictogramme de femme marche depuis la droite vers la maison entre 00:01.80 et 00:03.00 ; silhouette simple, veste corail, aucun visage détaillé, aucune nouvelle personne. Entre 00:03.00 et 00:04.20, le texte « UNE MAISON » arrive par glissement vertical puis « QUI BOUGE. » s’écrit par révélation mot par mot, blanc cassé avec un mot accentué en cyan. De 00:04.20 à 00:05.00, tous les éléments se stabilisent, la ligne de trajectoire pulse une seule fois et le cadre respire légèrement. Caméra fixe, composition centrée, mouvements propres synchronisés, easing fluide, profondeur légère, lisibilité mobile. Interdit : morphing, mains ou visages déformés, personnages ou objets supplémentaires, changements de vêtements ou de décor, mouvements brusques, coupe, zoom caméra agressif, texte parasite, sous-titres, logo, watermark ou rénovation instantanée.`;

const HOUSE_VIDEO_TEXT_TOP = "Laquelle choisiriez-vous pour vivre ?";
const HOUSE_VIDEO_TEXT_BOTTOM = "Combien pensez-vous que ces constructions valent ?";
const HOUSE_VIDEO_MOTION_PROMPT = `À partir d’une vidéo source réelle montrant une femme qui compare deux maisons différentes, conserver exactement la vraie femme, son visage naturel, ses mains, ses vêtements, les deux architectures, la piscine, le jardin, le chemin et la lumière originale. Produire une vidéo verticale 9:16 de 5 secondes à 30 fps en utilisant les 5 premières secondes de la source. De 00:00.00 à 00:00.35, laisser apparaître le plan réel avec un léger fondu depuis le noir. De 00:00.35 à 00:02.45, afficher uniquement le texte « Laquelle choisiriez-vous pour vivre ? » dans une zone sombre translucide en haut, avec une entrée par glissement vertical, opacité 0 % vers 100 % et easing doux. De 00:02.45 à 00:02.75, garder la femme et les deux maisons parfaitement lisibles avec une respiration de caméra très légère. De 00:02.75 à 00:05.00, afficher uniquement le texte « Combien pensez-vous que ces constructions valent ? » dans une zone sombre translucide en bas, avec une révélation gauche-droite et une stabilisation avant la fin. Masquer proprement les éventuels textes déjà incrustés dans la vidéo source avant d’ajouter ces overlays afin qu’il n’y ait jamais de doublon. Ne modifier ni la femme ni les maisons ; conserver une image réaliste, une perspective stable, des mouvements de caméra très lents, des ombres cohérentes et une excellente lisibilité mobile. Interdit : autre texte, étiquette A/B, prix, logo, watermark, sous-titre, nouveau personnage, nouvelle maison, morphing, visage ou mains déformés, changement de vêtements, changement de décor, zoom agressif, tremblement, coupe brutale, objet ajouté ou disparition artificielle.`;

function defaultValues(sequence: Sequence): Record<string, string> {
  const base: Record<string, string> = {
    eyebrow: sequence.family === "Intros" ? "HOOK D'OUVERTURE" : sequence.family.toUpperCase(),
    headline: sequence.key === "chapter" ? "CHAPITRE 01" : sequence.key === "countdown" || sequence.key === "suspense" ? "3" : "ATTENDS.",
    support: ["quiz", "audience-question"].includes(sequence.key) ? "Et toi, tu en penses quoi ?" : "Ce que tu vas voir change tout",
    label: "Nouveau projet",
    value: sequence.key === "goal" ? "72%" : sequence.key === "followers" ? "12 480" : "42%",
    items: "Idée\nCréation\nPublication",
    left: "OPTION A",
    right: "OPTION B",
    leftValue: "72%",
    rightValue: "28%",
    cta: "S'abonner",
    handle: "@trackcontent",
    author: "Kevin · créateur",
    character: "👩",
  };

  if (sequence.key === "house-5s-pro") {
    base.eyebrow = "PROJET MAISON · 5 S";
    base.headline = "UNE MAISON / QUI BOUGE.";
    base.support = "De l'idée à la visite, en un mouvement.";
    base.label = "TRAJECTOIRE 01";
    base.character = "👩";
  }
  if (sequence.key === "quote") base.headline = "LE BON OUTIL CHANGE TOUT.";
  if (sequence.key === "kinetic" || sequence.key === "impact" || sequence.key === "stacked") base.headline = "MOTION DESIGN";
  if (sequence.key === "typewriter") base.headline = "Créer plus vite.";
  if (sequence.key === "quiz" || sequence.key === "audience-question") base.headline = "Quelle est ta réponse ?";
  if (sequence.key === "testimonial") base.headline = "Une expérience fluide.";
  if (sequence.key === "split-image-text") base.headline = "Avant de publier";
  return base;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return Boolean(value) && typeof value === "object" && !Array.isArray(value);
}

function isCanvasFormat(value: unknown): value is CanvasFormat {
  return value === "16:9" || value === "1:1" || value === "9:16";
}

function isBackgroundMode(value: unknown): value is BackgroundMode {
  return value === "solid" || value === "gradient" || value === "transparent";
}

function isAnimationMode(value: unknown): value is AnimationMode {
  return value === "smooth" || value === "spring" || value === "snappy" || value === "glitch" || value === "reveal";
}

function isHexColor(value: unknown): value is string {
  return typeof value === "string" && /^#[0-9a-f]{6}$/i.test(value);
}

function clampNumber(value: unknown, minimum: number, maximum: number, fallback: number): number {
  const parsed = typeof value === "number" ? value : Number(value);
  return Number.isFinite(parsed) ? Math.min(maximum, Math.max(minimum, parsed)) : fallback;
}

function sanitizeValues(value: unknown, fallback: Record<string, string>): Record<string, string> {
  if (!isRecord(value)) return fallback;
  const safeValues = { ...fallback };
  for (const [key, entry] of Object.entries(value)) {
    if (typeof entry === "string") safeValues[key] = entry.slice(0, 2000);
  }
  return safeValues;
}

function defaultDraft(sequence: Sequence): MotionDraft {
  return {
    values: defaultValues(sequence),
    duration: sequence.duration,
    styleVariant: 1,
    paletteIndex: 0,
    font: FONTS[0],
    backgroundMode: "gradient",
    backgroundColor: PALETTES[0].background,
    accentColor: PALETTES[0].colors[0],
    secondaryColor: PALETTES[0].colors[3],
    animationMode: "smooth",
    intensity: 72,
    transparent: false,
  };
}

function normalizeDraft(value: unknown, sequence: Sequence): MotionDraft {
  const fallback = defaultDraft(sequence);
  if (!isRecord(value)) return fallback;
  const paletteIndex = typeof value.paletteIndex === "number" && Number.isInteger(value.paletteIndex) && value.paletteIndex >= 0 && value.paletteIndex < PALETTES.length ? value.paletteIndex : fallback.paletteIndex;
  return {
    values: sanitizeValues(value.values, fallback.values),
    duration: clampNumber(value.duration, 1, 8, fallback.duration),
    styleVariant: Math.round(clampNumber(value.styleVariant, 1, 6, fallback.styleVariant)),
    paletteIndex,
    font: typeof value.font === "string" && FONTS.includes(value.font) ? value.font : fallback.font,
    backgroundMode: isBackgroundMode(value.backgroundMode) ? value.backgroundMode : fallback.backgroundMode,
    backgroundColor: isHexColor(value.backgroundColor) ? value.backgroundColor : fallback.backgroundColor,
    accentColor: isHexColor(value.accentColor) ? value.accentColor : fallback.accentColor,
    secondaryColor: isHexColor(value.secondaryColor) ? value.secondaryColor : fallback.secondaryColor,
    animationMode: isAnimationMode(value.animationMode) ? value.animationMode : fallback.animationMode,
    intensity: Math.round(clampNumber(value.intensity, 10, 100, fallback.intensity)),
    transparent: typeof value.transparent === "boolean" ? value.transparent : fallback.transparent,
  };
}

function normalizeProjectSnapshot(value: unknown): MotionProjectSnapshot | null {
  if (!isRecord(value) || value.version !== 1) return null;
  const montage = Array.isArray(value.montage) ? value.montage.filter((key): key is string => typeof key === "string" && SEQUENCE_MAP.has(key)).slice(0, 100) : [];
  const storedSelectedKey = typeof value.selectedKey === "string" && SEQUENCE_MAP.has(value.selectedKey) ? value.selectedKey : "";
  const selectedKey = storedSelectedKey || montage[0] || "";
  const drafts: Record<string, MotionDraft> = {};
  if (isRecord(value.drafts)) {
    for (const [key, draft] of Object.entries(value.drafts)) {
      const sequence = SEQUENCE_MAP.get(key);
      if (sequence) drafts[key] = normalizeDraft(draft, sequence);
    }
  }
  return { version: 1, selectedKey, montage, format: isCanvasFormat(value.format) ? value.format : "16:9", drafts };
}

function fieldsFor(sequence: Sequence): FieldConfig[] {
  const fields: FieldConfig[] = [
    { key: "eyebrow", label: "Surtitre", placeholder: "ÉTAPE 01" },
    { key: "headline", label: "Titre principal", placeholder: "Votre texte" },
    { key: "support", label: "Sous-titre", placeholder: "Une précision courte" },
  ];
  if (sequence.key === "house-5s-pro") fields.push({ key: "label", label: "Badge de scène" }, { key: "character", label: "Personnage · emoji ou nom", placeholder: "👩" });
  if (["steps", "steps-timeline", "revealed-list", "checklist", "agenda", "journey"].includes(sequence.key)) fields.push({ key: "items", label: "Éléments · un par ligne", multiline: true, placeholder: "Idée\nCréation\nPublication" });
  if (["versus", "versus-split"].includes(sequence.key)) fields.push({ key: "left", label: "Libellé gauche" }, { key: "right", label: "Libellé droite" }, { key: "leftValue", label: "Valeur gauche" }, { key: "rightValue", label: "Valeur droite" });
  if (["animated-stat", "stats-chain", "followers", "goal", "retention", "countdown", "suspense", "drumroll"].includes(sequence.key)) fields.push({ key: "value", label: "Valeur / chiffre" }, { key: "label", label: "Légende" });
  if (["lower-third", "subscribe", "subscribe-reminder", "notification-youtube", "notification-instagram", "notification-tiktok", "notification-x"].includes(sequence.key)) fields.push({ key: "handle", label: "Nom / identifiant" }, { key: "cta", label: "Action" });
  if (["quote", "quiz", "audience-question", "testimonial"].includes(sequence.key)) fields.push({ key: "author", label: "Auteur / réponse" });
  return fields;
}

function downloadBlob(blob: Blob, filename: string) {
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = filename;
  anchor.click();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}

function LocalImage({ src, alt, className }: { src: string; alt: string; className?: string }) {
  // Blob URLs come from the user's local file picker; Next Image cannot optimize them.
  // eslint-disable-next-line @next/next/no-img-element
  return <img src={src} alt={alt} className={className} />;
}

async function loadVideoForExport(src: string): Promise<HTMLVideoElement> {
  const video = document.createElement("video");
  video.src = src;
  video.muted = true;
  video.playsInline = true;
  video.preload = "auto";
  await new Promise<void>((resolve, reject) => {
    const onLoaded = () => { video.removeEventListener("error", onError); resolve(); };
    const onError = () => { video.removeEventListener("loadeddata", onLoaded); reject(new Error("video-load")); };
    video.addEventListener("loadeddata", onLoaded, { once: true });
    video.addEventListener("error", onError, { once: true });
    video.load();
  });
  await video.play().catch(() => undefined);
  return video;
}

function formatSeconds(value: number) {
  return `${value.toFixed(1)} s`;
}

function splitItems(value: string) {
  return value.split("\n").map((item) => item.trim()).filter(Boolean).slice(0, 6);
}

function iconFor(sequence: Sequence) {
  if (sequence.key === "house-5s-pro") return "⌂";
  if (sequence.family === "Data") return "▥";
  if (sequence.family === "Transitions") return "◒";
  if (sequence.family === "Texte") return "T";
  if (sequence.family === "Outils créateur") return "✦";
  if (sequence.family === "Bonus") return "✳";
  return "◇";
}

export default function MotionStudio({
  embedded = false,
  projectId = "",
}: {
  embedded?: boolean;
  projectId?: string;
} = {}) {
  const [selectedKey, setSelectedKey] = useState("");
  const [searchQuery, setSearchQuery] = useState("");
  const [values, setValues] = useState<Record<string, string>>({});
  const [paletteIndex, setPaletteIndex] = useState(0);
  const [font, setFont] = useState(FONTS[0]);
  const [format, setFormat] = useState<CanvasFormat>("9:16");
  const [backgroundMode, setBackgroundMode] = useState<BackgroundMode>("gradient");
  const [backgroundColor, setBackgroundColor] = useState("#080a12");
  const [accentColor, setAccentColor] = useState(PALETTES[0].colors[0]);
  const [secondaryColor, setSecondaryColor] = useState(PALETTES[0].colors[3]);
  const [animationMode, setAnimationMode] = useState<AnimationMode>("smooth");
  const [intensity, setIntensity] = useState(72);
  const [duration, setDuration] = useState(0);
  const [styleVariant, setStyleVariant] = useState(1);
  const [selectedBeatIndex, setSelectedBeatIndex] = useState(0);
  const [transparent, setTransparent] = useState(false);
  const [activeTab, setActiveTab] = useState<StudioTab>("editor");
  const [montage, setMontage] = useState<string[]>([]);
  const [sceneDrafts, setSceneDrafts] = useState<Record<string, MotionDraft>>({});
  const [sceneMedia, setSceneMedia] = useState<Record<string, MotionMediaDraft>>({});
  const [previewNonce, setPreviewNonce] = useState(0);
  const [isPlaying, setIsPlaying] = useState(false);
  const [exporting, setExporting] = useState(false);
  const [message, setMessage] = useState("Choisissez une séquence dans la bibliothèque");
  const [imageUrl, setImageUrl] = useState<string | null>(null);
  const [videoUrl, setVideoUrl] = useState<string | null>(null);
  const [videoName, setVideoName] = useState<string | null>(null);
  const [audioUrl, setAudioUrl] = useState<string | null>(null);
  const [audioName, setAudioName] = useState<string | null>(null);
  const dispatch = useAppDispatch();
  const [createToolsArtifact] = useCreateToolsArtifactMutation();
  const storedSnapshot = useAppSelector((state) => selectMotionSnapshot(state, projectId));
  const storageReadyRef = useRef(false);
  const hydratedProjectRef = useRef("");

  const activeSequence = selectedKey ? SEQUENCE_MAP.get(selectedKey) : undefined;
  const hasActiveSequence = Boolean(activeSequence);
  const selectedSequence = activeSequence || SEQUENCES[0];
  const selectedBeat = HOUSE_BEATS[selectedBeatIndex] || HOUSE_BEATS[0];
  const palette = PALETTES[paletteIndex];
  const selectedFields = useMemo(() => activeSequence ? fieldsFor(activeSequence) : [], [activeSequence]);
  const visibleSequences = useMemo(() => {
    const query = searchQuery.trim().toLocaleLowerCase();
    if (!query) return SEQUENCES;
    return SEQUENCES.filter((sequence) => `${sequence.title} ${sequence.family} ${sequence.description}`.toLocaleLowerCase().includes(query));
  }, [searchQuery]);
  const totalDuration = montage.reduce((sum, key) => {
    const sequence = SEQUENCE_MAP.get(key);
    const draft = key === selectedKey ? currentDraft() : sceneDrafts[key];
    return sum + (draft?.duration || sequence?.duration || 0);
  }, 0);
  const items = splitItems(values.items || "");

  function currentDraft(): MotionDraft {
    return { values, duration, styleVariant, paletteIndex, font, backgroundMode, backgroundColor, accentColor, secondaryColor, animationMode, intensity, transparent };
  }

  function applyDraft(draft: MotionDraft): void {
    setValues(draft.values);
    setDuration(draft.duration);
    setStyleVariant(draft.styleVariant);
    setPaletteIndex(draft.paletteIndex);
    setFont(draft.font);
    setBackgroundMode(draft.backgroundMode);
    setBackgroundColor(draft.backgroundColor);
    setAccentColor(draft.accentColor);
    setSecondaryColor(draft.secondaryColor);
    setAnimationMode(draft.animationMode);
    setIntensity(draft.intensity);
    setTransparent(draft.transparent);
  }

  useEffect(() => {
    if (!isPlaying) return;
    const timer = window.setTimeout(() => setIsPlaying(false), duration * 1000);
    return () => window.clearTimeout(timer);
  }, [duration, isPlaying, previewNonce]);

  useEffect(() => {
    storageReadyRef.current = false;
    hydratedProjectRef.current = "";
    // A project without a Motion snapshot must not inherit the previous project's editor state.
    // eslint-disable-next-line react-hooks/set-state-in-effect
    setSelectedKey("");
    setValues({});
    setDuration(0);
    setMontage([]);
    setSceneDrafts({});
    setSceneMedia({});
    setImageUrl(null);
    setVideoUrl(null);
    setVideoName(null);
    setAudioUrl(null);
    setAudioName(null);
    setActiveTab("editor");
    setMessage("Choisissez une séquence dans la bibliothèque");
    if (projectId) dispatch(motionSnapshotHydrateRequested({ projectId }));
    const timer = window.setTimeout(() => { storageReadyRef.current = true; }, 0);
    return () => window.clearTimeout(timer);
  }, [dispatch, projectId]);

  useEffect(() => {
    if (!projectId || !storedSnapshot || hydratedProjectRef.current === projectId) return;
    const snapshot = normalizeProjectSnapshot(storedSnapshot);
    if (!snapshot) return;
    hydratedProjectRef.current = projectId;
    const sequence = snapshot.selectedKey ? SEQUENCE_MAP.get(snapshot.selectedKey) : undefined;
    // Hydrating local state from the Redux snapshot is an intentional effect-side synchronization.
    // eslint-disable-next-line react-hooks/set-state-in-effect
    setSelectedKey(sequence?.key || "");
    setMontage(snapshot.montage);
    setFormat(snapshot.format);
    setSceneDrafts(snapshot.drafts);
    setSceneMedia({});
    const draft = sequence ? snapshot.drafts[sequence.key] || defaultDraft(sequence) : undefined;
    if (draft) applyDraft(draft);
    storageReadyRef.current = true;
  }, [projectId, storedSnapshot]);

  useEffect(() => {
    if (!storageReadyRef.current || !projectId || !selectedKey) return;
    const drafts = { ...sceneDrafts, [selectedKey]: { values, duration, styleVariant, paletteIndex, font, backgroundMode, backgroundColor, accentColor, secondaryColor, animationMode, intensity, transparent } };
    const snapshot: MotionProjectSnapshot = { version: 1, selectedKey, montage, format, drafts };
    dispatch(motionSnapshotChanged({ projectId, snapshot }));
  }, [selectedKey, montage, format, values, duration, styleVariant, paletteIndex, font, backgroundMode, backgroundColor, accentColor, secondaryColor, animationMode, intensity, transparent, sceneDrafts, dispatch, projectId]);

  useEffect(() => () => {
    if (imageUrl) URL.revokeObjectURL(imageUrl);
  }, [imageUrl]);

  useEffect(() => () => {
    if (videoUrl) URL.revokeObjectURL(videoUrl);
  }, [videoUrl]);

  useEffect(() => () => {
    if (audioUrl) URL.revokeObjectURL(audioUrl);
  }, [audioUrl]);

  function selectSequence(key: string) {
    const nextSequence = SEQUENCE_MAP.get(key);
    if (!nextSequence) return;
    if (key === selectedKey) {
      setActiveTab("editor");
      return;
    }
    if (selectedKey) setSceneDrafts((current) => ({ ...current, [selectedKey]: currentDraft() }));
    setSelectedKey(key);
    applyDraft(sceneDrafts[key] || defaultDraft(nextSequence));
    const media = sceneMedia[key];
    setImageUrl(media?.imageFile ? URL.createObjectURL(media.imageFile) : null);
    setVideoUrl(media?.videoFile ? URL.createObjectURL(media.videoFile) : null);
    setVideoName(media?.videoName || null);
    setAudioUrl(media?.audioFile ? URL.createObjectURL(media.audioFile) : null);
    setAudioName(media?.audioName || null);
    setActiveTab("editor");
    setMessage(`${nextSequence.title} sélectionné`);
  }

  function activateHousePro() {
    const nextSequence = SEQUENCE_MAP.get("house-5s-pro")!;
    if (selectedKey) setSceneDrafts((current) => ({ ...current, [selectedKey]: currentDraft() }));
    setSelectedKey(nextSequence.key);
    applyDraft(sceneDrafts[nextSequence.key] || defaultDraft(nextSequence));
    setFormat("9:16");
    setMontage([nextSequence.key]);
    setImageUrl(null);
    setVideoUrl(null);
    setVideoName(null);
    setAudioUrl(null);
    setAudioName(null);
    setActiveTab("editor");
    setMessage("Preset Maison · 5 s pro activé");
  }

  function updateValue(key: string, value: string) {
    setValues((current) => ({ ...current, [key]: value }));
  }

  function applyPalette(index: number) {
    const next = PALETTES[index];
    setPaletteIndex(index);
    setBackgroundColor(next.background);
    setAccentColor(next.colors[0]);
    setSecondaryColor(next.colors[3]);
  }

  function selectImage(event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0];
    if (!file) return;
    if (!selectedKey) return;
    setSceneMedia((current) => ({ ...current, [selectedKey]: { ...current[selectedKey], imageFile: file, imageName: file.name } }));
    setImageUrl(URL.createObjectURL(file));
    setMessage(`Image « ${file.name} » chargée localement`);
  }

  function selectVideo(event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0];
    event.target.value = "";
    if (!file) return;
    if (!selectedKey) return;
    setSceneMedia((current) => ({ ...current, [selectedKey]: { ...current[selectedKey], videoFile: file, videoName: file.name } }));
    setVideoUrl(URL.createObjectURL(file));
    setVideoName(file.name);
    if (selectedKey === "house-5s-pro") {
      setDuration(5);
      setValues((current) => ({
        ...current,
        eyebrow: "",
        headline: `${HOUSE_VIDEO_TEXT_TOP} / ${HOUSE_VIDEO_TEXT_BOTTOM}`,
        support: "",
        label: "",
      }));
    }
    setMessage(`Vidéo réelle « ${file.name} » chargée localement`);
  }

  function selectAudio(event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0];
    if (!file) return;
    if (!selectedKey) return;
    setSceneMedia((current) => ({ ...current, [selectedKey]: { ...current[selectedKey], audioFile: file, audioName: file.name } }));
    setAudioUrl(URL.createObjectURL(file));
    setAudioName(file.name);
    setMessage(`Piste « ${file.name} » ajoutée localement`);
  }

  function importConfiguration(event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0];
    event.target.value = "";
    if (!file) return;
    void file.text().then((raw) => {
      try {
        const payload = JSON.parse(raw) as unknown;
        if (!isRecord(payload)) throw new Error("invalid project");
        const sequencePayload = isRecord(payload.sequence) ? payload.sequence : {};
        const visualPayload = isRecord(payload.visual) ? payload.visual : {};
        const nextKey = typeof sequencePayload.key === "string" && SEQUENCE_MAP.has(sequencePayload.key) ? sequencePayload.key : selectedKey || "house-5s-pro";
        const nextSequence = SEQUENCE_MAP.get(nextKey) || selectedSequence;
        const importedPaletteIndex = typeof visualPayload.palette === "string" ? PALETTES.findIndex((option) => option.name === visualPayload.palette) : -1;
        const draft = normalizeDraft({ ...visualPayload, ...sequencePayload, paletteIndex: importedPaletteIndex >= 0 ? importedPaletteIndex : undefined }, nextSequence);
        setSelectedKey(nextKey);
        setSceneDrafts((current) => ({ ...current, [nextKey]: draft }));
        applyDraft(draft);
        setImageUrl(null);
        setVideoUrl(null);
        setVideoName(null);
        setAudioUrl(null);
        setAudioName(null);
        const importedMontage = Array.isArray(payload.montage) ? payload.montage.flatMap((item) => isRecord(item) && typeof item.key === "string" && SEQUENCE_MAP.has(item.key) ? [item.key] : []).slice(0, 100) : [];
        if (importedMontage?.length) setMontage(importedMontage);
        setMessage(`Configuration « ${file.name} » importée`);
      } catch {
        setMessage("Import impossible · utilisez un fichier .json Motion Studio");
      }
    });
  }

  function addToMontage(key = selectedKey) {
    if (!key || !SEQUENCE_MAP.has(key)) {
      setMessage("Sélectionnez une séquence avant de l'ajouter au montage");
      return;
    }
    setMontage((current) => [...current, key]);
    setMessage(`${SEQUENCE_MAP.get(key)?.title || "Séquence"} ajoutée au montage`);
  }

  function moveMontage(index: number, direction: -1 | 1) {
    setMontage((current) => {
      const nextIndex = index + direction;
      if (nextIndex < 0 || nextIndex >= current.length) return current;
      const next = [...current];
      [next[index], next[nextIndex]] = [next[nextIndex], next[index]];
      return next;
    });
  }

  function removeFromMontage(index: number) {
    setMontage((current) => current.length <= 1 ? current : current.filter((_, itemIndex) => itemIndex !== index));
  }

  function preview() {
    if (!hasActiveSequence) {
      setMessage("Choisissez une séquence dans la bibliothèque avant de prévisualiser");
      return;
    }
    setPreviewNonce((current) => current + 1);
    setIsPlaying(true);
    setMessage(`Prévisualisation · ${formatSeconds(duration)}`);
  }

  function exportConfiguration() {
    if (!hasActiveSequence) {
      setMessage("Choisissez une séquence dans la bibliothèque avant d'exporter");
      return;
    }
    const payload = {
      format,
      projectName: `Motion Studio — ${selectedSequence.title}`,
      sequence: { ...selectedSequence, values, duration, styleVariant },
      visual: { palette: palette.name, font, backgroundMode, backgroundColor, accentColor, secondaryColor, transparent, animationMode, intensity },
      montage: montage.map((key) => ({ ...SEQUENCE_MAP.get(key), duration: SEQUENCE_MAP.get(key)?.duration })),
      prompt: selectedKey === "house-5s-pro" ? (videoUrl ? HOUSE_VIDEO_MOTION_PROMPT : HOUSE_MOTION_PROMPT) : undefined,
      videoFile: videoName,
      audioFile: audioName,
      exportedAt: new Date().toISOString(),
    };
    downloadBlob(new Blob([JSON.stringify(payload, null, 2)], { type: "application/json" }), "motion-studio-projet.json");
    const operation = createToolRun(
      "motion",
      { projectId: projectId || undefined, mode: projectId ? "project" : "quick" },
      [selectedKey, videoName || "", audioName || ""],
      { action: "export-configuration", format, duration },
    );
    dispatch(toolRunUpserted({ ...operation, status: "running", updatedAt: new Date().toISOString() }));
    void createToolsArtifact({
      projectId: projectId || undefined,
      toolId: "motion",
      name: "motion-studio-projet.json",
      kind: "json",
      mimeType: "application/json",
      data: payload,
      prompt: typeof payload.prompt === "string" ? payload.prompt : undefined,
      metadata: { action: "export-configuration", sequence: selectedSequence.title, format },
      artifactId: operation.operationId + "-result",
    }).unwrap()
      .then((artifact) => dispatch(toolRunUpserted({ ...operation, status: "completed", outputIds: [artifact.artifactId], proof: { persisted: true }, updatedAt: new Date().toISOString() })))
      .catch(() => dispatch(toolRunUpserted({ ...operation, status: "completed", proof: { persisted: false }, nextAction: "Conserver le fichier de configuration téléchargé.", updatedAt: new Date().toISOString() })));
    setMessage("Configuration .json exportée localement");
  }

  async function copyHouseMotionPrompt() {
    const prompt = videoUrl ? HOUSE_VIDEO_MOTION_PROMPT : HOUSE_MOTION_PROMPT;
    try {
      await navigator.clipboard.writeText(prompt);
      setMessage("Prompt vidéo 5 s copié");
    } catch {
      setMessage("Copie indisponible · utilisez Télécharger le prompt");
    }
  }

  function downloadHouseMotionPrompt() {
    const prompt = videoUrl ? HOUSE_VIDEO_MOTION_PROMPT : HOUSE_MOTION_PROMPT;
    downloadBlob(new Blob([prompt], { type: "text/plain;charset=utf-8" }), "prompt-maison-motion-5s.txt");
    setMessage("Prompt vidéo 5 s téléchargé");
  }

  async function exportWebM() {
    if (activeTab === "editor" && !hasActiveSequence) {
      setMessage("Choisissez une séquence dans la bibliothèque avant d'exporter");
      return;
    }
    if (activeTab === "montage" && !montage.length) {
      setMessage("Ajoutez une séquence au montage avant d'exporter");
      return;
    }
    if (typeof MediaRecorder === "undefined") {
      exportConfiguration();
      setMessage("WebM indisponible dans ce navigateur · configuration exportée");
      return;
    }
    setExporting(true);
    setMessage(activeTab === "montage" ? "Export du montage WebM local en cours…" : "Export WebM local en cours…");
    const canvas = document.createElement("canvas");
    const dimensions = format === "16:9" ? [1280, 720] : format === "1:1" ? [720, 720] : [720, 1280];
    canvas.width = dimensions[0];
    canvas.height = dimensions[1];
    const context = canvas.getContext("2d");
    if (!context) {
      setExporting(false);
      exportConfiguration();
      setMessage("Canvas indisponible · configuration exportée");
      return;
    }
    let sourceVideo: HTMLVideoElement | null = null;
    const exportVideo = activeTab === "editor" && selectedKey === "house-5s-pro" ? videoUrl : null;
    if (exportVideo) {
      try {
        sourceVideo = await loadVideoForExport(exportVideo);
      } catch {
        setExporting(false);
        setMessage("Vidéo réelle illisible · export annulé");
        return;
      }
    }
    if (typeof canvas.captureStream !== "function" || (typeof MediaRecorder.isTypeSupported === "function" && !MediaRecorder.isTypeSupported("video/webm"))) {
      setExporting(false);
      exportConfiguration();
      setMessage("WebM indisponible dans ce navigateur · configuration exportée");
      return;
    }
    const canvasStream = canvas.captureStream(30);
    let stream = canvasStream;
    let audioContext: AudioContext | null = null;
    let audioElement: HTMLAudioElement | null = null;
    if (audioUrl) {
      try {
        audioElement = new Audio(audioUrl);
        audioContext = new AudioContext();
        const audioSource = audioContext.createMediaElementSource(audioElement);
        const audioDestination = audioContext.createMediaStreamDestination();
        audioSource.connect(audioDestination);
        audioSource.connect(audioContext.destination);
        stream = new MediaStream([...canvasStream.getVideoTracks(), ...audioDestination.stream.getAudioTracks()]);
      } catch {
        setMessage("Piste audio ignorée · export vidéo sans audio");
        audioElement = null;
        audioContext = null;
        stream = canvasStream;
      }
    }
    let recorder: MediaRecorder;
    try {
      recorder = new MediaRecorder(stream, { mimeType: "video/webm" });
    } catch {
      stream.getTracks().forEach((track) => track.stop());
      setExporting(false);
      exportConfiguration();
      setMessage("WebM indisponible dans ce navigateur · configuration exportée");
      return;
    }
    const chunks: BlobPart[] = [];
    recorder.ondataavailable = (event) => { if (event.data.size) chunks.push(event.data); };
    const exportEntries = activeTab === "montage" ? montage.map((key) => {
      const sequence = SEQUENCE_MAP.get(key) || SEQUENCES[0];
      const draft = key === selectedKey ? currentDraft() : sceneDrafts[key] || defaultDraft(sequence);
      return { sequence, values: draft.values, duration: Math.max(1.5, Math.min(8, draft.duration)) };
    }) : [{ sequence: selectedSequence, values, duration: Math.max(1.5, Math.min(8, duration)) }];
    const elapsedDuration = exportEntries.reduce((sum, entry) => sum + entry.duration, 0);
    // Chromium peut omettre la première tranche de capture lorsque le premier
    // frame arrive après MediaRecorder.start(). Une petite marge de capture
    // garde la durée utile à 5,0 s (ou à la durée totale du montage) sans
    // changer le timing visuel de la séquence.
    const recordingDuration = elapsedDuration + 0.085;
    const startedAt = performance.now();
    const recorderStopped = new Promise<void>((resolve) => { recorder.onstop = () => resolve(); });
    recorder.start();
    if (audioElement) await audioElement.play().catch(() => undefined);
    await new Promise<void>((resolve) => {
      const draw = (now: number) => {
        const capturedElapsed = (now - startedAt) / 1000;
        const elapsed = Math.min(elapsedDuration, capturedElapsed);
        let cursor = 0;
        let currentEntry = exportEntries[exportEntries.length - 1];
        for (const entry of exportEntries) {
          if (elapsed <= cursor + entry.duration) {
            currentEntry = entry;
            break;
          }
          cursor += entry.duration;
        }
        const progress = Math.min(1, Math.max(0, (elapsed - cursor) / currentEntry.duration));
        if (sourceVideo && currentEntry.sequence.key === "house-5s-pro") {
          drawHouseVideoFrame(context, canvas.width, canvas.height, progress, sourceVideo, accentColor, secondaryColor, font);
        } else {
          drawExportFrame(context, canvas.width, canvas.height, progress, currentEntry.sequence, currentEntry.values, palette, accentColor, secondaryColor, font, backgroundMode, backgroundColor, animationMode, intensity, transparent);
        }
        if (capturedElapsed >= recordingDuration) {
          recorder.stop();
          resolve();
          return;
        }
        window.requestAnimationFrame(draw);
      };
      window.requestAnimationFrame(draw);
    });
    await recorderStopped;
    sourceVideo?.pause();
    audioElement?.pause();
    await audioContext?.close();
    stream.getTracks().forEach((track) => track.stop());
    downloadBlob(new Blob(chunks, { type: "video/webm" }), `motion-studio-${activeTab === "montage" ? "montage" : selectedKey}.webm`);
    setExporting(false);
    setMessage("Export WebM terminé · fichier local prêt pour CapCut");
  }

  return <section className={`motion-studio ${embedded ? "motion-studio-embedded" : ""}`} aria-label="Motion Studio" style={{ "--motion-font": `'${font}', Arial, sans-serif` } as CSSProperties}>
    {embedded ? (
      <StudioContextBarSurface surface="tool:motion">
        <span className="studio-contextbar-label"><small>SÉQUENCE ACTIVE</small><strong>{hasActiveSequence ? selectedSequence.title : "Aucune séquence"}</strong></span>
        <button type="button" className="studio-contextbar-action" onClick={activateHousePro}><span>5 s</span> Preset pro</button>
        <button type="button" className={`studio-contextbar-action ${activeTab === "montage" ? "is-selected" : ""}`} onClick={() => setActiveTab((current) => current === "montage" ? "editor" : "montage")}>Montage · {montage.length}</button>
        <div className="studio-contextbar-segmented" aria-label="Format de sortie">{FORMATS.map((option) => <button type="button" className={format === option.value ? "active" : ""} key={option.value} onClick={() => setFormat(option.value)}>{option.label}</button>)}</div>
        <span className="studio-contextbar-spacer" />
        <button type="button" className="studio-contextbar-action" onClick={preview}>{isPlaying ? "Lecture…" : "Prévisualiser"} <span aria-hidden="true">▶</span></button>
        <button type="button" className="studio-contextbar-action studio-contextbar-primary" onClick={() => void exportWebM()} disabled={exporting}>{exporting ? "Export…" : "Exporter"} <span aria-hidden="true">↗</span></button>
        <details className="studio-contextbar-menu">
          <summary className="studio-contextbar-action" aria-label="Importer ou exporter la configuration">Configuration <span aria-hidden="true">⌄</span></summary>
          <div className="studio-contextbar-menu-panel">
            <label className="studio-contextbar-menu-action studio-contextbar-file">Importer une configuration<input type="file" accept="application/json,.json" onChange={importConfiguration} /></label>
            <button type="button" className="studio-contextbar-menu-action" onClick={exportConfiguration}>Exporter la configuration</button>
          </div>
        </details>
      </StudioContextBarSurface>
    ) : null}
    <header className={`motion-appbar ${embedded ? "motion-appbar-embedded" : ""}`}>
      {!embedded ? <div className="motion-wordmark"><Link href="/tools" className="motion-back-button">← Outils</Link><span className="motion-logo">✦</span><div><strong>Motion Studio</strong><small>Design System</small></div></div> : <div className="motion-embedded-label"><span className="motion-logo">✦</span><strong>Motion workspace</strong><small>Configuration locale · liée au projet actif</small></div>}
      <div className="motion-project-title"><strong>{hasActiveSequence ? selectedSequence.title : "Aucune séquence active"}</strong><small>{hasActiveSequence ? "Autosauvegarde locale · il y a quelques secondes" : "La bibliothèque est prête pour ce projet"}</small></div>
      <div className="motion-app-actions"><button type="button" className="motion-pro-button" onClick={activateHousePro}><span>5 s</span>Preset pro</button><button type="button" className="motion-add-montage-button" onClick={() => addToMontage()}>+ Montage</button><button type="button" className={`motion-top-montage-button ${activeTab === "montage" ? "active" : ""}`} onClick={() => setActiveTab((current) => current === "montage" ? "editor" : "montage")}>Montage <span>{montage.length}</span></button><div className="motion-format-tabs" aria-label="Format de sortie">{FORMATS.map((option) => <button type="button" className={format === option.value ? "active" : ""} key={option.value} onClick={() => setFormat(option.value)}>{option.label}</button>)}</div><button type="button" className="motion-preview-button" onClick={preview}>{isPlaying ? "Lecture…" : "Prévisualiser"}<span>▶</span></button><span className="motion-local-pill"><i /> LOCAL</span><label className="motion-ghost-button motion-import-label">Importer / exporter<input type="file" accept="application/json,.json" onChange={importConfiguration} /></label><button type="button" className="motion-export-button" onClick={() => void exportWebM()} disabled={exporting}>{exporting ? "Export…" : "Exporter"}<span>↗</span></button></div>
    </header>

    <div className="motion-workspace">
      <aside className="motion-library" aria-label="Bibliothèque d'animations">
        <div className="motion-library-heading"><div><span className="motion-kicker">BIBLIOTHÈQUE</span><strong>Animations</strong></div><span className="motion-count">{SEQUENCES.length}</span></div>
        <label className="motion-search"><span>⌕</span><input aria-label="Rechercher une animation" placeholder="Rechercher" value={searchQuery} onChange={(event) => setSearchQuery(event.target.value)} /></label>
        <div className="motion-family-list">
          {FAMILY_ORDER.map((family) => {
            const familySequences = visibleSequences.filter((sequence) => sequence.family === family);
            if (!familySequences.length) return null;
            return <details className="motion-family" key={family} open={family === "Templates pro" || family === selectedSequence.family}>
              <summary className="motion-family-summary"><span className="motion-family-label">{family}</span><span className="motion-family-chevron" aria-hidden="true">⌄</span></summary>
              <div className="motion-family-items">{familySequences.map((sequence) => <button type="button" className={`motion-sequence-link ${selectedKey === sequence.key ? "active" : ""}`} key={sequence.key} onClick={() => selectSequence(sequence.key)}><span className="motion-sequence-icon">{iconFor(sequence)}</span><span>{sequence.title}</span>{selectedKey === sequence.key ? <i>●</i> : null}</button>)}</div>
            </details>;
          })}
        </div>
        <div className="motion-library-foot"><span className="motion-status-dot" /><div><strong>Bibliothèque locale</strong><small>53 séquences · 1 preset pro</small></div></div>
      </aside>

      <main className="motion-editor">
        {activeTab === "editor" ? hasActiveSequence ? <>
          <div className="motion-editor-toolbar">
            <div className="motion-scene-heading"><span className="motion-kicker">SCÈNE ACTIVE</span><strong>{selectedSequence.title}</strong><small>{selectedSequence.description}</small></div>
            <div className="motion-scene-actions"><span className="motion-scene-time">{formatSeconds(duration)}</span><button type="button" onClick={preview}>{isPlaying ? "Lecture…" : "Lire la scène"}<span>▶</span></button></div>
          </div>
          <div className={`motion-canvas-wrap format-${format.replace(":", "-")}`}><div className={`motion-canvas motion-background-${backgroundMode} ${isPlaying ? "is-playing" : ""}`} key={previewNonce} style={{ background: transparent ? "transparent" : backgroundMode === "solid" ? backgroundColor : backgroundMode === "gradient" ? `radial-gradient(circle at 72% 35%, ${secondaryColor}55, transparent 38%), radial-gradient(circle at 26% 68%, ${accentColor}45, transparent 44%), ${backgroundColor}` : "transparent" }}>
            {imageUrl ? <LocalImage className="motion-canvas-image" src={imageUrl} alt="Aperçu importé dans la scène" /> : null}
            <div className="motion-canvas-grid" /><div className="motion-orb motion-orb-a" style={{ background: accentColor }} /><div className="motion-orb motion-orb-b" style={{ background: secondaryColor }} />
            <div className={`motion-art motion-animation-${animationMode} motion-style-${styleVariant}`} style={{ "--motion-accent": accentColor, "--motion-secondary": secondaryColor } as CSSProperties}>{renderPreview(selectedSequence, values, items, accentColor, secondaryColor, imageUrl, videoUrl)}</div>
            <div className="motion-canvas-corner top-left">{format}</div><div className="motion-canvas-corner bottom-right">{selectedSequence.key} · {styleVariant}/6</div>
          </div></div>
          {selectedKey === "house-5s-pro" ? <><HouseMotionTimeline selectedBeatIndex={selectedBeatIndex} onSelect={setSelectedBeatIndex} /><HouseMotionPrompt prompt={videoUrl ? HOUSE_VIDEO_MOTION_PROMPT : HOUSE_MOTION_PROMPT} onCopy={() => void copyHouseMotionPrompt()} onDownload={downloadHouseMotionPrompt} /></> : null}
          <div className="motion-transport"><button type="button" aria-label="Rejouer la séquence" onClick={preview}>↺</button><button type="button" aria-label={isPlaying ? "Pause" : "Lire"} onClick={() => setIsPlaying((current) => !current)}>{isPlaying ? "Ⅱ" : "▶"}</button><div className="motion-transport-track"><span style={{ width: isPlaying ? "72%" : "18%" }} /></div><span>{isPlaying ? formatSeconds(duration) : "00:00"}</span><span>{formatSeconds(duration)}</span></div>
        </> : <div className="motion-empty-state"><span className="motion-empty-state-icon">✦</span><strong>Aucune séquence active</strong><p>Ce projet Motion ne contient encore aucune séquence. Choisissez une animation dans la bibliothèque pour commencer.</p><small>Les données sont enregistrées uniquement dans le projet Studio actif.</small></div> : <MontageView montage={montage} totalDuration={totalDuration} selectedKey={selectedKey} onSelect={selectSequence} onAdd={() => addToMontage()} onMove={moveMontage} onRemove={removeFromMontage} />}
        <div className="motion-editor-note"><span>ⓘ</span><p>Chaque séquence est indépendante : modifiez-la, ajoutez-la au montage, puis exportez le fichier local pour CapCut.</p><button type="button" onClick={() => setMessage("Utilisez Prévisualiser pour lire la scène et Exporter pour créer le fichier local.")}>Aide</button></div>
        {message ? <div className="motion-toast" role="status"><span />{message}</div> : null}
      </main>

      <aside className="motion-inspector" aria-label="Inspecteur de scène">
        {hasActiveSequence ? <>
        <div className="motion-inspector-heading"><div><span className="motion-kicker">INSPECTEUR</span><strong>Élément sélectionné</strong></div><button type="button" aria-label="Réinitialiser les réglages" onClick={() => { applyPalette(0); setFont(FONTS[0]); setStyleVariant(1); setAnimationMode("smooth"); setIntensity(72); setBackgroundMode("gradient"); setTransparent(false); }}>↻</button></div>
        <div className="motion-inspector-context"><span className="motion-inspector-context-index">{String(selectedBeatIndex + 1).padStart(2, "0")}</span><div><strong>{selectedBeat.label}</strong><small>{selectedBeat.detail} · {selectedBeat.start}–{selectedBeat.end} s</small></div><span className="motion-inspector-context-kind">BEAT</span></div>
        <details className="motion-inspector-section motion-inspector-accordion" open><summary className="motion-inspector-title"><strong>Style</strong><span>VARIANTE {styleVariant}/6</span></summary><div className="motion-style-grid">{[1, 2, 3, 4, 5, 6].map((variant) => <button type="button" key={variant} className={styleVariant === variant ? "active" : ""} onClick={() => setStyleVariant(variant)}><span className={`motion-style-sample sample-${variant}`} /><small>Style {variant}</small></button>)}</div></details>
        <details className="motion-inspector-section motion-inspector-accordion"><summary className="motion-inspector-title"><strong>Palette</strong><span>{palette.name}</span></summary><div className="motion-palette-grid">{PALETTES.map((option, index) => <button type="button" key={option.name} aria-label={`Palette ${option.name}`} className={paletteIndex === index ? "active" : ""} onClick={() => applyPalette(index)}>{option.colors.map((color) => <i key={color} style={{ background: color }} />)}</button>)}</div><div className="motion-color-row"><label>Fond<input type="color" value={backgroundColor} onChange={(event) => setBackgroundColor(event.target.value)} /></label><label>Accent<input type="color" value={accentColor} onChange={(event) => setAccentColor(event.target.value)} /></label><label>Secondaire<input type="color" value={secondaryColor} onChange={(event) => setSecondaryColor(event.target.value)} /></label></div></details>
        <details className="motion-inspector-section motion-inspector-accordion"><summary className="motion-inspector-title"><strong>Typographie & fond</strong><span>{font}</span></summary><label className="motion-select-label">Police<select value={font} onChange={(event) => setFont(event.target.value)}>{FONTS.map((option) => <option value={option} key={option}>{option}</option>)}</select></label><label className="motion-select-label">Fond<select value={backgroundMode} onChange={(event) => { const nextMode = event.target.value as BackgroundMode; setBackgroundMode(nextMode); setTransparent(nextMode === "transparent"); }}><option value="gradient">Gradient</option><option value="solid">Couleur pleine</option><option value="transparent">Transparent</option></select></label></details>
        <details className="motion-inspector-section motion-inspector-accordion motion-fields" open><summary className="motion-inspector-title"><strong>Contenu & médias</strong><span>ÉDITABLE</span></summary>{selectedFields.map((field) => <label className="motion-field" key={field.key}><span>{field.label}</span>{field.multiline ? <textarea value={values[field.key] || ""} placeholder={field.placeholder} onChange={(event) => updateValue(field.key, event.target.value)} rows={3} /> : <input value={values[field.key] || ""} placeholder={field.placeholder} onChange={(event) => updateValue(field.key, event.target.value)} />}</label>)}{selectedKey === "house-5s-pro" ? <label className="motion-upload motion-video-upload"><span>▣</span><div><strong>{videoName || "Importer la vidéo réelle"}</strong><small>MP4, WebM · traité localement · 5 s utilisés</small></div><input type="file" accept="video/*" onChange={selectVideo} /></label> : null}{["house-5s-pro", "image-markers", "before-after", "split-image-text", "card-neon", "card-soft"].includes(selectedKey) ? <label className="motion-upload"><span>▧</span><div><strong>{imageUrl ? "Changer l'image" : "Ajouter une image"}</strong><small>PNG, JPG · traité localement</small></div><input type="file" accept="image/*" onChange={selectImage} /></label> : null}<label className="motion-upload motion-audio-upload"><span>♫</span><div><strong>{audioName || "Ajouter une piste audio"}</strong><small>MP3, WAV · optionnel et local</small></div><input type="file" accept="audio/*" onChange={selectAudio} /></label></details>
        <details className="motion-inspector-section motion-inspector-accordion"><summary className="motion-inspector-title"><strong>Timing & mouvement</strong><span>{formatSeconds(duration)}</span></summary><div className="motion-range-heading"><strong>Durée</strong><output>{formatSeconds(duration)}</output></div><input className="motion-range" type="range" min="1" max="8" step="0.1" value={duration} onChange={(event) => setDuration(Number(event.target.value))} /><div className="motion-range-heading"><strong>Intensité</strong><output>{intensity}%</output></div><input className="motion-range" type="range" min="10" max="100" value={intensity} onChange={(event) => setIntensity(Number(event.target.value))} /><label className="motion-select-label">Mouvement<select value={animationMode} onChange={(event) => setAnimationMode(event.target.value as AnimationMode)}><option value="smooth">Fluide</option><option value="spring">Ressort</option><option value="snappy">Percutant</option><option value="glitch">Glitch</option><option value="reveal">Révélation</option></select></label></details>
        <label className="motion-check-row"><input type="checkbox" checked={transparent} onChange={(event) => { const nextTransparent = event.target.checked; setTransparent(nextTransparent); if (nextTransparent) setBackgroundMode("transparent"); else if (backgroundMode === "transparent") setBackgroundMode("gradient"); }} /><span>Exporter avec fond transparent</span></label>
        <button type="button" className="motion-inspector-export" onClick={() => void exportWebM()} disabled={exporting}>{exporting ? "Création du WebM…" : "Exporter cette séquence"}<span>↗</span></button>
        <p className="motion-inspector-foot">Aucun token ni compte. Médias traités localement ; le WebM et la configuration sont créés dans votre navigateur.</p>
        </> : <div className="motion-inspector-empty"><span>⌁</span><strong>Inspecteur vide</strong><p>Sélectionnez une animation dans la bibliothèque pour afficher ses réglages, ses médias et son timing.</p></div>}
      </aside>
    </div>
  </section>;
}

function renderPreview(sequence: Sequence, values: Record<string, string>, items: string[], accent: string, secondary: string, imageUrl: string | null, videoUrl: string | null): ReactNode {
  const key = sequence.key;
  if (key === "house-5s-pro") return videoUrl
    ? <HouseMotionVideoPreview videoUrl={videoUrl} />
    : <HouseMotionPreview values={values} accent={accent} secondary={secondary} imageUrl={imageUrl} />;
  if (["versus", "versus-split"].includes(key)) return <div className="motion-versus"><span className="motion-preview-eyebrow">{values.eyebrow}</span><div className="motion-versus-row"><div><b>{values.left}</b><strong>{values.leftValue}</strong></div><span>VS</span><div><b>{values.right}</b><strong>{values.rightValue}</strong></div></div><p>{values.support}</p></div>;
  if (["bar-chart", "line-chart", "stats-chain"].includes(key)) return <div className="motion-data"><span className="motion-preview-eyebrow">{values.eyebrow}</span><strong>{values.headline}</strong><div className={`motion-chart ${key === "line-chart" ? "line" : ""}`}>{[38, 62, 48, 82, 70, 94].map((height, index) => <i key={index} style={{ height: `${height}%`, background: index % 2 ? secondary : accent }} />)}</div><small>{values.support}</small></div>;
  if (["steps", "steps-timeline", "journey", "agenda", "revealed-list", "checklist"].includes(key)) return <div className="motion-steps"><span className="motion-preview-eyebrow">{values.eyebrow}</span><strong>{values.headline}</strong><div className="motion-step-list">{items.map((item, index) => <div key={`${item}-${index}`}><b>{String(index + 1).padStart(2, "0")}</b><span>{item}</span><i style={{ background: index % 2 ? secondary : accent }} /></div>)}</div></div>;
  if (key.includes("notification")) return <div className="motion-notification"><span className="motion-notification-icon">{key.includes("instagram") ? "◎" : key.includes("tiktok") ? "♪" : key.includes("x") ? "𝕏" : "▶"}</span><div><b>{values.handle}</b><p>{values.support}</p></div><strong>×</strong></div>;
  if (["goal", "retention", "followers"].includes(key)) return <div className="motion-meter"><span className="motion-preview-eyebrow">{values.eyebrow}</span><strong>{values.value}</strong><p>{values.label}</p><div><i style={{ width: `${key === "goal" ? "72" : key === "retention" ? "64" : "86"}%`, background: `linear-gradient(90deg, ${accent}, ${secondary})` }} /></div><small>{values.support}</small></div>;
  if (["image-markers", "before-after", "split-image-text", "card-neon", "card-soft"].includes(key)) return <div className="motion-image-card">{imageUrl ? <LocalImage src={imageUrl} alt="Aperçu" /> : <div className="motion-image-placeholder"><span>▧</span><small>VOTRE IMAGE</small></div>}<div className="motion-image-copy"><span className="motion-preview-eyebrow">{values.eyebrow}</span><strong>{values.headline}</strong><p>{values.support}</p><i style={{ background: accent }} /></div></div>;
  if (["quiz", "audience-question"].includes(key)) return <div className="motion-question"><span className="motion-preview-eyebrow">QUESTION À L&apos;AUDIENCE</span><strong>{values.headline}</strong><div><span>Moi je pense que…</span><b style={{ background: accent }}>→</b></div><small>{values.support}</small></div>;
  if (["countdown", "suspense", "drumroll"].includes(key)) return <div className="motion-countdown"><span className="motion-preview-eyebrow">{values.eyebrow}</span><strong>{values.value || values.headline}</strong><small>{values.label}</small><div className="motion-rings" style={{ borderColor: accent }}><i style={{ borderColor: secondary }} /></div></div>;
  if (["lower-third", "subscribe", "subscribe-reminder"].includes(key)) return <div className="motion-lower-third"><span className="motion-avatar" style={{ background: accent }}>K</span><div><strong>{values.handle}</strong><small>{values.support}</small></div><b style={{ color: accent }}>{values.cta}</b></div>;
  if (key === "testimonial") return <div className="motion-testimonial"><div className="motion-stars" style={{ color: accent }}>★★★★★</div><strong>{values.headline}</strong><p>“{values.support}”</p><small>{values.author}</small></div>;
  return <div className="motion-default-art"><span className="motion-preview-eyebrow">{values.eyebrow}</span><strong>{values.headline}</strong><p>{values.support}</p>{key === "logo-sting" ? <div className="motion-logo-mark" style={{ borderColor: accent, color: accent }}>✦</div> : key === "wipe" || key === "circle-wipe" || key === "vertical-blinds" ? <div className="motion-transition-shape" style={{ background: `linear-gradient(135deg, ${accent}, ${secondary})` }} /> : <div className="motion-default-underline" style={{ background: `linear-gradient(90deg, ${accent}, ${secondary})` }} />}</div>;
}

function HouseMotionPreview({ values, accent, secondary, imageUrl }: { values: Record<string, string>; accent: string; secondary: string; imageUrl: string | null }) {
  const headlineParts = (values.headline || "UNE MAISON / QUI BOUGE.").split("/").map((part) => part.trim()).filter(Boolean);
  const headlineTop = headlineParts[0] || "UNE MAISON";
  const headlineBottom = headlineParts[1] || "QUI BOUGE.";
  return <div className="motion-house-scene" style={{ "--house-accent": accent, "--house-secondary": secondary } as CSSProperties}>
    {imageUrl ? <LocalImage className="motion-house-reference-image" src={imageUrl} alt="Image de référence de la maison" /> : null}
    <div className="motion-house-vignette" />
    <div className="motion-house-grid" />
    <div className="motion-house-sun" />
    <div className="motion-house-route"><span /><i /><b>TRAJECTOIRE</b></div>
    <div className="motion-house-object motion-house-object-home"><span>⌂</span><small>MAISON</small></div>
    <div className="motion-house-object motion-house-object-person"><span>{values.character || "👩"}</span><small>VISITE</small></div>
    <div className="motion-house-copy">
      <span className="motion-house-eyebrow">{values.eyebrow}</span>
      <strong><span>{headlineTop}</span><em>{headlineBottom}</em></strong>
      <p>{values.support}</p>
    </div>
    <div className="motion-house-badge"><span>{values.label}</span><b>00:05</b></div>
    <div className="motion-house-bottom"><span>TRACK / MOTION</span><i /><small>30 FPS · 9:16</small></div>
  </div>;
}

function HouseMotionVideoPreview({ videoUrl }: { videoUrl: string }) {
  return <div className="motion-house-video-preview">
    <video src={videoUrl} autoPlay loop muted playsInline aria-label="Vidéo réelle des deux maisons et de la femme" />
    <div className="motion-house-video-scrim motion-house-video-scrim-top" />
    <div className="motion-house-video-scrim motion-house-video-scrim-bottom" />
    <p className="motion-house-video-question motion-house-video-question-top">Laquelle choisiriez-vous<br />pour vivre&nbsp;?</p>
    <p className="motion-house-video-question motion-house-video-question-bottom">Combien pensez-vous que<br />ces constructions valent&nbsp;?</p>
  </div>;
}

function drawExportFrame(context: CanvasRenderingContext2D, width: number, height: number, progress: number, sequence: Sequence, values: Record<string, string>, palette: Palette, accent: string, secondary: string, font: string, backgroundMode: BackgroundMode, backgroundColor: string, animationMode: AnimationMode, intensity: number, transparent: boolean) {
  context.clearRect(0, 0, width, height);
  if (backgroundMode !== "transparent" && !transparent) {
    context.fillStyle = backgroundColor;
    context.fillRect(0, 0, width, height);
    const glow = context.createRadialGradient(width * .72, height * .32, 0, width * .72, height * .32, width * .55);
    glow.addColorStop(0, `${secondary}66`);
    glow.addColorStop(1, `${palette.background}00`);
    context.fillStyle = glow;
    context.fillRect(0, 0, width, height);
  }
  if (sequence.key === "house-5s-pro") {
    drawHouseExportFrame(context, width, height, progress, values, accent, secondary, font, intensity);
    return;
  }
  const eased = animationMode === "snappy" ? Math.min(1, progress * 1.7) : animationMode === "spring" ? Math.min(1, progress * 1.2) : progress;
  const scale = .86 + eased * .14;
  context.save();
  context.translate(width / 2, height / 2);
  context.scale(scale, scale);
  context.globalAlpha = Math.min(1, .35 + progress * 1.2);
  context.textAlign = "center";
  context.fillStyle = accent;
  context.font = `800 ${Math.max(14, width * .018)}px ${font}`;
  context.fillText(values.eyebrow || sequence.family.toUpperCase(), 0, -height * .18);
  context.fillStyle = "#f8fafc";
  context.font = `800 ${Math.max(34, width * .085)}px ${font}`;
  const headline = values.headline || sequence.title;
  context.fillText(headline.slice(0, 24), 0, height * .03);
  context.fillStyle = "#b6bbc9";
  context.font = `500 ${Math.max(13, width * .022)}px ${font}`;
  context.fillText((values.support || sequence.description).slice(0, 48), 0, height * .14);
  context.restore();
  context.globalAlpha = .72;
  context.strokeStyle = secondary;
  context.lineWidth = Math.max(2, width * .004);
  context.beginPath();
  context.arc(width * .5, height * .5, Math.min(width, height) * (.26 + intensity / 1000), -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * progress);
  context.stroke();
  context.globalAlpha = 1;
}

function drawHouseVideoFrame(context: CanvasRenderingContext2D, width: number, height: number, progress: number, video: HTMLVideoElement, accent: string, secondary: string, font: string) {
  context.clearRect(0, 0, width, height);
  if (video.readyState >= 2 && video.videoWidth && video.videoHeight) {
    const scale = Math.max(width / video.videoWidth, height / video.videoHeight);
    const sourceWidth = width / scale;
    const sourceHeight = height / scale;
    const sourceX = (video.videoWidth - sourceWidth) / 2;
    const sourceY = (video.videoHeight - sourceHeight) / 2;
    context.drawImage(video, sourceX, sourceY, sourceWidth, sourceHeight, 0, 0, width, height);
  } else {
    context.fillStyle = "#0b1727";
    context.fillRect(0, 0, width, height);
  }

  const topScrim = context.createLinearGradient(0, 0, 0, height * .24);
  topScrim.addColorStop(0, "rgba(5, 16, 32, 1)");
  topScrim.addColorStop(.72, "rgba(5, 16, 32, .98)");
  topScrim.addColorStop(1, "rgba(5, 16, 32, .86)");
  context.fillStyle = topScrim;
  context.fillRect(0, 0, width, height * .24);

  const bottomScrim = context.createLinearGradient(0, height * .75, 0, height);
  bottomScrim.addColorStop(0, "rgba(5, 16, 32, .86)");
  bottomScrim.addColorStop(.28, "rgba(5, 16, 32, .98)");
  bottomScrim.addColorStop(1, "rgba(5, 16, 32, 1)");
  context.fillStyle = bottomScrim;
  context.fillRect(0, height * .75, width, height * .25);

  const easeOut = (value: number) => 1 - Math.pow(1 - Math.min(1, Math.max(0, value)), 3);
  const topIn = easeOut((progress - .04) / .16);
  const topOut = 1 - easeOut((progress - .48) / .1);
  const topAlpha = Math.min(topIn, topOut);
  const bottomAlpha = easeOut((progress - .52) / .16);
  const drawQuestion = (lines: string[], y: number, alpha: number, offsetY: number, size: number) => {
    if (alpha <= 0) return;
    context.save();
    context.globalAlpha = Math.min(1, alpha);
    context.textAlign = "center";
    context.textBaseline = "middle";
    context.fillStyle = "#ffffff";
    context.shadowColor = "rgba(0, 0, 0, .3)";
    context.shadowBlur = Math.max(3, width * .008);
    context.font = `850 ${size}px ${font}`;
    lines.forEach((line, index) => context.fillText(line, width / 2, y + offsetY + index * size * 1.08));
    context.restore();
  };
  drawQuestion(["Laquelle choisiriez-vous", "pour vivre ?"], height * .075, topAlpha, (1 - topIn) * -height * .025, Math.max(20, width * .044));
  drawQuestion(["Combien pensez-vous que", "ces constructions valent ?"], height * .87, bottomAlpha, (1 - bottomAlpha) * height * .03, Math.max(18, width * .037));

  context.save();
  context.globalAlpha = .82;
  context.fillStyle = accent;
  context.fillRect(width * .08, height * .205, width * .18 * topAlpha, Math.max(3, width * .006));
  context.fillStyle = secondary;
  context.fillRect(width * .08, height * .79, width * .18 * bottomAlpha, Math.max(3, width * .006));
  context.restore();
}

function drawHouseExportFrame(context: CanvasRenderingContext2D, width: number, height: number, progress: number, values: Record<string, string>, accent: string, secondary: string, font: string, intensity: number) {
  const ease = progress < .5 ? 2 * progress * progress : 1 - Math.pow(-2 * progress + 2, 2) / 2;
  const homeX = width * (.17 + ease * .38);
  const personX = width * (.82 - ease * .29);
  const baseline = height * .42;
  context.save();
  context.globalAlpha = .2;
  context.strokeStyle = secondary;
  context.lineWidth = Math.max(2, width * .003);
  context.setLineDash([width * .012, width * .01]);
  context.beginPath();
  context.moveTo(width * .11, baseline + height * .07);
  context.lineTo(width * .86, baseline + height * .07);
  context.stroke();
  context.setLineDash([]);

  context.globalAlpha = Math.min(1, .25 + progress * 1.2);
  context.strokeStyle = accent;
  context.lineWidth = Math.max(2, width * .006);
  context.beginPath();
  context.arc(homeX, baseline, width * .105, 0, Math.PI * 2);
  context.stroke();
  context.fillStyle = "#f8fafc";
  context.font = `800 ${Math.max(42, width * .14)}px ${font}`;
  context.textAlign = "center";
  context.fillText("⌂", homeX, baseline + height * .045);
  context.font = `800 ${Math.max(12, width * .018)}px ${font}`;
  context.fillStyle = accent;
  context.fillText("MAISON", homeX, baseline + height * .14);

  context.font = `800 ${Math.max(28, width * .085)}px "Segoe UI Emoji", ${font}`;
  context.fillStyle = secondary;
  context.fillText(values.character || "👩", personX, baseline + height * .06);
  context.font = `800 ${Math.max(11, width * .017)}px ${font}`;
  context.fillStyle = secondary;
  context.fillText("VISITE", personX, baseline + height * .14);

  const textProgress = Math.min(1, Math.max(0, (progress - .34) / .25));
  context.globalAlpha = textProgress;
  context.textAlign = "left";
  context.fillStyle = "#f8fafc";
  context.font = `850 ${Math.max(28, width * .075)}px ${font}`;
  const headlineParts = (values.headline || "UNE MAISON / QUI BOUGE.").split("/").map((part) => part.trim()).filter(Boolean);
  context.fillText((headlineParts[0] || "UNE MAISON").slice(0, 22), width * .1, height * .62 + (1 - textProgress) * height * .04);
  context.fillStyle = secondary;
  context.fillText((headlineParts[1] || "QUI BOUGE.").slice(0, 22), width * .1, height * .7 + (1 - textProgress) * height * .04);
  context.font = `500 ${Math.max(13, width * .022)}px ${font}`;
  context.fillStyle = "#cbd1df";
  context.fillText((values.support || "De l'idée à la visite").slice(0, 42), width * .1, height * .77);
  context.globalAlpha = Math.min(1, .35 + progress);
  context.font = `800 ${Math.max(12, width * .018)}px ${font}`;
  context.fillStyle = accent;
  context.fillText((values.eyebrow || "PROJET MAISON").slice(0, 26), width * .1, height * .16);
  context.globalAlpha = .75;
  context.strokeStyle = secondary;
  context.lineWidth = Math.max(2, width * .004);
  context.beginPath();
  context.arc(width * .1, height * .86, Math.min(width, height) * (.025 + intensity / 3500), -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * progress);
  context.stroke();
  context.restore();
}

function HouseMotionTimeline({ selectedBeatIndex, onSelect }: { selectedBeatIndex: number; onSelect: (index: number) => void }) {
  return <section className="motion-pro-timeline" aria-label="Découpage de la scène Maison 5 secondes">
    <div className="motion-pro-section-heading"><div><span className="motion-kicker">DÉCOUPAGE · 5 SECONDES</span><strong>Une vraie micro-séquence</strong></div><span className="motion-pro-spec">9:16 · 30 FPS · 5.0 S</span></div>
    <div className="motion-pro-beat-bar">{HOUSE_BEATS.map((beat, index) => <button type="button" aria-pressed={selectedBeatIndex === index} className={`motion-pro-beat motion-pro-beat-${beat.tone} ${selectedBeatIndex === index ? "selected" : ""}`} key={beat.label} style={{ width: beat.width }} onClick={() => onSelect(index)}><strong>{beat.label}</strong><small>{beat.start}–{beat.end}</small></button>)}</div>
    <div className="motion-pro-beat-list">{HOUSE_BEATS.map((beat, index) => <button type="button" aria-pressed={selectedBeatIndex === index} className={selectedBeatIndex === index ? "selected" : ""} key={beat.label} onClick={() => onSelect(index)}><span>{String(index + 1).padStart(2, "0")}</span><div><strong>{beat.label}</strong><small>{beat.detail}</small></div><b>{beat.start} — {beat.end} s</b></button>)}</div>
  </section>;
}

function HouseMotionPrompt({ prompt, onCopy, onDownload }: { prompt: string; onCopy: () => void; onDownload: () => void }) {
  return <section className="motion-pro-prompt" aria-label="Prompt vidéo Maison 5 secondes">
    <div className="motion-pro-section-heading"><div><span className="motion-kicker">PROMPT · PRÊT À REPRENDRE</span><strong>Continuité de scène</strong></div><span className="motion-pro-prompt-status"><i /> ORIGINAL · LOCAL</span></div>
    <p>{prompt}</p>
    <div className="motion-pro-prompt-actions"><button type="button" onClick={onCopy}>Copier le prompt</button><button type="button" onClick={onDownload}>Télécharger .txt</button></div>
  </section>;
}

function MontageView({ montage, totalDuration, selectedKey, onSelect, onAdd, onMove, onRemove }: { montage: string[]; totalDuration: number; selectedKey: string; onSelect: (key: string) => void; onAdd: () => void; onMove: (index: number, direction: -1 | 1) => void; onRemove: (index: number) => void }) {
  return <div className="motion-montage-view"><div className="motion-montage-heading"><div><span className="motion-kicker">TIMELINE · MONTAGE</span><h2>Enchaîner les séquences</h2><p>Ordonnez les scènes et exportez un seul fichier continu.</p></div><div className="motion-montage-total"><strong>{formatSeconds(totalDuration)}</strong><small>durée totale</small></div></div><div className="motion-montage-track"><div className="motion-montage-ruler"><span>00:00</span><span>{formatSeconds(totalDuration / 2)}</span><span>{formatSeconds(totalDuration)}</span></div>{montage.map((key, index) => { const sequence = SEQUENCE_MAP.get(key) || SEQUENCES[0]; return <article className={`motion-montage-card ${selectedKey === key ? "active" : ""}`} key={`${key}-${index}`}><button type="button" className="motion-montage-card-main" onClick={() => onSelect(key)}><span className="motion-montage-index">{String(index + 1).padStart(2, "0")}</span><div><strong>{sequence.title}</strong><small>{sequence.family} · {formatSeconds(sequence.duration)}</small></div><i style={{ background: PALETTES[index % PALETTES.length].colors[index % 4] }} /></button><div className="motion-montage-actions"><button type="button" onClick={() => onMove(index, -1)} disabled={index === 0} aria-label="Monter la séquence">↑</button><button type="button" onClick={() => onMove(index, 1)} disabled={index === montage.length - 1} aria-label="Descendre la séquence">↓</button><button type="button" onClick={() => onRemove(index)} disabled={montage.length <= 1} aria-label="Supprimer la séquence">×</button></div></article>; })}<button type="button" className="motion-add-card" onClick={onAdd}>+ Ajouter une séquence</button></div><div className="motion-montage-footer"><span><i />{montage.length} scènes prêtes</span><small>Les réglages de chaque scène restent modifiables depuis l&apos;éditeur.</small></div></div>;
}
