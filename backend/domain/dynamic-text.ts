export const DYNAMIC_TEXT_VERSION = 1 as const;
export const DYNAMIC_TEXT_FPS = 30;
export const DYNAMIC_TEXT_MIN_DURATION_SECONDS = 3;
export const DYNAMIC_TEXT_MAX_DURATION_SECONDS = 180;
export const DYNAMIC_TEXT_DEFAULT_DURATION_SECONDS = 30;

export type DynamicTextSafeZone = "upper" | "center" | "lower";
export type DynamicTextCueRole = "normal" | "important" | "number" | "cta";
export type DynamicTextEnterEffect = "fade-up" | "pop" | "slide-left" | "typewriter" | "card" | "badge";

export type DynamicTextTemplate = {
  id: string;
  version: typeof DYNAMIC_TEXT_VERSION;
  name: string;
  description: string;
  useCase: string;
  safeZone: DynamicTextSafeZone;
  maxLines: 1 | 2;
  fontSize: number;
  fontWeight: number;
  letterSpacing: number;
  primaryColor: string;
  accentColor: string;
  backgroundColor: string;
  enterEffect: DynamicTextEnterEffect;
  activeEffect: "none" | "highlight-word" | "keyword-punch" | "card-pulse" | "cta-pulse";
  capcutEditable: boolean;
  tags: string[];
};

export type DynamicTextCue = {
  id: string;
  text: string;
  startUs: number;
  durationUs: number;
  role: DynamicTextCueRole;
  emphasis: boolean;
};

export type DynamicTextDraft = {
  version: typeof DYNAMIC_TEXT_VERSION;
  templateId: string;
  title: string;
  text: string;
  durationSeconds: number;
  cues: DynamicTextCue[];
  showProgress: boolean;
  accentColor: string;
  backgroundColor: string;
  updatedAt: string;
};

export type DynamicTextPreflight = {
  ready: boolean;
  blockers: string[];
  warnings: string[];
  wordCount: number;
  durationSeconds: number;
  estimatedLines: number;
  checks: Array<{ label: string; ok: boolean; detail: string }>;
};

export const DYNAMIC_TEXT_TEMPLATES: DynamicTextTemplate[] = [
  {
    id: "clean-captions",
    version: DYNAMIC_TEXT_VERSION,
    name: "Sous-titre propre",
    description: "Lecture stable, contraste élevé et mouvement discret.",
    useCase: "Voix off, tutoriels et vidéos explicatives.",
    safeZone: "lower",
    maxLines: 2,
    fontSize: 54,
    fontWeight: 700,
    letterSpacing: 0,
    primaryColor: "#ffffff",
    accentColor: "#c9f467",
    backgroundColor: "#111827",
    enterEffect: "fade-up",
    activeEffect: "highlight-word",
    capcutEditable: true,
    tags: ["sous-titre", "lisible", "voix", "tutoriel"],
  },
  {
    id: "karaoke-highlight",
    version: DYNAMIC_TEXT_VERSION,
    name: "Karaoké mot par mot",
    description: "Le mot prononcé devient immédiatement visible en accent.",
    useCase: "Narration courte, storytelling et rythme social.",
    safeZone: "lower",
    maxLines: 1,
    fontSize: 66,
    fontWeight: 850,
    letterSpacing: 1,
    primaryColor: "#f8fafc",
    accentColor: "#ffcf5a",
    backgroundColor: "#10121d",
    enterEffect: "pop",
    activeEffect: "highlight-word",
    capcutEditable: true,
    tags: ["karaoké", "mot par mot", "rythme", "social"],
  },
  {
    id: "hook-impact",
    version: DYNAMIC_TEXT_VERSION,
    name: "Hook impact",
    description: "Accroche courte en capitales avec apparition énergique.",
    useCase: "Les premières secondes et les phrases d’ouverture.",
    safeZone: "center",
    maxLines: 2,
    fontSize: 82,
    fontWeight: 900,
    letterSpacing: 2,
    primaryColor: "#ffffff",
    accentColor: "#ff426d",
    backgroundColor: "#251225",
    enterEffect: "pop",
    activeEffect: "keyword-punch",
    capcutEditable: true,
    tags: ["hook", "accroche", "impact", "zoom"],
  },
  {
    id: "keyword-punch",
    version: DYNAMIC_TEXT_VERSION,
    name: "Mot-clé central",
    description: "Un mot important prend la place visuelle sans perdre le contexte.",
    useCase: "Chiffres, erreurs, résultats et idées fortes.",
    safeZone: "center",
    maxLines: 2,
    fontSize: 76,
    fontWeight: 850,
    letterSpacing: 0,
    primaryColor: "#f8fafc",
    accentColor: "#48d7ff",
    backgroundColor: "#0b1d2a",
    enterEffect: "slide-left",
    activeEffect: "keyword-punch",
    capcutEditable: false,
    tags: ["mot-clé", "chiffre", "résultat", "preuve"],
  },
  {
    id: "advice-card",
    version: DYNAMIC_TEXT_VERSION,
    name: "Carte conseil",
    description: "Bloc arrondi, repère de progression et texte pédagogique.",
    useCase: "Astuces, étapes et listes courtes.",
    safeZone: "center",
    maxLines: 2,
    fontSize: 48,
    fontWeight: 720,
    letterSpacing: 0,
    primaryColor: "#172033",
    accentColor: "#c9f467",
    backgroundColor: "#eaf2d5",
    enterEffect: "card",
    activeEffect: "card-pulse",
    capcutEditable: true,
    tags: ["conseil", "étape", "liste", "pédagogie"],
  },
  {
    id: "cta-final",
    version: DYNAMIC_TEXT_VERSION,
    name: "CTA final",
    description: "Appel à l’action clair avec badge et pulsation légère.",
    useCase: "Fin de vidéo, abonnement, commentaire ou téléchargement.",
    safeZone: "lower",
    maxLines: 2,
    fontSize: 60,
    fontWeight: 850,
    letterSpacing: .5,
    primaryColor: "#ffffff",
    accentColor: "#9f7aea",
    backgroundColor: "#181229",
    enterEffect: "badge",
    activeEffect: "cta-pulse",
    capcutEditable: true,
    tags: ["cta", "fin", "abonnement", "action"],
  },
];

