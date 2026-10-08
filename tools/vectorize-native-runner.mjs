#!/usr/bin/env node

import { createHash, randomUUID } from "node:crypto";
import { access, copyFile, lstat, mkdir, readFile, readdir, realpath, rename, stat, statfs, unlink, writeFile } from "node:fs/promises";
import { spawnSync } from "node:child_process";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { withResourceLease } from "./resource-scheduler.mjs";
import { resolveRuntime } from "./hyperframes-native-runner.mjs";

const PROJECT_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const PROFILE_IDS = new Set(["illustration-couleur", "personnage-plat", "logo", "noir-et-blanc"]);
const MAX_SOURCE_BYTES = 10 * 1024 * 1024;
const MIN_FREE_BYTES = 1024 * 1024 * 1024;
const ANALYSIS_RESOURCES = { profile: "render", memoryMiB: 4096, cpuThreads: 2, locks: ["heavy-render"] };
const EXPORT_RESOURCES = { profile: "write", memoryMiB: 512, cpuThreads: 1, locks: ["capcut-write"] };

export function parseArgs(argv) {
  const allowed = new Set(["--action", "--project-id", "--draft-id", "--project-title", "--expected-revision", "--source-media-id", "--profile", "--prompt", "--job-id"]);
  const values = {};
  for (let index = 0; index < argv.length; index += 1) {
    const flag = argv[index];
    const value = argv[index + 1];
    if (!allowed.has(flag) || value === undefined || value.startsWith("--")) throw new Error(`Argument Vectorize refusé près de ${flag || "fin de ligne"}.`);
    if (Object.hasOwn(values, flag)) throw new Error(`Argument répété : ${flag}.`);
    values[flag] = value;
    index += 1;
  }
  const required = (flag) => {
    const value = String(values[flag] || "").trim();
    if (!value) throw new Error(`${flag} est obligatoire.`);
    return value;
  };
  const action = required("--action");
  if (!new Set(["sources", "preflight", "run", "export"]).has(action)) throw new Error("Action Vectorize attendue : sources, preflight, run ou export.");
  const projectId = required("--project-id");
  const draftId = required("--draft-id");
  const projectTitle = required("--project-title");
  const expectedRevision = Number(required("--expected-revision"));
  if (!Number.isSafeInteger(expectedRevision) || expectedRevision < 1) throw new Error("Révision Desktop attendue invalide.");
  if (projectId === "desktop-global" || projectId.length > 150 || draftId.length > 200 || projectTitle.length > 160) throw new Error("Le contexte du projet Vectorize dépasse les limites autorisées.");
  const sourceMediaId = String(values["--source-media-id"] || "").trim();
  const profile = values["--profile"] || "illustration-couleur";
  const prompt = values["--prompt"] || "";
  const jobId = String(values["--job-id"] || "").trim();
  if (["preflight", "run"].includes(action) && !sourceMediaId) throw new Error("Choisis explicitement une image du brouillon CapCut lié.");
  if (["preflight", "run"].includes(action) && !PROFILE_IDS.has(profile)) throw new Error("Profil Vectorize inconnu.");
  if (prompt.length > 600) throw new Error("Le prompt dépasse 600 caractères.");
  if (action === "export" && !/^[0-9a-f-]{36}$/i.test(jobId)) throw new Error("Un job Vectorize terminé est requis pour l’export.");
  return { action, projectId, draftId, projectTitle, expectedRevision, sourceMediaId, profile, prompt, jobId };
}

function desktopDataDir() {
  const configured = String(process.env.TRACK_CONTENT_DESKTOP_DATA_DIR || "").trim();
  if (!configured) throw new Error("Le dossier de données utilisateur Track Content Desktop n’est pas configuré.");
  const localAppData = String(process.env.LOCALAPPDATA || "").trim();
  if (!localAppData) throw new Error("LOCALAPPDATA est absent; le dossier de données Desktop ne peut pas être vérifié.");
  const expected = path.resolve(localAppData, "TrackContent", "Desktop");
  const resolved = path.resolve(configured);
  if (resolved.toLowerCase() !== expected.toLowerCase()) throw new Error(`Le dossier de données doit être ${expected}.`);
  return expected;
}

function configureDesktopRuntime(dataDir) {
  process.env.TRACK_CONTENT_DESKTOP_NATIVE = "1";
  process.env.TRACK_VECTORIZE_ROOT = path.join(dataDir, "artifacts", "vectorize", "jobs");
  const runtimeDirectory = path.resolve(process.env.TRACK_CONTENT_DESKTOP_RUNTIME_DIR || path.join(PROJECT_ROOT, "runtime"));
  process.env.TRACK_CONTENT_DESKTOP_RUNTIME_DIR = runtimeDirectory;
  process.env.TRACK_VECTORIZE_PYTHON = resolveDesktopPython(runtimeDirectory);
}

export function resolveDesktopPython(runtimeDirectory) {
  return path.resolve(runtimeDirectory, "python", "python.exe");
}

