import { createHash, randomUUID } from "node:crypto";
import { createReadStream } from "node:fs";
import { access, lstat, mkdir, open, readFile, readdir, realpath, stat, statfs, writeFile } from "node:fs/promises";
import { spawn, spawnSync } from "node:child_process";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { getResourceSchedulerStatus, registerResourceProcess, resourceLeaseEnvironment, verifyResourceLease } from "./resource-scheduler.mjs";
import { terminateProcessTree } from "./local-process.mjs";
import {
  cleanFrameSequence,
  resolveOpenToonzWebmRuntime,
  stageFrameSequence,
  validateOpenToonzWebm,
  webmEncodeArgs,
} from "./opentoonz-webm-encoder.mjs";

const ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const PROJECTS_ROOT = path.resolve(process.env.TRACK_CONTENT_PROJECT_ROOT || path.join(ROOT, "project"));
const MiB = 1024 * 1024;
const MANIFEST_FORMAT = "track-content-opentoonz-render-manifest";
const RENDER_RESOURCES = Object.freeze({
  profile: "render",
  memoryMiB: 4096,
  cpuThreads: 2,
  locks: ["heavy-render", "opentoonz-render"],
});
const MAX_MANIFEST_BYTES = 1024 * 1024;
const MAX_SCENE_BYTES = 256 * MiB;
const MAX_RENDERED_FRAMES = 300;
const MAX_IMAGE_PIXELS = 50_000_000;
const MAX_LOG_CHARS = 2_000_000;
const RENDER_TIMEOUT_MS = 60 * 60 * 1000;

function fail(message) {
  throw new Error(message);
}

function parseArgs(argv) {
  const values = {};
  const allowed = new Set(["--action", "--project-id", "--local-project-id", "--manifest", "--preflight-digest"]);
  for (let index = 0; index < argv.length; index += 1) {
    const flag = argv[index];
    if (!allowed.has(flag) || Object.hasOwn(values, flag)) fail("Argument non reconnu ou répété : " + flag);
    const value = argv[index + 1];
    if (!value || value.startsWith("--")) fail("Valeur manquante pour " + flag);
    values[flag] = value;
    index += 1;
  }
  const action = values["--action"] || "";
  if (!["preflight", "render"].includes(action)) fail("Utilise --action preflight ou --action render.");
  for (const flag of ["--project-id", "--local-project-id", "--manifest"]) {
    if (!values[flag]) fail("Argument obligatoire : " + flag);
  }
  if (action === "render" && !/^[a-f0-9]{64}$/i.test(values["--preflight-digest"] || "")) {
    fail("Le rendu exige le preflightDigest SHA-256 fourni par opentoonz.preflight.");
  }
  return {
    action,
    projectId: values["--project-id"],
    localProjectId: values["--local-project-id"],
    manifestPath: values["--manifest"],
    preflightDigest: values["--preflight-digest"] || "",
  };
}

function isWithin(root, target) {
  const relative = path.relative(root, target);
  return relative === "" || (!relative.startsWith(".." + path.sep) && relative !== ".." && !path.isAbsolute(relative));
}

function resolveRelative(root, relative, label) {
  if (typeof relative !== "string" || !relative.trim() || path.isAbsolute(relative)) fail(label + " doit être un chemin relatif.");
  if (relative.split(/[\\/]/).some((part) => part === ".." || part === ".")) fail(label + " ne peut pas sortir ou remonter dans le dossier parent.");
  const resolved = path.resolve(root, relative);
  if (!isWithin(root, resolved) || resolved === root) fail(label + " doit rester sous son dossier racine.");
  return resolved;
}

function toProjectRelative(projectRoot, absolutePath) {
  return path.relative(projectRoot, absolutePath).split(path.sep).join("/");
}

function strictKeys(value, allowed, label) {
  if (!value || typeof value !== "object" || Array.isArray(value)) fail(label + " doit être un objet JSON.");
  const extra = Object.keys(value).filter((key) => !allowed.includes(key));
  if (extra.length) fail(label + " contient un champ inconnu : " + extra.join(", ") + ".");
}

function requireText(value, label, minimum = 3) {
  if (typeof value !== "string" || value.trim().length < minimum) fail(label + " doit contenir au moins " + minimum + " caractères utiles.");
  const normalized = value.trim();
  if (/à remplacer|a remplacer|à compléter|a completer|replace this|todo|placeholder/i.test(normalized)) {
    fail(label + " contient encore un texte d’exemple à remplacer.");
  }
  return normalized;
}

function requireInteger(value, label, minimum, maximum) {
  if (!Number.isSafeInteger(value) || value < minimum || value > maximum) {
    fail(label + " doit être un entier entre " + minimum + " et " + maximum + ".");
  }
  return value;
}

async function sha256File(filePath) {
  const digest = createHash("sha256");
  for await (const chunk of createReadStream(filePath)) digest.update(chunk);
  return digest.digest("hex");
}

async function existingFile(projectRoot, relative, label, { maximumBytes = Number.MAX_SAFE_INTEGER, allowEmpty = false } = {}) {
  const candidate = resolveRelative(projectRoot, relative, label);
  const initial = await lstat(candidate);
  if (initial.isSymbolicLink() || !initial.isFile() || (!allowEmpty && initial.size < 1) || initial.size > maximumBytes) {
    fail(label + " doit être un fichier normal sous la limite de " + maximumBytes + " octets.");
  }
  const canonical = await realpath(candidate);
  if (!isWithin(projectRoot, canonical)) fail(label + " sort du dossier réel du projet.");
  const checked = await lstat(canonical);
  if (checked.isSymbolicLink() || !checked.isFile() || checked.size !== initial.size) fail(label + " a changé pendant son contrôle.");
  return { absolute: canonical, sizeBytes: checked.size };
}