const TEMPLATE_MAP = new Map(DYNAMIC_TEXT_TEMPLATES.map((template) => [template.id, template]));

function safeText(value: unknown, fallback: string, max = 5000): string {
  return typeof value === "string" ? value.replace(/\r\n/g, "\n").trim().slice(0, max) : fallback;
}

function clampDuration(value: unknown): number {
  const parsed = Math.round(Number(value));
  if (!Number.isFinite(parsed)) return DYNAMIC_TEXT_DEFAULT_DURATION_SECONDS;
  return Math.min(DYNAMIC_TEXT_MAX_DURATION_SECONDS, Math.max(DYNAMIC_TEXT_MIN_DURATION_SECONDS, parsed));
}

function finiteUs(value: unknown, fallback = 0): number {
  const parsed = Math.round(Number(value));
  return Number.isSafeInteger(parsed) ? Math.max(0, parsed) : fallback;
}

function cueRole(word: string, index: number, total: number): DynamicTextCueRole {
  if (/\d|%|€|\$/.test(word)) return "number";
  if (index >= Math.max(0, total - 3)) return "cta";
  if (word.replace(/[^\p{L}]/gu, "").length >= 7 || index === 0) return "important";
  return "normal";
}

export function getDynamicTextTemplate(templateId: string): DynamicTextTemplate {
  return TEMPLATE_MAP.get(templateId) || DYNAMIC_TEXT_TEMPLATES[0];
}

export function createDynamicTextCues(text: string, durationSeconds: number): DynamicTextCue[] {
  const words = (safeText(text, "").match(/\S+/g) || []).slice(0, 400);
  if (!words.length) return [];
  const durationUs = Math.max(1, Math.round(clampDuration(durationSeconds) * 1_000_000));
  const slotDurationUs = Math.max(1, Math.floor(durationUs / words.length));
  return words.slice(0, 400).map((word, index, list) => {
    const startUs = Math.min(durationUs - 1, index * slotDurationUs);
    const endUs = index === list.length - 1 ? durationUs : Math.min(durationUs, (index + 1) * slotDurationUs);
    const role = cueRole(word, index, list.length);
    return {
      id: "cue-" + String(index + 1).padStart(4, "0"),
      text: word,
      startUs,
      durationUs: Math.max(1, endUs - startUs),
      role,
      emphasis: role !== "normal",
    };
  });
}