export function verifyDesktopLinkAt(dataDir, context) {
  const { DatabaseSync } = requireSqlite();
  const database = new DatabaseSync(path.join(dataDir, "track-content.db"), { readOnly: true });
  try {
    const row = database.prepare(`
      SELECT p.project_id, p.title, p.current_revision, p.archived_at_ms,
             l.draft_id, l.studio_title, l.capcut_title
      FROM projects p LEFT JOIN capcut_links l ON l.project_id=p.project_id
      WHERE p.project_id=?
    `).get(context.projectId);
    if (!row || row.archived_at_ms !== null || row.draft_id !== context.draftId
      || row.title !== context.projectTitle || row.studio_title !== context.projectTitle || row.capcut_title !== context.projectTitle) {
      throw new Error("La liaison Desktop/CapCut doit être active et les titres doivent correspondre exactement.");
    }
    if (!Number.isInteger(row.current_revision) || row.current_revision !== context.expectedRevision) throw new Error("La révision du projet Desktop a changé depuis la préparation de l’action Vectorize.");
    return { projectId: row.project_id, projectTitle: row.title, draftId: row.draft_id, expectedRevision: row.current_revision };
  } finally { database.close(); }
}

function requireSqlite() {
  // node:sqlite est intégré au runtime Node distribué avec Desktop.
  return sqliteModule;
}

import * as sqliteModule from "node:sqlite";

function commandAvailable(command, args) {
  const result = spawnSync(command, args, { encoding: "utf8", windowsHide: true, timeout: 15_000 });
  return !result.error && result.status === 0;
}

function commandText(command, args) {
  const result = spawnSync(command, args, { encoding: "utf8", windowsHide: true, timeout: 15_000 });
  return !result.error && result.status === 0 ? `${result.stdout || ""}\n${result.stderr || ""}`.trim() : "";
}

async function packageVersion(packageName) {
  try {
    let directory = path.dirname(fileURLToPath(import.meta.resolve(packageName)));
    for (let depth = 0; depth < 8; depth += 1) {
      const packageFile = path.join(directory, "package.json");
      const value = JSON.parse(await readFile(packageFile, "utf8").catch(() => "null"));
      if (value?.name === packageName && typeof value.version === "string") return value.version;
      const parent = path.dirname(directory);
      if (parent === directory) break;
      directory = parent;
    }
  } catch { /* The preflight reports this as a missing or incompatible package. */ }
  return "";
}

async function inspectDependencies() {
  const python = process.env.TRACK_VECTORIZE_PYTHON;
  const pythonReady = Boolean(python && await stat(python).then((info) => info.isFile()).catch(() => false)
    && commandAvailable(python, ["-c", "import vtracer, PIL"]));
  const pythonVersions = pythonReady ? commandText(python, ["-c", "import importlib.metadata as m; print('vtracer='+m.version('vtracer')); print('Pillow='+m.version('Pillow'))"]) : "";
  const ffmpegVersion = commandText("ffmpeg", ["-version"]).split(/\r?\n/u)[0] || "";
  const ffprobeVersion = commandText("ffprobe", ["-version"]).split(/\r?\n/u)[0] || "";
  const ffmpegEncoders = commandText("ffmpeg", ["-hide_banner", "-encoders"]);
  const availableH264Encoders = ["libx264", "libopenh264", "h264_qsv", "h264_mf"].filter((encoder) => new RegExp(`\\b${encoder}\\b`, "u").test(ffmpegEncoders));
  const ffmpegReady = Boolean(ffmpegVersion);
  const ffprobeReady = Boolean(ffprobeVersion);
  let svgoReady = false;
  let hyperframesReady = false;
  try { await import("svgo"); svgoReady = true; } catch { /* reported below */ }
  const svgo = await packageVersion("svgo");
  const runtime = resolveRuntime();
  let hyperframes = "";
  try {
    const manifest = JSON.parse(await readFile(runtime.enginePackage, "utf8"));
    hyperframes = String(manifest.version || "");
    await Promise.all([access(runtime.engineEntry), access(runtime.browser)]);
    hyperframesReady = hyperframes === "0.8.41";
  } catch { /* reported below */ }
  const versionCompatibility = Boolean(svgo && Number(svgo.split(".")[0]) === 4 && hyperframes === "0.8.41");
  const blockers = [];
  if (!pythonReady) blockers.push("Python Desktop avec VTracer et Pillow indisponible; aucune installation automatique ne sera lancée.");
  if (!ffmpegReady || !ffprobeReady) blockers.push("FFmpeg/FFprobe ne sont pas disponibles dans le runtime Desktop.");
  if (ffmpegReady && availableH264Encoders.length === 0) blockers.push("FFmpeg ne fournit aucun encodeur H.264 compatible avec le MP4 vertical attendu.");
  if (!svgoReady) blockers.push("SVGO n’est pas présent dans les dépendances Desktop.");
  if (!hyperframesReady) blockers.push("HyperFrames 0.8.41 ou son navigateur local livré est absent ou incompatible dans le runtime Desktop.");
  if ((svgoReady || hyperframesReady) && !versionCompatibility) blockers.push("Les versions SVGO/HyperFrames installées ne correspondent pas aux versions compatibles déclarées pour Vectorize.");
  return {
    pythonReady, ffmpegReady, ffprobeReady, svgoReady, hyperframesReady, versionCompatibility,
    versions: {
      python: pythonVersions.split(/\r?\n/u).filter(Boolean), ffmpeg: ffmpegVersion, ffprobe: ffprobeVersion,
      svgo, hyperframes,
    },
    h264Encoders: availableH264Encoders, blockers,
  };
}