async function verifyOutputAncestors(projectRoot, outputRoot) {
  if (!isWithin(projectRoot, outputRoot) || outputRoot === projectRoot) fail("Le dossier de sortie doit rester dans le projet.");
  let current = projectRoot;
  const relative = path.relative(projectRoot, outputRoot);
  for (const segment of relative.split(path.sep).filter(Boolean)) {
    current = path.join(current, segment);
    try {
      const info = await lstat(current);
      if (info.isSymbolicLink() || !info.isDirectory()) fail("Un parent de sortie est un lien symbolique ou n’est pas un dossier.");
      const canonical = await realpath(current);
      if (!isWithin(projectRoot, canonical)) fail("Un dossier du chemin de sortie sort du projet.");
    } catch (error) {
      if (error?.code === "ENOENT") break;
      throw error;
    }
  }
  let probe = outputRoot;
  while (true) {
    try {
      const info = await stat(probe);
      if (!info.isDirectory()) fail("Le parent de sortie existant n’est pas un dossier.");
      return { existingDirectory: await realpath(probe), outputRoot };
    } catch (error) {
      if (error?.code !== "ENOENT") throw error;
      const parent = path.dirname(probe);
      if (parent === probe || !isWithin(projectRoot, parent)) fail("Aucun parent de sortie sûr n’a été trouvé.");
      probe = parent;
    }
  }
}

function readRegistryToonzRoot(key) {
  const result = spawnSync("reg.exe", ["query", key, "/v", "TOONZROOT"], {
    encoding: "utf8",
    windowsHide: true,
    timeout: 5000,
  });
  if (result.error || result.status !== 0) return "";
  const match = String(result.stdout || "").match(/TOONZROOT\s+REG_\w+\s+(.+?)\s*$/im);
  return match?.[1]?.trim() || "";
}

async function resolveStuffRoot() {
  if (process.platform !== "win32") fail("Cette action est configurée pour l’installation Windows d’OpenToonz du projet.");
  const candidates = [
    process.env.TOONZROOT?.trim(),
    readRegistryToonzRoot("HKLM\\Software\\OpenToonz\\OpenToonz"),
    readRegistryToonzRoot("HKLM\\Software\\WOW6432Node\\OpenToonz\\OpenToonz"),
    readRegistryToonzRoot("HKCU\\Software\\OpenToonz\\OpenToonz"),
  ].filter(Boolean);
  for (const candidate of [...new Set(candidates)]) {
    try {
      const info = await lstat(candidate);
      const canonical = await realpath(candidate);
      if (!info.isDirectory() || info.isSymbolicLink()) continue;
      const farm = await stat(path.join(canonical, "toonzfarm"));
      if (farm.isDirectory()) return canonical;
    } catch {
      // Continue through the known OpenToonz registry and environment sources.
    }
  }
  fail("Le dossier TOONZROOT d’OpenToonz est introuvable ou ne contient pas toonzfarm.");
}

async function resolveTcomposer() {
  const names = process.platform === "win32" ? ["tcomposer.exe"] : ["tcomposer"];
  const candidates = [];
  if (process.env.OPEN_TOONZ_TCOMPOSER?.trim()) candidates.push(process.env.OPEN_TOONZ_TCOMPOSER.trim());
  for (const root of [process.env.ProgramFiles, process.env["ProgramFiles(x86)"]].filter(Boolean)) {
    candidates.push(...names.map((name) => path.join(root, "OpenToonz", name)));
  }
  for (const directory of (process.env.PATH || "").split(path.delimiter).filter(Boolean)) {
    candidates.push(...names.map((name) => path.join(directory, name)));
  }
  for (const candidate of [...new Set(candidates)]) {
    let info;
    let canonical;
    try {
      info = await lstat(candidate);
      if (info.isSymbolicLink() || !info.isFile() || info.size < 1024) continue;
      canonical = await realpath(candidate);
    } catch {
      // Continue through the explicit install and PATH candidates.
      continue;
    }
    const versionResult = spawnSync(canonical, ["-version"], {
      encoding: "utf8",
      windowsHide: true,
      timeout: 10_000,
    });
    const versionOutput = String(versionResult.stdout || "") + "\n" + String(versionResult.stderr || "");
    const versionMatch = versionOutput.match(/OpenToonz\s+v?(\d+)\.(\d+)\.(\d+)/i);
    if (versionResult.error || !versionMatch) {
      fail("Impossible de lire la version de tcomposer avec -version.");
    }
    const version = versionMatch.slice(1, 4).join(".");
    if (versionMatch[1] !== "1" || versionMatch[2] !== "8") {
      fail("Cette action exige tcomposer 1.8.x; version détectée : " + version + ".");
    }
    return { executable: canonical, sizeBytes: info.size, sha256: await sha256File(canonical), version };
  }
  fail("tcomposer.exe est introuvable. Installe OpenToonz ou renseigne OPEN_TOONZ_TCOMPOSER.");
}