export function createDynamicTextDraft(templateId = DYNAMIC_TEXT_TEMPLATES[0].id, text = "Voici une idée claire à retenir", durationSeconds = DYNAMIC_TEXT_DEFAULT_DURATION_SECONDS): DynamicTextDraft {
  const template = getDynamicTextTemplate(templateId);
  const safeDuration = clampDuration(durationSeconds);
  return {
    version: DYNAMIC_TEXT_VERSION,
    templateId: template.id,
    title: template.name,
    text: safeText(text, "", 5000),
    durationSeconds: safeDuration,
    cues: createDynamicTextCues(text, safeDuration),
    showProgress: true,
    accentColor: template.accentColor,
    backgroundColor: template.backgroundColor,
    updatedAt: new Date().toISOString(),
  };
}

export function normalizeDynamicTextDraft(value: unknown): DynamicTextDraft {
  const input = value && typeof value === "object" && !Array.isArray(value) ? value as Record<string, unknown> : {};
  const template = getDynamicTextTemplate(safeText(input.templateId, DYNAMIC_TEXT_TEMPLATES[0].id, 80));
  const durationSeconds = clampDuration(input.durationSeconds);
  const text = safeText(input.text, "", 5000);
  const rawCues = Array.isArray(input.cues) ? input.cues : [];
  const cues = rawCues.length
    ? rawCues.slice(0, 400).flatMap((raw, index): DynamicTextCue[] => {
      if (!raw || typeof raw !== "object") return [];
      const entry = raw as Record<string, unknown>;
      const word = safeText(entry.text, "", 160);
      const requestedDurationUs = finiteUs(entry.durationUs);
      if (!word || requestedDurationUs < 1) return [];
      const totalDurationUs = Math.max(1, Math.round(durationSeconds * 1_000_000));
      const startUs = Math.min(Math.max(0, finiteUs(entry.startUs)), totalDurationUs - 1);
      const durationUs = Math.min(requestedDurationUs, totalDurationUs - startUs);
      if (durationUs < 1) return [];
      const role = entry.role === "important" || entry.role === "number" || entry.role === "cta" ? entry.role : "normal";
      return [{ id: safeText(entry.id, "cue-" + String(index + 1).padStart(4, "0"), 80), text: word, startUs, durationUs, role, emphasis: entry.emphasis === true || role !== "normal" }];
    })
    : createDynamicTextCues(text, durationSeconds);
  return {
    ...createDynamicTextDraft(template.id, text, durationSeconds),
    title: safeText(input.title, template.name, 160),
    cues,
    showProgress: input.showProgress !== false,
    accentColor: /^#[0-9a-f]{6}$/i.test(String(input.accentColor || "")) ? String(input.accentColor) : template.accentColor,
    backgroundColor: /^#[0-9a-f]{6}$/i.test(String(input.backgroundColor || "")) ? String(input.backgroundColor) : template.backgroundColor,
    updatedAt: safeText(input.updatedAt, new Date().toISOString(), 80),
  };
}

export function switchDynamicTextTemplate(draft: DynamicTextDraft, templateId: string): DynamicTextDraft {
  const normalized = normalizeDynamicTextDraft(draft);
  const previous = getDynamicTextTemplate(normalized.templateId);
  const template = getDynamicTextTemplate(templateId);
  return {
    ...normalized,
    templateId: template.id,
    title: normalized.title === previous.name ? template.name : normalized.title,
    accentColor: template.accentColor,
    backgroundColor: template.backgroundColor,
    updatedAt: new Date().toISOString(),
  };
}

export function updateDynamicTextDuration(draft: DynamicTextDraft, durationSeconds: number): DynamicTextDraft {
  const normalized = normalizeDynamicTextDraft(draft);
  const safeDuration = clampDuration(durationSeconds);
  return { ...normalized, durationSeconds: safeDuration, cues: createDynamicTextCues(normalized.text, safeDuration), updatedAt: new Date().toISOString() };
}

export function estimateDynamicTextLines(draft: DynamicTextDraft): number {
  const normalized = normalizeDynamicTextDraft(draft);
  const template = getDynamicTextTemplate(normalized.templateId);
  const before = template.maxLines === 1 ? 2 : 3;
  const after = template.maxLines === 1 ? 3 : 4;
  const charsPerLine = Math.max(8, Math.floor(900 / (template.fontSize * .5)));
  let maximum = 1;
  normalized.cues.forEach((_cue, index) => {
    const start = Math.max(0, index - before);
    const end = Math.min(normalized.cues.length, index + after);
    const visibleText = normalized.cues.slice(start, end).map((cue) => cue.text).join(" ");
    maximum = Math.max(maximum, Math.ceil(visibleText.length / charsPerLine));
  });
  return maximum;
}

