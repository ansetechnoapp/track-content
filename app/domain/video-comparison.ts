export type ComparisonLayout = "split" | "source-a-full" | "source-b-full";
export type ComparisonUsageStatus = "à étudier" | "étudiée" | "utilisée" | "publiée";
export type ComparisonRightsStatus = "inconnu" | "à demander" | "autorisé" | "original";
export type ComparisonConfidence = "inconnue" | "faible" | "moyenne" | "élevée";

export type ComparisonSource = {
  sourceId: string;
  label: string;
  placement: "top" | "bottom";
  platform: "TikTok" | "Autre";
  canonicalUrl: string;
  videoId: string;
  creator: string;
  title: string;
  localPath: string;
  fileName: string;
  durationSeconds: number | null;
  width: number | null;
  height: number | null;
  sha256: string;
  usageStatus: ComparisonUsageStatus;
  rightsStatus: ComparisonRightsStatus;
  notes: string;
};

export type ComparisonPrice = {
  min: number | null;
  max: number | null;
  currency: string;
  region: string;
  confidence: ComparisonConfidence;
  assumptions: string;
  includes: string;
  excludes: string;
};

export type ComparisonSegment = {
  id: string;
  startSeconds: number;
  endSeconds: number;
  layout: ComparisonLayout;
  caption: string;
  sourceAStartSeconds: number;
  sourceBStartSeconds: number;
  note: string;
};

export type VideoComparisonProject = {
  enabled: boolean;
  targetDurationSeconds: number;
  width: number;
  height: number;
  frameRate: number;
  sourceA: ComparisonSource;
  sourceB: ComparisonSource;
  priceA: ComparisonPrice;
  priceB: ComparisonPrice;
  hook: string;
  reveal: string;
  cta: string;
  voiceOverNote: string;
  musicNote: string;
  timeline: ComparisonSegment[];
  planStatus: "brouillon" | "prêt pour CapCut" | "monté dans CapCut";
  updatedAt: string;
};

const SOURCE_A_PATH =
  "C:\\Users\\kevin\\Allproject\\track_content\\media\\Download_tiktok\\Watch this incredible transformation as an abandoned concrete structure in the middle of the woods is turned into a cozy, fully-functional off-grid shelter! From framing and insulating the walls to building out a beauti.mp4";
const SOURCE_B_PATH =
  "C:\\Users\\kevin\\Allproject\\track_content\\media\\Download_tiktok\\I built Cozy House inside Square Shaped Pipe.mp4";

export function canonicalizeTikTokUrl(value: string): { url: string; videoId: string } {
  const input = value.trim();
  const match = input.match(/tiktok\.com\/@([^/]+)\/video\/(\d+)/i);
  if (!match) return { url: input, videoId: "" };
  return { url: `https://www.tiktok.com/@${match[1]}/video/${match[2]}`, videoId: match[2] };
}

export function sourceKey(source: Pick<ComparisonSource, "canonicalUrl" | "videoId" | "sha256" | "localPath">): string {
  const canonical = canonicalizeTikTokUrl(source.canonicalUrl).url;
  return (canonical || source.videoId || source.sha256 || source.localPath).trim().toLocaleLowerCase();
}

export function defaultComparisonSourceA(): ComparisonSource {
  return {
    sourceId: "comparison-source-a",
    label: "Maison A · structure béton en forêt",
    placement: "top",
    platform: "TikTok",
    canonicalUrl: "https://www.tiktok.com/@joeconstructlog/video/7661333130875342102",
    videoId: "7661333130875342102",
    creator: "Joe-ConstructLog",
    title: "Transformation d’une structure béton abandonnée en abri autonome",
    localPath: SOURCE_A_PATH,
    fileName: SOURCE_A_PATH.split("\\").at(-1) || "source-a.mp4",
    durationSeconds: 54.4,
    width: 576,
    height: 1024,
    sha256: "",
    usageStatus: "à étudier",
    rightsStatus: "inconnu",
    notes: "Source de référence TikTok. Vérifier les droits avant publication.",
  };
}