async function linkedSources(context) {
  const { listCapcutDraftImages } = await import("./capcut-track-export-service.mjs");
  const result = await listCapcutDraftImages(context.draftId);
  if (result.name !== context.projectTitle || result.draftId !== context.draftId) throw new Error("Le brouillon inspecté ne correspond pas au titre Desktop exact.");
  return result;
}

async function preflight(context, dataDir, link) {
  const images = await linkedSources(context);
  const image = images.images.find((candidate) => candidate.mediaId === context.sourceMediaId);
  const blockers = [];
  if (!image || image.kind !== "photo") blockers.push("L’image sélectionnée n’est plus une photo du brouillon CapCut lié.");
  else if (!image.available) blockers.push("Le fichier image choisi est introuvable sur le disque.");
  const sourceBytes = image?.available ? await stat(image.path).then((info) => info.size).catch(() => 0) : 0;
  if (!sourceBytes) blockers.push("La taille de l’image source est inconnue ou nulle.");
  if (sourceBytes > MAX_SOURCE_BYTES) blockers.push("L’image source dépasse la limite de 10 Mio.");
  const dependencies = await inspectDependencies();
  blockers.push(...dependencies.blockers);
  let sourceDimensions = null;
  let sourceFormat = "";
  if (image?.available && sourceBytes > 0 && sourceBytes <= MAX_SOURCE_BYTES && dependencies.pythonReady) {
    const probe = commandText(process.env.TRACK_VECTORIZE_PYTHON, ["-c", "import json,sys; from PIL import Image; Image.MAX_IMAGE_PIXELS=24000000; im=Image.open(sys.argv[1]); width,height=im.size; image_format=im.format; im.verify(); print(json.dumps({'format':image_format,'width':width,'height':height}))", image.path]);
    try {
      const inspected = JSON.parse(probe);
      sourceFormat = typeof inspected.format === "string" ? inspected.format : "";
      sourceDimensions = { width: inspected.width, height: inspected.height };
    } catch { /* The blocker below explains the failed image probe. */ }
    if (!sourceFormat || !sourceImageFormatMatchesPath(image.path, sourceFormat)) {
      blockers.push("Le format réel décodé ne correspond pas à l’extension du fichier image sélectionné.");
    }
    if (!sourceDimensions || !Number.isInteger(sourceDimensions.width) || !Number.isInteger(sourceDimensions.height)
      || sourceDimensions.width < 1 || sourceDimensions.height < 1 || sourceDimensions.width > 8000 || sourceDimensions.height > 8000
      || sourceDimensions.width * sourceDimensions.height > 24_000_000) {
      blockers.push("Pillow ne peut pas valider une image décodable jusqu’à 8 000 px par côté et 24 millions de pixels.");
      sourceDimensions = null;
    }
  }
  let freeBytes = 0;
  try {
    const space = await statfs(dataDir, { bigint: true });
    freeBytes = Number(space.bavail * space.bsize > BigInt(Number.MAX_SAFE_INTEGER) ? BigInt(Number.MAX_SAFE_INTEGER) : space.bavail * space.bsize);
    if (freeBytes < MIN_FREE_BYTES + sourceBytes) blockers.push("La bibliothèque Desktop doit garder 1 Gio de réserve après la copie et le rendu.");
  } catch (error) { blockers.push(`Espace libre impossible à vérifier : ${error.message}`); }
  return {
    format: "track-content-vectorize-preflight-v1", schemaVersion: 1,
    projectId: link.projectId, projectTitle: link.projectTitle, draftId: link.draftId, expectedRevision: link.expectedRevision,
    sourceMediaId: context.sourceMediaId, sourceName: image?.fileName || "", profile: context.profile,
    promptSha256: createHash("sha256").update(context.prompt).digest("hex"), ready: blockers.length === 0,
    blockers, sourceBytes, sourceDimensions, sourceFormat, freeBytes, dependencies,
    resources: { ...ANALYSIS_RESOURCES }, destination: path.join(dataDir, "artifacts", "vectorize"),
    warnings: ["Le rendu produit un SVG, un MP4 vertical de 5 secondes et neuf images de référence.", "Le préflight ne démarre ni VTracer ni HyperFrames."],
  };
}

function sleep(milliseconds) { return new Promise((resolve) => setTimeout(resolve, milliseconds)); }

const SOURCE_TYPES = new Map([
  ["image/png", { extension: "png", signature: (bytes) => bytes.subarray(0, 8).equals(Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])) }],
  ["image/jpeg", { extension: "jpg", signature: (bytes) => bytes.length >= 3 && bytes[0] === 0xff && bytes[1] === 0xd8 && bytes[2] === 0xff }],
  ["image/webp", { extension: "webp", signature: (bytes) => bytes.length >= 12 && bytes.toString("ascii", 0, 4) === "RIFF" && bytes.toString("ascii", 8, 12) === "WEBP" }],
]);

const SOURCE_MIME_BY_EXTENSION = new Map([
  [".png", "image/png"], [".jpg", "image/jpeg"], [".jpeg", "image/jpeg"], [".webp", "image/webp"],
]);
const SOURCE_MIME_BY_PILLOW_FORMAT = new Map([
  ["PNG", "image/png"], ["JPEG", "image/jpeg"], ["WEBP", "image/webp"],
]);