async function loadManifest(args) {
  if (!/^\d{8,}$/.test(args.localProjectId)) fail("local-project-id doit être le numéro numérique du dossier project/.");
  if (!/^projet-[a-z0-9-]+$/i.test(args.projectId)) fail("project-id doit être l’identifiant Studio inscrit dans Info.md.");
  const projectsInfo = await lstat(PROJECTS_ROOT);
  if (projectsInfo.isSymbolicLink() || !projectsInfo.isDirectory()) fail("TRACK_CONTENT_PROJECT_ROOT doit désigner le dossier canonique project/.");
  const projectsRoot = await realpath(PROJECTS_ROOT);
  for (const rootDocument of ["AGENTS.md", "Index.md"]) {
    await existingFile(projectsRoot, rootDocument, rootDocument);
  }
  const projectCandidate = path.resolve(projectsRoot, args.localProjectId);
  const projectInfo = await lstat(projectCandidate);
  if (projectInfo.isSymbolicLink() || !projectInfo.isDirectory()) fail("Le dossier local demandé n’est pas un dossier-projet normal.");
  const projectRoot = await realpath(projectCandidate);
  if (!isWithin(projectsRoot, projectRoot)) fail("Le dossier local réel sort du registre project/.");

  const manifestCandidate = resolveRelative(projectsRoot, args.manifestPath, "manifest");
  const manifestInfo = await lstat(manifestCandidate);
  if (manifestInfo.isSymbolicLink() || !manifestInfo.isFile() || manifestInfo.size < 1 || manifestInfo.size > MAX_MANIFEST_BYTES) {
    fail("Le manifeste doit être un fichier JSON normal de 1 Mio au plus.");
  }
  const manifestFile = await realpath(manifestCandidate);
  if (!isWithin(projectRoot, manifestFile)) fail("Le manifeste doit se trouver dans le dossier du projet demandé.");
  const manifestProjectPath = toProjectRelative(projectRoot, manifestFile);
  if (!manifestProjectPath.toLowerCase().startsWith("production/opentoonz/")) {
    fail("Le manifeste doit rester sous production/opentoonz/.");
  }
  const manifestBytes = await readFile(manifestFile);
  let manifest;
  try { manifest = JSON.parse(manifestBytes.toString("utf8")); } catch { fail("Le manifeste JSON est invalide."); }
  strictKeys(manifest, [
    "format",
    "schemaVersion",
    "projectId",
    "localProjectId",
    "context",
    "scenePath",
    "frameRange",
    "frameRateForAssembly",
    "outputName",
    "expectedOutputDimensions",
    "requireAlphaChannel",
  ], "manifest");
  if (manifest.format !== MANIFEST_FORMAT || manifest.schemaVersion !== 1) {
    fail("Le manifeste doit utiliser " + MANIFEST_FORMAT + ", schemaVersion 1.");
  }
  if (manifest.projectId !== args.projectId || manifest.localProjectId !== args.localProjectId) {
    fail("Les identifiants du manifeste ne correspondent pas au projet sélectionné.");
  }

  const infoFile = await existingFile(projectRoot, "Info.md", "Info.md");
  const infoText = await readFile(infoFile.absolute, "utf8");
  const registeredId = infoText.match(/Identifiant Studio[^\r\n]*?:\s*([^\x60]+)\x60/i)?.[1];
  if (registeredId !== args.projectId) fail("project-id ne correspond pas à l’identifiant Studio inscrit dans Info.md.");

  const context = manifest.context;
  strictKeys(context, ["summary", "animationIntent", "visualDirection", "documentsRead"], "context");
  const summary = requireText(context.summary, "context.summary", 60);
  const animationIntent = requireText(context.animationIntent, "context.animationIntent", 24);
  const visualDirection = requireText(context.visualDirection, "context.visualDirection", 15);
  if (!Array.isArray(context.documentsRead) || context.documentsRead.length < 3 || context.documentsRead.length > 30) {
    fail("context.documentsRead doit lister de 3 à 30 documents du projet réellement lus par l’agent.");
  }
  const documents = new Set();
  for (const [index, relative] of context.documentsRead.entries()) {
    const normalized = requireText(relative, "context.documentsRead[" + index + "]", 3).replaceAll("\\", "/");
    if (documents.has(normalized)) fail("context.documentsRead contient un document répété : " + normalized + ".");
    await existingFile(projectRoot, normalized, "context.documentsRead[" + index + "]", { allowEmpty: true });
    documents.add(normalized);
  }
  for (const required of ["Info.md", "plan.md", "users.md"]) {
    if (!documents.has(required)) fail("context.documentsRead doit inclure " + required + ".");
  }
  for (const optional of ["Prompts.md", "production/storyboard.md"]) {
    try {
      await lstat(path.join(projectRoot, optional));
      if (!documents.has(optional)) fail("Lis " + optional + ", puis ajoute-le à context.documentsRead.");
    } catch (error) {
      if (error?.code !== "ENOENT") throw error;
    }
  }

  strictKeys(manifest.frameRange, ["start", "end", "step"], "frameRange");
  const start = requireInteger(manifest.frameRange.start, "frameRange.start", 1, 1_000_000);
  const end = requireInteger(manifest.frameRange.end, "frameRange.end", start, 1_000_000);
  const step = requireInteger(manifest.frameRange.step, "frameRange.step", 1, 100);
  const frameCount = Math.floor((end - start) / step) + 1;
  if (frameCount > MAX_RENDERED_FRAMES) fail("La plage dépasse " + MAX_RENDERED_FRAMES + " images par action; rends les plans par segments plus courts.");
  const frameRateForAssembly = Number(manifest.frameRateForAssembly);
  if (!Number.isFinite(frameRateForAssembly) || frameRateForAssembly < 1 || frameRateForAssembly > 60) {
    fail("frameRateForAssembly doit être compris entre 1 et 60 images par seconde pour rester compatible avec le Studio.");
  }
  if (typeof manifest.outputName !== "string" || !/^[a-z0-9][a-z0-9_-]{0,59}$/.test(manifest.outputName)) {
    fail("outputName doit être un nom de fichier simple en minuscules, chiffres, tiret ou soulignement.");
  }
  strictKeys(manifest.expectedOutputDimensions, ["width", "height"], "expectedOutputDimensions");
  const width = requireInteger(manifest.expectedOutputDimensions.width, "expectedOutputDimensions.width", 1, 16384);
  const height = requireInteger(manifest.expectedOutputDimensions.height, "expectedOutputDimensions.height", 1, 16384);
  if (width * height > MAX_IMAGE_PIXELS) fail("La définition dépasse " + MAX_IMAGE_PIXELS + " pixels par image.");
  if (manifest.requireAlphaChannel !== true) {
    fail("requireAlphaChannel doit être true pour intégrer le rendu comme personnage transparent dans le Studio.");
  }

  const sceneRelative = String(manifest.scenePath || "").replaceAll("\\", "/");
  if (!sceneRelative.toLowerCase().startsWith("production/opentoonz/scenes/") || path.extname(sceneRelative).toLowerCase() !== ".tnz") {
    fail("scenePath doit désigner une scène .tnz sous production/opentoonz/scenes/.");
  }
  const scene = await existingFile(projectRoot, sceneRelative, "scenePath", { maximumBytes: MAX_SCENE_BYTES });
  const sceneSha256 = await sha256File(scene.absolute);
  const manifestSha256 = createHash("sha256").update(manifestBytes).digest("hex");
  return {
    manifest,
    manifestFile,
    manifestProjectPath,
    manifestSha256,
    projectId: args.projectId,
    localProjectId: args.localProjectId,
    projectRoot,
    context: { summary, animationIntent, visualDirection, documentsRead: [...documents] },
    scene: { absolute: scene.absolute, relative: sceneRelative, sizeBytes: scene.sizeBytes, sha256: sceneSha256 },
    frameRange: { start, end, step },
    frameCount,
    frameRateForAssembly,
    outputName: manifest.outputName,
    expectedOutputDimensions: { width, height },
    requireAlphaChannel: manifest.requireAlphaChannel,
  };
}

