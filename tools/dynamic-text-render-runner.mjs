#!/usr/bin/env node

import { createHash, randomUUID } from "node:crypto";
import { createReadStream } from "node:fs";
import { constants as fsConstants } from "node:fs";
import { access, copyFile, lstat, mkdir, readFile, realpath, stat, statfs } from "node:fs/promises";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath, pathToFileURL } from "node:url";
import { resolveDesktopDataRoot, resolveRuntime } from "./hyperframes-native-runner.mjs";
import { createHyperFramesCompositionRender, getHyperFramesRender, getHyperFramesRenderFile } from "./hyperframes-render-service.mjs";

const PROJECT_ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const MAX_REQUEST_BYTES = 1024 * 1024;
const MAX_CUES = 400;
const BUNDLE_AND_TEMP_RESERVE_MIB = 1024;
const TEMPLATE_IDS = new Set(["clean-captions", "karaoke-highlight", "hook-impact", "keyword-punch", "advice-card", "cta-final"]);
const COLOR = /^#[0-9a-f]{6}$/i;

function appDataRoot() {
  const result = resolveDesktopDataRoot();
  if (!result.ready) throw new Error(result.reason || "Le profil Desktop partagé est introuvable.");
  return result.path;
}

function strictKeys(value, allowed, label) {
  if (!value || typeof value !== "object" || Array.isArray(value)) throw new Error(`${label} doit être un objet JSON.`);
  const unknown = Object.keys(value).find((key) => !allowed.includes(key));
  if (unknown) throw new Error(`${label} contient un champ inconnu : ${unknown}.`);
}

export function normalizeRequest(value, expectedProjectId = "") {
  strictKeys(value, ["schema_version", "request_id", "project_id", "quality", "draft", "template"], "Demande de rendu");
  if (value.schema_version !== 1) throw new Error("schema_version doit être égal à 1.");
  if (typeof value.request_id !== "string" || !/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i.test(value.request_id)) throw new Error("request_id doit être un UUID v4.");
  if (typeof value.project_id !== "string" || !/^[a-zA-Z0-9][a-zA-Z0-9._-]{0,119}$/.test(value.project_id)) {
    throw new Error("project_id natif invalide.");
  }
  if (expectedProjectId && value.project_id !== expectedProjectId) throw new Error("project_id ne correspond pas au projet approuvé par le pont Desktop.");
  if (!new Set(["preview", "final"]).has(value.quality)) throw new Error("quality doit être preview ou final.");
  strictKeys(value.draft, ["version", "templateId", "title", "text", "durationSeconds", "cues", "showProgress", "accentColor", "backgroundColor", "updatedAt"], "draft");
  strictKeys(value.template, ["id", "version", "name", "description", "useCase", "safeZone", "maxLines", "fontSize", "fontWeight", "letterSpacing", "primaryColor", "accentColor", "backgroundColor", "enterEffect", "activeEffect", "capcutEditable", "tags"], "template");
  if (value.draft.version !== 1 || !Array.isArray(value.draft.cues) || value.draft.cues.length > MAX_CUES) throw new Error("Le draft doit être v1 et contenir au plus 400 cues.");
  if (typeof value.template.id !== "string" || !TEMPLATE_IDS.has(value.template.id) || value.draft.templateId !== value.template.id) throw new Error("Le template du draft et le template rendu ne correspondent pas à un modèle connu.");
  if (typeof value.draft.title !== "string" || value.draft.title.trim().length < 1 || value.draft.title.length > 160) throw new Error("Le titre doit contenir de 1 à 160 caractères.");
  if (typeof value.draft.text !== "string" || value.draft.text.trim().length < 1 || value.draft.text.length > 5000) throw new Error("text doit contenir de 1 à 5 000 caractères.");
  if (typeof value.draft.updatedAt !== "string" || value.draft.updatedAt.length > 40) throw new Error("updatedAt doit être un horodatage texte borné.");
  if (!Number.isInteger(value.draft.durationSeconds) || value.draft.durationSeconds < 3 || value.draft.durationSeconds > 180) throw new Error("durationSeconds doit être compris entre 3 et 180.");
  if (typeof value.draft.showProgress !== "boolean" || !COLOR.test(value.draft.accentColor) || !COLOR.test(value.draft.backgroundColor)) throw new Error("Les couleurs et l’option de progression du draft sont invalides.");
  const totalUs = value.draft.durationSeconds * 1_000_000;
  for (const [index, cue] of value.draft.cues.entries()) {
    strictKeys(cue, ["id", "text", "startUs", "durationUs", "role", "emphasis"], `draft.cues[${index}]`);
    if (typeof cue.text !== "string" || !cue.text.trim() || cue.text.length > 160
      || !Number.isSafeInteger(cue.startUs) || cue.startUs < 0
      || !Number.isSafeInteger(cue.durationUs) || cue.durationUs < 1
      || cue.startUs + cue.durationUs > totalUs
      || !["normal", "important", "number", "cta"].includes(cue.role)
      || typeof cue.emphasis !== "boolean") {
      throw new Error(`Le cue ${index + 1} ne respecte pas le schéma du renderer.`);
    }
  }
  if (!value.draft.cues.length) throw new Error("Au moins un cue synchronisé est requis.");
  if (value.template.version !== 1 || typeof value.template.name !== "string" || typeof value.template.description !== "string"
    || typeof value.template.useCase !== "string" || !["upper", "center", "lower"].includes(value.template.safeZone)
    || ![1, 2].includes(value.template.maxLines) || !Number.isFinite(value.template.fontSize)
    || !Number.isFinite(value.template.fontWeight) || !Number.isFinite(value.template.letterSpacing)
    || !COLOR.test(value.template.primaryColor) || !COLOR.test(value.template.accentColor)
    || !COLOR.test(value.template.backgroundColor) || !["fade-up", "pop", "slide-left", "typewriter", "card", "badge"].includes(value.template.enterEffect)
    || !["none", "highlight-word", "keyword-punch", "card-pulse", "cta-pulse"].includes(value.template.activeEffect)
    || value.template.fontSize < 28 || value.template.fontSize > 120 || value.template.fontWeight < 400 || value.template.fontWeight > 900
    || value.template.letterSpacing < -2 || value.template.letterSpacing > 8 || !Array.isArray(value.template.tags)
    || value.template.tags.length > 20
    || value.template.tags.some((tag) => typeof tag !== "string") || typeof value.template.capcutEditable !== "boolean") {
    throw new Error("La définition du template ne respecte pas le schéma du renderer.");
  }
  return value;
}

