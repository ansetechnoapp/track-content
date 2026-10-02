import { createHash, randomUUID } from "node:crypto";
import { createReadStream } from "node:fs";
import { access, lstat, mkdir, readFile, realpath, rename, rm, stat, statfs } from "node:fs/promises";
import { constants as fsConstants } from "node:fs";
import { spawnSync } from "node:child_process";
import { createServer } from "node:net";
import { Readable } from "node:stream";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import ffmpegStatic from "ffmpeg-static";
import { resolveRemotionBrowserOptions } from "./remotion-runtime.mjs";

const PROJECT_ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const CATALOG_PATH = path.join(PROJECT_ROOT, "native", "track-content-desktop", "resources", "motion-template-catalog.v1.json");
const MAX_REQUEST_BYTES = 1024 * 1024;
const MAX_MEDIA_BYTES = 10 * 1024 * 1024;
const UUID_V4 = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i;
const MEDIA_ID = /^media-[a-f0-9-]{20,80}$/;
const COLOR = /^#[0-9a-f]{6}$/i;
let localVideoServer = null;
let localVideoOrigin = "";

function desktopRoot() {
  const appData = process.env.LOCALAPPDATA;
  if (!appData) throw new Error("LOCALAPPDATA est absent; le runner Motion Desktop ne peut pas localiser son stockage.");
  return path.join(appData, "TrackContent", "Desktop");
}

function strictKeys(value, allowed, label) {
  const extra = Object.keys(value).filter((key) => !allowed.includes(key));
  if (extra.length) throw new Error(`${label} contient un champ inconnu : ${extra.join(", ")}.`);
}

function safeText(value, label, maximum) {
  if (typeof value !== "string" || value.length > maximum) throw new Error(`${label} doit être un texte de ${maximum} caractères au plus.`);
  return value;
}

async function loadCatalog() {
  const catalog = JSON.parse(await readFile(CATALOG_PATH, "utf8"));
  if (catalog.schema_version !== 1 || !Array.isArray(catalog.templates) || catalog.templates.length !== 123) {
    throw new Error("Le catalogue Motion embarqué est absent ou ne contient pas les 123 templates attendus.");
  }
  return catalog;
}

async function validateMedia(assetId, projectId, expectedKinds, dataRoot) {
  if (!MEDIA_ID.test(assetId)) throw new Error(`Identifiant de média invalide : ${assetId || "vide"}.`);
  const mediaRoot = path.join(dataRoot, "motion-media");
  const [rootPath, canonicalMediaRoot] = await Promise.all([realpath(dataRoot), realpath(mediaRoot)]);
  if (!canonicalMediaRoot.startsWith(rootPath + path.sep)) throw new Error("Le dossier motion-media sort de la bibliothèque Desktop.");
  const binary = path.join(canonicalMediaRoot, `${assetId}.bin`);
  const metadataPath = path.join(canonicalMediaRoot, `${assetId}.json`);
  const [binaryInfo, metadataInfo, metadata] = await Promise.all([
    lstat(binary), lstat(metadataPath), readFile(metadataPath, "utf8").then(JSON.parse),
  ]);
  if (binaryInfo.isSymbolicLink() || !binaryInfo.isFile() || binaryInfo.size < 1 || binaryInfo.size > MAX_MEDIA_BYTES
    || metadataInfo.isSymbolicLink() || !metadataInfo.isFile() || metadataInfo.size > 64 * 1024) {
    throw new Error(`Le média ${assetId} est absent, détourné ou dépasse 10 Mio.`);
  }
  const expectedHash = createHash("sha256").update(projectId).digest("hex").slice(0, 32);
  if (metadata.assetId !== assetId || metadata.projectIdHash !== expectedHash || !expectedKinds.includes(metadata.mimeType)) {
    throw new Error(`Le média ${assetId} n’appartient pas au projet actif ou son type ne correspond pas.`);
  }
  const digest = await sha256File(binary);
  if (metadata.sha256 !== digest || metadata.sizeBytes !== binaryInfo.size) throw new Error(`L’empreinte du média ${assetId} ne correspond plus aux métadonnées.`);
  return { assetId, path: binary, sizeBytes: binaryInfo.size, mimeType: metadata.mimeType };
}

async function sha256File(filePath) {
  const digest = createHash("sha256");
  for await (const chunk of createReadStream(filePath)) digest.update(chunk);
  return digest.digest("hex");
}