function inheritedLeaseId() {
  try {
    return JSON.parse(process.env.TRACK_CONTENT_RESOURCE_LEASE || "{}").id || "";
  } catch {
    return "";
  }
}

async function verifyRenderCapacity(renderAlreadyLeased) {
  const status = await getResourceSchedulerStatus();
  const ownId = inheritedLeaseId();
  const active = status.active.filter((lease) => lease.id !== ownId);
  const memoryBudgetMiB = status.limits.totalMemoryMiB - status.limits.minimumFreeMemoryMiB;
  const reservedMemoryMiB = active.reduce((sum, lease) => sum + Number(lease.resources?.memoryMiB || 0), 0);
  const reservedCpuThreads = active.reduce((sum, lease) => sum + Number(lease.resources?.cpuThreads || 0), 0);
  const reservedLocks = new Set(active.flatMap((lease) => lease.resources?.locks || []));
  const additionalMemoryMiB = renderAlreadyLeased ? 0 : RENDER_RESOURCES.memoryMiB;
  const blockers = [];
  if (memoryBudgetMiB < RENDER_RESOURCES.memoryMiB) blockers.push("Le budget RAM disponible après la réserve système est insuffisant.");
  if (reservedMemoryMiB + RENDER_RESOURCES.memoryMiB > memoryBudgetMiB) blockers.push("Le budget RAM réservé par les autres tâches laisse trop peu de place.");
  if (status.limits.cpuThreads < RENDER_RESOURCES.cpuThreads) blockers.push("Le plafond CPU configuré est inférieur aux 2 threads demandés.");
  if (reservedCpuThreads + RENDER_RESOURCES.cpuThreads > status.limits.cpuThreads) blockers.push("Le plafond CPU est déjà réservé par d’autres tâches.");
  const minimumFreeRequired = status.limits.minimumFreeMemoryMiB + additionalMemoryMiB;
  if (status.availableMemoryMiB < minimumFreeRequired) blockers.push("La mémoire libre doit dépasser la réserve système de " + status.limits.minimumFreeMemoryMiB + " Mio et le budget du rendu.");
  for (const lock of RENDER_RESOURCES.locks) {
    if (reservedLocks.has(lock)) blockers.push("Le verrou " + lock + " est détenu par une autre tâche.");
  }
  if (blockers.length) fail("Précontrôle des ressources OpenToonz bloqué : " + blockers.join(" "));
  return {
    memoryMiB: RENDER_RESOURCES.memoryMiB,
    cpuThreads: RENDER_RESOURCES.cpuThreads,
    locks: RENDER_RESOURCES.locks,
    minimumFreeMemoryMiB: status.limits.minimumFreeMemoryMiB,
    availableMemoryMiB: status.availableMemoryMiB,
    schedulerAlreadyGranted: renderAlreadyLeased,
    activeOtherRuns: active.length,
  };
}