export function sourceImageFormatMatchesPath(imagePath, pillowFormat) {
  const declaredMime = SOURCE_MIME_BY_EXTENSION.get(path.extname(imagePath).toLowerCase());
  const decodedMime = SOURCE_MIME_BY_PILLOW_FORMAT.get(String(pillowFormat || "").toUpperCase());
  return Boolean(declaredMime && decodedMime && declaredMime === decodedMime);
}

function expectedMimeType(name, sourceMimeType) {
  if (name.startsWith("source.")) return sourceMimeType;
  if (name.endsWith(".svg")) return "image/svg+xml";
  if (name.endsWith(".mp4")) return "video/mp4";
  if (name.endsWith(".json")) return "application/json";
  if (name.endsWith(".png")) return "image/png";
  return "";
}

function serviceMimeType(name, sourceMimeType) {
  // The source route keeps the historical source.png URL but returns the bytes' real MIME.
  return name === "source.png" ? sourceMimeType : expectedMimeType(name, sourceMimeType);
}

function sameJson(left, right) {
  return JSON.stringify(left) === JSON.stringify(right);
}

function artifactProjection(artifacts) {
  return artifacts.filter((artifact) => artifact.name !== "report.json")
    .map(({ name, storageRef, mimeType, sha256, sizeBytes }) => ({ name, storageRef, mimeType, sha256, sizeBytes }));
}

async function readReceiptIfPresent(receiptPath) {
  try {
    const info = await lstat(receiptPath);
    if (!info.isFile() || info.isSymbolicLink()) return { __invalidReceipt: true };
    return JSON.parse(await readFile(receiptPath, "utf8"));
  }
  catch (error) {
    if (error?.code === "ENOENT") return null;
    return { __invalidReceipt: true };
  }
}

async function assertSafeResultDirectory(dataDir, resultDirectory) {
  const relativePath = path.relative(path.resolve(dataDir), path.resolve(resultDirectory));
  if (!relativePath || relativePath === ".." || relativePath.startsWith(`..${path.sep}`) || path.isAbsolute(relativePath)) {
    throw new Error("Le dossier de résultats Vectorize sort de la bibliothèque Desktop.");
  }
  const info = await lstat(resultDirectory);
  if (!info.isDirectory() || info.isSymbolicLink()) throw new Error("Le dossier de résultats Vectorize doit être un dossier local normal.");
  const [dataReal, resultReal] = await Promise.all([realpath(dataDir), realpath(resultDirectory)]);
  const realRelative = path.relative(dataReal, resultReal);
  if (!realRelative || realRelative === ".." || realRelative.startsWith(`..${path.sep}`) || path.isAbsolute(realRelative)) {
    throw new Error("Le dossier de résultats Vectorize résout hors de la bibliothèque Desktop.");
  }
}

async function createSafeResultDirectory(dataDir, resultDirectory) {
  await mkdir(dataDir, { recursive: true });
  const dataInfo = await lstat(dataDir);
  if (!dataInfo.isDirectory() || dataInfo.isSymbolicLink()) {
    throw new Error("La bibliothèque Desktop doit être un dossier local normal.");
  }
  const dataRoot = path.resolve(dataDir);
  const relativePath = path.relative(dataRoot, path.resolve(resultDirectory));
  if (!relativePath || relativePath === ".." || relativePath.startsWith(`..${path.sep}`) || path.isAbsolute(relativePath)) {
    throw new Error("Le dossier de résultats Vectorize sort de la bibliothèque Desktop.");
  }
  const dataReal = await realpath(dataDir);
  let current = dataRoot;
  for (const segment of relativePath.split(path.sep).filter(Boolean)) {
    const next = path.join(current, segment);
    let info;
    try { info = await lstat(next); }
    catch (error) {
      if (error?.code !== "ENOENT") throw error;
      try { await mkdir(next); }
      catch (createError) { if (createError?.code !== "EEXIST") throw createError; }
      info = await lstat(next);
    }
    if (!info.isDirectory() || info.isSymbolicLink()) {
      throw new Error(`Le chemin de résultats Vectorize contient un lien ou un élément non-dossier : ${next}`);
    }
    const resolved = await realpath(next);
    const resolvedRelative = path.relative(dataReal, resolved);
    if (!resolvedRelative || resolvedRelative === ".." || resolvedRelative.startsWith(`..${path.sep}`) || path.isAbsolute(resolvedRelative)) {
      throw new Error("Le dossier de résultats Vectorize résout hors de la bibliothèque Desktop.");
    }
    current = next;
  }
  await assertSafeResultDirectory(dataDir, resultDirectory);
}

async function removeInterruptedReceiptWrites(resultDirectory, artifactNames = []) {
  const pendingReceipt = /^desktop-receipt\.json\.[0-9a-f-]{36}\.pending$/i;
  for (const name of await readdir(resultDirectory)) {
    const pendingArtifact = artifactNames.some((artifactName) => name.startsWith(`${artifactName}.`)
      && /^[0-9a-f-]{36}\.pending$/i.test(name.slice(artifactName.length + 1)));
    if (pendingReceipt.test(name) || pendingArtifact) {
      await unlink(path.join(resultDirectory, name)).catch((error) => { if (error?.code !== "ENOENT") throw error; });
    }
  }
}