export function normalizeRequest(value, expectedProjectId = "") {
  strictKeys(value, ["format", "schema_version", "request_id", "project_id", "expected_revision", "quality", "draft"], "request");
  if (value.format !== "track-content-motion-template-request-v1" || value.schema_version !== 1) throw new Error("Format de demande Motion Desktop inconnu.");
  if (typeof value.request_id !== "string" || !UUID_V4.test(value.request_id)) throw new Error("request_id doit être un UUID v4.");
  if (typeof value.project_id !== "string" || !/^[A-Za-z0-9][A-Za-z0-9._-]{0,119}$/.test(value.project_id)) throw new Error("project_id natif invalide.");
  if (expectedProjectId && expectedProjectId !== value.project_id) throw new Error("project_id ne correspond pas au projectId approuvé par le pont Desktop.");
  if (!Number.isSafeInteger(value.expected_revision) || value.expected_revision < 0) throw new Error("expected_revision est invalide.");
  if (!["preview", "final"].includes(value.quality)) throw new Error("quality doit être preview ou final.");
  strictKeys(value.draft, ["version", "templateId", "title", "durationSeconds", "format", "imageMode", "backgroundMode", "backgroundVideoAssetId", "backgroundVideoName", "backgroundVideoDurationSeconds", "showSubtitles", "subtitle", "accent", "background", "slots", "voiceAssetId", "voiceName", "automationText", "automationAnchor", "automationVariant", "updatedAt"], "draft");
  if (!Array.isArray(value.draft.slots) || value.draft.slots.length < 1 || value.draft.slots.length > 360) throw new Error("Le storyboard doit contenir de 1 à 360 emplacements.");
  return value;
}

async function readRequest(requestPath, dataRoot, expectedProjectId) {
  const inputRoot = path.join(dataRoot, "agent-inputs");
  const [rootCanonical, inputCanonical] = await Promise.all([realpath(dataRoot), realpath(inputRoot)]);
  if (!inputCanonical.startsWith(rootCanonical + path.sep)) throw new Error("Le dossier agent-inputs sort de Desktop.");
  const unresolved = path.resolve(requestPath);
  const initialInfo = await lstat(unresolved);
  if (!initialInfo.isFile() || initialInfo.isSymbolicLink() || initialInfo.size > MAX_REQUEST_BYTES) throw new Error("La demande doit être un fichier JSON ordinaire de 1 Mio au plus.");
  const [canonicalInput, canonicalFile] = await Promise.all([realpath(inputCanonical), realpath(unresolved)]);
  if (!canonicalFile.startsWith(canonicalInput + path.sep)) throw new Error("La demande doit venir de Desktop agent-inputs.");
  const checked = await lstat(canonicalFile);
  if (!checked.isFile() || checked.isSymbolicLink() || checked.size > MAX_REQUEST_BYTES) throw new Error("Le fichier de demande a changé depuis son contrôle.");
  const value = JSON.parse(await readFile(canonicalFile, "utf8"));
  return { request: normalizeRequest(value, expectedProjectId), requestPath: canonicalFile };
}