async function readRequest(requestPath, dataRoot, expectedProjectId = "") {
  const inputRoot = await checkDirectoryChain(dataRoot, ["agent-inputs"]);
  const unresolvedPath = path.resolve(requestPath);
  const originalInfo = await lstat(unresolvedPath);
  if (!originalInfo.isFile() || originalInfo.isSymbolicLink() || originalInfo.size > MAX_REQUEST_BYTES) {
    throw new Error("La demande doit être un fichier JSON ordinaire de 1 Mio au plus.");
  }
  const [canonicalRoot, canonicalPath] = await Promise.all([realpath(inputRoot), realpath(unresolvedPath)]);
  const inputRootWithSeparator = canonicalRoot.endsWith(path.sep) ? canonicalRoot : canonicalRoot + path.sep;
  if (!canonicalPath.startsWith(inputRootWithSeparator)) throw new Error("La demande doit venir du dossier Desktop agent-inputs.");
  const file = await lstat(canonicalPath);
  if (!file.isFile() || file.isSymbolicLink() || file.size > MAX_REQUEST_BYTES) throw new Error("La demande doit être un fichier JSON ordinaire de 1 Mio au plus.");
  const parsed = JSON.parse(await readFile(canonicalPath, "utf8"));
  return { request: normalizeRequest(parsed, expectedProjectId), requestPath: canonicalPath };
}

async function checkDirectoryChain(dataRoot, segments, { create = false } = {}) {
  const canonicalRoot = await realpath(dataRoot);
  let current = canonicalRoot;
  let missingParent = false;
  for (const segment of segments) {
    current = path.join(current, segment);
    if (missingParent && !create) continue;
    if (create) await mkdir(current).catch((error) => { if (error.code !== "EEXIST") throw error; });
    let info;
    try { info = await lstat(current); }
    catch (error) {
      if (error.code === "ENOENT" && !create) { missingParent = true; continue; }
      throw error;
    }
    if (info.isSymbolicLink() || !info.isDirectory()) throw new Error(`La destination contient un lien symbolique ou un élément qui n’est pas un dossier : ${current}`);
    const canonicalCurrent = await realpath(current);
    const relative = path.relative(canonicalRoot, canonicalCurrent);
    if (!relative || relative === ".." || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)) {
      throw new Error(`La destination sort du dossier de données Desktop : ${current}`);
    }
    current = canonicalCurrent;
  }
  return current;
}