async function buildPreflight(args, { renderAlreadyLeased = false } = {}) {
  const loaded = await loadManifest(args);
  const [tcomposer, stuffRoot, webmRuntime, resourceStatus] = await Promise.all([
    resolveTcomposer(),
    resolveStuffRoot(),
    resolveOpenToonzWebmRuntime(),
    verifyRenderCapacity(renderAlreadyLeased),
  ]);
  const outputRoot = path.join(loaded.projectRoot, "production", "opentoonz", "renders");
  const outputParent = await verifyOutputAncestors(loaded.projectRoot, outputRoot);
  const disk = await statfs(outputParent.existingDirectory, { bigint: true });
  const availableDiskBytes = Number(disk.bavail * disk.bsize);
  const estimatedPngBytes = loaded.frameCount * loaded.expectedOutputDimensions.width * loaded.expectedOutputDimensions.height * 4;
  const estimatedWebmBytes = Math.max(32 * MiB, Math.ceil(estimatedPngBytes * 0.5));
  const estimatedDiskBytes = Math.max(128 * MiB, estimatedPngBytes + estimatedWebmBytes);
  if (!Number.isFinite(availableDiskBytes) || availableDiskBytes < estimatedDiskBytes) {
    fail("Espace disque insuffisant : environ " + Math.ceil(estimatedDiskBytes / MiB) + " Mio requis, " +
      Math.floor(availableDiskBytes / MiB) + " Mio disponibles sur le volume de sortie.");
  }

  const digestBasis = {
    projectId: loaded.projectId,
    localProjectId: loaded.localProjectId,
    manifestSha256: loaded.manifestSha256,
    sceneSha256: loaded.scene.sha256,
    tcomposerSha256: tcomposer.sha256,
    tcomposerVersion: tcomposer.version,
    toonzRoot: stuffRoot,
    ffmpegSha256: webmRuntime.ffmpeg.sha256,
    ffprobeSha256: webmRuntime.ffprobe.sha256,
    webmEncoder: webmRuntime.encoder,
    webmPixelFormat: webmRuntime.pixelFormat,
    frameRange: loaded.frameRange,
    frameRateForAssembly: loaded.frameRateForAssembly,
    outputName: loaded.outputName,
    expectedOutputDimensions: loaded.expectedOutputDimensions,
    requireAlphaChannel: loaded.requireAlphaChannel,
  };
  const preflightDigest = createHash("sha256").update(JSON.stringify(digestBasis)).digest("hex");
  const result = {
    format: "track-content-opentoonz-preflight-v1",
    status: "ready",
    project: { projectId: loaded.projectId, localProjectId: loaded.localProjectId },
    application: {
      executable: tcomposer.executable,
      executableSha256: tcomposer.sha256,
      executableBytes: tcomposer.sizeBytes,
      stuffRoot,
      version: tcomposer.version,
    },
    webm: {
      ffmpeg: { executable: webmRuntime.ffmpeg.executable, sha256: webmRuntime.ffmpeg.sha256, version: webmRuntime.ffmpeg.version },
      ffprobe: { executable: webmRuntime.ffprobe.executable, sha256: webmRuntime.ffprobe.sha256, version: webmRuntime.ffprobe.version },
      encoder: webmRuntime.encoder,
      pixelFormat: webmRuntime.pixelFormat,
      preservesAlpha: true,
    },
    manifest: { path: loaded.manifestProjectPath, sha256: loaded.manifestSha256 },
    scene: { path: loaded.scene.relative, sha256: loaded.scene.sha256, sizeBytes: loaded.scene.sizeBytes },
    context: loaded.context,
    render: {
      frameRange: loaded.frameRange,
      frameCount: loaded.frameCount,
      frameRateForAssembly: loaded.frameRateForAssembly,
      outputDurationSeconds: loaded.frameCount / loaded.frameRateForAssembly,
      expectedOutputDimensions: loaded.expectedOutputDimensions,
      requireAlphaChannel: loaded.requireAlphaChannel,
      imageFormat: "PNG",
      videoFormat: "WebM VP9",
      videoPixelFormat: webmRuntime.pixelFormat,
      outputBaseDirectory: "production/opentoonz/renders/<run-id>",
      outputName: loaded.outputName,
    },
    storage: {
      checkedOnVolumeAt: outputParent.existingDirectory,
      availableBytes: availableDiskBytes,
      estimatedBytes: estimatedDiskBytes,
      estimatedPngBytes,
      estimatedWebmBytes,
    },
    resources: resourceStatus,
    preflightDigest,
    limitations: [
      "La scène doit être enregistrée; OpenToonz rend son état sauvegardé.",
      "Les dessins et médias référencés par le fichier TNZ doivent rester accessibles.",
      "frameRange.step échantillonne les dessins; la cadence déclarée donne la durée du WebM (nombre d’images divisées par la cadence). Pour garder la durée d’une scène échantillonnée tous les n dessins, réduire la cadence de sortie d’un facteur n.",
      "La scène doit exporter un fond réellement transparent; le préflight vérifie la présence du canal alpha, pas son contenu visuel.",
    ],
  };
  return { loaded, tcomposer, stuffRoot, webmRuntime, outputRoot, outputParent, result };
}

function appendTail(current, chunk) {
  return (current + chunk.toString("utf8")).slice(-MAX_LOG_CHARS);
}

async function markerExists(marker) {
  if (!marker) return false;
  try { await access(marker); return true; } catch { return false; }
}

async function runTcomposer(plan, outputPattern) {
  const args = [
    plan.loaded.scene.absolute,
    "-o", outputPattern,
    "-range", String(plan.loaded.frameRange.start), String(plan.loaded.frameRange.end),
    "-step", String(plan.loaded.frameRange.step),
    "-shrink", "1",
    "-multimedia", "0",
    "-nthreads", String(RENDER_RESOURCES.cpuThreads),
    "-maxtilesize", "medium",
    "-TOONZROOT", plan.stuffRoot,
  ];
  const cancelMarker = process.env.TRACK_AGENT_CANCEL_FILE || "";
  if (await markerExists(cancelMarker)) return { code: 130, signal: null, stdout: "", stderr: "", cancelled: true, timedOut: false, args };
  const startedAt = Date.now();
  let child;
  try {
    child = spawn(plan.tcomposer.executable, args, {
      cwd: path.dirname(plan.tcomposer.executable),
      env: resourceLeaseEnvironment({ ...process.env, TOONZROOT: plan.stuffRoot }),
      windowsHide: true,
      stdio: ["ignore", "pipe", "pipe"],
    });
  } catch (error) {
    return {
      code: -1,
      signal: null,
      stdout: "",
      stderr: "",
      cancelled: false,
      timedOut: false,
      elapsedMs: Date.now() - startedAt,
      args,
      launchError: error instanceof Error ? error.message : String(error),
    };
  }
  let stdout = "";
  let stderr = "";
  let cancelled = false;
  let timedOut = false;
  let closed = false;
  let registrationError = null;
  let launchError = null;
  const unregisterPromise = child.pid
    ? registerResourceProcess(child.pid).catch((error) => {
      registrationError = error instanceof Error ? error.message : String(error);
      terminateProcessTree(child);
      return () => undefined;
    })
    : Promise.resolve(() => undefined);
  child.once("error", (error) => {
    launchError = error instanceof Error ? error.message : String(error);
  });
  child.stdout.on("data", (chunk) => {
    stdout = appendTail(stdout, chunk);
    process.stdout.write(chunk);
  });
  child.stderr.on("data", (chunk) => {
    stderr = appendTail(stderr, chunk);
    process.stderr.write(chunk);
  });
  const timeout = setTimeout(() => {
    if (closed) return;
    timedOut = true;
    terminateProcessTree(child);
  }, RENDER_TIMEOUT_MS);
  const cancelCheck = setInterval(() => {
    if (closed || cancelled) return;
    void markerExists(cancelMarker).then((found) => {
      if (!found || closed || cancelled) return;
      cancelled = true;
      terminateProcessTree(child);
    });
  }, 250);
  cancelCheck.unref?.();
  const result = await new Promise((resolve) => {
    child.once("close", (code, signal) => {
      closed = true;
      clearTimeout(timeout);
      clearInterval(cancelCheck);
      resolve({ code: code ?? -1, signal: signal || null });
    });
  }).finally(() => {
    closed = true;
    clearTimeout(timeout);
    clearInterval(cancelCheck);
  });
  const unregister = await unregisterPromise;
  unregister();
  return {
    ...result,
    stdout,
    stderr,
    cancelled,
    timedOut,
    elapsedMs: Date.now() - startedAt,
    args,
    launchError,
    registrationError,
  };
}

