import { bundle } from "@remotion/bundler";
import { renderMedia, selectComposition } from "@remotion/renderer";
import { createHash, randomUUID } from "node:crypto";
import { createReadStream } from "node:fs";
import { appendFile, mkdir, rm, stat, writeFile, readFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { spawnSync } from "node:child_process";
import ffmpegStatic from "ffmpeg-static";
import { isAllowedOrigin, localCorsHeaders } from "./local-security.mjs";
import { withResourceLease } from "./resource-scheduler.mjs";
import { resolveRemotionBrowserOptions } from "./remotion-runtime.mjs";

const PROJECT_ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const ENTRY_POINT = path.join(PROJECT_ROOT, "remotion", "index.ts");
const LOCAL_WORK_ROOT = process.env.TRACK_CONTENT_DESKTOP_DATA_DIR
  ? path.resolve(process.env.TRACK_CONTENT_DESKTOP_DATA_DIR)
  : path.join(PROJECT_ROOT, "work");
const LOCAL_VIDEO_PORT = Math.max(1, Math.min(65535, Number.parseInt(process.env.TRACK_VIDEO_PORT || "8788", 10) || 8788));
const LOCAL_VIDEO_ORIGIN = `http://127.0.0.1:${LOCAL_VIDEO_PORT}`;
const RENDER_ROOT = path.join(LOCAL_WORK_ROOT, "motion-renders");
const MEDIA_ROOT = path.join(LOCAL_WORK_ROOT, "motion-media");
const MOTION_LOG_PATH = path.join(LOCAL_WORK_ROOT, "motion-render.log");
const MAX_BODY_BYTES = 48 * 1024 * 1024;
const MAX_MEDIA_BINARY_BYTES = 10 * 1024 * 1024;
// 10 Mo binaires deviennent environ 13,4 Mo en base64 ; la requête JSON
// doit donc accepter cette expansion sans tronquer la data URL.
const MAX_MEDIA_BODY_BYTES = 16 * 1024 * 1024;
const MAX_MEDIA_DATA_URL_CHARS = 15 * 1024 * 1024;
const MOTION_RENDER_CONCURRENCY = Math.max(1, Math.min(2, Number.parseInt(process.env.REMOTION_RENDER_CONCURRENCY || "2", 10) || 2));
const MOTION_RENDER_RESOURCES = Object.freeze({ profile: "render", memoryMiB: 4096, cpuThreads: 3, locks: ["heavy-render"] });
const MOTION_MEDIA_ID_PATTERN = /^media-[a-f0-9-]{20,80}$/;
const MOTION_TEMPLATE_FORMATS = new Set(["9:16", "16:9"]);
const MOTION_TEMPLATE_BACKGROUND_MODES = new Set(["image-series", "video"]);
const TEMPLATE_LAYOUTS = new Set(["full-bleed", "detail-pair", "collage-three", "split-compare", "filmstrip", "annotated-card", "timeline", "proof-stats", "reveal-cta"]);
const TEMPLATE_MOTIONS = new Set(["cinematic-push", "detail-drift", "mosaic-assemble", "split-swipe", "film-roll", "focus-orbit", "timeline-sweep", "stat-punch", "curtain-reveal", "chapter-cascade", "occlusion-track", "material-flow", "echo-trail", "autopsy-peel", "trajectory-draw", "mirror-drift", "causal-rewind", "surface-scan", "radial-orbit", "gravity-pivot", "witness-lock", "seam-stitch"]);
const TEMPLATE_TRANSITIONS = new Set(["soft-dissolve", "vertical-wipe", "grid-pop", "side-swipe", "frame-flash", "focus-iris", "progress-wipe", "number-punch", "curtain-open", "chapter-fade", "occlusion-cover", "material-bloom", "echo-offset", "layer-peel", "path-draw", "mirror-snap", "causal-rewind", "surface-wipe", "radial-collapse", "gravity-turn", "witness-swap", "seam-join"]);
const TEMPLATE_EFFECTS = new Set(["story-contrast", "product-clean", "local-warm", "tutorial-blueprint", "transformation-flash", "data-grid", "testimonial-glow", "travel-film", "estate-editorial", "recipe-macro", "fitness-pulse", "launch-neon", "portal-depth", "material-ink", "temporal-echo", "xray-blueprint", "trajectory-ink", "mirror-ghost", "causal-pulse", "surface-light", "radial-shards", "gravity-field", "object-lock", "seam-glow"]);
const TEMPLATE_AUTOMATION_MODES = new Set(["standard-story", "occlusion-portal", "material-reveal", "temporal-echo", "visual-autopsy", "trajectory-map", "mirror-future", "causal-loop", "surface-scan", "radial-recompose", "gravity-shift", "object-witness", "seam-stitch"]);
const DYNAMIC_TEXT_TEMPLATE_IDS = new Set(["clean-captions", "karaoke-highlight", "hook-impact", "keyword-punch", "advice-card", "cta-final"]);
const DYNAMIC_TEXT_SAFE_ZONES = new Set(["upper", "center", "lower"]);
const DYNAMIC_TEXT_ENTER_EFFECTS = new Set(["fade-up", "pop", "slide-left", "typewriter", "card", "badge"]);
const DYNAMIC_TEXT_ACTIVE_EFFECTS = new Set(["none", "highlight-word", "keyword-punch", "card-pulse", "cta-pulse"]);
const QUIZ_VIDEO_TEMPLATE_IDS = new Set(["africa-flags-mosaic", "africa-flags-scanner", "africa-flags-scoreboard"]);
const QUIZ_VIDEO_VARIANTS = new Set(["mosaic-pop", "scanner-reveal", "score-punch"]);
const QUIZ_VIDEO_COUNTRY_IDS = new Set(["ghana", "senegal", "nigeria"]);
const QUIZ_VIDEO_COUNTRY_DEFAULTS = {
  ghana: { name: "Ghana", title: "Quiz drapeaux d’Afrique · Ghana", hook: "Tu reconnais ce drapeau ?", question: "Quel pays correspond à ce drapeau ?", options: ["Ghana", "Éthiopie", "Sénégal"], explanation: "Le Ghana se reconnaît à ses bandes rouge, jaune et verte, avec une étoile noire." },
  senegal: { name: "Sénégal", title: "Quiz drapeaux d’Afrique · Sénégal", hook: "Ce drapeau te dit quelque chose ?", question: "Quel pays possède ce drapeau ?", options: ["Sénégal", "Mali", "Cameroun"], explanation: "Le Sénégal possède trois bandes verticales verte, jaune et rouge, avec une étoile verte au centre." },
  nigeria: { name: "Nigeria", title: "Quiz drapeaux d’Afrique · Nigeria", hook: "À quel pays appartient ce drapeau ?", question: "Quel pays correspond à ce drapeau ?", options: ["Nigeria", "Niger", "Côte d’Ivoire"], explanation: "Le drapeau du Nigeria alterne trois bandes verticales : vert, blanc, vert." },
};
let bundlePromise;
let activeRender = false;

function readRecord(value) {
  return value && typeof value === "object" && !Array.isArray(value) ? value : {};
}

function clamp(value, min, max, fallback) {
  const number = Number(value);
  return Number.isFinite(number) ? Math.min(max, Math.max(min, number)) : fallback;
}

function safeText(value, fallback, max) {
  return typeof value === "string" ? value.trim().slice(0, max) : fallback;
}

export function motionRequestId(request) {
  const raw = Array.isArray(request?.headers?.["x-track-request-id"])
    ? request.headers["x-track-request-id"][0]
    : request?.headers?.["x-track-request-id"];
  const requestId = safeText(raw, "", 120);
  return /^[a-z0-9-]{8,120}$/i.test(requestId) ? requestId : `motion-${randomUUID()}`;
}

export async function logMotionRenderRejection({ requestId, reason, status = 429 }) {
  await writeMotionLog("rejected", { requestId, status, reason });
}

async function writeMotionLog(event, details = {}) {
  const entry = JSON.stringify({ at: new Date().toISOString(), scope: "motion-render", event, ...details });
  try {
    await mkdir(path.dirname(MOTION_LOG_PATH), { recursive: true });
    await appendFile(MOTION_LOG_PATH, `${entry}\n`, "utf8");
  } catch {
    // Les diagnostics ne doivent jamais empêcher un rendu local.
  }
}

function sanitizeDraft(value) {
  const input = readRecord(value);
  const durationSeconds = Math.round(clamp(input.durationSeconds, 5, 180, 30));
  const imageMode = input.imageMode === "provided-images" ? "provided-images" : "fixed-cadence";
  const format = MOTION_TEMPLATE_FORMATS.has(input.format) ? input.format : "9:16";
  const backgroundMode = MOTION_TEMPLATE_BACKGROUND_MODES.has(input.backgroundMode) ? input.backgroundMode : "image-series";
  const backgroundVideoAssetId = safeText(input.backgroundVideoAssetId, "", 180);
  const backgroundVideoDurationSeconds = Math.min(180, Math.max(0, Number(input.backgroundVideoDurationSeconds) || 0));
  const voiceAssetId = safeText(input.voiceAssetId, "", 180);
  const slots = Array.isArray(input.slots) ? input.slots : [];
  const templateId = safeText(input.templateId, "visual-story-chronological", 120);
  const hasVideoBackground = backgroundMode === "video" && Boolean(backgroundVideoAssetId);
  const providedSlots = slots.filter((slot) => {
    const normalizedSlot = readRecord(slot);
    return Boolean(safeText(normalizedSlot.mediaId, "", 180)) || (hasVideoBackground && Boolean(safeText(normalizedSlot.caption, "", 240)));
  });
  if (imageMode === "provided-images" && providedSlots.length < 1 && !(backgroundMode === "video" && backgroundVideoAssetId)) {
    throw Object.assign(new Error("Fournissez au moins une image pour le rendu final."), { statusCode: 422 });
  }
  if (templateId === "audio-centered-cards" && !voiceAssetId) throw Object.assign(new Error("Fournissez un audio ou une narration pour ce template."), { statusCode: 422 });
  if (backgroundMode === "video" && (!backgroundVideoAssetId || backgroundVideoDurationSeconds <= 0)) throw Object.assign(new Error("Réimportez la vidéo de fond pour vérifier sa durée et pouvoir la boucler."), { statusCode: 422 });
  const expectedImageCount = hasVideoBackground ? Math.max(1, providedSlots.length) : imageMode === "provided-images" ? Math.max(1, providedSlots.length) : Math.max(1, Math.round(durationSeconds * 2));
  const sourceSlots = imageMode === "provided-images" || hasVideoBackground ? providedSlots : Array.from({ length: expectedImageCount }, (_, index) => slots[index]);
  const normalizedSlots = Array.from({ length: expectedImageCount }, (_, index) => {
    const slot = readRecord(sourceSlots[index]);
    const width = Math.max(0, Math.round(Number(slot.width) || 0));
    const height = Math.max(0, Math.round(Number(slot.height) || 0));
    return {
      id: safeText(slot.id, `template-slot-${String(index + 1).padStart(3, "0")}`, 120),
      index: index + 1,
      role: safeText(slot.role, `image ${index + 1}`, 120),
      caption: safeText(slot.caption, "", 240),
      mediaId: safeText(slot.mediaId, "", 180),
      mediaName: safeText(slot.mediaName, "", 180),
      width,
      height,
      aspectRatio: width && height ? Number((width / height).toFixed(4)) : 0,
      cropMode: slot.cropMode === "contain" ? "contain" : "cover",
    };
  });
  if (templateId === "audio-centered-cards" && !normalizedSlots.some((slot) => Boolean(slot.caption))) throw Object.assign(new Error("Ajoutez au moins un texte sur une carte avant le rendu."), { statusCode: 422 });
  return {
    version: 5,
    templateId,
    title: safeText(input.title, "Vidéo Motion sans titre", 160),
    durationSeconds,
    format,
    imageMode,
    backgroundMode,
    backgroundVideoAssetId,
    backgroundVideoName: safeText(input.backgroundVideoName, "", 180),
    backgroundVideoDurationSeconds,
    showSubtitles: input.showSubtitles !== false,
    subtitle: safeText(input.subtitle, "", 600),
    accent: /^#[0-9a-f]{6}$/i.test(String(input.accent || "")) ? String(input.accent) : "#ff426d",
    background: /^#[0-9a-f]{6}$/i.test(String(input.background || "")) ? String(input.background) : "#101828",
    slots: normalizedSlots,
    voiceAssetId,
    voiceName: safeText(input.voiceName, "", 180),
    automationText: safeText(input.automationText, "", 180),
    automationAnchor: safeText(input.automationAnchor, "", 180),
    automationVariant: Math.round(clamp(input.automationVariant, 1, 3, 1)),
    updatedAt: new Date().toISOString(),
  };
}

function sanitizeTemplate(value, draft) {
  const input = readRecord(value);
  const layout = TEMPLATE_LAYOUTS.has(input.layout) ? input.layout : "full-bleed";
  const motion = TEMPLATE_MOTIONS.has(input.motion) ? input.motion : "cinematic-push";
  const transition = TEMPLATE_TRANSITIONS.has(input.transition) ? input.transition : "soft-dissolve";
  const effect = TEMPLATE_EFFECTS.has(input.effect) ? input.effect : "story-contrast";
  const rawProfile = readRecord(input.motionProfile);
  const motionProfile = {
    id: safeText(rawProfile.id, "choreography-fallback", 80),
    label: safeText(rawProfile.label, "axe neutre", 120),
    x: clamp(rawProfile.x, -1, 1, 0),
    y: clamp(rawProfile.y, -1, 1, 0),
    intensity: clamp(rawProfile.intensity, .7, 1.25, 1),
    tempo: clamp(rawProfile.tempo, .7, 1.3, 1),
    phase: clamp(rawProfile.phase, 0, 1, 0),
  };
  const rawAutomation = readRecord(input.automation);
  const rawInputs = Array.isArray(rawAutomation.inputs) ? rawAutomation.inputs : [];
  const rawParameters = Array.isArray(rawAutomation.parameters) ? rawAutomation.parameters : [];
  const rawOutputs = Array.isArray(rawAutomation.outputs) ? rawAutomation.outputs : [];
  const automationMode = TEMPLATE_AUTOMATION_MODES.has(rawAutomation.mode) ? rawAutomation.mode : "standard-story";
  const roles = Array.isArray(input.imageRoles) ? input.imageRoles.filter((role) => typeof role === "string").slice(0, 20) : [];
  return {
    id: safeText(input.id, draft.templateId, 120),
    name: safeText(input.name, "Template Motion", 160),
    categoryId: safeText(input.categoryId, "hooks-story", 80),
    categoryName: safeText(input.categoryName, "Hooks & récit", 120),
    layout,
    motion,
    motionProfile,
    transition,
    effect,
    description: safeText(input.description, "Template vertical automatisé.", 400),
    imageRoles: roles.length ? roles : ["visuel", "détail", "résultat"],
    defaultAccent: /^#[0-9a-f]{6}$/i.test(String(input.defaultAccent || "")) ? String(input.defaultAccent) : draft.accent,
    defaultBackground: /^#[0-9a-f]{6}$/i.test(String(input.defaultBackground || "")) ? String(input.defaultBackground) : draft.background,
    tags: Array.isArray(input.tags) ? input.tags.filter((tag) => typeof tag === "string").slice(0, 20) : [],
    automation: {
      mode: automationMode,
      label: safeText(rawAutomation.label, "Storyboard piloté", 120),
      shortDescription: safeText(rawAutomation.shortDescription, "Recette visuelle automatisée.", 300),
      level: ["direct", "guided", "advanced"].includes(rawAutomation.level) ? rawAutomation.level : "direct",
      trigger: safeText(rawAutomation.trigger, "Changement de slot", 180),
      inputs: rawInputs.filter((item) => typeof item === "string").slice(0, 8).map((item) => safeText(item, "", 120)),
      parameters: rawParameters.filter((item) => typeof item === "string").slice(0, 12).map((item) => safeText(item, "", 120)),
      outputs: rawOutputs.filter((item) => typeof item === "string").slice(0, 8).map((item) => safeText(item, "", 120)),
      batchable: rawAutomation.batchable !== false,
      estimatedManualActions: Math.round(clamp(rawAutomation.estimatedManualActions, 0, 99, 3)),
    },
  };
}

function dynamicTextCuesFromText(text, durationSeconds) {
  const words = (safeText(text, "", 5000).match(/\S+/g) || []).slice(0, 400);
  const durationUs = Math.max(1, Math.round(durationSeconds * 1_000_000));
  const slotUs = Math.max(1, Math.floor(durationUs / Math.max(1, words.length)));
  return words.slice(0, 400).map((word, index) => ({
    id: "cue-" + String(index + 1).padStart(4, "0"),
    text: word,
    startUs: Math.min(durationUs - 1, index * slotUs),
    durationUs: index === words.length - 1 ? Math.max(1, durationUs - index * slotUs) : slotUs,
    role: index === 0 ? "important" : /\d|%|€|\$/.test(word) ? "number" : index >= Math.max(0, words.length - 3) ? "cta" : word.length >= 7 ? "important" : "normal",
    emphasis: index === 0 || /\d|%|€|\$/.test(word) || index >= Math.max(0, words.length - 3) || word.length >= 7,
  }));
}

function sanitizeDynamicTextDraft(value) {
  const input = readRecord(value);
  const durationSeconds = Math.round(clamp(input.durationSeconds, 3, 180, 30));
  const text = safeText(input.text, "", 5000);
  const rawCues = Array.isArray(input.cues) ? input.cues : [];
  const cues = rawCues.length
    ? rawCues.slice(0, 400).flatMap((cue, index) => {
      const item = readRecord(cue);
      const word = safeText(item.text, "", 160);
       const requestedDurationUs = Math.round(Number(item.durationUs));
       const totalDurationUs = Math.max(1, Math.round(durationSeconds * 1_000_000));
       if (!word || !Number.isFinite(requestedDurationUs) || requestedDurationUs < 1) return [];
       const startUs = Math.min(totalDurationUs - 1, Math.max(0, Math.round(Number(item.startUs) || 0)));
       const durationUs = Math.min(requestedDurationUs, totalDurationUs - startUs);
       if (durationUs < 1) return [];
       return [{ id: "cue-" + String(index + 1).padStart(4, "0"), text: word, startUs, durationUs, role: ["important", "number", "cta"].includes(item.role) ? item.role : "normal", emphasis: item.emphasis === true }];
    })
    : dynamicTextCuesFromText(text, durationSeconds);
  if (!text || !cues.length) throw Object.assign(new Error("Saisissez un texte synchronisé avant le rendu."), { statusCode: 422 });
  return {
    version: 1,
    templateId: safeText(input.templateId, "clean-captions", 80),
    title: safeText(input.title, "Texte dynamique sans titre", 160),
    text,
    durationSeconds,
    cues,
    showProgress: input.showProgress !== false,
    accentColor: /^#[0-9a-f]{6}$/i.test(String(input.accentColor || "")) ? String(input.accentColor) : "#c9f467",
    backgroundColor: /^#[0-9a-f]{6}$/i.test(String(input.backgroundColor || "")) ? String(input.backgroundColor) : "#111827",
    updatedAt: new Date().toISOString(),
  };
}

function sanitizeDynamicTextTemplate(value, draft) {
  const input = readRecord(value);
  return {
    id: DYNAMIC_TEXT_TEMPLATE_IDS.has(input.id) ? input.id : draft.templateId,
    version: 1,
    name: safeText(input.name, "Sous-titre propre", 160),
    description: safeText(input.description, "Texte dynamique vertical.", 400),
    useCase: safeText(input.useCase, "Texte synchronisé.", 240),
    safeZone: DYNAMIC_TEXT_SAFE_ZONES.has(input.safeZone) ? input.safeZone : "lower",
    maxLines: Number(input.maxLines) === 1 ? 1 : 2,
    fontSize: Math.round(clamp(input.fontSize, 28, 120, 54)),
    fontWeight: Math.round(clamp(input.fontWeight, 400, 900, 700)),
    letterSpacing: clamp(input.letterSpacing, -2, 8, 0),
    primaryColor: /^#[0-9a-f]{6}$/i.test(String(input.primaryColor || "")) ? String(input.primaryColor) : "#ffffff",
    accentColor: draft.accentColor,
    backgroundColor: draft.backgroundColor,
    enterEffect: DYNAMIC_TEXT_ENTER_EFFECTS.has(input.enterEffect) ? input.enterEffect : "fade-up",
    activeEffect: DYNAMIC_TEXT_ACTIVE_EFFECTS.has(input.activeEffect) ? input.activeEffect : "highlight-word",
    capcutEditable: input.capcutEditable !== false,
    tags: Array.isArray(input.tags) ? input.tags.filter((tag) => typeof tag === "string").slice(0, 20) : [],
  };
}

function estimateDynamicTextLines(draft, template) {
  const before = template.maxLines === 1 ? 2 : 3;
  const after = template.maxLines === 1 ? 3 : 4;
  const charsPerLine = Math.max(8, Math.floor(900 / (template.fontSize * 0.5)));
  let maximum = 1;
  draft.cues.forEach((_cue, index) => {
    const start = Math.max(0, index - before);
    const end = Math.min(draft.cues.length, index + after);
    const visibleText = draft.cues.slice(start, end).map((cue) => cue.text).join(" ");
    maximum = Math.max(maximum, Math.ceil(visibleText.length / charsPerLine));
  });
  return maximum;
}

function sanitizeQuizVideoDraft(value) {
  const input = readRecord(value);
  const countryId = QUIZ_VIDEO_COUNTRY_IDS.has(input.countryId) ? input.countryId : "ghana";
  const country = QUIZ_VIDEO_COUNTRY_DEFAULTS[countryId];
  const durationSeconds = Math.round(clamp(input.durationSeconds, 5, 15, 5));
  const options = Array.isArray(input.options) ? input.options.slice(0, 3).map((option, index) => safeText(option, country.options[index] || `Option ${index + 1}`, 80)) : country.options.slice();
  while (options.length < 3) options.push(country.options[options.length] || `Option ${options.length + 1}`);
  return {
    version: 1,
    templateId: safeText(input.templateId, "africa-flags-mosaic", 100),
    countryId,
    title: safeText(input.title, country.title, 160),
    hook: safeText(input.hook, country.hook, 120),
    question: safeText(input.question, country.question, 220),
    options,
    correctIndex: Math.round(clamp(input.correctIndex, 0, 2, 0)),
    explanation: safeText(input.explanation, country.explanation, 320),
    durationSeconds,
    updatedAt: safeText(input.updatedAt, new Date().toISOString(), 40),
  };
}

function sanitizeQuizVideoTemplate(value) {
  const input = readRecord(value);
  const id = QUIZ_VIDEO_TEMPLATE_IDS.has(input.id) ? input.id : "africa-flags-mosaic";
  const defaults = id === "africa-flags-scanner"
    ? { name: "Scanner national", variant: "scanner-reveal", background: "#0b2030", accent: "#65e6cf", secondary: "#4e8cff" }
    : id === "africa-flags-scoreboard"
      ? { name: "Scoreboard express", variant: "score-punch", background: "#24152b", accent: "#ff7b54", secondary: "#9e7bff" }
      : { name: "Mosaïque éclat", variant: "mosaic-pop", background: "#12182d", accent: "#f8c84e", secondary: "#ee5b4d" };
  return {
    id,
    version: 1,
    subject: "africa-flags",
    subjectLabel: "DRAPEAUX D’AFRIQUE",
    name: safeText(input.name, defaults.name, 160),
    description: safeText(input.description, "Quiz vertical spécifique.", 300),
    animationVariant: QUIZ_VIDEO_VARIANTS.has(input.animationVariant) ? input.animationVariant : defaults.variant,
    backgroundColor: /^#[0-9a-f]{6}$/i.test(String(input.backgroundColor || "")) ? String(input.backgroundColor) : defaults.background,
    accentColor: /^#[0-9a-f]{6}$/i.test(String(input.accentColor || "")) ? String(input.accentColor) : defaults.accent,
    secondaryColor: /^#[0-9a-f]{6}$/i.test(String(input.secondaryColor || "")) ? String(input.secondaryColor) : defaults.secondary,
    tags: Array.isArray(input.tags) ? input.tags.filter((tag) => typeof tag === "string").slice(0, 12) : ["drapeaux", "Afrique", "quiz"],
  };
}

async function getServeUrl() {
  if (!bundlePromise) bundlePromise = withResourceLease(MOTION_RENDER_RESOURCES, () => bundle({ entryPoint: ENTRY_POINT, outDir: path.join(RENDER_ROOT, "bundle") }));
  return bundlePromise;
}

function ffmpegCommand() {
  return ffmpegStatic || "ffmpeg";
}

function validateOutput(filePath, expectedWidth, expectedHeight, expectedDuration) {
  const probe = spawnSync(ffmpegCommand(), ["-hide_banner", "-i", filePath], { encoding: "utf8", windowsHide: true, timeout: 30_000 });
  if (probe.error) throw probe.error;
  const output = `${probe.stdout || ""}\n${probe.stderr || ""}`;
  const dimensions = output.match(/Video:[^\r\n]*?(\d{3,5})x(\d{3,5})/i);
  if (!dimensions || Number(dimensions[1]) !== expectedWidth || Number(dimensions[2]) !== expectedHeight) throw new Error(`Résolution inattendue : attendu ${expectedWidth}×${expectedHeight}.`);
  const duration = output.match(/Duration:\s*(\d+):(\d+):(\d+(?:\.\d+)?)/i);
  if (duration) {
    const actual = Number(duration[1]) * 3600 + Number(duration[2]) * 60 + Number(duration[3]);
    if (Math.abs(actual - expectedDuration) > 0.08) throw new Error(`Durée inattendue : attendu ${expectedDuration} s.`);
  }
  const decode = spawnSync(ffmpegCommand(), ["-hide_banner", "-loglevel", "error", "-i", filePath, "-frames:v", "1", "-f", "null", "-"], { encoding: "utf8", windowsHide: true, timeout: 30_000 });
  if (decode.status !== 0) throw new Error("Le MP4 produit est illisible.");
}

async function readBody(request, maxBytes = MAX_BODY_BYTES, message = "La configuration dépasse 48 Mo.") {
  const chunks = [];
  let size = 0;
  for await (const chunk of request) {
    size += chunk.length;
    if (size > maxBytes) throw Object.assign(new Error(message), { statusCode: 413 });
    chunks.push(chunk);
  }
  return Buffer.concat(chunks).toString("utf8");
}

function projectHash(projectId) {
  return createHash("sha256").update(projectId).digest("hex").slice(0, 32);
}

function mediaPaths(assetId) {
  return { data: path.join(MEDIA_ROOT, `${assetId}.bin`), meta: path.join(MEDIA_ROOT, `${assetId}.json`) };
}

function motionMediaError(index, reason) {
  return Object.assign(new Error(`L’image ${index + 1} ${reason}. Réimportez-la avant le rendu.`), { statusCode: 422 });
}

async function assertDraftMediaReady(projectId, draft) {
  const expectedProjectHash = projectHash(projectId);
  for (const [index, slot] of draft.slots.entries()) {
    if (!slot.mediaId && draft.backgroundMode === "video" && draft.backgroundVideoAssetId) continue;
    if (!slot.mediaId && draft.imageMode === "provided-images") continue;
    if (!MOTION_MEDIA_ID_PATTERN.test(slot.mediaId)) throw motionMediaError(index, "est manquante ou son identifiant est invalide");
    try {
      const paths = mediaPaths(slot.mediaId);
      const [info, metadataRaw] = await Promise.all([stat(paths.data), readFile(paths.meta, "utf8")]);
      const metadata = readRecord(JSON.parse(metadataRaw));
      const mimeType = safeText(metadata.mimeType, "", 80);
      if (!info.isFile() || info.size < 1 || info.size > MAX_MEDIA_BINARY_BYTES) throw motionMediaError(index, "est illisible ou dépasse la limite autorisée");
      if (metadata.assetId !== slot.mediaId || metadata.projectIdHash !== expectedProjectHash || !/^image\/(?:png|jpeg|webp)$/.test(mimeType)) throw motionMediaError(index, "n’est pas disponible pour ce projet");
    } catch (error) {
      if (Number(error?.statusCode) === 422) throw error;
      throw motionMediaError(index, "est introuvable");
    }
  }
  if (draft.backgroundMode !== "video" && !draft.slots.some((slot) => Boolean(slot.mediaId))) {
    throw Object.assign(new Error("Fournissez au moins une image pour le template Motion."), { statusCode: 422 });
  }
  if (draft.backgroundMode === "video") {
    if (!MOTION_MEDIA_ID_PATTERN.test(draft.backgroundVideoAssetId)) throw Object.assign(new Error("Le fond vidéo est sélectionné mais aucun fichier vidéo valide n’est fourni."), { statusCode: 422 });
    try {
      const paths = mediaPaths(draft.backgroundVideoAssetId);
      const [info, metadataRaw] = await Promise.all([stat(paths.data), readFile(paths.meta, "utf8")]);
      const metadata = readRecord(JSON.parse(metadataRaw));
      const mimeType = safeText(metadata.mimeType, "", 80);
      if (!info.isFile() || info.size < 1 || info.size > MAX_MEDIA_BINARY_BYTES || metadata.assetId !== draft.backgroundVideoAssetId || metadata.projectIdHash !== expectedProjectHash || !/^video\/(?:mp4|webm)$/.test(mimeType)) {
        throw Object.assign(new Error("Le fond vidéo n’est pas disponible pour ce projet."), { statusCode: 422 });
      }
    } catch (error) {
      if (Number(error?.statusCode) === 422) throw error;
      throw Object.assign(new Error("Le fond vidéo est introuvable. Réimportez-le avant le rendu."), { statusCode: 422 });
    }
  }
  if (draft.voiceAssetId) {
    if (!MOTION_MEDIA_ID_PATTERN.test(draft.voiceAssetId)) throw Object.assign(new Error("L’audio fourni a un identifiant invalide."), { statusCode: 422 });
    try {
      const paths = mediaPaths(draft.voiceAssetId);
      const [info, metadataRaw] = await Promise.all([stat(paths.data), readFile(paths.meta, "utf8")]);
      const metadata = readRecord(JSON.parse(metadataRaw));
      const mimeType = safeText(metadata.mimeType, "", 80);
      if (!info.isFile() || info.size < 1 || info.size > MAX_MEDIA_BINARY_BYTES || metadata.assetId !== draft.voiceAssetId || metadata.projectIdHash !== expectedProjectHash || !/^audio\/(?:mpeg|wav|x-wav|ogg|aac|mp4|x-m4a)$/.test(mimeType)) {
        throw Object.assign(new Error("L’audio n’est pas disponible pour ce projet."), { statusCode: 422 });
      }
    } catch (error) {
      if (Number(error?.statusCode) === 422) throw error;
      throw Object.assign(new Error("L’audio est introuvable. Réimportez-le avant le rendu."), { statusCode: 422 });
    }
  }
}

function renderMetaPath(renderId) {
  return path.join(RENDER_ROOT, `${renderId}.json`);
}

export function getMotionRenderPath(renderId) {
  if (!/^dynamic-text-\d+-[a-f0-9]{8}$/.test(String(renderId || ""))) {
    throw new Error("Identifiant de rendu Texte dynamique invalide.");
  }
  return path.join(RENDER_ROOT, `${renderId}.mp4`);
}

export function getMotionRenderMetadataPath(renderId) {
  if (!/^dynamic-text-\d+-[a-f0-9]{8}$/.test(String(renderId || ""))) {
    throw new Error("Identifiant de rendu Texte dynamique invalide.");
  }
  return renderMetaPath(renderId);
}

function decodeMediaDataUrl(value) {
  const match = /^data:(image\/(?:png|jpeg|jpg|webp)|video\/(?:mp4|webm)|audio\/(?:mpeg|wav|x-wav|ogg|aac|mp4|x-m4a));base64,([a-z0-9+/=\r\n]+)$/i.exec(value);
  if (!match) throw Object.assign(new Error("Format média non pris en charge. Utilisez PNG, JPEG, WebP, MP4, WebM ou audio MP3/WAV/M4A."), { statusCode: 400 });
  const data = Buffer.from(match[2], "base64");
  if (!data.length || data.length > MAX_MEDIA_BINARY_BYTES) throw Object.assign(new Error("Média trop volumineux (10 Mo maximum)."), { statusCode: 413 });
  return { mimeType: match[1].toLowerCase() === "image/jpg" ? "image/jpeg" : match[1].toLowerCase(), data };
}

export async function createMotionMediaRequest(request) {
  const payload = readRecord(JSON.parse(await readBody(request, MAX_MEDIA_BODY_BYTES, "La requête média dépasse 16 Mo.")));
  const projectId = safeText(payload.projectId, "", 120);
  if (!projectId) return { status: 400, body: { error: "Projet Studio obligatoire." } };
  const dataUrl = typeof payload.dataUrl === "string" ? payload.dataUrl.trim() : "";
  if (dataUrl.length > MAX_MEDIA_DATA_URL_CHARS) throw Object.assign(new Error("Média trop volumineux (10 Mo maximum)."), { statusCode: 413 });
  const decoded = decodeMediaDataUrl(dataUrl);
  const assetId = `media-${randomUUID()}`;
  const paths = mediaPaths(assetId);
  await mkdir(MEDIA_ROOT, { recursive: true });
  try {
    await writeFile(paths.data, decoded.data);
    await writeFile(paths.meta, JSON.stringify({ assetId, projectIdHash: projectHash(projectId), fileName: safeText(payload.fileName, `${assetId}.img`, 180), mimeType: decoded.mimeType, width: Math.max(0, Math.round(Number(payload.width) || 0)), height: Math.max(0, Math.round(Number(payload.height) || 0)), createdAt: new Date().toISOString() }), "utf8");
  } catch (error) {
    await Promise.all([rm(paths.data, { force: true }).catch(() => undefined), rm(paths.meta, { force: true }).catch(() => undefined)]);
    throw error;
  }
  return { status: 200, body: { assetId, url: `${LOCAL_VIDEO_ORIGIN}/api/motion/media/${assetId}?projectId=${encodeURIComponent(projectId)}` } };
}

export async function deleteMotionMediaRequest(request) {
  const url = new URL(request.url || "/", "http://127.0.0.1");
  const match = /^\/api\/motion\/media\/(media-[a-f0-9-]{20,80})$/.exec(url.pathname);
  if (!match) return { status: 404, body: { error: "Image Motion introuvable." } };
  const requestedProject = url.searchParams.get("projectId")?.trim();
  if (!requestedProject) return { status: 400, body: { error: "Projet Studio obligatoire pour supprimer le média." } };
  const paths = mediaPaths(match[1]);
  try {
    const metadataRaw = await readFile(paths.meta, "utf8");
    const metadata = readRecord(JSON.parse(metadataRaw));
    if (metadata.projectIdHash !== projectHash(requestedProject)) return { status: 404, body: { error: "Image Motion introuvable." } };
  } catch {
    return { status: 404, body: { error: "Image Motion introuvable." } };
  }
  await Promise.all([rm(paths.data, { force: true }), rm(paths.meta, { force: true })]);
  return { status: 200, body: { deleted: match[1] } };
}

export async function serveMotionMedia(request, response) {
  const url = new URL(request.url || "/", "http://127.0.0.1");
  const match = /^\/api\/motion\/media\/(media-[a-f0-9-]{20,80})$/.exec(url.pathname);
  if (!match || request.method !== "GET") return false;
  const paths = mediaPaths(match[1]);
  try {
    const [info, metadataRaw] = await Promise.all([stat(paths.data), readFile(paths.meta, "utf8")]);
    const metadata = readRecord(JSON.parse(metadataRaw));
    const requestedProject = url.searchParams.get("projectId")?.trim();
    if (!requestedProject) throw Object.assign(new Error("Projet Studio obligatoire pour accéder au média."), { statusCode: 400 });
    if (metadata.projectIdHash !== projectHash(requestedProject)) throw new Error("Média introuvable.");
    const fileName = safeText(metadata.fileName, `${match[1]}.img`, 180).replace(/[\\/\r\n"]+/g, "_") || `${match[1]}.img`;
    const contentDisposition = url.searchParams.get("download") === "1"
      ? `attachment; filename*=UTF-8''${encodeURIComponent(fileName)}`
      : "inline";
    response.writeHead(200, { "Content-Type": safeText(metadata.mimeType, "application/octet-stream", 80), "Content-Length": String(info.size), "Content-Disposition": contentDisposition, "X-Content-Type-Options": "nosniff", "Cache-Control": "private, max-age=31536000, immutable", ...localCorsHeaders(request.headers, "GET, OPTIONS") });
    createReadStream(paths.data).pipe(response);
  } catch (error) {
    const status = Number(error?.statusCode) || 404;
    response.writeHead(status, { "Content-Type": "application/json; charset=utf-8", ...localCorsHeaders(request.headers, "GET, OPTIONS") });
    response.end(JSON.stringify({ error: status === 400 ? "Projet Studio obligatoire pour accéder au média." : "Image Motion introuvable." }));
  }
  return true;
}

export async function renderVisualStoryRequest(request) {
  const requestId = motionRequestId(request);
  if (activeRender) {
    await logMotionRenderRejection({ requestId, reason: "render-already-active" });
    return { status: 429, body: { error: "Un rendu Remotion est déjà en cours. Réessayez après sa fin.", requestId } };
  }
  activeRender = true;
  const startedAt = Date.now();
  let projectId = "";
  let draft;
  let quality = "";
  let renderId = "";
  let outputPath = "";
  let renderMetadataPath = "";
  try {
    const payload = readRecord(JSON.parse(await readBody(request)));
    projectId = safeText(payload.projectId, "", 120);
    if (!projectId) {
      await writeMotionLog("rejected", { requestId, status: 400, reason: "missing-project" });
      return { status: 400, body: { error: "Projet Studio obligatoire.", requestId } };
    }
    draft = sanitizeDraft(payload.draft);
    const template = sanitizeTemplate(payload.template, draft);
    await assertDraftMediaReady(projectId, draft);
    quality = payload.quality === "preview" ? "preview" : "final";
    const scale = quality === "preview" ? 0.5 : 1;
    const baseWidth = draft.format === "16:9" ? 1920 : 1080;
    const baseHeight = draft.format === "16:9" ? 1080 : 1920;
    const width = Math.round(baseWidth * scale);
    const height = Math.round(baseHeight * scale);
    await mkdir(RENDER_ROOT, { recursive: true });
    renderId = `template-${Date.now()}-${randomUUID().slice(0, 8)}`;
    outputPath = path.join(RENDER_ROOT, `${renderId}.mp4`);
    renderMetadataPath = renderMetaPath(renderId);
    await writeMotionLog("started", { requestId, renderId, projectIdHash: projectHash(projectId), imageMode: draft.imageMode, imageCount: draft.slots.length, durationSeconds: draft.durationSeconds, quality });
    const serveUrl = await getServeUrl();
    const inputProps = { draft, template, mediaBaseUrl: `${LOCAL_VIDEO_ORIGIN}/api/motion/media?projectId=${encodeURIComponent(projectId)}` };
    const browserOptions = resolveRemotionBrowserOptions();
    const composition = await selectComposition({ serveUrl, id: "TemplateVideo", inputProps, ...browserOptions });
    await withResourceLease(MOTION_RENDER_RESOURCES, () => renderMedia({ composition, serveUrl, codec: "h264", outputLocation: outputPath, inputProps, scale, overwrite: true, concurrency: MOTION_RENDER_CONCURRENCY, chromiumOptions: { gl: "angle" }, videoBitrate: quality === "preview" ? "4M" : "10M", ...browserOptions }));
    validateOutput(outputPath, width, height, draft.durationSeconds);
    const info = await stat(outputPath);
    const safeTitle = draft.title.replace(/[^a-z0-9-_]+/gi, "-").replace(/-+/g, "-").replace(/^-|-$/g, "").slice(0, 48) || "track-video";
    const fileName = `${safeTitle}-${draft.format.replace(":", "x")}-${draft.durationSeconds}s-${quality}.mp4`;
    await writeFile(renderMetadataPath, JSON.stringify({ renderId, fileName, projectIdHash: projectHash(projectId), createdAt: new Date().toISOString() }), "utf8");
    const fileUrl = `${LOCAL_VIDEO_ORIGIN}/api/motion/files/${renderId}?projectId=${encodeURIComponent(projectId)}`;
    await writeMotionLog("completed", { requestId, renderId, projectIdHash: projectHash(projectId), imageMode: draft.imageMode, imageCount: draft.slots.length, durationSeconds: draft.durationSeconds, quality, size: info.size, durationMs: Date.now() - startedAt });
    return { status: 200, body: { renderId, fileName, size: info.size, width, height, quality, durationSeconds: draft.durationSeconds, downloadUrl: `${fileUrl}&download=1`, previewUrl: fileUrl, requestId } };
  } catch (error) {
    await Promise.all([
      outputPath ? rm(outputPath, { force: true }).catch(() => undefined) : Promise.resolve(),
      renderMetadataPath ? rm(renderMetadataPath, { force: true }).catch(() => undefined) : Promise.resolve(),
    ]);
    const status = Number(error?.statusCode) || (error instanceof SyntaxError ? 400 : 500);
    const message = error instanceof Error ? error.message.slice(0, 1200) : "Le rendu Remotion a échoué.";
    await writeMotionLog("failed", { requestId, renderId, projectIdHash: projectId ? projectHash(projectId) : "", imageMode: draft?.imageMode || "", imageCount: draft?.slots?.length || 0, durationSeconds: draft?.durationSeconds || 0, quality, status, durationMs: Date.now() - startedAt, message });
    return { status, body: { error: message, requestId } };
  } finally {
    activeRender = false;
  }
}

export async function renderDynamicTextRequest(request) {
  const requestId = motionRequestId(request);
  if (activeRender) {
    await logMotionRenderRejection({ requestId, reason: "dynamic-text-render-already-active" });
    return { status: 429, body: { error: "Un rendu Remotion est déjà en cours. Réessayez après sa fin.", requestId } };
  }
  activeRender = true;
  const startedAt = Date.now();
  let projectId = "";
  let draft;
  let quality = "";
  let renderId = "";
  let outputPath = "";
  let renderMetadataPath = "";
  try {
    const payload = readRecord(JSON.parse(await readBody(request)));
    projectId = safeText(payload.projectId, "", 120);
    if (!projectId) {
      await writeMotionLog("rejected", { requestId, tool: "dynamic-text", status: 400, reason: "missing-project" });
      return { status: 400, body: { error: "Projet Studio obligatoire.", requestId } };
    }
    draft = sanitizeDynamicTextDraft(payload.draft);
    const template = sanitizeDynamicTextTemplate(payload.template, draft);
    if (estimateDynamicTextLines(draft, template) > template.maxLines) throw Object.assign(new Error("Le texte dépasse la limite de lignes du template choisi."), { statusCode: 422 });
    quality = payload.quality === "preview" ? "preview" : "final";
    const scale = quality === "preview" ? 0.5 : 1;
    const width = Math.round(1080 * scale);
    const height = Math.round(1920 * scale);
    await mkdir(RENDER_ROOT, { recursive: true });
    renderId = "dynamic-text-" + Date.now() + "-" + randomUUID().slice(0, 8);
    outputPath = path.join(RENDER_ROOT, renderId + ".mp4");
    renderMetadataPath = renderMetaPath(renderId);
    await writeMotionLog("started", { requestId, tool: "dynamic-text", renderId, projectIdHash: projectHash(projectId), wordCount: draft.cues.length, durationSeconds: draft.durationSeconds, quality });
    const serveUrl = await getServeUrl();
    const inputProps = { draft, template };
    const browserOptions = resolveRemotionBrowserOptions();
    const composition = await selectComposition({ serveUrl, id: "DynamicText", inputProps, ...browserOptions });
    await withResourceLease(MOTION_RENDER_RESOURCES, () => renderMedia({ composition, serveUrl, codec: "h264", outputLocation: outputPath, inputProps, scale, overwrite: true, concurrency: MOTION_RENDER_CONCURRENCY, chromiumOptions: { gl: "angle" }, videoBitrate: quality === "preview" ? "4M" : "10M", ...browserOptions }));
    validateOutput(outputPath, width, height, draft.durationSeconds);
    const info = await stat(outputPath);
    const safeTitle = draft.title.replace(/[^a-z0-9-_]+/gi, "-").replace(/-+/g, "-").replace(/^-|-$/g, "").slice(0, 48) || "texte-dynamique";
    const fileName = safeTitle + "-" + draft.durationSeconds + "s-" + quality + ".mp4";
    await writeFile(renderMetadataPath, JSON.stringify({ renderId, fileName, projectIdHash: projectHash(projectId), createdAt: new Date().toISOString() }), "utf8");
    const fileUrl = "http://127.0.0.1:8788/api/motion/files/" + renderId + "?projectId=" + encodeURIComponent(projectId);
    await writeMotionLog("completed", { requestId, tool: "dynamic-text", renderId, projectIdHash: projectHash(projectId), wordCount: draft.cues.length, durationSeconds: draft.durationSeconds, quality, size: info.size, durationMs: Date.now() - startedAt });
    return { status: 200, body: { renderId, fileName, size: info.size, width, height, quality, durationSeconds: draft.durationSeconds, downloadUrl: fileUrl + "&download=1", previewUrl: fileUrl, requestId } };
  } catch (error) {
    await Promise.all([
      outputPath ? rm(outputPath, { force: true }).catch(() => undefined) : Promise.resolve(),
      renderMetadataPath ? rm(renderMetadataPath, { force: true }).catch(() => undefined) : Promise.resolve(),
    ]);
    const status = Number(error?.statusCode) || (error instanceof SyntaxError ? 400 : 500);
    const message = error instanceof Error ? error.message.slice(0, 1200) : "Le rendu du texte dynamique a échoué.";
    await writeMotionLog("failed", { requestId, tool: "dynamic-text", renderId, projectIdHash: projectId ? projectHash(projectId) : "", wordCount: draft?.cues?.length || 0, durationSeconds: draft?.durationSeconds || 0, quality, status, durationMs: Date.now() - startedAt, message });
    return { status, body: { error: message, requestId } };
  } finally {
    activeRender = false;
  }
}

export async function renderQuizVideoRequest(request) {
  const requestId = motionRequestId(request);
  if (activeRender) {
    await logMotionRenderRejection({ requestId, reason: "quiz-video-render-already-active" });
    return { status: 429, body: { error: "Un rendu Remotion est déjà en cours. Réessayez après sa fin.", requestId } };
  }
  activeRender = true;
  const startedAt = Date.now();
  let projectId = "";
  let draft;
  let quality = "";
  let renderId = "";
  let outputPath = "";
  let renderMetadataPath = "";
  try {
    const payload = readRecord(JSON.parse(await readBody(request)));
    projectId = safeText(payload.projectId, "", 120);
    if (!projectId) return { status: 400, body: { error: "Projet Studio obligatoire.", requestId } };
    draft = sanitizeQuizVideoDraft(payload.draft);
    const template = sanitizeQuizVideoTemplate(payload.template);
    if (draft.question.length < 8 || draft.options.length !== 3 || draft.options.some((option) => option.length < 2) || draft.correctIndex < 0 || draft.correctIndex > 2 || draft.explanation.length < 12) {
      throw Object.assign(new Error("Le quiz est incomplet : question, trois options, réponse correcte et explication sont obligatoires."), { statusCode: 422 });
    }
    quality = payload.quality === "preview" ? "preview" : "final";
    const scale = quality === "preview" ? 0.5 : 1;
    const width = Math.round(1080 * scale);
    const height = Math.round(1920 * scale);
    await mkdir(RENDER_ROOT, { recursive: true });
    renderId = `quiz-video-${Date.now()}-${randomUUID().slice(0, 8)}`;
    outputPath = path.join(RENDER_ROOT, `${renderId}.mp4`);
    renderMetadataPath = renderMetaPath(renderId);
    await writeMotionLog("started", { requestId, tool: "quiz-video", renderId, projectIdHash: projectHash(projectId), templateId: template.id, durationSeconds: draft.durationSeconds, keyframeCount: 9, quality });
    const serveUrl = await getServeUrl();
    const inputProps = { draft, template };
    const browserOptions = resolveRemotionBrowserOptions();
    const composition = await selectComposition({ serveUrl, id: "QuizVideo", inputProps, ...browserOptions });
    await withResourceLease(MOTION_RENDER_RESOURCES, () => renderMedia({ composition, serveUrl, codec: "h264", outputLocation: outputPath, inputProps, scale, overwrite: true, concurrency: MOTION_RENDER_CONCURRENCY, chromiumOptions: { gl: "angle" }, videoBitrate: quality === "preview" ? "4M" : "10M", ...browserOptions }));
    validateOutput(outputPath, width, height, draft.durationSeconds);
    const info = await stat(outputPath);
    const safeTitle = draft.title.replace(/[^a-z0-9-_]+/gi, "-").replace(/-+/g, "-").replace(/^-|-$/g, "").slice(0, 48) || "quiz-video";
    const fileName = `${safeTitle}-${draft.durationSeconds}s-${quality}.mp4`;
    await writeFile(renderMetadataPath, JSON.stringify({ renderId, fileName, projectIdHash: projectHash(projectId), createdAt: new Date().toISOString() }), "utf8");
    const fileUrl = `http://127.0.0.1:8788/api/motion/files/${renderId}?projectId=${encodeURIComponent(projectId)}`;
    await writeMotionLog("completed", { requestId, tool: "quiz-video", renderId, projectIdHash: projectHash(projectId), templateId: template.id, durationSeconds: draft.durationSeconds, keyframeCount: 9, quality, size: info.size, durationMs: Date.now() - startedAt });
    return { status: 200, body: { renderId, fileName, size: info.size, width, height, quality, durationSeconds: draft.durationSeconds, downloadUrl: `${fileUrl}&download=1`, previewUrl: fileUrl, requestId } };
  } catch (error) {
    await Promise.all([
      outputPath ? rm(outputPath, { force: true }).catch(() => undefined) : Promise.resolve(),
      renderMetadataPath ? rm(renderMetadataPath, { force: true }).catch(() => undefined) : Promise.resolve(),
    ]);
    const status = Number(error?.statusCode) || (error instanceof SyntaxError ? 400 : 500);
    const message = error instanceof Error ? error.message.slice(0, 1200) : "Le rendu du quiz a échoué.";
    await writeMotionLog("failed", { requestId, tool: "quiz-video", renderId, projectIdHash: projectId ? projectHash(projectId) : "", durationSeconds: draft?.durationSeconds || 0, keyframeCount: 9, quality, status, durationMs: Date.now() - startedAt, message });
    return { status, body: { error: message, requestId } };
  } finally {
    activeRender = false;
  }
}

export async function serveVisualStoryFile(request, response) {
  const url = new URL(request.url || "/", "http://127.0.0.1");
  const match = /^\/api\/motion\/files\/([a-z0-9-]+)$/.exec(url.pathname);
  if (!match || request.method !== "GET") return false;
  const filePath = path.join(RENDER_ROOT, `${match[1]}.mp4`);
  try {
    const info = await stat(filePath);
    const metadata = await readFile(renderMetaPath(match[1]), "utf8").then((value) => readRecord(JSON.parse(value))).catch(() => ({}));
    if (metadata.projectIdHash) {
      const requestedProject = url.searchParams.get("projectId")?.trim();
      if (!requestedProject) throw Object.assign(new Error("Projet Studio obligatoire pour accéder au rendu."), { statusCode: 400 });
      if (metadata.projectIdHash !== projectHash(requestedProject)) throw new Error("Fichier Remotion introuvable.");
    }
    const fileName = safeText(metadata.fileName, `${match[1]}.mp4`, 180).replace(/[\\/\r\n"]+/g, "_") || `${match[1]}.mp4`;
    let start = 0;
    let end = info.size - 1;
    const range = request.headers.range;
    if (range) {
      const parsed = /^bytes=(\d+)-(\d*)$/.exec(range);
      if (!parsed) throw Object.assign(new Error("Range invalide"), { statusCode: 416 });
      start = Number(parsed[1]);
      end = parsed[2] ? Math.min(Number(parsed[2]), end) : end;
      if (start > end || start >= info.size) throw Object.assign(new Error("Range invalide"), { statusCode: 416 });
    }
    const contentDisposition = url.searchParams.get("download") === "1"
      ? `attachment; filename*=UTF-8''${encodeURIComponent(fileName)}`
      : "inline";
    response.writeHead(range ? 206 : 200, { "Content-Type": "video/mp4", "Content-Length": String(end - start + 1), "Content-Disposition": contentDisposition, "X-Content-Type-Options": "nosniff", "Accept-Ranges": "bytes", "Cache-Control": "no-store", ...localCorsHeaders(request.headers, "GET, OPTIONS"), ...(range ? { "Content-Range": `bytes ${start}-${end}/${info.size}` } : {}) });
    createReadStream(filePath, { start, end }).pipe(response);
  } catch (error) {
    const status = Number(error?.statusCode) === 400 ? 400 : Number(error?.statusCode) === 416 ? 416 : 404;
    response.writeHead(status, { "Content-Type": "application/json; charset=utf-8", ...localCorsHeaders(request.headers, "GET, OPTIONS") });
    response.end(JSON.stringify({ error: status === 400 ? "Projet Studio obligatoire pour accéder au rendu." : "Fichier Remotion introuvable." }));
  }
  return true;
}

export async function handleMotionRender(request, response) {
  const url = new URL(request.url || "/", "http://127.0.0.1");
  if (url.pathname.startsWith("/api/motion/files/")) return serveVisualStoryFile(request, response);
  if (url.pathname.startsWith("/api/motion/media/")) {
    if (request.method === "OPTIONS") {
      response.writeHead(204, localCorsHeaders(request.headers, "GET, DELETE, OPTIONS"));
      response.end();
      return true;
    }
    if (request.method === "DELETE") {
      if (!isAllowedOrigin(request.headers)) {
        response.writeHead(403, { "Content-Type": "application/json; charset=utf-8", ...localCorsHeaders(request.headers, "DELETE, OPTIONS") });
        response.end(JSON.stringify({ error: "Origine locale requise." }));
        return true;
      }
      try {
        const result = await deleteMotionMediaRequest(request);
        response.writeHead(result.status, { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store", ...localCorsHeaders(request.headers, "DELETE, OPTIONS") });
        response.end(JSON.stringify(result.body));
      } catch (error) {
        const status = Number(error?.statusCode) || 500;
        response.writeHead(status, { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store", ...localCorsHeaders(request.headers, "DELETE, OPTIONS") });
        response.end(JSON.stringify({ error: error instanceof Error ? error.message.slice(0, 240) : "Suppression média impossible." }));
      }
      return true;
    }
    return serveMotionMedia(request, response);
  }
  if (url.pathname === "/api/motion/media") {
    if (request.method === "OPTIONS") {
      response.writeHead(204, localCorsHeaders(request.headers, "POST, OPTIONS"));
      response.end();
      return true;
    }
    if (request.method !== "POST" || !isAllowedOrigin(request.headers)) {
      response.writeHead(request.method !== "POST" ? 405 : 403, { "Content-Type": "application/json; charset=utf-8", ...localCorsHeaders(request.headers, "POST, OPTIONS") });
      response.end(JSON.stringify({ error: request.method !== "POST" ? "Méthode non prise en charge." : "Origine locale requise." }));
      return true;
    }
    try {
      const result = await createMotionMediaRequest(request);
      response.writeHead(result.status, { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store", ...localCorsHeaders(request.headers, "POST, OPTIONS") });
      response.end(JSON.stringify(result.body));
    } catch (error) {
      const status = Number(error?.statusCode) || (error instanceof SyntaxError ? 400 : 422);
      response.writeHead(status, { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store", ...localCorsHeaders(request.headers, "POST, OPTIONS") });
      response.end(JSON.stringify({ error: error instanceof Error ? error.message.slice(0, 240) : "Import média impossible." }));
    }
    return true;
  }
  if (url.pathname === "/api/dynamic-text/render") {
    if (request.headers["x-track-internal"] !== "tools-v1") {
      response.writeHead(403, { "Content-Type": "application/json; charset=utf-8" });
      response.end(JSON.stringify({ error: "Accès interne requis." }));
      return true;
    }
    if (request.method !== "POST") {
      response.writeHead(405, { "Content-Type": "application/json; charset=utf-8" });
      response.end(JSON.stringify({ error: "Méthode non prise en charge." }));
      return true;
    }
    const result = await renderDynamicTextRequest(request);
    response.writeHead(result.status, { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store" });
    response.end(JSON.stringify(result.body));
    return true;
  }
  if (url.pathname === "/api/quiz-video/render") {
    if (request.headers["x-track-internal"] !== "tools-v1") {
      response.writeHead(403, { "Content-Type": "application/json; charset=utf-8" });
      response.end(JSON.stringify({ error: "Accès interne requis." }));
      return true;
    }
    if (request.method !== "POST") {
      response.writeHead(405, { "Content-Type": "application/json; charset=utf-8" });
      response.end(JSON.stringify({ error: "Méthode non prise en charge." }));
      return true;
    }
    const result = await renderQuizVideoRequest(request);
    response.writeHead(result.status, { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store" });
    response.end(JSON.stringify(result.body));
    return true;
  }
  if (url.pathname !== "/api/motion/render") return false;
  if (request.headers["x-track-internal"] !== "tools-v1") {
    response.writeHead(403, { "Content-Type": "application/json; charset=utf-8" });
    response.end(JSON.stringify({ error: "Accès interne requis." }));
    return true;
  }
  if (request.method !== "POST") {
    response.writeHead(405, { "Content-Type": "application/json; charset=utf-8" });
    response.end(JSON.stringify({ error: "Méthode non prise en charge." }));
    return true;
  }
  const result = await renderVisualStoryRequest(request);
  response.writeHead(result.status, { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store" });
  response.end(JSON.stringify(result.body));
  return true;
}