export function defaultComparisonSourceB(): ComparisonSource {
  return {
    sourceId: "comparison-source-b",
    label: "Maison B · maison dans un tube carré",
    placement: "bottom",
    platform: "TikTok",
    canonicalUrl: "https://www.tiktok.com/@scapemagicc/video/7669927547811024141",
    videoId: "7669927547811024141",
    creator: "Aiworkflows2 · @scapemagicc",
    title: "I built Cozy House inside Square Shaped Pipe",
    localPath: SOURCE_B_PATH,
    fileName: SOURCE_B_PATH.split("\\").at(-1) || "source-b.mp4",
    durationSeconds: 74.67,
    width: 720,
    height: 1280,
    sha256: "",
    usageStatus: "à étudier",
    rightsStatus: "inconnu",
    notes: "Source de référence TikTok. Vérifier les droits avant publication.",
  };
}

export function defaultComparisonPrice(): ComparisonPrice {
  return {
    min: null,
    max: null,
    currency: "EUR",
    region: "À préciser",
    confidence: "inconnue",
    assumptions: "Décrire les matériaux, la main-d’œuvre, le transport et la région avant de chiffrer.",
    includes: "",
    excludes: "",
  };
}

export function defaultComparisonTimeline(): ComparisonSegment[] {
  return [
    { id: "comparison-segment-01", startSeconds: 0, endSeconds: 5, layout: "split", caption: "Accroche · choisir avant la révélation", sourceAStartSeconds: 0, sourceBStartSeconds: 0, note: "Les deux constructions sont visibles sans associer de prix." },
    { id: "comparison-segment-02", startSeconds: 5, endSeconds: 18, layout: "split", caption: "Comparer les gestes et les contraintes", sourceAStartSeconds: 8, sourceBStartSeconds: 8, note: "Rythme lisible, sans audio original." },
    { id: "comparison-segment-03", startSeconds: 18, endSeconds: 25, layout: "source-a-full", caption: "Plan fort maison A", sourceAStartSeconds: 36, sourceBStartSeconds: 0, note: "Plan plein écran bref pour montrer le détail." },
    { id: "comparison-segment-04", startSeconds: 25, endSeconds: 32, layout: "source-b-full", caption: "Plan fort maison B", sourceAStartSeconds: 0, sourceBStartSeconds: 51, note: "Plan plein écran bref pour montrer le détail." },
    { id: "comparison-segment-05", startSeconds: 32, endSeconds: 40, layout: "split", caption: "Révélation des estimations", sourceAStartSeconds: 47, sourceBStartSeconds: 66, note: "Afficher les hypothèses avec le prix, puis demander si le choix change." },
  ];
}

export function defaultVideoComparisonProject(): VideoComparisonProject {
  return {
    enabled: true,
    targetDurationSeconds: 40,
    width: 1080,
    height: 1920,
    frameRate: 30,
    sourceA: defaultComparisonSourceA(),
    sourceB: defaultComparisonSourceB(),
    priceA: defaultComparisonPrice(),
    priceB: defaultComparisonPrice(),
    hook: "Vous avez 5 secondes pour choisir la construction qui vous plaît le plus… sans connaître son prix. A ou B ?",
    reveal: "La maison A est estimée entre [prix A min] et [prix A max], la maison B entre [prix B min] et [prix B max]. Ton choix change-t-il ?",
    cta: "Écris A ou B en commentaire avant la révélation, puis dis-nous si le prix a changé ton choix.",
    voiceOverNote: "Voix off personnelle uniquement. Les vidéos sources restent muettes pour éviter de superposer deux pistes et de reprendre un audio protégé.",
    musicNote: "Ajouter dans CapCut une musique de la bibliothèque TikTok ou une piste dont la licence autorise la publication.",
    timeline: defaultComparisonTimeline(),
    planStatus: "brouillon",
    updatedAt: new Date().toISOString(),
  };
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return Boolean(value) && typeof value === "object" && !Array.isArray(value);
}

function stringValue(value: unknown, fallback: string): string {
  return typeof value === "string" ? value : fallback;
}

function nullableNumber(value: unknown, fallback: number | null): number | null {
  return typeof value === "number" && Number.isFinite(value) ? value : fallback;
}

