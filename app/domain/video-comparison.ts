export type ComparisonLayout = "text-only" | "split" | "source-a-full" | "source-b-full" | "source-a-overlay-on-b-full";
export type ComparisonUsageStatus = "à étudier" | "étudiée" | "utilisée" | "publiée";
export type ComparisonConfidence = "inconnue" | "faible" | "moyenne" | "élevée";
export type ComparisonTemplateId = "alternating-3s-v1" | "fullscreen-then-split-3s-v1" | "reverse-alternating-3s-v1" | "fullscreen-duel-3s-v1" | "custom";

export type ComparisonTemplate = {
  id: ComparisonTemplateId;
  label: string;
  description: string;
  sequence: readonly ComparisonLayout[];
  sequenceLabel: string;
};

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

export type ComparisonAudio = {
  enabled: boolean;
  label: string;
  localPath: string;
  fileName: string;
  durationSeconds: number | null;
  startSeconds: number;
  volume: number;
  fadeInSeconds: number;
  fadeOutSeconds: number;
  notes: string;
};

export type ComparisonIntroMotion = {
  enabled: boolean;
  label: string;
  localPath: string;
  fileName: string;
  durationSeconds: number | null;
  width: number | null;
  height: number | null;
  notes: string;
};

export type ComparisonCapcutSettings = {
  width: number;
  height: number;
  frameRate: number;
  splitLayout: "a-top-b-bottom";
  sourceAudioMuted: boolean;
  addTextOverlays: boolean;
  openAfterCreate: boolean;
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

export type ComparisonTimelineMode = "full-sources-aligned-v1";

export const COMPARISON_TIMELINE_PROFILE = "alternating-3s-v1" as const;
export const DEFAULT_COMPARISON_TEMPLATE_ID = "fullscreen-then-split-3s-v1" as const;

const COMPARISON_INTRO_DURATION_SECONDS = 5;
const COMPARISON_VIDEO_BLOCK_DURATION_SECONDS = 3;
const COMPARISON_VIDEO_BLOCK_COUNT = 16;
const COMPARISON_OUTRO_DURATION_SECONDS = 8;
const SECONDS_EPSILON = 0.000001;

export const comparisonTemplates: readonly ComparisonTemplate[] = [
  {
    id: COMPARISON_TIMELINE_PROFILE,
    label: "Alternance classique · 3 s",
    description: "Le modèle actuel, équilibré entre comparaison et plans plein écran.",
    sequence: ["split", "source-a-full", "split", "source-b-full"],
    sequenceLabel: "Vue partagée → A plein écran → vue partagée → B plein écran",
  },
  {
    id: "fullscreen-then-split-3s-v1",
    label: "Plein écran puis comparaison",
    description: "Présente A et B séparément avant de les réunir dans la vue partagée.",
    sequence: ["source-a-full", "source-b-full", "split"],
    sequenceLabel: "A plein écran → B plein écran → vue partagée",
  },
  {
    id: "reverse-alternating-3s-v1",
    label: "Alternance inversée · 3 s",
    description: "Commence par la vue partagée et donne la priorité à B au deuxième plan.",
    sequence: ["split", "source-b-full", "split", "source-a-full"],
    sequenceLabel: "Vue partagée → B plein écran → vue partagée → A plein écran",
  },
  {
    id: "fullscreen-duel-3s-v1",
    label: "Duel plein écran · 3 s",
    description: "Enchaîne les deux vidéos en plein écran pour un rythme plus direct.",
    sequence: ["source-a-full", "source-b-full"],
    sequenceLabel: "A plein écran → B plein écran",
  },
];

const comparisonTemplateById = new Map<ComparisonTemplateId, ComparisonTemplate>(comparisonTemplates.map((template) => [template.id, template]));

export function comparisonTemplate(templateId: ComparisonTemplateId | undefined): ComparisonTemplate | null {
  if (!templateId || templateId === "custom") return null;
  return comparisonTemplateById.get(templateId) || comparisonTemplateById.get(DEFAULT_COMPARISON_TEMPLATE_ID) || null;
}

export function comparisonTemplateLabel(templateId: ComparisonTemplateId | undefined): string {
  if (templateId === "custom") return "Plan manuel personnalisé";
  return comparisonTemplate(templateId)?.label || comparisonTemplate(DEFAULT_COMPARISON_TEMPLATE_ID)?.label || "Plein écran puis comparaison";
}

export function comparisonTemplateSequenceLabel(templateId: ComparisonTemplateId | undefined): string {
  if (templateId === "custom") return "Séquence manuelle conservée dans la timeline";
  return comparisonTemplate(templateId)?.sequenceLabel || comparisonTemplate(DEFAULT_COMPARISON_TEMPLATE_ID)?.sequenceLabel || "A plein écran → B plein écran → vue partagée";
}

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
  audio: ComparisonAudio;
  introMotion: ComparisonIntroMotion;
  capcutSettings: ComparisonCapcutSettings;
  hook: string;
  reveal: string;
  cta: string;
  voiceOverNote: string;
  musicNote: string;
  timeline: ComparisonSegment[];
  comparisonTemplateId?: ComparisonTemplateId;
  timelineMode?: ComparisonTimelineMode;
  planStatus: "brouillon" | "prêt pour CapCut" | "monté dans CapCut";
  capcutProjectPath?: string;
  capcutDraftId?: string;
  capcutCreatedAt?: string;
  capcutTimelineProfile?: typeof COMPARISON_TIMELINE_PROFILE;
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
    notes: "Source de référence TikTok.",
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
    notes: "Source de référence TikTok.",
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

export function defaultComparisonAudio(): ComparisonAudio {
  return {
    enabled: false,
    label: "Musique ou voix off",
    localPath: "",
    fileName: "",
    durationSeconds: null,
    startSeconds: 0,
    volume: 0.75,
    fadeInSeconds: 0.2,
    fadeOutSeconds: 0.5,
    notes: "Facultatif. Utiliser une voix personnelle ou une musique adaptée au montage.",
  };
}

export function defaultComparisonIntroMotion(): ComparisonIntroMotion {
  return {
    enabled: false,
    label: "Intro motion · femme entre deux maisons",
    localPath: "",
    fileName: "",
    durationSeconds: null,
    width: null,
    height: null,
    notes: "Facultatif. Cette vidéo couvre les 0 à 5 s et porte déjà les deux textes de l’introduction.",
  };
}

export function defaultComparisonCapcutSettings(): ComparisonCapcutSettings {
  return {
    width: 1080,
    height: 1920,
    frameRate: 30,
    splitLayout: "a-top-b-bottom",
    sourceAudioMuted: true,
    addTextOverlays: true,
    openAfterCreate: true,
  };
}

export function blankComparisonSource(role: "a" | "b"): ComparisonSource {
  return {
    sourceId: `comparison-source-${role}`,
    label: `Vidéo ${role.toUpperCase()}`,
    placement: role === "a" ? "top" : "bottom",
    platform: "Autre",
    canonicalUrl: "",
    videoId: "",
    creator: "",
    title: "",
    localPath: "",
    fileName: "",
    durationSeconds: null,
    width: null,
    height: null,
    sha256: "",
    usageStatus: "à étudier",
    notes: "",
  };
}

function layoutCaption(layout: ComparisonLayout, blockNumber: string): string {
  if (layout === "split") return `Vue partagée · séquence ${blockNumber}`;
  if (layout === "source-a-full") return `A plein écran · séquence ${blockNumber}`;
  if (layout === "source-b-full") return `B plein écran · séquence ${blockNumber}`;
  if (layout === "source-a-overlay-on-b-full") return `A incrustée · séquence ${blockNumber}`;
  return `Texte seul · séquence ${blockNumber}`;
}

function layoutNote(layout: ComparisonLayout): string {
  if (layout === "split") return "A en haut et B en bas pendant trois secondes ; les deux sources montrent leur intervalle suivant.";
  if (layout === "source-a-full") return "A occupe tout le cadre pendant trois secondes ; B attend sa propre séquence et n’avance pas pendant ce plan.";
  if (layout === "source-b-full") return "B occupe tout le cadre pendant trois secondes ; A attend sa propre séquence et n’avance pas pendant ce plan.";
  if (layout === "source-a-overlay-on-b-full") return "A est incrustée sur B plein écran pendant trois secondes ; les deux sources montrent leur intervalle suivant.";
  return "Aucune vidéo pendant ce passage ; le texte CapCut occupe le cadre.";
}

function layoutShowsSource(layout: ComparisonLayout, role: "a" | "b"): boolean {
  return layout === "split"
    || layout === "source-a-overlay-on-b-full"
    || (role === "a" && layout === "source-a-full")
    || (role === "b" && layout === "source-b-full");
}

function roundSeconds(value: number): number {
  return Number(value.toFixed(6));
}

function validSourceDuration(value: number | null | undefined): number | null {
  return typeof value === "number" && Number.isFinite(value) && value > 0 ? roundSeconds(value) : null;
}

function alignedRemainderNote(role: "a" | "b", duration: number): string {
  const label = role === "a" ? "A" : "B";
  return `${label} continue seul(e) pendant le reste de ${duration} s après la fin de l’autre source ; aucune image de ${label === "A" ? "B" : "A"} n’est inventée.`;
}

/**
 * Build a timeline that never skips visible source material. A source cursor
 * advances only when that source is displayed. This keeps the first B block at
 * B[0–3] after A[0–3], then shows A[3–6] and B[3–6] together in the first split
 * block. Once one source ends, the remaining source is appended full-screen.
 */
export function comparisonTimelineForSources(
  templateId: ComparisonTemplateId = DEFAULT_COMPARISON_TEMPLATE_ID,
  sourceADurationSeconds: number | null | undefined,
  sourceBDurationSeconds: number | null | undefined,
): ComparisonSegment[] {
  const sourceADuration = validSourceDuration(sourceADurationSeconds);
  const sourceBDuration = validSourceDuration(sourceBDurationSeconds);
  if (sourceADuration === null || sourceBDuration === null) return comparisonTimelineForTemplate(templateId);

  const template = comparisonTemplate(templateId) || comparisonTemplate(DEFAULT_COMPARISON_TEMPLATE_ID);
  const sequence = template?.sequence || ["split", "source-a-full", "split", "source-b-full"];
  const timeline: ComparisonSegment[] = [
    {
      id: "comparison-segment-01",
      startSeconds: 0,
      endSeconds: COMPARISON_INTRO_DURATION_SECONDS,
      layout: "text-only",
      caption: "Accroche · choisir avant la révélation",
      sourceAStartSeconds: 0,
      sourceBStartSeconds: 0,
      note: "Aucune vidéo pendant l’accroche : le texte CapCut occupe les cinq premières secondes.",
    },
  ];
  let sourceACursor = 0;
  let sourceBCursor = 0;
  let outputCursor = COMPARISON_INTRO_DURATION_SECONDS;
  let blockIndex = 0;
  while (sourceACursor < sourceADuration - SECONDS_EPSILON && sourceBCursor < sourceBDuration - SECONDS_EPSILON) {
    const layout = sequence[blockIndex % sequence.length];
    const showsA = layoutShowsSource(layout, "a");
    const showsB = layoutShowsSource(layout, "b");
    const availableDurations = [
      showsA ? sourceADuration - sourceACursor : Number.POSITIVE_INFINITY,
      showsB ? sourceBDuration - sourceBCursor : Number.POSITIVE_INFINITY,
    ];
    const blockDuration = roundSeconds(Math.min(COMPARISON_VIDEO_BLOCK_DURATION_SECONDS, ...availableDurations));
    if (blockDuration <= SECONDS_EPSILON) break;
    const blockNumber = String(blockIndex + 1).padStart(2, "0");
    const startSeconds = roundSeconds(outputCursor);
    const endSeconds = roundSeconds(startSeconds + blockDuration);
    timeline.push({
      id: `comparison-segment-${String(timeline.length + 1).padStart(2, "0")}`,
      startSeconds,
      endSeconds,
      layout,
      caption: layoutCaption(layout, blockNumber),
      sourceAStartSeconds: roundSeconds(sourceACursor),
      sourceBStartSeconds: roundSeconds(sourceBCursor),
      note: layoutNote(layout),
    });
    if (showsA) sourceACursor = roundSeconds(sourceACursor + blockDuration);
    if (showsB) sourceBCursor = roundSeconds(sourceBCursor + blockDuration);
    outputCursor = endSeconds;
    blockIndex += 1;
  }

  const remainderRole: "a" | "b" | null = sourceACursor < sourceADuration - SECONDS_EPSILON
    && sourceBCursor >= sourceBDuration - SECONDS_EPSILON
    ? "a"
    : sourceBCursor < sourceBDuration - SECONDS_EPSILON
      && sourceACursor >= sourceADuration - SECONDS_EPSILON
      ? "b"
      : null;
  if (remainderRole) {
    const remainderEnd = remainderRole === "a" ? sourceADuration : sourceBDuration;
    let remainderCursor = remainderRole === "a" ? sourceACursor : sourceBCursor;
    const remainderDuration = roundSeconds(remainderEnd - remainderCursor);
    while (remainderCursor < remainderEnd - SECONDS_EPSILON) {
      const blockDuration = roundSeconds(Math.min(COMPARISON_VIDEO_BLOCK_DURATION_SECONDS, remainderEnd - remainderCursor));
      const startSeconds = roundSeconds(outputCursor);
      const endSeconds = roundSeconds(startSeconds + blockDuration);
      const layout: ComparisonLayout = remainderRole === "a" ? "source-a-full" : "source-b-full";
      timeline.push({
        id: `comparison-segment-${String(timeline.length + 1).padStart(2, "0")}`,
        startSeconds,
        endSeconds,
        layout,
        caption: `${remainderRole === "a" ? "Reste A" : "Reste B"} · séquence ${String(blockIndex + 1).padStart(2, "0")}`,
        sourceAStartSeconds: roundSeconds(sourceACursor),
        sourceBStartSeconds: roundSeconds(sourceBCursor),
        note: alignedRemainderNote(remainderRole, roundSeconds(remainderDuration)),
      });
      remainderCursor = roundSeconds(remainderCursor + blockDuration);
      if (remainderRole === "a") sourceACursor = remainderCursor;
      else sourceBCursor = remainderCursor;
      outputCursor = endSeconds;
      blockIndex += 1;
    }
  }

  const outroStartSeconds = outputCursor;
  timeline.push({
    id: `comparison-segment-${String(timeline.length + 1).padStart(2, "0")}`,
    startSeconds: outroStartSeconds,
    endSeconds: roundSeconds(outroStartSeconds + COMPARISON_OUTRO_DURATION_SECONDS),
    layout: "text-only",
    caption: "Révélation et appel à l’action",
    sourceAStartSeconds: 0,
    sourceBStartSeconds: 0,
    note: "Aucune vidéo : révélation de la donnée comparative puis appel à l’action à la fin de la timeline.",
  });
  return timeline;
}

export function comparisonTimelineForTemplate(templateId: ComparisonTemplateId = DEFAULT_COMPARISON_TEMPLATE_ID): ComparisonSegment[] {
  const template = comparisonTemplate(templateId) || comparisonTemplate(DEFAULT_COMPARISON_TEMPLATE_ID);
  const sequence = template?.sequence || ["split", "source-a-full", "split", "source-b-full"];
  const introEndSeconds = COMPARISON_INTRO_DURATION_SECONDS;
  const outroStartSeconds = introEndSeconds + COMPARISON_VIDEO_BLOCK_COUNT * COMPARISON_VIDEO_BLOCK_DURATION_SECONDS;
  const timeline: ComparisonSegment[] = [
    { id: "comparison-segment-01", startSeconds: 0, endSeconds: introEndSeconds, layout: "text-only", caption: "Accroche · choisir avant la révélation", sourceAStartSeconds: 0, sourceBStartSeconds: 0, note: "Aucune vidéo pendant l’accroche : le texte CapCut occupe les cinq premières secondes." },
  ];
  let sourceACursor = 0;
  let sourceBCursor = 0;
  for (let index = 0; index < COMPARISON_VIDEO_BLOCK_COUNT; index += 1) {
    const startSeconds = introEndSeconds + index * COMPARISON_VIDEO_BLOCK_DURATION_SECONDS;
    const endSeconds = startSeconds + COMPARISON_VIDEO_BLOCK_DURATION_SECONDS;
    const layout = sequence[index % sequence.length];
    const blockNumber = String(index + 1).padStart(2, "0");
    timeline.push({
      id: `comparison-segment-${String(index + 2).padStart(2, "0")}`,
      startSeconds,
      endSeconds,
      layout,
      caption: layoutCaption(layout, blockNumber),
      sourceAStartSeconds: sourceACursor,
      sourceBStartSeconds: sourceBCursor,
      note: layoutNote(layout),
    });
    if (layoutShowsSource(layout, "a")) sourceACursor += COMPARISON_VIDEO_BLOCK_DURATION_SECONDS;
    if (layoutShowsSource(layout, "b")) sourceBCursor += COMPARISON_VIDEO_BLOCK_DURATION_SECONDS;
  }
  timeline.push({ id: "comparison-segment-18", startSeconds: outroStartSeconds, endSeconds: outroStartSeconds + COMPARISON_OUTRO_DURATION_SECONDS, layout: "text-only", caption: "Révélation et appel à l’action", sourceAStartSeconds: 0, sourceBStartSeconds: 0, note: "Aucune vidéo : révélation du prix puis appel à l’action à la fin de la timeline." });
  return timeline;
}

function comparableTimelineShape(timeline: unknown): Array<[number, number, ComparisonLayout, number, number, string]> | null {
  if (!Array.isArray(timeline)) return null;
  const shape = timeline.map((item) => {
    if (!isRecord(item)) return null;
    const layoutValues: ComparisonLayout[] = ["text-only", "split", "source-a-full", "source-b-full", "source-a-overlay-on-b-full"];
    if (!layoutValues.includes(item.layout as ComparisonLayout)) return null;
    const start = Number(item.startSeconds);
    const end = Number(item.endSeconds);
    const sourceAStart = Number(item.sourceAStartSeconds);
    const sourceBStart = Number(item.sourceBStartSeconds);
    if (![start, end, sourceAStart, sourceBStart].every(Number.isFinite)) return null;
    const caption = String(item.caption || "").normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLocaleLowerCase();
    return [start, end, item.layout as ComparisonLayout, sourceAStart, sourceBStart, caption] as [number, number, ComparisonLayout, number, number, string];
  });
  return shape.every(Boolean) ? shape as Array<[number, number, ComparisonLayout, number, number, string]> : null;
}

export function detectComparisonTemplate(timeline: unknown): ComparisonTemplateId {
  const actual = comparableTimelineShape(timeline);
  if (!actual) return "custom";
  for (const template of comparisonTemplates) {
    const expected = comparableTimelineShape(comparisonTimelineForTemplate(template.id));
    if (expected && expected.length === actual.length && expected.every((item, index) => item.every((value, valueIndex) => value === actual[index][valueIndex]))) return template.id;
  }
  return "custom";
}

export function defaultComparisonTimeline(): ComparisonSegment[] {
  return comparisonTimelineForTemplate(DEFAULT_COMPARISON_TEMPLATE_ID);
}

export function defaultVideoComparisonProject(): VideoComparisonProject {
  return {
    enabled: true,
    targetDurationSeconds: 61,
    width: 1080,
    height: 1920,
    frameRate: 30,
    sourceA: defaultComparisonSourceA(),
    sourceB: defaultComparisonSourceB(),
    priceA: defaultComparisonPrice(),
    priceB: defaultComparisonPrice(),
    audio: defaultComparisonAudio(),
    introMotion: defaultComparisonIntroMotion(),
    capcutSettings: defaultComparisonCapcutSettings(),
    hook: "Vous avez 5 secondes pour choisir la construction qui vous plaît le plus… sans connaître son prix. A ou B ?",
    reveal: "La maison A est estimée entre [prix A min] et [prix A max], la maison B entre [prix B min] et [prix B max]. Ton choix change-t-il ?",
    cta: "Écris A ou B en commentaire avant la révélation, puis dis-nous si le prix a changé ton choix.",
    voiceOverNote: "Voix off personnelle uniquement. Les vidéos sources restent muettes pour éviter de superposer deux pistes et de reprendre un audio protégé.",
    musicNote: "Ajouter dans CapCut une musique adaptée au montage.",
    timeline: defaultComparisonTimeline(),
    comparisonTemplateId: DEFAULT_COMPARISON_TEMPLATE_ID,
    planStatus: "brouillon",
    updatedAt: new Date().toISOString(),
  };
}

export function blankVideoComparisonProject(): VideoComparisonProject {
  const defaults = defaultVideoComparisonProject();
  return {
    ...defaults,
    sourceA: blankComparisonSource("a"),
    sourceB: blankComparisonSource("b"),
    priceA: {
      ...defaults.priceA,
      assumptions: "Décrire la donnée, son unité, son périmètre et ses hypothèses avant de la présenter.",
    },
    priceB: {
      ...defaults.priceB,
      assumptions: "Décrire la donnée, son unité, son périmètre et ses hypothèses avant de la présenter.",
    },
    introMotion: {
      ...defaults.introMotion,
      label: "Intro motion optionnelle",
      notes: "Facultatif. Cette vidéo couvre les 0 à 5 s et peut porter les textes d’introduction.",
    },
    hook: "Donne envie de comparer les deux vidéos avant la révélation. A ou B ?",
    reveal: "Présente le résultat de la comparaison entre A et B à partir des données préparées.",
    cta: "Indique ton choix ou ton observation après la révélation.",
    voiceOverNote: "Facultatif. Utiliser une voix personnelle ; les vidéos sources peuvent rester muettes.",
    musicNote: "Ajouter uniquement une musique adaptée au montage.",
    timeline: defaults.timeline.map((segment) => ({
      ...segment,
      note: segment.note.replace("révélation du prix", "révélation de la donnée comparative"),
    })),
    comparisonTemplateId: DEFAULT_COMPARISON_TEMPLATE_ID,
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

function comparisonAudio(value: unknown, fallback: ComparisonAudio): ComparisonAudio {
  if (!isRecord(value)) return fallback;
  return {
    ...fallback,
    enabled: typeof value.enabled === "boolean" ? value.enabled : fallback.enabled,
    label: stringValue(value.label, fallback.label),
    localPath: stringValue(value.localPath, fallback.localPath),
    fileName: stringValue(value.fileName, fallback.fileName),
    durationSeconds: nullableNumber(value.durationSeconds, fallback.durationSeconds),
    startSeconds: Math.max(0, nullableNumber(value.startSeconds, fallback.startSeconds) || 0),
    volume: Math.min(1, Math.max(0, nullableNumber(value.volume, fallback.volume) ?? fallback.volume)),
    fadeInSeconds: Math.max(0, nullableNumber(value.fadeInSeconds, fallback.fadeInSeconds) || 0),
    fadeOutSeconds: Math.max(0, nullableNumber(value.fadeOutSeconds, fallback.fadeOutSeconds) || 0),
    notes: stringValue(value.notes, fallback.notes),
  };
}

function comparisonIntroMotion(value: unknown, fallback: ComparisonIntroMotion): ComparisonIntroMotion {
  if (!isRecord(value)) return fallback;
  return {
    ...fallback,
    enabled: typeof value.enabled === "boolean" ? value.enabled : fallback.enabled,
    label: stringValue(value.label, fallback.label),
    localPath: stringValue(value.localPath, fallback.localPath),
    fileName: stringValue(value.fileName, fallback.fileName),
    durationSeconds: nullableNumber(value.durationSeconds, fallback.durationSeconds),
    width: nullableNumber(value.width, fallback.width),
    height: nullableNumber(value.height, fallback.height),
    notes: stringValue(value.notes, fallback.notes),
  };
}

function capcutSettings(value: unknown, fallback: ComparisonCapcutSettings): ComparisonCapcutSettings {
  if (!isRecord(value)) return fallback;
  return {
    ...fallback,
    width: Math.max(1, nullableNumber(value.width, fallback.width) || fallback.width),
    height: Math.max(1, nullableNumber(value.height, fallback.height) || fallback.height),
    frameRate: Math.max(1, nullableNumber(value.frameRate, fallback.frameRate) || fallback.frameRate),
    splitLayout: "a-top-b-bottom",
    sourceAudioMuted: typeof value.sourceAudioMuted === "boolean" ? value.sourceAudioMuted : fallback.sourceAudioMuted,
    addTextOverlays: typeof value.addTextOverlays === "boolean" ? value.addTextOverlays : fallback.addTextOverlays,
    openAfterCreate: typeof value.openAfterCreate === "boolean" ? value.openAfterCreate : fallback.openAfterCreate,
  };
}

function matchesReferenceTimeline(value: unknown, expected: readonly (readonly [string, number, number, ComparisonLayout, string])[]): boolean {
  if (!Array.isArray(value) || value.length !== expected.length) return false;
  const comparableText = (text: unknown) => String(text || "").normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLocaleLowerCase();
  return value.every((item, index) => {
    if (!isRecord(item)) return false;
    const [id, start, end, layout, caption] = expected[index];
    return item.id === id && item.startSeconds === start && item.endSeconds === end && item.layout === layout && comparableText(item.caption) === comparableText(caption);
  });
}

function isLegacyReferenceTimeline(value: unknown): boolean {
  return matchesReferenceTimeline(value, [
    ["comparison-segment-01", 0, 5, "split", "Accroche · choisir avant la révélation"],
    ["comparison-segment-02", 5, 18, "split", "Comparer les gestes et les contraintes"],
    ["comparison-segment-03", 18, 25, "source-a-full", "Plan fort maison A"],
    ["comparison-segment-04", 25, 32, "source-b-full", "Plan fort maison B"],
    ["comparison-segment-05", 32, 40, "split", "Révélation des estimations"],
  ]);
}

function isPreviousReferenceTimeline(value: unknown): boolean {
  return matchesReferenceTimeline(value, [
    ["comparison-segment-01", 0, 5, "text-only", "Accroche · choisir avant la révélation"],
    ["comparison-segment-02", 5, 10, "split", "Première comparaison"],
    ["comparison-segment-03", 10, 23, "split", "Comparer les gestes et les contraintes"],
    ["comparison-segment-04", 23, 30, "source-a-full", "Plan fort maison A"],
    ["comparison-segment-05", 30, 37, "source-a-overlay-on-b-full", "A incrustée sur B plein écran"],
    ["comparison-segment-06", 37, 38, "source-a-full", "Dernier détail maison A"],
    ["comparison-segment-07", 38, 46, "source-b-full", "Dernier détail maison B"],
    ["comparison-segment-08", 46, 50.833333, "text-only", "Révélation et appel à l’action"],
  ]);
}

export function parseVideoComparisonProject(value: unknown): VideoComparisonProject | null {
  if (!isRecord(value)) return null;
  const defaults = defaultVideoComparisonProject();
  const layoutValues: ComparisonLayout[] = ["text-only", "split", "source-a-full", "source-b-full", "source-a-overlay-on-b-full"];
  const numericTargetDuration = Number(value.targetDurationSeconds);
  const migrateLegacyTimeline = (isLegacyReferenceTimeline(value.timeline) && numericTargetDuration === 40)
    || (isPreviousReferenceTimeline(value.timeline) && Math.abs(numericTargetDuration - 50.833333) < 0.001);
  const hasUnversionedCapcutDraft = value.planStatus === "monté dans CapCut"
    && Boolean(stringValue(value.capcutProjectPath, ""))
    && stringValue(value.capcutTimelineProfile, "") !== COMPARISON_TIMELINE_PROFILE;
  const resetCapcutDraft = migrateLegacyTimeline || hasUnversionedCapcutDraft;
  const timeline = migrateLegacyTimeline
    ? defaults.timeline
    : Array.isArray(value.timeline)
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
  const detectedTemplateId = detectComparisonTemplate(timeline);
  const timelineMode: ComparisonTimelineMode | undefined = value.timelineMode === "full-sources-aligned-v1"
    ? "full-sources-aligned-v1"
    : undefined;
  const rawTemplateId = stringValue(value.comparisonTemplateId, "");
  const storedTemplateId: ComparisonTemplateId | undefined = rawTemplateId === "custom"
    ? "custom"
    : comparisonTemplates.some((template) => template.id === rawTemplateId)
      ? rawTemplateId as ComparisonTemplateId
      : undefined;
  const comparisonTemplateId: ComparisonTemplateId = storedTemplateId === "custom"
    ? "custom"
    : timelineMode
      ? storedTemplateId || DEFAULT_COMPARISON_TEMPLATE_ID
      : storedTemplateId && storedTemplateId === detectedTemplateId
        ? storedTemplateId
        : detectedTemplateId;
  const persistedTimelineMode = comparisonTemplateId === "custom" ? undefined : timelineMode;
  const planStatus = resetCapcutDraft
    ? "brouillon"
    : value.planStatus === "prêt pour CapCut" || value.planStatus === "monté dans CapCut" ? value.planStatus : "brouillon";
  return {
    ...defaults,
    enabled: typeof value.enabled === "boolean" ? value.enabled : defaults.enabled,
    targetDurationSeconds: migrateLegacyTimeline
      ? defaults.targetDurationSeconds
      : Math.max(5, nullableNumber(value.targetDurationSeconds, defaults.targetDurationSeconds) || defaults.targetDurationSeconds),
    width: Math.max(1, nullableNumber(value.width, defaults.width) || defaults.width),
    height: Math.max(1, nullableNumber(value.height, defaults.height) || defaults.height),
    frameRate: Math.max(1, nullableNumber(value.frameRate, defaults.frameRate) || defaults.frameRate),
    sourceA: source(value.sourceA, defaults.sourceA),
    sourceB: source(value.sourceB, defaults.sourceB),
    priceA: price(value.priceA, defaults.priceA),
    priceB: price(value.priceB, defaults.priceB),
    audio: comparisonAudio(value.audio, defaults.audio),
    introMotion: comparisonIntroMotion(value.introMotion, defaults.introMotion),
    capcutSettings: capcutSettings(value.capcutSettings, defaults.capcutSettings),
    hook: stringValue(value.hook, defaults.hook),
    reveal: stringValue(value.reveal, defaults.reveal),
    cta: stringValue(value.cta, defaults.cta),
    voiceOverNote: stringValue(value.voiceOverNote, defaults.voiceOverNote),
    musicNote: stringValue(value.musicNote, defaults.musicNote),
    timeline,
    comparisonTemplateId,
    timelineMode: persistedTimelineMode,
    planStatus,
    capcutProjectPath: resetCapcutDraft ? "" : stringValue(value.capcutProjectPath, ""),
    capcutDraftId: resetCapcutDraft ? "" : stringValue(value.capcutDraftId, ""),
    capcutCreatedAt: resetCapcutDraft ? "" : stringValue(value.capcutCreatedAt, ""),
    capcutTimelineProfile: resetCapcutDraft || stringValue(value.capcutTimelineProfile, "") !== COMPARISON_TIMELINE_PROFILE ? undefined : COMPARISON_TIMELINE_PROFILE,
    updatedAt: stringValue(value.updatedAt, defaults.updatedAt),
  };
}

export function comparisonToCapCutMarkdown(comparison: VideoComparisonProject, projectTitle: string): string {
  const money = (price: ComparisonPrice) => price.min === null && price.max === null
    ? "À compléter"
    : `${price.min ?? "?"}–${price.max ?? "?"} ${price.currency}`;
  const sourceBlock = (role: string, source: ComparisonSource) => [
    `- ${role} · ${source.label}`,
    `  - URL : ${source.canonicalUrl}`,
    `  - Fichier : ${source.fileName}`,
    `  - Chemin indiqué : ${source.localPath}`,
    `  - Statut d’utilisation : ${source.usageStatus}`,
  ].join("\n");
  const timeline = comparison.timeline.map((segment) => [
    `- ${segment.startSeconds}–${segment.endSeconds} s · ${segment.layout} · ${segment.caption}`,
    `  - Source A : ${segment.sourceAStartSeconds} s · Source B : ${segment.sourceBStartSeconds} s`,
    `  - Note : ${segment.note}`,
  ].join("\n")).join("\n");
  const firstSegment = comparison.timeline[0];
  const introductionEndSeconds = firstSegment?.startSeconds === 0 && firstSegment.layout === "text-only" && firstSegment.endSeconds > 0 ? firstSegment.endSeconds : 5;
  return [
    `# Plan CapCut · ${projectTitle}`,
    "",
    "## Projet",
    `- Format : ${comparison.width}×${comparison.height} · ${comparison.frameRate} fps`,
    `- Durée cible : ${comparison.targetDurationSeconds} s`,
    `- Modèle de montage : ${comparisonTemplateLabel(comparison.comparisonTemplateId)}`,
    `- Séquence répétée : ${comparisonTemplateSequenceLabel(comparison.comparisonTemplateId)}`,
    `- Couverture des sources : ${comparison.timelineMode === "full-sources-aligned-v1" ? "chaque source avance seulement lorsqu’elle est affichée ; les plans partagés utilisent l’intervalle suivant des deux sources, puis le reste est ajouté seul avec un dernier bloc partiel si nécessaire" : "timeline fixe selon le modèle choisi"}`,
    "- Compilation : automatique dans un nouveau brouillon CapCut local",
    `- Structure : ${comparison.introMotion.enabled ? `intro motion réelle sur la piste basse de 0 à ${introductionEndSeconds} s ; A et B sont placées sur les pistes supérieures à partir de ${introductionEndSeconds} s` : `piste vidéo basse réellement vide de 0 à ${introductionEndSeconds} s ; A et B sont placées sur les pistes supérieures`}`,
    `- Paramètres CapCut : ${comparison.capcutSettings.width}×${comparison.capcutSettings.height} · ${comparison.capcutSettings.frameRate} fps · A en haut / B en bas`,
    `- Intro motion 0–${introductionEndSeconds} s : ${comparison.introMotion.enabled ? `${comparison.introMotion.fileName || "vidéo locale"} · ${comparison.introMotion.localPath}` : "désactivée ; texte CapCut seul"}`,
    `- Audio : ${comparison.audio.enabled ? `${comparison.audio.fileName || "fichier local"} · volume ${comparison.audio.volume}` : "aucun fichier audio activé"}`,
    "",
    "## Sources tracées",
    sourceBlock("A", comparison.sourceA),
    sourceBlock("B", comparison.sourceB),
    "",
    "## Données comparatives à afficher",
    `- Donnée A : ${money(comparison.priceA)} · ${comparison.priceA.region} · confiance ${comparison.priceA.confidence}`,
    `  - Hypothèses : ${comparison.priceA.assumptions}`,
    `- Donnée B : ${money(comparison.priceB)} · ${comparison.priceB.region} · confiance ${comparison.priceB.confidence}`,
    `  - Hypothèses : ${comparison.priceB.assumptions}`,
    "",
    "## Texte",
    "### Accroche (0–5 s)",
    comparison.hook,
    "",
    "### Révélation",
    comparison.reveal,
    "",
    "### Appel à l’action",
    comparison.cta,
    "",
    "## Timeline CapCut",
    timeline,
    "",
    "## Contrôles après création automatique",
    "1. Vérifier que le nouveau brouillon CapCut est bien visible dans les projets locaux.",
    "2. Vérifier A en haut et B en bas sur les plans split, puis les passages plein écran.",
    "3. Vérifier les trois textes : accroche, révélation et appel à l’action.",
    "4. Ajouter la voix off et une musique autorisée, puis relire le rendu.",
    "5. Exporter et contrôler le fichier final avant publication.",
    "",
    comparison.voiceOverNote,
    comparison.musicNote,
    "",
  ].join("\n");
}
