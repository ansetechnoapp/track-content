#!/usr/bin/env node

import { createHash, randomUUID } from "node:crypto";
import { constants as fsConstants } from "node:fs";
import { access, copyFile, lstat, mkdir, readFile, realpath, stat, statfs, unlink } from "node:fs/promises";
import { createReadStream } from "node:fs";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { getResourceSchedulerStatus } from "./resource-scheduler.mjs";
import { resolveDesktopDataRoot as resolveCanonicalDesktopDataRoot, resolveRuntime } from "./hyperframes-native-runner.mjs";
import { createHyperFramesCompositionRender, getHyperFramesRender, getHyperFramesRenderFile } from "./hyperframes-render-service.mjs";

const ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const MAX_JSON_CHARS = 10_000;
const ALLOWED_ROOT_KEYS = ["schemaVersion", "projectId", "draft", "template"];
const ALLOWED_DRAFT_KEYS = ["version", "templateId", "countryId", "title", "hook", "question", "options", "correctIndex", "explanation", "durationSeconds", "updatedAt"];
const ALLOWED_TEMPLATE_KEYS = ["id", "version", "subject", "subjectLabel", "name", "description", "animationVariant", "backgroundColor", "accentColor", "secondaryColor", "tags"];
const COUNTRY_IDS = new Set(["ghana", "senegal", "nigeria"]);
const TEMPLATE_IDS = new Set(["africa-flags-mosaic", "africa-flags-scanner", "africa-flags-scoreboard"]);
const TEMPLATE_VARIANTS = new Map([
  ["africa-flags-mosaic", "mosaic-pop"],
  ["africa-flags-scanner", "scanner-reveal"],
  ["africa-flags-scoreboard", "score-punch"],
]);
const HEX_COLOR = /^#[0-9a-f]{6}$/i;

export function parseArgs(args) {
  const result = {};
  for (let index = 0; index < args.length;) {
    const flag = args[index];
    if (flag === "--") {
      index += 1;
      continue;
    }
    if (flag === "--preflight-only") {
      result.preflightOnly = true;
      index += 1;
      continue;
    }
    const value = args[index + 1];
    if (!value) throw new Error(`Valeur manquante après ${flag || "argument"}.`);
    if (flag === "--project-id") result.projectId = value;
    else if (flag === "--quality") result.quality = value;
    else if (flag === "--draft-json") result.draftJson = value;
    else if (flag === "--draft-json-file") result.draftJsonFile = value;
    else throw new Error(`Option refusée par le renderer Quiz vidéo : ${flag}.`);
    index += 2;
  }
  if (!result.projectId || result.projectId.length > 120 || /[\r\n\0]/.test(result.projectId)) throw new Error("projectId invalide.");
  if (!new Set(["preview", "final"]).has(result.quality)) throw new Error("La qualité doit être preview ou final.");
  if (result.draftJson && result.draftJsonFile) throw new Error("Utilisez draft-json ou draft-json-file, pas les deux.");
  if (result.draftJson && result.draftJson.length > MAX_JSON_CHARS) throw new Error(`Le brouillon JSON dépasse ${MAX_JSON_CHARS} caractères.`);
  if (!result.draftJson && (!result.draftJsonFile || result.draftJsonFile.length > 1024 || /[\r\n\0]/.test(result.draftJsonFile))) {
    throw new Error("Fournissez un payload avec --draft-json ou un fichier Desktop agent-inputs avec --draft-json-file.");
  }
  return result;
}

function record(value, label) {
  if (!value || typeof value !== "object" || Array.isArray(value)) throw new Error(`${label} doit être un objet JSON.`);
  return value;
}

function exactKeys(value, expected, label) {
  const keys = Object.keys(value).sort();
  if (keys.join("\0") !== [...expected].sort().join("\0")) throw new Error(`${label} contient des champs inconnus ou manquants.`);
}