function source(value: unknown, fallback: ComparisonSource): ComparisonSource {
  if (!isRecord(value)) return fallback;
  const canonical = canonicalizeTikTokUrl(stringValue(value.canonicalUrl, fallback.canonicalUrl));
  const placement = value.placement === "bottom" ? "bottom" : "top";
  const usageStatus: ComparisonUsageStatus = ["à étudier", "étudiée", "utilisée", "publiée"].includes(String(value.usageStatus)) ? value.usageStatus as ComparisonUsageStatus : fallback.usageStatus;
  const rightsStatus: ComparisonRightsStatus = ["inconnu", "à demander", "autorisé", "original"].includes(String(value.rightsStatus)) ? value.rightsStatus as ComparisonRightsStatus : fallback.rightsStatus;
  return {
    ...fallback,
    sourceId: stringValue(value.sourceId, fallback.sourceId),
    label: stringValue(value.label, fallback.label),
    placement,
    platform: value.platform === "Autre" ? "Autre" : "TikTok",
    canonicalUrl: canonical.url,
    videoId: stringValue(value.videoId, canonical.videoId || fallback.videoId),
    creator: stringValue(value.creator, fallback.creator),
    title: stringValue(value.title, fallback.title),
    localPath: stringValue(value.localPath, fallback.localPath),
    fileName: stringValue(value.fileName, fallback.fileName),
    durationSeconds: nullableNumber(value.durationSeconds, fallback.durationSeconds),
    width: nullableNumber(value.width, fallback.width),
    height: nullableNumber(value.height, fallback.height),
    sha256: stringValue(value.sha256, fallback.sha256),
    usageStatus,
    rightsStatus,
    notes: stringValue(value.notes, fallback.notes),
  };
}

function price(value: unknown, fallback: ComparisonPrice): ComparisonPrice {
  if (!isRecord(value)) return fallback;
  const confidence: ComparisonConfidence = ["inconnue", "faible", "moyenne", "élevée"].includes(String(value.confidence)) ? value.confidence as ComparisonConfidence : fallback.confidence;
  return {
    ...fallback,
    min: nullableNumber(value.min, fallback.min),
    max: nullableNumber(value.max, fallback.max),
    currency: stringValue(value.currency, fallback.currency),
    region: stringValue(value.region, fallback.region),
    confidence,
    assumptions: stringValue(value.assumptions, fallback.assumptions),
    includes: stringValue(value.includes, fallback.includes),
    excludes: stringValue(value.excludes, fallback.excludes),
  };
}

export function parseVideoComparisonProject(value: unknown): VideoComparisonProject | null {
  if (!isRecord(value)) return null;
  const defaults = defaultVideoComparisonProject();
  const layoutValues: ComparisonLayout[] = ["split", "source-a-full", "source-b-full"];
  const timeline = Array.isArray(value.timeline)
    ? value.timeline.filter(isRecord).map((item, index) => ({
      id: stringValue(item.id, `comparison-segment-${String(index + 1).padStart(2, "0")}`),
      startSeconds: Math.max(0, nullableNumber(item.startSeconds, index ? index * 5 : 0) || 0),
      endSeconds: Math.max(0, nullableNumber(item.endSeconds, index ? index * 5 + 5 : 5) || 5),
      layout: layoutValues.includes(item.layout as ComparisonLayout) ? item.layout as ComparisonLayout : "split",
      caption: stringValue(item.caption, "Plan de comparaison"),
      sourceAStartSeconds: Math.max(0, nullableNumber(item.sourceAStartSeconds, 0) || 0),
      sourceBStartSeconds: Math.max(0, nullableNumber(item.sourceBStartSeconds, 0) || 0),
      note: stringValue(item.note, ""),
    }))
    : defaults.timeline;
  const planStatus = value.planStatus === "prêt pour CapCut" || value.planStatus === "monté dans CapCut" ? value.planStatus : "brouillon";
  return {
    ...defaults,
    enabled: typeof value.enabled === "boolean" ? value.enabled : defaults.enabled,
    targetDurationSeconds: Math.max(5, nullableNumber(value.targetDurationSeconds, defaults.targetDurationSeconds) || defaults.targetDurationSeconds),
    width: Math.max(1, nullableNumber(value.width, defaults.width) || defaults.width),
    height: Math.max(1, nullableNumber(value.height, defaults.height) || defaults.height),
    frameRate: Math.max(1, nullableNumber(value.frameRate, defaults.frameRate) || defaults.frameRate),
    sourceA: source(value.sourceA, defaults.sourceA),
    sourceB: source(value.sourceB, defaults.sourceB),
    priceA: price(value.priceA, defaults.priceA),
    priceB: price(value.priceB, defaults.priceB),
    hook: stringValue(value.hook, defaults.hook),
    reveal: stringValue(value.reveal, defaults.reveal),
    cta: stringValue(value.cta, defaults.cta),
    voiceOverNote: stringValue(value.voiceOverNote, defaults.voiceOverNote),
    musicNote: stringValue(value.musicNote, defaults.musicNote),
    timeline,
    planStatus,
    updatedAt: stringValue(value.updatedAt, defaults.updatedAt),
  };
}