async function assertSafeArtifactTargets(resultDirectory, artifactNames) {
  for (const name of artifactNames) {
    const targetPath = path.join(resultDirectory, name);
    let info;
    try { info = await lstat(targetPath); }
    catch (error) { if (error?.code === "ENOENT") continue; throw error; }
    if (!info.isFile() || info.isSymbolicLink()) {
      throw new Error(`L’artefact Vectorize « ${name} » existe mais n’est pas un fichier normal; publication interrompue.`);
    }
  }
}

async function replaceFileAtomically(targetPath, writeTemporary) {
  const temporaryPath = `${targetPath}.${randomUUID()}.pending`;
  try {
    await writeTemporary(temporaryPath);
    await rename(temporaryPath, targetPath);
  } finally {
    await unlink(temporaryPath).catch((error) => { if (error?.code !== "ENOENT") throw error; });
  }
}

async function copyFileAtomically(sourcePath, targetPath) {
  return replaceFileAtomically(targetPath, (temporaryPath) => copyFile(sourcePath, temporaryPath));
}

async function verifyPublishedResult(receipt, resultDirectory, expected) {
  if (!receipt || receipt.__invalidReceipt || receipt.format !== "track-content-vectorize-result-v1" || receipt.schemaVersion !== 1 || receipt.status !== "completed") return false;
  for (const key of ["projectId", "projectTitle", "draftId", "expectedRevision", "sourceMediaId", "sourceMimeType", "jobId", "profile", "promptSha256", "sourceSha256", "jobPath", "resultDirectory"]) {
    if (receipt[key] !== expected[key]) return false;
  }
  const requiredNames = expected.names;
  if (!Array.isArray(receipt.artifacts) || receipt.artifacts.length !== requiredNames.length) return false;
  const byName = new Map(receipt.artifacts.map((artifact) => [artifact?.name, artifact]));
  if (byName.size !== requiredNames.length || requiredNames.some((name) => !byName.has(name))) return false;
  const entries = (await readdir(resultDirectory)).sort();
  if (!sameJson(entries, [...requiredNames, "desktop-receipt.json"].sort())) return false;
  for (const name of requiredNames) {
    const artifact = byName.get(name);
    const targetPath = path.join(resultDirectory, name);
    const expectedMime = expectedMimeType(name, expected.sourceMimeType);
    if (!artifact || artifact.storageRef !== targetPath || artifact.mimeType !== expectedMime || artifact.kind !== kindFor(name)) return false;
    const info = await lstat(targetPath);
    if (!info.isFile() || info.isSymbolicLink()) return false;
    const bytes = await readFile(targetPath);
    if (artifact.sizeBytes !== bytes.length || artifact.sha256 !== createHash("sha256").update(bytes).digest("hex")) return false;
    if (name.startsWith("source.") && (!SOURCE_TYPES.get(expected.sourceMimeType)?.signature(bytes) || artifact.sha256 !== expected.sourceSha256)) return false;
  }
  const report = JSON.parse(await readFile(path.join(resultDirectory, "report.json"), "utf8"));
  const reportArtifact = byName.get("report.json");
  if (Object.hasOwn(report, "downloadUrls") || !sameJson(report.desktopArtifacts, artifactProjection(receipt.artifacts))) return false;
  const reportBytes = await readFile(path.join(resultDirectory, "report.json"));
  return reportArtifact.sizeBytes === reportBytes.length
    && reportArtifact.sha256 === createHash("sha256").update(reportBytes).digest("hex");
}