async function runWebmEncoder(plan, args) {
  const startedAt = Date.now();
  const startedAtIso = new Date(startedAt).toISOString();
  const cancelMarker = process.env.TRACK_AGENT_CANCEL_FILE || "";
  if (await markerExists(cancelMarker)) {
    return {
      code: 130,
      signal: null,
      stdout: "",
      stderr: "",
      cancelled: true,
      timedOut: false,
      elapsedMs: 0,
      startedAt: startedAtIso,
      completedAt: new Date().toISOString(),
      args,
    };
  }
  let child;
  try {
    child = spawn(plan.webmRuntime.ffmpeg.executable, args, {
      cwd: path.dirname(plan.webmRuntime.ffmpeg.executable),
      env: resourceLeaseEnvironment({ ...process.env, TOONZROOT: plan.stuffRoot }),
      windowsHide: true,
      stdio: ["ignore", "pipe", "pipe"],
    });
  } catch (error) {
    return {
      code: -1,
      signal: null,
      stdout: "",
      stderr: "",
      cancelled: false,
      timedOut: false,
      elapsedMs: Date.now() - startedAt,
      startedAt: startedAtIso,
      completedAt: new Date().toISOString(),
      args,
      launchError: error instanceof Error ? error.message : String(error),
    };
  }
  let stdout = "";
  let stderr = "";
  let cancelled = false;
  let timedOut = false;
  let closed = false;
  let registrationError = null;
  let launchError = null;
  const unregisterPromise = child.pid
    ? registerResourceProcess(child.pid).catch((error) => {
      registrationError = error instanceof Error ? error.message : String(error);
      terminateProcessTree(child);
      return () => undefined;
    })
    : Promise.resolve(() => undefined);
  child.once("error", (error) => {
    launchError = error instanceof Error ? error.message : String(error);
  });
  child.stdout.on("data", (chunk) => {
    stdout = appendTail(stdout, chunk);
    process.stdout.write(chunk);
  });
  child.stderr.on("data", (chunk) => {
    stderr = appendTail(stderr, chunk);
    process.stderr.write(chunk);
  });
  const timeout = setTimeout(() => {
    if (closed) return;
    timedOut = true;
    terminateProcessTree(child);
  }, RENDER_TIMEOUT_MS);
  const cancelCheck = setInterval(() => {
    if (closed || cancelled) return;
    void markerExists(cancelMarker).then((found) => {
      if (!found || closed || cancelled) return;
      cancelled = true;
      terminateProcessTree(child);
    });
  }, 250);
  cancelCheck.unref?.();
  const result = await new Promise((resolve) => {
    child.once("close", (code, signal) => {
      closed = true;
      clearTimeout(timeout);
      clearInterval(cancelCheck);
      resolve({ code: code ?? -1, signal: signal || null });
    });
  }).finally(() => {
    closed = true;
    clearTimeout(timeout);
    clearInterval(cancelCheck);
  });
  const unregister = await unregisterPromise;
  unregister();
  return {
    ...result,
    stdout,
    stderr,
    cancelled,
    timedOut,
    elapsedMs: Date.now() - startedAt,
    startedAt: startedAtIso,
    completedAt: new Date().toISOString(),
    args,
    launchError,
    registrationError,
  };
}

async function inspectPng(filePath, projectRoot, expected) {
  const info = await lstat(filePath);
  if (info.isSymbolicLink() || !info.isFile() || info.size < 33) fail("PNG absent, vide ou détourné : " + path.basename(filePath) + ".");
  const header = Buffer.alloc(26);
  const handle = await open(filePath, "r");
  try {
    const read = await handle.read(header, 0, header.length, 0);
    if (read.bytesRead !== header.length
      || header.subarray(0, 8).toString("hex") !== "89504e470d0a1a0a"
      || header.toString("ascii", 12, 16) !== "IHDR") {
      fail("En-tête PNG invalide : " + path.basename(filePath) + ".");
    }
  } finally {
    await handle.close();
  }
  const width = header.readUInt32BE(16);
  const height = header.readUInt32BE(20);
  const colorType = header[25];
  if (width !== expected.width || height !== expected.height) {
    fail("Définition inattendue pour " + path.basename(filePath) + " : " + width + "×" + height + ", attendu " + expected.width + "×" + expected.height + ".");
  }
  const alphaChannel = colorType === 4 || colorType === 6;
  if (expected.requireAlphaChannel && !alphaChannel) fail("Le PNG ne contient pas de canal alpha : " + path.basename(filePath) + ".");
  return {
    path: toProjectRelative(projectRoot, filePath),
    fileName: path.basename(filePath),
    sizeBytes: info.size,
    width,
    height,
    alphaChannel,
    sha256: await sha256File(filePath),
  };
}

