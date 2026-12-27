import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import { access, copyFile, lstat, mkdir, readFile, realpath, rm, stat, statfs } from "node:fs/promises";
import { constants as fsConstants } from "node:fs";
import { spawnSync } from "node:child_process";
import { createServer as createHttpServer } from "node:http";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { resolveDesktopDataRoot, resolveRuntime } from "./desktop-runtime-paths.mjs";
import { createHyperFramesMotionRender, getHyperFramesRender, getHyperFramesRenderFile } from "./hyperframes-render-service.mjs";
import { desktopRoot as desktopSourceRoot } from "./desktop-root.mjs";

const PROJECT_ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const CATALOG_PATH = path.join(desktopSourceRoot(PROJECT_ROOT), "resources", "motion-template-catalog.v1.json");
const MAX_REQUEST_BYTES = 1024 * 1024;
const MAX_MEDIA_BYTES = 10 * 1024 * 1024;
const UUID_V4 = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i;
const MEDIA_ID = /^media-[a-f0-9-]{20,80}$/;
const COLOR = /^#[0-9a-f]{6}$/i;
let localVideoServer = null;
let localVideoOrigin = "";

function desktopRoot() {
  const result = resolveDesktopDataRoot();
  if (!result.ready) throw new Error(result.reason || "Le profil Desktop partagé est introuvable.");
  return result.path;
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
  const runtime = resolveRuntime();
  const manifest = JSON.parse(await readFile(runtime.enginePackage, "utf8"));
  if (manifest.version !== "0.8.41") throw new Error(`HyperFrames Desktop 0.8.41 requis; version détectée : ${manifest.version || "inconnue"}.`);
  await Promise.all([runtime.engineEntry, runtime.browser, runtime.ffmpeg].map((file) => access(file)));
  const browserCheck = spawnSync(runtime.browser, ["--version"], { encoding: "utf8", windowsHide: true, timeout: 15_000, maxBuffer: 1024 * 1024 });
  if (browserCheck.error || browserCheck.status !== 0 || !/(?:Chrome|Chromium)/iu.test(`${browserCheck.stdout || ""}${browserCheck.stderr || ""}`)) {
    throw new Error(`Chrome Headless Shell HyperFrames absent ou incompatible : ${browserCheck.error?.message || (browserCheck.stderr || "").slice(0, 400)}`);
  }
  const ffmpegCheck = spawnSync(runtime.ffmpeg, ["-version"], { encoding: "utf8", windowsHide: true, timeout: 20_000, maxBuffer: 1024 * 1024 });
  if (ffmpegCheck.error || ffmpegCheck.status !== 0) throw new Error(`FFmpeg absent ou incompatible : ${ffmpegCheck.error?.message || (ffmpegCheck.stderr || "").slice(0, 400)}`);
  const encoderCheck = spawnSync(runtime.ffmpeg, ["-hide_banner", "-encoders"], { encoding: "utf8", windowsHide: true, timeout: 20_000, maxBuffer: 2 * 1024 * 1024 });
  if (encoderCheck.error || encoderCheck.status !== 0 || !/\blibopenh264\b/u.test(`${encoderCheck.stdout || ""}${encoderCheck.stderr || ""}`)) {
    throw new Error("FFmpeg HyperFrames doit exposer l’encodeur logiciel libopenh264.");
  }
  const space = await statfs(dataRoot);
  return { node: process.versions.node, packages: { hyperframes: manifest.version }, ffmpeg: String(ffmpegCheck.stdout || ffmpegCheck.stderr || "").split(/\r?\n/, 1)[0].trim(), ffmpegPath: runtime.ffmpeg, browserExecutable: runtime.browser, availableSpaceBytes: Number(space.bavail) * Number(space.bsize) };
}