async function rendererCapabilities(dataRoot) {
  const runtime = resolveRuntime();
  const manifest = JSON.parse(await readFile(runtime.enginePackage, "utf8"));
  if (manifest.version !== "0.8.41") throw new Error("HyperFrames Desktop 0.8.41 requis; version détectée : " + (manifest.version || "inconnue") + ".");
  await Promise.all([
    runtime.engineEntry, runtime.browser, runtime.ffmpeg,
    path.join(PROJECT_ROOT, "app", "domain", "dynamic-text-hyperframes", "component.ts"),
  ].map((file) => access(file)));
  const browserCheck = spawnSync(runtime.browser, ["--version"], { encoding: "utf8", windowsHide: true, timeout: 15_000, maxBuffer: 1024 * 1024 });
  if (browserCheck.error || browserCheck.status !== 0 || !/(?:Chrome|Chromium)/iu.test((browserCheck.stdout || "") + (browserCheck.stderr || ""))) {
    throw new Error("Chrome Headless Shell HyperFrames absent ou incompatible : " + (browserCheck.error?.message || (browserCheck.stderr || "").slice(0, 400)));
  }
  const ffmpeg = runtime.ffmpeg;
  const ffmpegCheck = spawnSync(ffmpeg, ["-version"], { encoding: "utf8", windowsHide: true, timeout: 20_000, maxBuffer: 1024 * 1024 });
  if (ffmpegCheck.error || ffmpegCheck.status !== 0) throw new Error("FFmpeg HyperFrames absent ou incompatible : " + (ffmpegCheck.error?.message || (ffmpegCheck.stderr || "").slice(0, 400)));
  const encoderCheck = spawnSync(ffmpeg, ["-hide_banner", "-encoders"], { encoding: "utf8", windowsHide: true, timeout: 20_000, maxBuffer: 2 * 1024 * 1024 });
  if (encoderCheck.error || encoderCheck.status !== 0 || !/\blibopenh264\b/u.test((encoderCheck.stdout || "") + (encoderCheck.stderr || ""))) {
    throw new Error("FFmpeg HyperFrames doit exposer l’encodeur logiciel libopenh264.");
  }
  const free = await statfs(dataRoot);
  return {
    node: process.versions.node,
    packages: { hyperframes: manifest.version },
    ffmpeg: String(ffmpegCheck.stdout || ffmpegCheck.stderr || "").split(/\r?\n/, 1)[0].trim(),
    browserExecutable: runtime.browser,
    ffmpegPath: runtime.ffmpeg,
    engineEntry: runtime.engineEntry,
    dataRoot,
    availableSpaceBytes: Number(free.bavail) * Number(free.bsize),
  };
}
export function outputEstimate(quality, durationSeconds) {
  const bitsPerSecond = quality === "preview" ? 4_000_000 : 10_000_000;
  const encodedMiB = (bitsPerSecond * durationSeconds / 8 / (1024 * 1024)) * 1.3;
  return BUNDLE_AND_TEMP_RESERVE_MIB + Math.ceil(encodedMiB);
}

export async function makePreflight(request, dataRoot) {
  const capabilities = await rendererCapabilities(dataRoot);
  await access(dataRoot, fsConstants.W_OK).catch(() => { throw new Error("Le dossier de données Desktop n’est pas accessible en écriture pour ce compte Windows."); });
  const expectedFreeMiB = outputEstimate(request.quality, request.draft.durationSeconds);
  const availableMiB = Math.floor(capabilities.availableSpaceBytes / (1024 * 1024));
  if (availableMiB < expectedFreeMiB) {
    throw new Error(`Espace insuffisant pour le rendu ${request.quality} : ${availableMiB} Mio libres, ${expectedFreeMiB} Mio demandés par l’estimation d’admission.`);
  }
  if (process.env.TRACK_AGENT_ARTIFACT_PROJECT_ID && process.env.TRACK_AGENT_ARTIFACT_PROJECT_ID !== request.project_id) {
    throw new Error("Le project_id de la demande diffère du projectId du run agent.");
  }
  const projectHash = createHash("sha256").update(request.project_id).digest("hex").slice(0, 24);
  const resultParent = await checkDirectoryChain(dataRoot, ["artifacts", "dynamic-text", projectHash]);
  const outputDir = path.join(resultParent, `render-${request.request_id}`);
  try {
    await lstat(outputDir);
    throw new Error("Le dossier de destination calculé existe déjà; créez une nouvelle demande avant de relancer le rendu.");
  } catch (error) { if (error.code !== "ENOENT") throw error; }
  const lease = process.env.TRACK_CONTENT_RESOURCE_LEASE ? JSON.parse(process.env.TRACK_CONTENT_RESOURCE_LEASE) : null;
  return {
    format: "track-content-dynamic-text-preflight-v1",
    schemaVersion: 1,
    ready: true,
    requestId: request.request_id,
    projectId: request.project_id,
    quality: request.quality,
    durationSeconds: request.draft.durationSeconds,
    outputDir,
    capabilities,
    resources: lease?.resources || null,
    disk: { availableMiB, requiredFreeMiB: expectedFreeMiB, estimate: true },
    frame: request.quality === "preview" ? { width: 540, height: 960, fps: 30 } : { width: 1080, height: 1920, fps: 30 },
    note: "L’espace requis inclut une réserve provisoire de 1 024 Mio pour le bundle et les temporaires; ce n’est pas une mesure de consommation.",
  };
}