async function render(args, plan) {
  if (plan.result.preflightDigest !== args.preflightDigest) {
    fail("Le manifeste, la scène, l’installation ou les paramètres ont changé depuis le préflight; relance opentoonz.preflight.");
  }
  const startedAt = new Date().toISOString();
  const runId = randomUUID();
  const parent = plan.outputRoot;
  await mkdir(parent, { recursive: true });
  const parentCanonical = await realpath(parent);
  if (!isWithin(plan.loaded.projectRoot, parentCanonical)) fail("Le dossier réel de sortie a changé ou sort du projet.");
  const runDirectory = path.join(parentCanonical, runId);
  await mkdir(runDirectory, { recursive: false });
  const outputPattern = path.join(runDirectory, plan.loaded.outputName + "..png");
  const stdoutPath = path.join(runDirectory, "tcomposer.stdout.log");
  const stderrPath = path.join(runDirectory, "tcomposer.stderr.log");
  const reportPath = path.join(runDirectory, "opentoonz-render-report.json");
  const execution = await runTcomposer(plan, outputPattern);
  await writeFile(stdoutPath, execution.stdout, { flag: "wx" });
  await writeFile(stderrPath, execution.stderr, { flag: "wx" });

  const files = (await readdir(runDirectory, { withFileTypes: true }))
    .filter((entry) => entry.isFile() && path.extname(entry.name).toLowerCase() === ".png")
    .map((entry) => path.join(runDirectory, entry.name))
    .sort((a, b) => path.basename(a).localeCompare(path.basename(b), "en", { numeric: true }));
  const validationErrors = [];
  if (execution.cancelled) validationErrors.push("Rendu annulé; les images partielles sont conservées pour diagnostic.");
  if (execution.timedOut) validationErrors.push("tcomposer a dépassé le délai de 60 minutes.");
  if (execution.launchError) validationErrors.push("tcomposer n’a pas pu démarrer : " + execution.launchError);
  if (execution.registrationError) validationErrors.push("Le processus tcomposer n’a pas pu être rattaché au bail partagé : " + execution.registrationError);
  if (execution.code !== 0) validationErrors.push("tcomposer s’est terminé avec le code " + execution.code + ".");
  const combinedLog = execution.stdout + "\n" + execution.stderr;
  if (/There were problems loading the scene|Some files may be missing|Couldn't find the project/i.test(combinedLog)) {
    validationErrors.push("tcomposer a signalé un problème au chargement de la scène ou de ses médias.");
  }
  if (files.length !== plan.loaded.frameCount) {
    validationErrors.push("Nombre d’images rendu : " + files.length + "; attendu : " + plan.loaded.frameCount + ".");
  }
  const frames = [];
  for (const file of files) {
    try {
      frames.push(await inspectPng(file, plan.loaded.projectRoot, {
        ...plan.loaded.expectedOutputDimensions,
        requireAlphaChannel: plan.loaded.requireAlphaChannel,
      }));
    } catch (error) {
      validationErrors.push(error instanceof Error ? error.message : String(error));
    }
  }
  const sourceSha256After = await sha256File(plan.loaded.scene.absolute);
  if (sourceSha256After !== plan.loaded.scene.sha256) validationErrors.push("Le fichier TNZ source a changé pendant le rendu.");

  const webmPath = path.join(runDirectory, plan.loaded.outputName + ".webm");
  const webmStdoutPath = path.join(runDirectory, "ffmpeg.stdout.log");
  const webmStderrPath = path.join(runDirectory, "ffmpeg.stderr.log");
  let webm = null;
  let webmExecution = null;
  let webmLogsWritten = false;
  if (validationErrors.length === 0) {
    let sequence = null;
    try {
      sequence = await stageFrameSequence(runDirectory, files);
      const webmArgs = webmEncodeArgs({
        inputPattern: sequence.pattern,
        outputPath: webmPath,
        frameCount: frames.length,
        frameRate: plan.loaded.frameRateForAssembly,
      });
      webmExecution = await runWebmEncoder(plan, webmArgs);
      await writeFile(webmStdoutPath, webmExecution.stdout, { flag: "wx" });
      await writeFile(webmStderrPath, webmExecution.stderr, { flag: "wx" });
      webmLogsWritten = true;
      if (webmExecution.cancelled) validationErrors.push("Assemblage WebM annulé; les PNG rendus sont conservés.");
      if (webmExecution.timedOut) validationErrors.push("FFmpeg a dépassé le délai de 60 minutes pendant l’assemblage WebM.");
      if (webmExecution.launchError) validationErrors.push("FFmpeg n’a pas pu démarrer : " + webmExecution.launchError);
      if (webmExecution.registrationError) validationErrors.push("Le processus FFmpeg n’a pas pu être rattaché au bail partagé : " + webmExecution.registrationError);
      if (webmExecution.code !== 0) validationErrors.push("FFmpeg s’est terminé avec le code " + webmExecution.code + ".");
      if (validationErrors.length === 0) {
        const verifiedWebm = await validateOpenToonzWebm(plan.webmRuntime, webmPath, {
          width: plan.loaded.expectedOutputDimensions.width,
          height: plan.loaded.expectedOutputDimensions.height,
          frameRate: plan.loaded.frameRateForAssembly,
          frameCount: frames.length,
        });
        webm = {
          ...verifiedWebm,
          path: toProjectRelative(plan.loaded.projectRoot, webmPath),
          fileName: path.basename(webmPath),
        };
      }
    } catch (error) {
      validationErrors.push(error instanceof Error ? error.message : String(error));
    } finally {
      if (sequence) {
        try {
          await cleanFrameSequence(runDirectory, sequence.directory);
        } catch (error) {
          validationErrors.push("Le dossier temporaire WebM n’a pas pu être nettoyé : " + (error instanceof Error ? error.message : String(error)));
        }
      }
    }
  }
  const completedAt = new Date().toISOString();
  const status = execution.cancelled || webmExecution?.cancelled ? "cancelled" : validationErrors.length ? "failed" : "completed";
  const report = {
    format: "track-content-opentoonz-render-report-v2",
    schemaVersion: 1,
    status,
    runId,
    project: { projectId: plan.loaded.projectId, localProjectId: plan.loaded.localProjectId },
    application: {
      executable: plan.tcomposer.executable,
      executableSha256: plan.tcomposer.sha256,
      version: plan.tcomposer.version,
      stuffRoot: plan.stuffRoot,
      webm: {
        ffmpeg: { executable: plan.webmRuntime.ffmpeg.executable, sha256: plan.webmRuntime.ffmpeg.sha256, version: plan.webmRuntime.ffmpeg.version },
        ffprobe: { executable: plan.webmRuntime.ffprobe.executable, sha256: plan.webmRuntime.ffprobe.sha256, version: plan.webmRuntime.ffprobe.version },
        encoder: plan.webmRuntime.encoder,
        pixelFormat: plan.webmRuntime.pixelFormat,
      },
    },
    manifest: { path: plan.loaded.manifestProjectPath, sha256: plan.loaded.manifestSha256, preflightDigest: plan.result.preflightDigest },
    scene: {
      path: plan.loaded.scene.relative,
      sha256Before: plan.loaded.scene.sha256,
      sha256After: sourceSha256After,
    },
    settings: {
      frameRange: plan.loaded.frameRange,
      requestedFrameCount: plan.loaded.frameCount,
      frameRateForAssembly: plan.loaded.frameRateForAssembly,
      expectedOutputDimensions: plan.loaded.expectedOutputDimensions,
      requireAlphaChannel: plan.loaded.requireAlphaChannel,
      command: [plan.tcomposer.executable, ...execution.args],
      webm: {
        container: "webm",
        codec: plan.webmRuntime.encoder,
        pixelFormat: plan.webmRuntime.pixelFormat,
        frameRate: plan.loaded.frameRateForAssembly,
        alphaRequired: true,
        command: webmExecution ? [plan.webmRuntime.ffmpeg.executable, ...webmExecution.args] : null,
      },
    },
    execution: {
      startedAt,
      completedAt,
      elapsedMs: execution.elapsedMs,
      exitCode: execution.code,
      signal: execution.signal,
      launchError: execution.launchError || null,
      registrationError: execution.registrationError || null,
      logs: {
        stdout: toProjectRelative(plan.loaded.projectRoot, stdoutPath),
        stderr: toProjectRelative(plan.loaded.projectRoot, stderrPath),
      },
      webmEncoding: webmExecution ? {
        startedAt: webmExecution.startedAt,
        completedAt: webmExecution.completedAt,
        elapsedMs: webmExecution.elapsedMs,
        exitCode: webmExecution.code,
        signal: webmExecution.signal,
        cancelled: webmExecution.cancelled,
        timedOut: webmExecution.timedOut,
        launchError: webmExecution.launchError || null,
        registrationError: webmExecution.registrationError || null,
        logs: webmLogsWritten ? {
          stdout: toProjectRelative(plan.loaded.projectRoot, webmStdoutPath),
          stderr: toProjectRelative(plan.loaded.projectRoot, webmStderrPath),
        } : null,
      } : null,
    },
    output: {
      directory: toProjectRelative(plan.loaded.projectRoot, runDirectory),
      frames,
      frameCount: frames.length,
      webm,
    },
    errors: validationErrors,
  };
  await writeFile(reportPath, JSON.stringify(report, null, 2) + "\n", { flag: "wx" });
  if (status !== "completed") {
    const error = new Error("Le rendu OpenToonz est " + status + ". Rapport : " + toProjectRelative(plan.loaded.projectRoot, reportPath));
    if (execution.cancelled) error.code = "ABORT_ERR";
    throw error;
  }
  return {
    format: report.format,
    status,
    runId,
    projectId: plan.loaded.projectId,
    outputDirectory: report.output.directory,
    frameCount: frames.length,
    webm,
    webmPath: webm?.path || null,
    reportPath: toProjectRelative(plan.loaded.projectRoot, reportPath),
    frameSha256: frames.map((frame) => ({ path: frame.path, sha256: frame.sha256 })),
  };
}