export function validateRequest(raw, projectId) {
  const request = record(JSON.parse(raw), "La demande Quiz vidéo");
  exactKeys(request, ALLOWED_ROOT_KEYS, "La demande Quiz vidéo");
  if (request.schemaVersion !== 1 || request.projectId !== projectId) throw new Error("schemaVersion ou projectId ne correspond pas au rendu demandé.");
  const draft = record(request.draft, "Le brouillon");
  exactKeys(draft, ALLOWED_DRAFT_KEYS, "Le brouillon");
  const template = record(request.template, "Le template");
  exactKeys(template, ALLOWED_TEMPLATE_KEYS, "Le template");
  if (draft.version !== 1 || !TEMPLATE_IDS.has(draft.templateId) || template.id !== draft.templateId) throw new Error("La version du brouillon ou le template Quiz vidéo est inconnu ou ne correspond pas au projet.");
  if (template.version !== 1 || template.subject !== "africa-flags" || template.animationVariant !== TEMPLATE_VARIANTS.get(template.id)
    || typeof template.subjectLabel !== "string" || template.subjectLabel.length > 100
    || typeof template.name !== "string" || !template.name.trim() || template.name.length > 160
    || typeof template.description !== "string" || template.description.length > 300
    || !HEX_COLOR.test(template.backgroundColor) || !HEX_COLOR.test(template.accentColor) || !HEX_COLOR.test(template.secondaryColor)
    || !Array.isArray(template.tags) || template.tags.length > 12 || template.tags.some((tag) => typeof tag !== "string" || tag.length > 80)) {
    throw new Error("La définition du template ne respecte pas le schéma Quiz vidéo v1.");
  }
  if (!COUNTRY_IDS.has(draft.countryId)) throw new Error("Le pays cible Quiz vidéo est inconnu.");
  const limits = [["title", 160], ["hook", 120], ["question", 220], ["explanation", 320]];
  for (const [key, max] of limits) {
    if (typeof draft[key] !== "string" || draft[key].length > max) throw new Error(`${key} doit être un texte de ${max} caractères maximum.`);
  }
  if (draft.question.trim().length < 8 || draft.explanation.trim().length < 12 || !draft.title.trim()) throw new Error("Le quiz doit inclure un titre, une question et une explication complète.");
  if (typeof draft.updatedAt !== "string" || draft.updatedAt.length > 40) throw new Error("updatedAt doit être un horodatage texte borné.");
  if (!Array.isArray(draft.options) || draft.options.length !== 3 || draft.options.some((option) => typeof option !== "string" || option.trim().length < 2 || option.length > 80)) throw new Error("Le quiz doit conserver exactement trois réponses de 2 à 80 caractères.");
  if (!Number.isInteger(draft.correctIndex) || draft.correctIndex < 0 || draft.correctIndex > 2) throw new Error("La bonne réponse doit désigner l’une des trois options.");
  if (!Number.isInteger(draft.durationSeconds) || draft.durationSeconds < 5 || draft.durationSeconds > 15) throw new Error("La durée doit être comprise entre 5 et 15 secondes.");
  return { projectId, draft, template };
}

export function resolveDesktopDataRoot(env = process.env) {
  return resolveCanonicalDesktopDataRoot(env);
}
export async function readDesktopDraftJson(filePath, dataRoot = resolveDesktopDataRoot().path) {
  if (!dataRoot) throw new Error("Le profil USERPROFILE est requis pour lire un JSON de rendu Desktop.");
  const inputRoot = path.join(dataRoot, "agent-inputs");
  const requestedPath = path.resolve(filePath);
  const inputRootInfo = await lstat(inputRoot);
  if (!inputRootInfo.isDirectory() || inputRootInfo.isSymbolicLink()) throw new Error("Desktop agent-inputs doit être un dossier local ordinaire.");
  const requestedInfo = await lstat(requestedPath);
  if (!requestedInfo.isFile() || requestedInfo.isSymbolicLink() || requestedInfo.size > MAX_JSON_CHARS * 4) {
    throw new Error(`Le JSON doit être un fichier ordinaire de ${MAX_JSON_CHARS} caractères maximum.`);
  }
  const [canonicalDataRoot, canonicalRoot, canonicalFile] = await Promise.all([realpath(dataRoot), realpath(inputRoot), realpath(requestedPath)]);
  if (path.dirname(canonicalRoot) !== canonicalDataRoot) throw new Error("Le dossier agent-inputs sort des données Desktop.");
  const rootWithSeparator = canonicalRoot.endsWith(path.sep) ? canonicalRoot : `${canonicalRoot}${path.sep}`;
  if (!canonicalFile.startsWith(rootWithSeparator)) throw new Error("Le JSON de rendu doit se trouver dans Desktop agent-inputs.");
  const source = (await readFile(canonicalFile, "utf8")).replace(/^\uFEFF/, "");
  if (source.length > MAX_JSON_CHARS) throw new Error(`Le brouillon JSON dépasse ${MAX_JSON_CHARS} caractères.`);
  return source;
}