export async function copyVerifiedOutputs(job, dataDir, projectId, dependencies = {}) {
  const getVectorizeJobFile = dependencies.getJobFile || (await import("./vectorize-service.mjs")).getVectorizeJobFile;
  const root = path.resolve(process.env.TRACK_VECTORIZE_ROOT);
  const projectKey = createHash("sha256").update(projectId).digest("hex").slice(0, 24);
  const resultDirectory = path.join(dataDir, "artifacts", "vectorize", projectKey, job.jobId);
  const sourceType = SOURCE_TYPES.get(job.sourceMimeType);
  if (job.status !== "completed" || job.projectId !== projectId || !job.ownerId || !/^[0-9a-f-]{36}$/i.test(job.jobId || "")
    || !job.projectTitle || !job.draftId || !job.sourceMediaId || !Number.isSafeInteger(job.expectedRevision) || job.expectedRevision < 1
    || !PROFILE_IDS.has(job.profile) || !sourceType || !/^[0-9a-f]{64}$/i.test(job.sourceSha256 || "") || typeof job.prompt !== "string") {
    throw new Error("Le job Vectorize terminé ne correspond pas à une publication Desktop complète et liée.");
  }
  const sourceName = `source.${sourceType.extension}`;
  const sourceNames = ["source.png", "traced.svg", "cleaned.svg", "optimized.svg", "output.mp4", "report.json", ...Array.from({ length: 9 }, (_, index) => `pose-${index + 1}-1080x1920.png`)];
  const names = sourceNames.map((name) => name === "source.png" ? sourceName : name.startsWith("pose-") ? name.replace("-1080x1920", "") : name);
  if (new Set(names).size !== names.length) throw new Error("Les sorties Vectorize contiennent des noms de fichiers en double.");
  const expected = {
    projectId, projectTitle: job.projectTitle, draftId: job.draftId, expectedRevision: job.expectedRevision,
    sourceMediaId: job.sourceMediaId, sourceMimeType: job.sourceMimeType, jobId: job.jobId, profile: job.profile,
    promptSha256: createHash("sha256").update(job.prompt).digest("hex"), sourceSha256: job.sourceSha256,
    jobPath: path.join(root, job.jobId, "job.json"), resultDirectory, names: [...names].sort(),
  };
  const receiptPath = path.join(resultDirectory, "desktop-receipt.json");
  const directoryInfo = await lstat(resultDirectory).catch((error) => { if (error?.code === "ENOENT") return null; throw error; });
  if (directoryInfo) {
    await assertSafeResultDirectory(dataDir, resultDirectory);
    await removeInterruptedReceiptWrites(resultDirectory, names);
  }
  const existingReceipt = await readReceiptIfPresent(receiptPath);
  if (existingReceipt && !existingReceipt.__invalidReceipt) {
    for (const key of Object.keys(expected).filter((name) => name !== "names")) {
      if (existingReceipt[key] !== expected[key]) throw new Error("Un reçu Vectorize déjà présent appartient à un contexte de projet ou de révision différent.");
    }
    if (await verifyPublishedResult(existingReceipt, resultDirectory, expected).catch(() => false)) return existingReceipt;
  }
  const outputs = [];
  for (const [index, name] of sourceNames.entries()) {
    const file = await getVectorizeJobFile(job.jobId, name, job.ownerId);
    if (!file) throw new Error(`La sortie obligatoire « ${name} » manque au job terminé.`);
    const targetName = names[index];
    const expectedMime = expectedMimeType(targetName, job.sourceMimeType);
    if (!expectedMime || file.contentType !== serviceMimeType(name, job.sourceMimeType)) {
      throw new Error(`Le type MIME de la sortie « ${name} » ne correspond pas à son contrat Vectorize.`);
    }
    outputs.push({ name, targetName, file, expectedMime });
  }
  await createSafeResultDirectory(dataDir, resultDirectory);
  await removeInterruptedReceiptWrites(resultDirectory, names);
  const existingNames = await readdir(resultDirectory);
  const allowedNames = new Set([...names, "desktop-receipt.json"]);
  const unexpectedNames = existingNames.filter((name) => !allowedNames.has(name));
  if (unexpectedNames.length) {
    if (existingReceipt) await unlink(receiptPath).catch(() => undefined);
    throw new Error(`Le dossier de résultats Vectorize contient des fichiers inattendus : ${unexpectedNames.join(", ")}.`);
  }
  await assertSafeArtifactTargets(resultDirectory, names);
  // Retire tout reçu invalide avant de réparer les fichiers qu’il décrivait.
  if (existingReceipt) await unlink(receiptPath).catch((error) => { if (error?.code !== "ENOENT") throw error; });
  const artifacts = [];
  for (const { name, targetName, file, expectedMime } of outputs) {
    const targetPath = path.join(resultDirectory, targetName);
    await copyFileAtomically(file.filePath, targetPath);
    const bytes = await readFile(targetPath);
    if (Number.isSafeInteger(file.size) && bytes.length !== file.size) throw new Error(`La taille copiée de « ${name} » ne correspond pas au fichier Vectorize.`);
    if (targetName === sourceName && (!sourceType.signature(bytes) || createHash("sha256").update(bytes).digest("hex") !== job.sourceSha256)) {
      throw new Error("Le contenu de l’image source ne correspond pas à son type MIME, son extension ou son empreinte du job.");
    }
    artifacts.push({ name: targetName, storageRef: targetPath, mimeType: expectedMime, kind: kindFor(targetName), sizeBytes: bytes.length, sha256: createHash("sha256").update(bytes).digest("hex") });
  }
  const reportPath = path.join(resultDirectory, "report.json");
  const report = JSON.parse(await readFile(reportPath, "utf8"));
  if (!report || Array.isArray(report) || typeof report !== "object") throw new Error("Le rapport Vectorize n’est pas un objet JSON exploitable.");
  delete report.downloadUrls;
  report.desktopArtifacts = artifactProjection(artifacts);
  await replaceFileAtomically(reportPath, (temporaryPath) => writeFile(temporaryPath, `${JSON.stringify(report, null, 2)}\n`, { flag: "wx" }));
  const reportBytes = await readFile(reportPath);
  const reportArtifact = artifacts.find((artifact) => artifact.name === "report.json");
  if (!reportArtifact) throw new Error("Le rapport Vectorize n’a pas été inclus dans le manifeste Desktop.");
  reportArtifact.sizeBytes = reportBytes.length;
  reportArtifact.sha256 = createHash("sha256").update(reportBytes).digest("hex");
  const jobPath = expected.jobPath;
  const receipt = {
    format: "track-content-vectorize-result-v1", schemaVersion: 1, status: "completed",
    projectId, projectTitle: job.projectTitle, draftId: job.draftId, expectedRevision: job.expectedRevision,
    sourceMediaId: job.sourceMediaId, sourceMimeType: job.sourceMimeType, jobId: job.jobId, profile: job.profile, prompt: job.prompt,
    promptSha256: createHash("sha256").update(job.prompt || "").digest("hex"),
    completedAt: job.completedAt, sourceSha256: job.sourceSha256, colors: job.colors,
    traced: job.traced, cleaned: job.cleaned, optimized: job.optimized, mp4: job.mp4,
    jobPath, resultDirectory, artifacts,
  };
  const finalNames = (await readdir(resultDirectory)).sort();
  if (!sameJson(finalNames, [...names].sort())) throw new Error("Le dossier publié ne contient pas exactement les artefacts attendus.");
  const finalReport = JSON.parse(await readFile(reportPath, "utf8"));
  if (!sameJson(finalReport.desktopArtifacts, artifactProjection(artifacts))) throw new Error("Le manifeste Desktop du rapport ne correspond pas aux artefacts copiés.");
  for (const artifact of artifacts) {
    const bytes = await readFile(artifact.storageRef);
    if (bytes.length !== artifact.sizeBytes || createHash("sha256").update(bytes).digest("hex") !== artifact.sha256) {
      throw new Error(`L’empreinte de l’artefact publié « ${artifact.name} » a changé avant la création du reçu.`);
    }
  }
  const receiptTemporary = `${receiptPath}.${randomUUID()}.pending`;
  try {
    await writeFile(receiptTemporary, `${JSON.stringify(receipt, null, 2)}\n`, { flag: "wx" });
    await rename(receiptTemporary, receiptPath);
  } finally { await unlink(receiptTemporary).catch(() => undefined); }
  if (!await verifyPublishedResult(receipt, resultDirectory, expected).catch(() => false)) {
    await unlink(receiptPath).catch(() => undefined);
    throw new Error("Le reçu Vectorize publié n’a pas passé sa vérification complète.");
  }
  return receipt;
}