async function sha256File(filePath) {
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(filePath)) hash.update(chunk);
  return hash.digest("hex");
}

async function render(request, preflight, dataRoot) {
  process.env.TRACK_CONTENT_DESKTOP_DATA_DIR = dataRoot;
  const [{ buildDynamicTextHyperFramesComponent }, { dynamicTextDuration }, { getDynamicTextTemplate }] = await Promise.all([
    import("../app/domain/dynamic-text-hyperframes/component.ts"),
    import("../app/domain/dynamic-text-hyperframes/timing.ts"),
    import("../app/domain/dynamic-text.ts"),
  ]);
  const template = getDynamicTextTemplate(request.draft.templateId);
  const compositionHtml = buildDynamicTextHyperFramesComponent({
    draft: request.draft, template, width: 1080, height: 1920, fps: 30,
    stylesheetHref: "vendor/tailwind.css", gsapHref: "vendor/gsap.min.js",
  });
  const renderStartedAt = new Date().toISOString();
  const projectHash = createHash("sha256").update(request.project_id).digest("hex").slice(0, 24);
  const resultParent = await checkDirectoryChain(dataRoot, ["artifacts", "dynamic-text", projectHash], { create: true });
  if (path.dirname(preflight.outputDir) !== resultParent) throw new Error("Le dossier de rendu a changé depuis le précontrôle.");
  const queued = await createHyperFramesCompositionRender({
    projectId: request.project_id, ownerId: "desktop-dynamic-text", quality: request.quality,
    compositionHtml, compositionId: "dynamic-text", outputName: "dynamic-text",
    durationSeconds: dynamicTextDuration(request.draft, 30), width: 1080, height: 1920,
    outputWidth: request.quality === "preview" ? 540 : 1080,
    outputHeight: request.quality === "preview" ? 960 : 1920, fps: 30,
  });
  const deadline = Date.now() + 30 * 60 * 1000;
  let render = queued;
  while (render.status === "queued" || render.status === "running") {
    if (Date.now() >= deadline) throw new Error("Le rendu HyperFrames Texte dynamique a dépassé le délai de 30 minutes.");
    await new Promise((resolve) => setTimeout(resolve, 400));
    render = await getHyperFramesRender(queued.jobId, "desktop-dynamic-text");
    if (!render) throw new Error("Le service HyperFrames a perdu l’identifiant du rendu Texte dynamique.");
  }
  if (render.status !== "completed" || !render.output) throw new Error(render.error || "Le rendu HyperFrames Texte dynamique n’a pas abouti.");
  const source = await getHyperFramesRenderFile(queued.jobId, "mp4", "desktop-dynamic-text");
  if (!source) throw new Error("Le MP4 HyperFrames terminé est absent du registre des rendus.");
  await mkdir(preflight.outputDir, { recursive: false });
  const outputPath = path.join(preflight.outputDir, source.fileName);
  await copyFile(source.filePath, outputPath);
  const outputInfo = await stat(outputPath);
  const sha256 = await sha256File(outputPath);
  const completedAt = new Date().toISOString();
  return {
    format: "track-content-dynamic-text-render-v1",
    schemaVersion: 1,
    requestId: request.request_id,
    projectId: request.project_id,
    quality: request.quality,
    renderId: queued.jobId,
    fileName: source.fileName,
    outputPath,
    sizeBytes: outputInfo.size,
    sha256,
    width: request.quality === "preview" ? 540 : 1080,
    height: request.quality === "preview" ? 960 : 1920,
    durationSeconds: dynamicTextDuration(request.draft, 30),
    rendererRequestId: queued.jobId,
    renderStartedAt,
    completedAt,
    outputDirectory: preflight.outputDir,
    estimatedDisk: preflight.disk,
  };
}
export async function runCli(argv = process.argv.slice(2)) {
  const preflightOnly = argv[0] === "--preflight-only";
  const offset = preflightOnly ? 1 : 0;
  if (argv.length !== offset + 2 || argv[offset] !== "--request") throw new Error("Usage : dynamic-text-render-runner.mjs [--preflight-only] --request <fichier-json>");
  const dataRoot = appDataRoot();
  const expectedProjectId = process.env.TRACK_AGENT_ARTIFACT_PROJECT_ID || "";
  const { request } = await readRequest(argv[offset + 1], dataRoot, expectedProjectId);
  const preflight = await makePreflight(request, dataRoot);
  if (preflightOnly) {
    console.log(JSON.stringify(preflight));
    return;
  }
  const receipt = await render(request, preflight, dataRoot);
  console.log(JSON.stringify(receipt));
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  runCli().catch((error) => {
    console.error(error instanceof Error ? error.message : String(error));
    process.exitCode = 1;
  });
}
