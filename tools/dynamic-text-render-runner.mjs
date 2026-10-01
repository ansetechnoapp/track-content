#!/usr/bin/env node

import { createHash, randomUUID } from "node:crypto";
import { createReadStream } from "node:fs";
import { constants as fsConstants } from "node:fs";
import { access, lstat, mkdir, readFile, realpath, rename, rm, stat, statfs } from "node:fs/promises";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath, pathToFileURL } from "node:url";
import ffmpegStatic from "ffmpeg-static";
import { resolveRemotionBrowserOptions } from "./remotion-runtime.mjs";
import { Readable } from "node:stream";

const PROJECT_ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const MAX_REQUEST_BYTES = 1024 * 1024;
const MAX_CUES = 400;
const BUNDLE_AND_TEMP_RESERVE_MIB = 1024;
const TEMPLATE_IDS = new Set(["clean-captions", "karaoke-highlight", "hook-impact", "keyword-punch", "advice-card", "cta-final"]);
const COLOR = /^#[0-9a-f]{6}$/i;

function appDataRoot() {
  const configured = process.env.TRACK_CONTENT_DESKTOP_DATA_DIR;
  if (configured) return path.resolve(configured);
  const localAppData = process.env.LOCALAPPDATA;
  if (!localAppData) throw new Error("LOCALAPPDATA ou TRACK_CONTENT_DESKTOP_DATA_DIR est requis pour le moteur natif.");
  return path.join(path.resolve(localAppData), "TrackContent", "Desktop");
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
  const packageJson = JSON.parse(await readFile(path.join(PROJECT_ROOT, "package.json"), "utf8"));
  const requiredPackages = ["@remotion/bundler", "@remotion/renderer", "remotion"];
  const versions = {};
  for (const name of requiredPackages) {
    const expected = packageJson.dependencies?.[name];
    const installedPath = path.join(PROJECT_ROOT, "node_modules", ...name.split("/"), "package.json");
    const installed = JSON.parse(await readFile(installedPath, "utf8"));
    if (!expected || installed.version !== expected) throw new Error(`${name} doit être ${expected || "déclaré"}; version trouvée : ${installed.version || "inconnue"}.`);
    versions[name] = installed.version;
  }
  const compositionSource = await readFile(path.join(PROJECT_ROOT, "remotion", "Root.tsx"), "utf8");
  if (!/id=["']DynamicText["']/.test(compositionSource) || !/component=\{DynamicTextComposition\}/.test(compositionSource)) {
    throw new Error("La composition Remotion DynamicText est absente de remotion/Root.tsx.");
  }
  const ffmpeg = ffmpegStatic || "ffmpeg";
  const ffmpegCheck = spawnSync(ffmpeg, ["-version"], { encoding: "utf8", windowsHide: true, timeout: 20_000, maxBuffer: 1024 * 1024 });
  if (ffmpegCheck.error || ffmpegCheck.status !== 0) throw new Error(`FFmpeg est absent ou incompatible : ${ffmpegCheck.error?.message || (ffmpegCheck.stderr || "").slice(0, 400)}`);
  const browserOptions = resolveRemotionBrowserOptions();
  if (browserOptions.browserExecutable) {
    await access(browserOptions.browserExecutable).catch(() => {
      throw new Error(`Chromium headless embarqué introuvable : ${browserOptions.browserExecutable}`);
    });
  }
  const free = await statfs(dataRoot);
  return {
    node: process.versions.node,
    packages: versions,
    ffmpeg: String(ffmpegCheck.stdout || ffmpegCheck.stderr || "").split(/\r?\n/, 1)[0].trim(),
    ...(browserOptions.browserExecutable ? { browserExecutable: browserOptions.browserExecutable } : {}),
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
  const { renderDynamicTextRequest, getMotionRenderPath, getMotionRenderMetadataPath } = await import("./remotion-render-service.mjs");
  const renderStartedAt = new Date().toISOString();
  const projectHash = createHash("sha256").update(request.project_id).digest("hex").slice(0, 24);
  const resultParent = await checkDirectoryChain(dataRoot, ["artifacts", "dynamic-text", projectHash], { create: true });
  if (path.dirname(preflight.outputDir) !== resultParent) throw new Error("Le dossier de rendu a changé depuis le précontrôle.");
  await mkdir(preflight.outputDir, { recursive: false });
  const requestId = `dynamic-text-${randomUUID()}`;
  const body = {
    projectId: request.project_id,
    quality: request.quality,
    draft: request.draft,
    template: request.template,
  };
  const input = Readable.from([Buffer.from(JSON.stringify(body), "utf8")]);
  input.url = "/api/dynamic-text/render";
  input.method = "POST";
  input.headers = { "x-track-request-id": requestId };
  const result = await renderDynamicTextRequest(input);
  if (result.status !== 200) throw new Error(result.body?.error || `Le moteur Remotion a répondu ${result.status}.`);
  const renderId = result.body.renderId;
  const sourcePath = getMotionRenderPath(renderId);
  const metadataPath = getMotionRenderMetadataPath(renderId);
  const sourceInfo = await stat(sourcePath);
  if (!sourceInfo.isFile() || sourceInfo.size < 1) throw new Error("Le fichier MP4 du moteur est absent ou vide.");
  const outputPath = path.join(preflight.outputDir, result.body.fileName);
  await rename(sourcePath, outputPath);
  await rm(metadataPath, { force: true });
  const outputInfo = await stat(outputPath);
  const sha256 = await sha256File(outputPath);
  const completedAt = new Date().toISOString();
  return {
    format: "track-content-dynamic-text-render-v1",
    schemaVersion: 1,
    requestId: request.request_id,
    projectId: request.project_id,
    quality: request.quality,
    renderId,
    fileName: result.body.fileName,
    outputPath,
    sizeBytes: outputInfo.size,
    sha256,
    width: result.body.width,
    height: result.body.height,
    durationSeconds: result.body.durationSeconds,
    rendererRequestId: result.body.requestId,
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