async function createProgressWriter(context, dataDir) {
  const runId = String(process.env.TRACK_AGENT_SCRIPT_RUN_ID || "");
  if (!/^agent-run-[0-9a-f-]{36}$/i.test(runId)) return async () => undefined;
  const root = path.join(dataDir, "agent-progress");
  const directory = path.join(root, "vectorize");
  await mkdir(directory, { recursive: true });
  const [dataReal, directoryReal, info] = await Promise.all([realpath(dataDir), realpath(directory), lstat(directory)]);
  const relative = path.relative(dataReal, directoryReal);
  if (!info.isDirectory() || info.isSymbolicLink() || !relative || relative === ".." || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)) {
    throw new Error("Le dossier de progression Vectorize sort de la bibliothèque Desktop.");
  }
  const projectKey = createHash("sha256").update(context.projectId).digest("hex").slice(0, 24);
  const target = path.join(directoryReal, `${projectKey}-${runId}.json`);
  let chain = Promise.resolve();
  return (phase, progress, status = "running", error = "", jobId = "") => {
    const value = {
      schemaVersion: 1, toolId: "vectorize", projectId: context.projectId, draftId: context.draftId,
      expectedRevision: context.expectedRevision, sourceMediaId: context.sourceMediaId, profile: context.profile,
      runId, jobId, status, phase: String(phase || "En cours").slice(0, 160),
      progress: Math.max(0, Math.min(1, Number(progress) || 0)), error: String(error || "").slice(0, 1000), updatedAt: new Date().toISOString(),
    };
    chain = chain.then(async () => {
      const temporary = `${target}.${randomUUID()}.pending`;
      await writeFile(temporary, `${JSON.stringify(value)}\n`, { flag: "wx" });
      await rename(temporary, target);
    });
    return chain;
  };
}

function kindFor(name) {
  if (name.endsWith(".mp4")) return "video";
  if (name.endsWith(".svg")) return "vector";
  if ([".png", ".jpg", ".webp"].includes(path.extname(name).toLowerCase())) return "image";
  return "report";
}

function assertCompletedJobMatches(job, projectId, ownerId, profile) {
  if (!job || job.status !== "completed" || job.projectId !== projectId || job.ownerId !== ownerId || job.profile !== profile) {
    throw new Error("Le job terminé ne correspond pas au projet, au propriétaire ou au profil demandés.");
  }
}