async function startMediaServer(dataRoot) {
  if (localVideoServer) return { module: localVideoServer, origin: localVideoOrigin };
  const server = createHttpServer(async (request, response) => {
    const url = new URL(request.url || "/", "http://127.0.0.1");
    const match = /^\/api\/motion\/media\/(media-[a-f0-9-]{20,80})$/u.exec(url.pathname);
    const corsHeaders = {
      "Access-Control-Allow-Origin": "*",
      "Access-Control-Allow-Methods": "GET, HEAD, OPTIONS",
      "Access-Control-Allow-Headers": "Range",
      "Access-Control-Expose-Headers": "Accept-Ranges, Content-Length, Content-Range, Content-Type",
      "X-Content-Type-Options": "nosniff",
      "Cache-Control": "no-store",
    };
    if (request.method === "OPTIONS") {
      response.writeHead(204, corsHeaders);
      response.end();
      return;
    }
    if (!match || !["GET", "HEAD"].includes(request.method || "")) {
      response.writeHead(404, { ...corsHeaders, "Content-Type": "application/json; charset=utf-8" });
      response.end(JSON.stringify({ error: "Média Motion introuvable." }));
      return;
    }
    try {
      const projectId = String(url.searchParams.get("projectId") || "");
      const media = await validateMedia(match[1], projectId, [
        "image/png", "image/jpeg", "image/webp", "video/mp4", "video/webm",
        "audio/mpeg", "audio/wav", "audio/x-m4a", "audio/ogg", "audio/aac",
      ], dataRoot);
      const info = await stat(media.path);
      let start = 0;
      let end = info.size - 1;
      const rangeHeader = request.headers.range;
      if (rangeHeader) {
        const range = /^bytes=(\d*)-(\d*)$/u.exec(rangeHeader);
        if (!range || (!range[1] && !range[2])) {
          response.writeHead(416, { ...corsHeaders, "Content-Range": `bytes */${info.size}` });
          response.end();
          return;
        }
        if (!range[1]) {
          const suffixLength = Number(range[2]);
          start = Math.max(0, info.size - suffixLength);
        } else {
          start = Number(range[1]);
          if (range[2]) end = Math.min(Number(range[2]), end);
        }
        if (start > end || start >= info.size) {
          response.writeHead(416, { ...corsHeaders, "Content-Range": `bytes */${info.size}` });
          response.end();
          return;
        }
      }
      const partial = Boolean(rangeHeader);
      response.writeHead(partial ? 206 : 200, {
        ...corsHeaders,
        "Content-Type": media.mimeType,
        "Content-Length": String(end - start + 1),
        "Accept-Ranges": "bytes",
        ...(partial ? { "Content-Range": `bytes ${start}-${end}/${info.size}` } : {}),
      });
      if (request.method === "HEAD") response.end();
      else createReadStream(media.path, { start, end }).pipe(response);
    } catch (error) {
      const status = Number(error?.statusCode) === 400 ? 400 : 404;
      response.writeHead(status, { ...corsHeaders, "Content-Type": "application/json; charset=utf-8" });
      response.end(JSON.stringify({ error: status === 400 ? "projectId requis pour accéder au média." : "Média Motion introuvable." }));
    }
  });
  await new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(0, "127.0.0.1", resolve);
  });
  localVideoServer = server;
  localVideoOrigin = `http://127.0.0.1:${server.address().port}`;
  return { module: server, origin: localVideoOrigin };
}