export function comparisonToCapCutMarkdown(comparison: VideoComparisonProject, projectTitle: string): string {
  const money = (price: ComparisonPrice) => price.min === null && price.max === null
    ? "À compléter"
    : `${price.min ?? "?"}–${price.max ?? "?"} ${price.currency}`;
  return `# Plan CapCut · ${projectTitle}\n\n## Projet\n- Format : ${comparison.width}×${comparison.height} · ${comparison.frameRate} fps\n- Durée cible : ${comparison.targetDurationSeconds} s\n- Édition finale : manuelle dans CapCut\n\n## Sources tracées\n- A · ${comparison.sourceA.label}\n  - URL : ${comparison.sourceA.canonicalUrl}\n  - Fichier : ${comparison.sourceA.fileName}\n  - Chemin indiqué : ${comparison.sourceA.localPath}\n  - Statut d’utilisation : ${comparison.sourceA.usageStatus}\n  - Droits : ${comparison.sourceA.rightsStatus}\n- B · ${comparison.sourceB.label}\n  - URL : ${comparison.sourceB.canonicalUrl}\n  - Fichier : ${comparison.sourceB.fileName}\n  - Chemin indiqué : ${comparison.sourceB.localPath}\n  - Statut d’utilisation : ${comparison.sourceB.usageStatus}\n  - Droits : ${comparison.sourceB.rightsStatus}\n\n## Estimations à afficher\n- Maison A : ${money(comparison.priceA)} · ${comparison.priceA.region} · confiance ${comparison.priceA.confidence}\n  - Hypothèses : ${comparison.priceA.assumptions}\n- Maison B : ${money(comparison.priceB)} · ${comparison.priceB.region} · confiance ${comparison.priceB.confidence}\n  - Hypothèses : ${comparison.priceB.assumptions}\n\n## Texte\n### Accroche (0–5 s)\n${comparison.hook}\n\n### Révélation\n${comparison.reveal}\n\n### Appel à l’action\n${comparison.cta}\n\n## Timeline CapCut\n${comparison.timeline.map((segment) => `- ${segment.startSeconds}–${segment.endSeconds} s · ${segment.layout} · ${segment.caption}\n  - Source A : ${segment.sourceAStartSeconds} s · Source B : ${segment.sourceBStartSeconds} s\n  - Note : ${segment.note}`).join("\n")}\n\n## Checklist manuelle\n1. Créer un projet CapCut 1080×1920, 30 fps.\n2. Importer les deux MP4 et placer A en haut, B en bas pour les segments split.\n3. Utiliser un recadrage centré avec fond flou pour garder les vidéos verticales lisibles dans chaque demi-écran.\n4. Passer brièvement en plein écran selon la timeline.\n5. Couper l’audio original des deux sources.\n6. Ajouter la voix off et une musique autorisée, puis relire les sous-titres.\n7. Exporter et contrôler le fichier final avant publication.\n\n${comparison.voiceOverNote}\n${comparison.musicNote}\n`;
}