async function runAnalysis(context, dataDir, link, checked, progress) {
  if (!checked.ready) throw new Error(`Le préflight Vectorize bloque le rendu : ${checked.blockers.join(" ")}`);
  await progress("Lecture de la photo liée à CapCut", 0.03);
  const { readCapcutDraftImage } = await import("./capcut-track-export-service.mjs");
  const { createVectorizeJob, createVectorizeSource, getVectorizeJob } = await import("./vectorize-service.mjs");
  const { image, bytes, mimeType } = await readCapcutDraftImage(link.draftId, context.sourceMediaId);
  if (bytes.length > MAX_SOURCE_BYTES) throw new Error("L’image CapCut a dépassé 10 Mio pendant sa lecture.");
  if (!SOURCE_TYPES.get(mimeType)?.signature(bytes)) {
    throw new Error("Le format réel des octets image ne correspond plus à l’extension du fichier sélectionné.");
  }
  const ownerId = `track-content-desktop:${createHash("sha256").update(link.projectId).digest("hex").slice(0, 24)}`;
  const source = await createVectorizeSource({ projectId: link.projectId, ownerId, fileName: image.fileName, dataUrl: `data:${mimeType};base64,${bytes.toString("base64")}` });
  await progress("Source vérifiée et copiée", 0.06);
  const created = await createVectorizeJob({ projectId: link.projectId, ownerId, sourceId: source.sourceId, profile: context.profile, animate: true, prompt: context.prompt });
  const startedAt = Date.now();
  let job = created;
  while (Date.now() - startedAt < 30 * 60 * 1000) {
    const cancelFile = String(process.env.TRACK_AGENT_CANCEL_FILE || "").trim();
    if (cancelFile && await access(cancelFile).then(() => true, () => false)) {
      const { cancelVectorizeJob } = await import("./vectorize-service.mjs");
      const cancellation = await cancelVectorizeJob(created.jobId, ownerId);
      if (!cancellation.cancelled && cancellation.status === "completed") {
        job = await getVectorizeJob(created.jobId, ownerId);
        if (!job) throw new Error("Le job Vectorize terminé n’est plus accessible pour enregistrer son reçu.");
        assertCompletedJobMatches(job, link.projectId, ownerId, context.profile);
        return copyVerifiedOutputs({ ...job, draftId: link.draftId, projectTitle: link.projectTitle, expectedRevision: link.expectedRevision, sourceMediaId: context.sourceMediaId, sourceMimeType: mimeType, ownerId }, dataDir, link.projectId);
      }
      const cancelDeadline = Date.now() + 20_000;
      while (Date.now() < cancelDeadline) {
        job = await getVectorizeJob(created.jobId, ownerId);
        if (!job || ["failed", "completed"].includes(job.status)) break;
        await sleep(250);
      }
      await progress("Annulation demandée", 1, "cancelled", "Le traitement a été annulé depuis Track Content Desktop.", created.jobId);
      throw Object.assign(new Error("Le job Vectorize a été annulé depuis Track Content Desktop."), { code: "ABORT_ERR" });
    }
    job = await getVectorizeJob(created.jobId, ownerId);
    if (!job) throw new Error("Le job Vectorize a disparu pendant le traitement.");
    await progress(job.phase || job.status, Math.max(0.07, 0.06 + Number(job.progress || 0) * 0.88), job.status === "queued" ? "queued" : "running", "", job.jobId);
    if (job.status === "completed") {
      assertCompletedJobMatches(job, link.projectId, ownerId, context.profile);
      return copyVerifiedOutputs({ ...job, draftId: link.draftId, projectTitle: link.projectTitle, expectedRevision: link.expectedRevision, sourceMediaId: context.sourceMediaId, sourceMimeType: mimeType, ownerId }, dataDir, link.projectId);
    }
    if (job.status === "failed") throw new Error(job.error || "Le pipeline Vectorize a échoué.");
    await sleep(750);
  }
  throw new Error("Le job Vectorize dépasse 30 minutes; son état persistant permet de le diagnostiquer.");
}

async function run(context) {
  const dataDir = desktopDataDir();
  configureDesktopRuntime(dataDir);
  const link = verifyDesktopLinkAt(dataDir, context);
  if (context.action === "sources") return { format: "track-content-vectorize-sources-v1", schemaVersion: 1, ...link, ...(await linkedSources(context)) };
  if (context.action === "export") {
    return withResourceLease(EXPORT_RESOURCES, async () => {
      const { exportVectorizeToCapcutTrack } = await import("./capcut-track-export-service.mjs");
      const images = await linkedSources(context);
      if (images.name !== link.projectTitle) throw new Error("Le titre CapCut a changé depuis la liaison Desktop.");
      const ownerId = `track-content-desktop:${createHash("sha256").update(link.projectId).digest("hex").slice(0, 24)}`;
      const result = await exportVectorizeToCapcutTrack({ projectId: link.projectId, draftId: link.draftId, jobId: context.jobId, ownerUserId: ownerId });
      return { format: "track-content-vectorize-capcut-export-v1", schemaVersion: 1, projectId: link.projectId, projectTitle: link.projectTitle, draftId: link.draftId, expectedRevision: link.expectedRevision, jobId: context.jobId, result, capcutWritePerformed: Boolean(result.created) };
    });
  }
  const checked = await preflight(context, dataDir, link);
  if (context.action === "preflight") return checked;
  const progress = await createProgressWriter(context, dataDir);
  await progress("En attente du bail partagé", 0.01, "queued");
  try {
    const result = await withResourceLease(ANALYSIS_RESOURCES, async () => {
      await progress("Ressources réservées", 0.02);
      return runAnalysis(context, dataDir, link, checked, progress);
    }, {
      onWaiting: () => process.stderr.write("En attente du bail partagé Vectorize (4 096 Mio, 2 threads, heavy-render).\n"),
      onAcquired: () => process.stderr.write("Bail partagé Vectorize réservé.\n"),
    });
    await progress("Fichiers vérifiés et prêts", 1, "completed", "", result.jobId);
    return {
      format: "track-content-vectorize-result-pointer-v1", schemaVersion: 1,
      projectId: context.projectId, draftId: context.draftId, jobId: result.jobId,
      receiptPath: path.join(result.resultDirectory, "desktop-receipt.json"),
    };
  } catch (error) {
    const cancelled = error?.code === "ABORT_ERR";
    await progress(cancelled ? "Annulation confirmée" : "Échec du traitement", 1, cancelled ? "cancelled" : "failed", error instanceof Error ? error.message : String(error));
    throw error;
  }
}

export { inspectDependencies, preflight };

async function main() {
  try {
    const request = parseArgs(process.argv.slice(2));
    process.stdout.write(`${JSON.stringify(await run(request))}\n`);
  } catch (error) {
    process.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`);
    process.exitCode = 1;
  }
}

if (path.resolve(process.argv[1] || "") === fileURLToPath(import.meta.url)) await main();