export async function validateDraft(request, dataRoot) {
  const catalog = await loadCatalog();
  const draft = request.draft;
  if (draft.version !== catalog.template_version) throw new Error("La version du brouillon ne correspond pas au catalogue Motion livré.");
  const template = catalog.templates.find((item) => item.id === draft.templateId);
  if (!template) throw new Error(`Template Motion inconnu : ${draft.templateId}.`);
  const duration = catalog.minimum_duration_seconds <= draft.durationSeconds && draft.durationSeconds <= catalog.maximum_duration_seconds;
  if (!Number.isInteger(draft.durationSeconds) || !duration) throw new Error("La durée Motion doit être comprise entre 5 et 180 secondes.");
  if (!new Set(catalog.formats).has(draft.format) || !new Set(catalog.image_modes).has(draft.imageMode) || !new Set(catalog.background_modes).has(draft.backgroundMode)) throw new Error("Format, mode image ou mode de fond Motion invalide.");
  safeText(draft.title, "title", 160);
  if (!draft.title.trim() || !COLOR.test(draft.accent) || !COLOR.test(draft.background) || typeof draft.showSubtitles !== "boolean") throw new Error("Le titre, les couleurs ou l’option de sous-titre sont invalides.");
  safeText(draft.subtitle, "subtitle", 600);
  safeText(draft.automationText, "automationText", 180);
  safeText(draft.automationAnchor, "automationAnchor", 180);
  if (!Number.isInteger(draft.automationVariant) || draft.automationVariant < 1 || draft.automationVariant > 3) throw new Error("automationVariant doit être compris entre 1 et 3.");
  const fixedCount = draft.durationSeconds * catalog.images_per_second;
  if (draft.imageMode === "fixed-cadence" && draft.slots.length !== fixedCount) throw new Error(`Le storyboard fixe demande exactement ${fixedCount} images.`);
  const imageAssets = [];
  for (const [index, slot] of draft.slots.entries()) {
    strictKeys(slot, ["id", "index", "role", "caption", "mediaId", "mediaName", "width", "height", "aspectRatio", "cropMode"], `draft.slots[${index}]`);
    if (slot.index !== index + 1 || !template.imageRoles.includes(slot.role) || !["cover", "contain"].includes(slot.cropMode)) throw new Error(`L’emplacement image ${index + 1} est invalide.`);
    safeText(slot.caption, `caption[${index + 1}]`, 240);
    safeText(slot.mediaName, `mediaName[${index + 1}]`, 180);
    if (slot.mediaId) imageAssets.push(await validateMedia(slot.mediaId, request.project_id, ["image/png", "image/jpeg", "image/webp"], dataRoot));
    else if (draft.imageMode === "fixed-cadence" && !(draft.backgroundMode === "video" && draft.backgroundVideoAssetId)) throw new Error(`L’image ${index + 1} manque pour le mode storyboard fixe.`);
  }
  let backgroundVideo = null;
  if (draft.backgroundMode === "video") backgroundVideo = await validateMedia(draft.backgroundVideoAssetId, request.project_id, ["video/mp4", "video/webm"], dataRoot);
  if (!backgroundVideo && imageAssets.length === 0) throw new Error("Ajoutez au moins une image ou une vidéo de fond avant le rendu.");
  let voice = null;
  if (draft.voiceAssetId) voice = await validateMedia(draft.voiceAssetId, request.project_id, ["audio/mpeg", "audio/wav", "audio/x-m4a", "audio/ogg", "audio/aac"], dataRoot);
  if (draft.templateId === "audio-centered-cards" && (!voice || !draft.slots.some((slot) => slot.caption.trim()))) throw new Error("Le template Audio → cartes requiert un fichier audio et au moins un texte de carte.");
  return { catalog, template, imageAssets, backgroundVideo, voice };
}