export async function preflightDesktopQuiz(options, { requireRenderLease = false } = {}) {
  const checks = [];
  const blockers = [];
  const check = (id, label, ok, detail) => {
    checks.push({ id, label, ok, detail });
    if (!ok) blockers.push(`${label} — ${detail}`);
  };
  let parsed;
  try {
    parsed = validateRequest(options.draftJson, options.projectId);
    check("quiz", "Demande Quiz vidéo", true, "JSON v1 fermé, projet, pays, template et trois réponses valides.");
  } catch (error) {
    check("quiz", "Demande Quiz vidéo", false, error instanceof Error ? error.message : String(error));
  }
  if (!new Set(["preview", "final"]).has(options.quality)) check("quality", "Qualité", false, "La qualité doit être preview ou final.");
  else check("quality", "Qualité", true, options.quality === "final" ? "1080 × 1920 à 30 i/s." : "540 × 960 à 30 i/s.");
  if (!parsed || !new Set(["preview", "final"]).has(options.quality)) {
    return { schemaVersion: 1, toolId: "quiz-video", projectId: options.projectId || "", quality: options.quality || "", ready: false, blockers, checks };
  }
  const { projectId } = parsed;
  const dataRoot = resolveDesktopDataRoot();
  const destinationRoot = dataRoot.path;
  const dataRootReady = dataRoot.ready && path.isAbsolute(destinationRoot);
  check("data-root", "Données Desktop", dataRootReady, dataRoot.reason);
  if (!dataRootReady) return { schemaVersion: 1, toolId: "quiz-video", projectId, quality: options.quality, ready: false, blockers, checks };
  const runtime = resolveRuntime();
  let manifest = null;
  let hyperFramesReady = false;
  let hyperFramesDetail = "Runtime HyperFrames absent.";
  try {
    manifest = JSON.parse(await readFile(runtime.enginePackage, "utf8"));
    await Promise.all([
      runtime.engineEntry, runtime.browser, runtime.ffmpeg,
      path.join(ROOT, "app", "domain", "quiz-video-hyperframes", "component.ts"),
    ].map((file) => access(file)));
    hyperFramesReady = manifest.version === "0.8.41";
    hyperFramesDetail = hyperFramesReady ? "HyperFrames Desktop " + manifest.version + " et composition .ts présents."
      : "HyperFrames Desktop 0.8.41 requis; détecté : " + (manifest.version || "inconnue") + ".";
  } catch (error) {
    hyperFramesDetail = error instanceof Error ? error.message : String(error);
  }
  check("hyperframes", "HyperFrames", hyperFramesReady, hyperFramesDetail);
  const browserCheck = spawnSync(runtime.browser, ["--version"], { encoding: "utf8", timeout: 15_000, windowsHide: true });
  const browserReady = !browserCheck.error && browserCheck.status === 0 && /(?:Chrome|Chromium)/iu.test((browserCheck.stdout || "") + (browserCheck.stderr || ""));
  check("browser", "Chrome Headless Shell", browserReady, browserReady ? String(browserCheck.stdout || browserCheck.stderr).trim() : (browserCheck.error?.message || "Chrome Headless Shell HyperFrames absent ou incompatible."));
  const ffmpeg = runtime.ffmpeg;
  const ffmpegCheck = spawnSync(ffmpeg, ["-version"], { encoding: "utf8", timeout: 15_000, windowsHide: true });
  const ffmpegReady = !ffmpegCheck.error && ffmpegCheck.status === 0;
  check("ffmpeg", "FFmpeg", ffmpegReady, ffmpegReady ? String(ffmpegCheck.stdout || ffmpegCheck.stderr).split(/\r?\n/, 1)[0].trim() : (ffmpegCheck.error?.message || "FFmpeg HyperFrames absent ou incompatible."));
  const encoderCheck = spawnSync(ffmpeg, ["-hide_banner", "-encoders"], { encoding: "utf8", timeout: 20_000, windowsHide: true });
  const encoderReady = !encoderCheck.error && encoderCheck.status === 0 && /\blibopenh264\b/u.test((encoderCheck.stdout || "") + (encoderCheck.stderr || ""));
  check("ffmpeg-encoder", "Encodeur H.264 logiciel", encoderReady, encoderReady ? "libopenh264 disponible." : "FFmpeg HyperFrames doit exposer libopenh264.");
  if (!hyperFramesReady || !browserReady || !ffmpegReady || !encoderReady) return { schemaVersion: 1, toolId: "quiz-video", projectId, quality: options.quality, ready: false, blockers, checks };

  const outputDirectory = path.join(destinationRoot, "artifacts", "quiz-video-renders", createHash("sha256").update(projectId).digest("hex").slice(0, 24));
  let destinationReady = false;
  let destinationDetail = "Dossier Desktop absent ou non accessible en écriture.";
  let freeBytes = 0;
  try {
    const rootInfo = await stat(destinationRoot);
    if (!rootInfo.isDirectory()) throw new Error("La racine des données Desktop n’est pas un dossier.");
    await access(destinationRoot, fsConstants.W_OK);
    await ensureContainedDirectory(destinationRoot, outputDirectory, { create: false });
    const capacity = await statfs(destinationRoot);
    freeBytes = Number(capacity.bavail) * Number(capacity.bsize);
    destinationReady = true;
    destinationDetail = "Dossier MP4 planifié sous la racine accessible : " + outputDirectory + "; les répertoires manquants seront créés au lancement.";
  } catch (error) { destinationDetail = error instanceof Error ? error.message : String(error); }
  const requiredBytes = options.quality === "final" ? 1024 ** 3 : 512 * 1024 ** 2;
  check("destination", "Destination", destinationReady, destinationDetail);
  const enoughDisk = destinationReady && freeBytes >= requiredBytes;
  check("disk", "Espace disque", enoughDisk, enoughDisk
    ? Math.floor(freeBytes / 1024 ** 2) + " Mio disponibles; seuil indicatif " + Math.floor(requiredBytes / 1024 ** 2) + " Mio."
    : Math.floor(freeBytes / 1024 ** 2) + " Mio disponibles; " + Math.floor(requiredBytes / 1024 ** 2) + " Mio requis avant rendu.");  const scheduler = await getResourceSchedulerStatus();
  const ownLease = scheduler.active.find((lease) => (lease.pids || []).includes(process.pid));
  const otherLeases = scheduler.active.filter((lease) => lease.id !== ownLease?.id);
  const reservedMemory = otherLeases.reduce((total, lease) => total + Number(lease.resources?.memoryMiB || 0), 0);
  const reservedCpu = otherLeases.reduce((total, lease) => total + Number(lease.resources?.cpuThreads || 0), 0);
  const memoryBudgetReady = scheduler.limits.totalMemoryMiB - scheduler.limits.minimumFreeMemoryMiB - reservedMemory >= 6144
    && scheduler.availableMemoryMiB >= scheduler.limits.minimumFreeMemoryMiB + 6144;
  check("memory", "Budget RAM", memoryBudgetReady, `${scheduler.availableMemoryMiB} Mio libres; le seuil garde ${scheduler.limits.minimumFreeMemoryMiB} Mio et réserve 6 144 Mio au rendu.`);
  const cpuBudgetReady = scheduler.limits.cpuThreads - reservedCpu >= 3;
  check("cpu", "Budget CPU", cpuBudgetReady, `${scheduler.limits.cpuThreads - reservedCpu} thread(s) disponibles sur le plafond ${scheduler.limits.cpuThreads}; le rendu demande 3.`);
  const heldRenderLock = otherLeases.some((lease) => lease.resources?.locks?.includes("heavy-render"));
  check("render-lock", "Verrou heavy-render", !heldRenderLock, heldRenderLock ? "Un autre processus détient actuellement le verrou heavy-render." : "Aucun autre rendu ne détient le verrou.");
  let inheritedLease = null;
  try { inheritedLease = process.env.TRACK_CONTENT_RESOURCE_LEASE ? JSON.parse(process.env.TRACK_CONTENT_RESOURCE_LEASE) : null; }
  catch { /* Présenté comme un blocage ci-dessous. */ }
  const leaseReady = requireRenderLease
    ? Boolean(ownLease && ownLease.id === inheritedLease?.id && (ownLease.pids || []).includes(process.pid)
      && inheritedLease?.resources?.locks?.includes("heavy-render")
      && inheritedLease.resources.memoryMiB >= 6144 && inheritedLease.resources.cpuThreads >= 3)
    : !heldRenderLock && memoryBudgetReady && cpuBudgetReady;
  check("scheduler", "Admission de l’ordonnanceur", leaseReady, requireRenderLease
    ? "Un bail parent actif doit inclure ce processus, heavy-render, 6 144 Mio et 3 threads."
    : "Les budgets observés permettent une réservation de rendu; l’état sera revérifié au lancement.");
  return { schemaVersion: 1, toolId: "quiz-video", projectId, quality: options.quality, ready: blockers.length === 0,
    checks, blockers, dataRoot: destinationRoot, destination: outputDirectory };
}