function requireRenderApproval(projectId) {
  if (process.env.TRACK_AGENT_SCRIPT_ID !== "opentoonz.render"
    || process.env.TRACK_AGENT_SCRIPT_PROJECT_ID !== projectId
    || process.env.TRACK_AGENT_DESKTOP_APPROVED_PROJECT_ID !== projectId) {
    fail("Rendu refusé : lance opentoonz.render depuis le gestionnaire avec une approbation fraîche liée au projet et aux paramètres.");
  }
}

export async function runCli(argv = process.argv.slice(2)) {
  const args = parseArgs(argv);
  if (process.env.TRACK_AGENT_SCRIPT_PROJECT_ID && process.env.TRACK_AGENT_SCRIPT_PROJECT_ID !== args.projectId) {
    fail("Le projectId fourni ne correspond pas au projet lié au run du gestionnaire agent.");
  }
  if (args.action === "render") {
    requireRenderApproval(args.projectId);
    await verifyResourceLease(RENDER_RESOURCES);
  }
  const plan = await buildPreflight(args, { renderAlreadyLeased: args.action === "render" });
  if (args.action === "preflight") {
    console.log(JSON.stringify(plan.result));
    return;
  }
  const result = await render(args, plan);
  console.log(JSON.stringify(result));
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  runCli().catch((error) => {
    console.error(error instanceof Error ? error.message : String(error));
    process.exitCode = error?.code === "ABORT_ERR" ? 130 : 1;
  });
}