async function checkRendererRuntime(dataRoot) {
  const packageJson = JSON.parse(await readFile(path.join(PROJECT_ROOT, "package.json"), "utf8"));
  const versions = {};
  for (const name of ["@remotion/bundler", "@remotion/renderer", "remotion"]) {
    const expected = packageJson.dependencies?.[name];
    const installed = JSON.parse(await readFile(path.join(PROJECT_ROOT, "node_modules", ...name.split("/"), "package.json"), "utf8"));
    if (!expected || installed.version !== expected) throw new Error(`${name} attendu en ${expected || "version déclarée"}, trouvé ${installed.version || "inconnu"}.`);
    versions[name] = installed.version;
  }
  const compositionSource = await readFile(path.join(PROJECT_ROOT, "remotion", "Root.tsx"), "utf8");
  if (!/id=["']TemplateVideo["']/.test(compositionSource) || !/component=\{TemplateVideoComposition\}/.test(compositionSource)) throw new Error("Composition TemplateVideo absente de Remotion Root.");
  const ffmpeg = ffmpegStatic || "ffmpeg";
  const ffmpegCheck = spawnSync(ffmpeg, ["-version"], { encoding: "utf8", windowsHide: true, timeout: 20_000, maxBuffer: 1024 * 1024 });
  if (ffmpegCheck.error || ffmpegCheck.status !== 0) throw new Error(`FFmpeg absent ou incompatible : ${ffmpegCheck.error?.message || (ffmpegCheck.stderr || "").slice(0, 400)}`);
  const browserOptions = resolveRemotionBrowserOptions();
  if (browserOptions.browserExecutable) await access(browserOptions.browserExecutable).catch(() => { throw new Error(`Chromium headless livré introuvable : ${browserOptions.browserExecutable}`); });
  const space = await statfs(dataRoot);
  return { node: process.versions.node, packages: versions, ffmpeg: String(ffmpegCheck.stdout || ffmpegCheck.stderr || "").split(/\r?\n/, 1)[0].trim(), browserExecutable: browserOptions.browserExecutable || null, availableSpaceBytes: Number(space.bavail) * Number(space.bsize) };
}

async function reserveLocalPort() {
  const server = createServer();
  await new Promise((resolve, reject) => { server.once("error", reject); server.listen(0, "127.0.0.1", resolve); });
  const port = server.address().port;
  await new Promise((resolve, reject) => server.close((error) => error ? reject(error) : resolve()));
  return port;
}

async function startMediaServer(dataRoot) {
  if (localVideoServer) return { module: localVideoServer, origin: localVideoOrigin };
  const port = await reserveLocalPort();
  process.env.TRACK_CONTENT_DESKTOP_DATA_DIR = dataRoot;
  process.env.TRACK_VIDEO_PORT = String(port);
  const serverModule = await import("./video-render-server.mjs");
  const origin = `http://127.0.0.1:${port}`;
  const startedAt = Date.now();
  while (Date.now() - startedAt < 30_000) {
    try {
      const response = await fetch(`${origin}/health`, { signal: AbortSignal.timeout(1500) });
      if (response.ok) {
        localVideoServer = serverModule;
        localVideoOrigin = origin;
        return { module: serverModule, origin };
      }
      throw new Error(`Le contrôle /health a répondu ${response.status}.`);
    } catch (error) {
      if (Date.now() - startedAt > 28_000) {
        await serverModule.closeVideoRenderServer().catch(() => undefined);
        throw error;
      }
      await new Promise((resolve) => setTimeout(resolve, 350));
    }
  }
  await serverModule.closeVideoRenderServer().catch(() => undefined);
  throw new Error("Le serveur média local n’a pas répondu à /health en 30 secondes.");
}

async function stopMediaServer() {
  if (!localVideoServer) return;
  const module = localVideoServer;
  localVideoServer = null;
  localVideoOrigin = "";
  await module.closeVideoRenderServer().catch(() => undefined);
}

export async function makePreflight(request, dataRoot) {
  const normalized = await validateDraft(request, dataRoot);
  const capabilities = await checkRendererRuntime(dataRoot);
  await access(dataRoot, fsConstants.W_OK).catch(() => { throw new Error("Le stockage Desktop n’est pas accessible en écriture."); });
  const baseWidth = request.draft.format === "16:9" ? 1920 : 1080;
  const baseHeight = request.draft.format === "16:9" ? 1080 : 1920;
  const scale = request.quality === "preview" ? 0.5 : 1;
  const width = Math.round(baseWidth * scale); const height = Math.round(baseHeight * scale);
  const bitrate = request.quality === "preview" ? 4_000_000 : 10_000_000;
  const requiredFreeMiB = 1024 + Math.ceil((bitrate * request.draft.durationSeconds / 8 / (1024 * 1024)) * 1.3);
  const availableMiB = Math.floor(capabilities.availableSpaceBytes / (1024 * 1024));
  if (availableMiB < requiredFreeMiB) throw new Error(`Espace libre insuffisant : ${availableMiB} Mio; ${requiredFreeMiB} Mio requis par estimation.`);
  const projectHash = createHash("sha256").update(request.project_id).digest("hex").slice(0, 24);
  const outputParent = path.join(dataRoot, "artifacts", "motion-template-renders", projectHash);
  await safeDirectory(dataRoot, ["artifacts", "motion-template-renders", projectHash], false);
  const outputDir = path.join(outputParent, `render-${request.request_id}`);
  try { await lstat(outputDir); throw new Error("Le dossier de destination de ce rendu existe déjà; créez une nouvelle demande."); }
  catch (error) { if (error.code !== "ENOENT") throw error; }
  const service = await startMediaServer(dataRoot);
  return {
    format: "track-content-motion-template-preflight-v1", schemaVersion: 1, ready: true,
    requestId: request.request_id, projectId: request.project_id, expectedRevision: request.expected_revision,
    quality: request.quality, templateId: normalized.template.id, templateName: normalized.template.name,
    durationSeconds: request.draft.durationSeconds, imageCount: normalized.imageAssets.length,
    width, height, fps: 30, outputDir,
    resources: process.env.TRACK_CONTENT_RESOURCE_LEASE ? JSON.parse(process.env.TRACK_CONTENT_RESOURCE_LEASE).resources || null : null,
    disk: { availableMiB, requiredFreeMiB, estimate: true },
    capabilities: { ...capabilities, mediaOrigin: service.origin },
  };
}

async function safeDirectory(dataRoot, segments, create) {
  const canonicalRoot = await realpath(dataRoot);
  let current = canonicalRoot;
  for (const segment of segments) {
    current = path.join(current, segment);
    if (create) await mkdir(current).catch((error) => { if (error.code !== "EEXIST") throw error; });
    let info;
    try { info = await lstat(current); }
    catch (error) { if (!create && error.code === "ENOENT") return current; throw error; }
    if (info.isSymbolicLink() || !info.isDirectory()) throw new Error(`La destination Desktop contient un lien symbolique ou un élément non dossier : ${current}`);
    const canonical = await realpath(current);
    if (!canonical.startsWith(canonicalRoot + path.sep)) throw new Error(`La destination sort de Desktop : ${current}`);
    current = canonical;
  }
  return current;
}

async function render(request, preflight, dataRoot) {
  const mediaServer = await startMediaServer(dataRoot);
  try {
    const outputDir = await safeDirectory(dataRoot, ["artifacts", "motion-template-renders", createHash("sha256").update(request.project_id).digest("hex").slice(0, 24), `render-${request.request_id}`], true);
    if (outputDir !== preflight.outputDir) throw new Error("La destination a changé depuis le précontrôle.");
    const { renderVisualStoryRequest, getMotionRenderPath, getMotionRenderMetadataPath } = await import("./remotion-render-service.mjs");
    const renderStartedAt = new Date().toISOString();
    const input = Readable.from([Buffer.from(JSON.stringify({ projectId: request.project_id, quality: request.quality, draft: request.draft }))]);
    input.url = "/api/motion/render"; input.method = "POST"; input.headers = { "x-track-request-id": `desktop-${request.request_id}` };
    const result = await renderVisualStoryRequest(input);
    if (result.status !== 200) throw new Error(result.body?.error || `Le moteur Remotion a répondu ${result.status}.`);
    const renderId = result.body.renderId;
    if (typeof renderId !== "string" || !/^template-[0-9]+-[a-f0-9]{8}$/.test(renderId)) throw new Error("Identifiant de rendu Remotion non reconnu.");
    const sourcePath = getMotionRenderPath(renderId);
    const metadataPath = getMotionRenderMetadataPath(renderId);
    const sourceInfo = await lstat(sourcePath);
    if (sourceInfo.isSymbolicLink() || !sourceInfo.isFile() || sourceInfo.size < 1) throw new Error("Le MP4 Remotion est absent ou vide.");
    if (typeof result.body.fileName !== "string" || path.basename(result.body.fileName) !== result.body.fileName || !result.body.fileName.toLowerCase().endsWith(".mp4")) throw new Error("Nom du MP4 Remotion invalide.");
    const outputPath = path.join(outputDir, result.body.fileName);
    await rename(sourcePath, outputPath);
    await rm(metadataPath, { force: true });
    const outputInfo = await stat(outputPath);
    const completedAt = new Date().toISOString();
    return {
      format: "track-content-motion-template-render-v1", schemaVersion: 1,
      requestId: request.request_id, projectId: request.project_id, expectedRevision: request.expected_revision,
      quality: request.quality, templateId: request.draft.templateId, renderId,
      draftSha256: createHash("sha256").update(JSON.stringify(request.draft)).digest("hex"),
      fileName: result.body.fileName, filePath: outputPath, mimeType: "video/mp4", sizeBytes: outputInfo.size,
      sha256: await sha256File(outputPath), width: result.body.width, height: result.body.height,
      durationSeconds: result.body.durationSeconds, rendererRequestId: result.body.requestId,
      renderStartedAt, completedAt, outputDirectory: outputDir, estimatedDisk: preflight.disk,
    };
  } catch (error) {
    await rm(preflight.outputDir, { recursive: true, force: true }).catch(() => undefined);
    throw error;
  } finally {
    await stopMediaServer();
  }
}

export async function runCli(argv = process.argv.slice(2)) {
  const preflightOnly = argv[0] === "--preflight-only";
  const offset = preflightOnly ? 1 : 0;
  if (argv.length !== offset + 2 || argv[offset] !== "--request") throw new Error("Usage : motion-template-desktop-runner.mjs [--preflight-only] --request <fichier-json>");
  const dataRoot = desktopRoot();
  const expectedProjectId = process.env.TRACK_AGENT_ARTIFACT_PROJECT_ID || "";
  const { request } = await readRequest(argv[offset + 1], dataRoot, expectedProjectId);
  const preflight = await makePreflight(request, dataRoot);
  if (preflightOnly) { console.log(JSON.stringify(preflight)); await stopMediaServer(); return; }
  console.log(JSON.stringify(await render(request, preflight, dataRoot)));
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  runCli().catch((error) => { console.error(error instanceof Error ? error.message : String(error)); process.exitCode = 1; });
}