export async function renderDesktopQuiz(options) {
  const preflight = await preflightDesktopQuiz(options, { requireRenderLease: true });
  if (!preflight.ready) throw new Error("Précontrôle Quiz vidéo bloqué : " + preflight.blockers.join(" "));
  process.env.TRACK_CONTENT_DESKTOP_DATA_DIR = preflight.dataRoot;
  const { projectId, draft, template } = validateRequest(options.draftJson, options.projectId);
  const outputDirectory = await ensureContainedDirectory(preflight.dataRoot, preflight.destination);
  const [{ buildQuizVideoHyperFramesComponent }, { quizVideoTiming }] = await Promise.all([
    import("../app/domain/quiz-video-hyperframes/component.ts"),
    import("../app/domain/quiz-video-hyperframes/timing.ts"),
  ]);
  const compositionHtml = buildQuizVideoHyperFramesComponent({
    draft, template, width: 1080, height: 1920, fps: 30,
    stylesheetHref: "vendor/tailwind.css", gsapHref: "vendor/gsap.min.js",
  });
  const renderStartedAt = new Date().toISOString();
  const startedMs = Date.now();
  const queued = await createHyperFramesCompositionRender({
    projectId, ownerId: "desktop-quiz-video", quality: options.quality,
    compositionHtml, compositionId: "quiz-video", outputName: "quiz-video",
    durationSeconds: quizVideoTiming(draft.durationSeconds, 30).duration,
    width: 1080, height: 1920,
    outputWidth: options.quality === "preview" ? 540 : 1080,
    outputHeight: options.quality === "preview" ? 960 : 1920, fps: 30,
  });
  const deadline = Date.now() + 30 * 60 * 1000;
  let render = queued;
  while (render.status === "queued" || render.status === "running") {
    if (Date.now() >= deadline) throw new Error("Le rendu HyperFrames Quiz vidéo a dépassé le délai de 30 minutes.");
    await new Promise((resolve) => setTimeout(resolve, 400));
    render = await getHyperFramesRender(queued.jobId, "desktop-quiz-video");
    if (!render) throw new Error("Le service HyperFrames a perdu l’identifiant du rendu Quiz vidéo.");
  }
  if (render.status !== "completed" || !render.output) throw new Error(render.error || "Le rendu HyperFrames Quiz vidéo n’a pas abouti.");
  const source = await getHyperFramesRenderFile(queued.jobId, "mp4", "desktop-quiz-video");
  if (!source) throw new Error("Le MP4 HyperFrames terminé est absent du registre des rendus.");
  const safeTitle = draft.title.replace(/[^a-z0-9-_]+/gi, "-").replace(/-+/g, "-").replace(/^-|-$/g, "").slice(0, 48) || "quiz-video";
  const fileName = safeTitle + "-" + draft.durationSeconds + "s-" + options.quality + ".mp4";
  const outputPath = path.join(outputDirectory, queued.jobId + "-" + randomUUID().slice(0, 8) + ".mp4");
  await copyFile(source.filePath, outputPath).catch((error) => {
    throw new Error("Le MP4 temporaire ne peut pas être enregistré dans la bibliothèque Desktop : " + error.message);
  });
  const info = await stat(outputPath);
  if (!info.isFile() || info.size < 1024) {
    await unlink(outputPath).catch(() => undefined);
    throw new Error("Le renderer HyperFrames a produit un MP4 vide ou trop petit.");
  }
  const digest = createHash("sha256");
  for await (const chunk of createReadStream(outputPath)) digest.update(chunk);
  const sha256 = digest.digest("hex");
  const completedAt = new Date().toISOString();
  return {
    format: "track-content-quiz-video-render",
    schemaVersion: 1,
    projectId,
    renderId: queued.jobId,
    quality: options.quality,
    fileName,
    filePath: outputPath,
    mimeType: "video/mp4",
    size: info.size,
    width: options.quality === "preview" ? 540 : 1080,
    height: options.quality === "preview" ? 960 : 1920,
    durationSeconds: quizVideoTiming(draft.durationSeconds, 30).duration,
    sha256,
    startedAt: renderStartedAt,
    completedAt,
    durationMs: Date.now() - startedMs,
    templateId: draft.templateId,
    countryId: draft.countryId,
  };
}
async function ensureContainedDirectory(dataRoot, targetDirectory, { create = true } = {}) {
  const rootRealPath = await realpath(dataRoot);
  const relative = path.relative(dataRoot, targetDirectory);
  if (!relative || relative === ".." || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)) {
    throw new Error("Le dossier de rendu sort des données Desktop.");
  }
  let current = dataRoot;
  for (const segment of relative.split(path.sep)) {
    current = path.join(current, segment);
    if (create) await mkdir(current).catch((error) => { if (error.code !== "EEXIST") throw error; });
    let info;
    try { info = await lstat(current); }
    catch (error) {
      if (error.code === "ENOENT" && !create) return { exists: false, plannedPath: targetDirectory };
      throw error;
    }
    if (info.isSymbolicLink() || !info.isDirectory()) throw new Error(`La destination contient un lien symbolique ou un élément qui n’est pas un dossier : ${current}`);
    const canonical = await realpath(current);
    const canonicalRelative = path.relative(rootRealPath, canonical);
    if (!canonicalRelative || canonicalRelative === ".." || canonicalRelative.startsWith(`..${path.sep}`) || path.isAbsolute(canonicalRelative)) {
      throw new Error(`La destination sort du dossier de données Desktop : ${current}`);
    }
    current = canonical;
  }
  return current;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    const options = parseArgs(process.argv.slice(2));
    if (options.draftJsonFile) options.draftJson = await readDesktopDraftJson(options.draftJsonFile);
    const receipt = options.preflightOnly ? await preflightDesktopQuiz(options) : await renderDesktopQuiz(options);
    process.stdout.write(`${JSON.stringify(receipt)}\n`);
    if (options.preflightOnly && !receipt.ready) process.exitCode = 1;
  } catch (error) {
    process.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`);
    process.exitCode = 1;
  }
}