async function stopMediaServer() {
  if (!localVideoServer) return;
  const server = localVideoServer;
  localVideoServer = null;
  localVideoOrigin = "";
  await new Promise((resolve) => server.close(() => resolve()));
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
    width, height, canvasWidth: baseWidth, canvasHeight: baseHeight, fps: 30, outputDir,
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
  await startMediaServer(dataRoot);
  try {
    const outputDir = await safeDirectory(dataRoot, ["artifacts", "motion-template-renders", createHash("sha256").update(request.project_id).digest("hex").slice(0, 24), `render-${request.request_id}`], true);
    if (outputDir !== preflight.outputDir) throw new Error("La destination a changé depuis le précontrôle.");
    const [{ buildMotionHyperFramesComponent }, { motionHyperFramesDurationFor }, { getMotionTemplate }] = await Promise.all([
      import("../backend/domain/motion-hyperframes/component.ts"),
      import("../backend/domain/motion-hyperframes/timing.ts"),
      import("../backend/domain/motion-template-catalog.ts"),
    ]);
    const template = getMotionTemplate(request.draft.templateId);
    if (template.id !== request.draft.templateId) throw new Error("Le template HyperFrames demandé est absent du catalogue source.");
    const mediaOrigin = localVideoOrigin;
    if (!mediaOrigin) throw new Error("Le serveur de médias local n’a pas fourni d’origine pour la composition HyperFrames.");
    const compositionHtml = buildMotionHyperFramesComponent({
      draft: request.draft,
      template,
      mediaBaseUrl: `${mediaOrigin}/api/motion/media?projectId=${encodeURIComponent(request.project_id)}`,
      width: preflight.canvasWidth,
      height: preflight.canvasHeight,
      fps: preflight.fps,
      stylesheetHref: "vendor/tailwind.css",
      gsapHref: "vendor/gsap.min.js",
    });
    const renderStartedAt = new Date().toISOString();
    const render = await createHyperFramesMotionRender({
      projectId: request.project_id,
      ownerId: "desktop-motion-template",
      quality: request.quality,
      compositionHtml,
      durationSeconds: motionHyperFramesDurationFor(request.draft.durationSeconds, preflight.fps),
      width: preflight.canvasWidth,
      height: preflight.canvasHeight,
      outputWidth: preflight.width,
      outputHeight: preflight.height,
      fps: preflight.fps,
      includeAudio: Boolean(request.draft.voiceAssetId),
    });
    const deadline = Date.now() + 30 * 60 * 1000;
    let renderState = render;
    while (renderState.status === "queued" || renderState.status === "running") {
      if (Date.now() >= deadline) throw new Error("Le rendu HyperFrames a dépassé le délai de 30 minutes.");
      await new Promise((resolve) => setTimeout(resolve, 400));
      renderState = await getHyperFramesRender(render.jobId, "desktop-motion-template");
      if (!renderState) throw new Error("Le service HyperFrames a perdu l’identifiant du rendu Desktop.");
    }
    if (renderState.status !== "completed") throw new Error(renderState.error || "Le moteur HyperFrames n’a pas terminé le rendu.");
    const source = await getHyperFramesRenderFile(render.jobId, "mp4", "desktop-motion-template");
    if (!source) throw new Error("Le MP4 HyperFrames terminé est absent du registre de rendus.");
    const sourcePath = source.filePath;
    const sourceInfo = await lstat(sourcePath);
    if (sourceInfo.isSymbolicLink() || !sourceInfo.isFile() || sourceInfo.size < 1) throw new Error("Le MP4 HyperFrames est absent ou vide.");
    const fileName = `motion-hyperframes-${request.draft.templateId}.mp4`;
    const outputPath = path.join(outputDir, fileName);
    await copyFile(sourcePath, outputPath);
    const outputInfo = await stat(outputPath);
    const completedAt = new Date().toISOString();
    return {
      format: "track-content-motion-template-render-v1", schemaVersion: 1,
      requestId: request.request_id, projectId: request.project_id, expectedRevision: request.expected_revision,
      quality: request.quality, templateId: request.draft.templateId, renderId: render.jobId,
      draftSha256: createHash("sha256").update(JSON.stringify(request.draft)).digest("hex"),
      fileName, filePath: outputPath, mimeType: "video/mp4", sizeBytes: outputInfo.size,
      sha256: await sha256File(outputPath), width: preflight.width, height: preflight.height,
      durationSeconds: motionHyperFramesDurationFor(request.draft.durationSeconds, preflight.fps), rendererRequestId: render.jobId,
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