function srtTimestamp(milliseconds: number): string {
  const safeMilliseconds = Math.max(0, Math.round(milliseconds));
  const hours = Math.floor(safeMilliseconds / 3_600_000);
  const minutes = Math.floor((safeMilliseconds % 3_600_000) / 60_000);
  const seconds = Math.floor((safeMilliseconds % 60_000) / 1_000);
  const millis = safeMilliseconds % 1_000;
  return String(hours).padStart(2, "0") + ":" + String(minutes).padStart(2, "0") + ":" + String(seconds).padStart(2, "0") + "," + String(millis).padStart(3, "0");
}

export function buildDynamicTextSrt(draft: DynamicTextDraft): string {
  return normalizeDynamicTextDraft(draft).cues.map((cue, index) => {
    const startMs = Math.floor(cue.startUs / 1_000);
    const endMs = Math.max(startMs + 1, Math.ceil((cue.startUs + cue.durationUs) / 1_000));
    return String(index + 1) + "\n" + srtTimestamp(startMs) + " --> " + srtTimestamp(endMs) + "\n" + cue.text + "\n";
  }).join("\n");
}

export function runDynamicTextPreflight(draft: DynamicTextDraft): DynamicTextPreflight {
  const normalized = normalizeDynamicTextDraft(draft);
  const template = getDynamicTextTemplate(normalized.templateId);
  const estimatedLines = estimateDynamicTextLines(normalized);
  const blockers = [
    ...(normalized.text ? [] : ["Saisissez un texte à animer."]),
    ...(normalized.cues.length ? [] : ["Aucun mot synchronisé n’a pu être construit."]),
    ...(estimatedLines > template.maxLines ? ["Le texte dépasse environ " + template.maxLines + " ligne(s) dans le template choisi."] : []),
  ];
  const warnings = [
    ...(normalized.cues.length > 160 ? ["Le texte est long pour une animation mot par mot ; vérifiez la lisibilité."] : []),
    ...(!template.capcutEditable ? ["Ce template est éditable dans le MP4/manifest, mais son effet complet n’est pas garanti dans CapCut."] : []),
  ];
  return {
    ready: blockers.length === 0,
    blockers,
    warnings,
    wordCount: normalized.cues.length,
    durationSeconds: normalized.durationSeconds,
    estimatedLines,
    checks: [
      { label: "Texte source", ok: Boolean(normalized.text), detail: normalized.text ? normalized.text.length + " caractères" : "Texte manquant" },
      { label: "Mots synchronisés", ok: normalized.cues.length > 0, detail: normalized.cues.length + " mot(s) horodaté(s)" },
      { label: "Format vertical", ok: true, detail: "1080 × 1920 · 30 fps" },
      { label: "Zone sûre", ok: true, detail: template.safeZone + " · maximum " + template.maxLines + " ligne(s)" },
      { label: "Débordement texte", ok: estimatedLines <= template.maxLines, detail: "environ " + estimatedLines + " ligne(s) visible(s)" },
    ],
  };
}

export function dynamicTextManifest(draft: DynamicTextDraft): Record<string, unknown> {
  const normalized = normalizeDynamicTextDraft(draft);
  const template = getDynamicTextTemplate(normalized.templateId);
  return {
    version: DYNAMIC_TEXT_VERSION,
    tool: "dynamic-text",
    templateId: template.id,
    templateName: template.name,
    format: "9:16",
    fps: DYNAMIC_TEXT_FPS,
    title: normalized.title,
    text: normalized.text,
    durationSeconds: normalized.durationSeconds,
    safeZone: template.safeZone,
    maxLines: template.maxLines,
    capcutEditable: template.capcutEditable,
    style: {
      fontSize: template.fontSize,
      fontWeight: template.fontWeight,
      letterSpacing: template.letterSpacing,
      primaryColor: template.primaryColor,
      accentColor: normalized.accentColor,
      backgroundColor: normalized.backgroundColor,
      enterEffect: template.enterEffect,
      activeEffect: template.activeEffect,
    },
    cues: normalized.cues,
  };
}
