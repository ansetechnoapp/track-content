#!/usr/bin/env node

import { createHash, randomUUID } from "node:crypto";
import { createReadStream } from "node:fs";
import { copyFile, lstat, mkdir, readFile, readdir, rename, rm, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { capcutRunning } from "./capcut-control-service.mjs";
import { defaultCapcutRoots, discoverCapcutProjects } from "./capcut-project-service.mjs";
import { ensureCommonMediaTree, ensureProjectMediaTree, getMediaRoot, getProjectMediaDir } from "./media-path-resolver.mjs";
import { resolvePrimaryWorktreeRoot } from "./worktree-runtime.mjs";
import { verifyResourceLease } from "./resource-scheduler.mjs";

const WORKTREE_ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const CONFIGURED_PROJECT_ROOT = String(process.env.TRACK_CONTENT_PROJECT_ROOT || "").trim();
if (CONFIGURED_PROJECT_ROOT && !path.isAbsolute(CONFIGURED_PROJECT_ROOT)) throw new Error("TRACK_CONTENT_PROJECT_ROOT doit être un chemin absolu.");
const PROJECT_ROOT = path.resolve(CONFIGURED_PROJECT_ROOT || path.join(resolvePrimaryWorktreeRoot(WORKTREE_ROOT), "project"));
if (path.basename(PROJECT_ROOT).toLowerCase() !== "project") throw new Error("TRACK_CONTENT_PROJECT_ROOT doit désigner le dossier project/ canonique.");
const MEDIA_EXTENSIONS = new Set([
  ".mp4", ".mov", ".m4v", ".webm", ".mkv", ".avi", ".wmv", ".flv", ".mpeg", ".mpg", ".mts", ".m2ts",
  ".png", ".jpg", ".jpeg", ".webp", ".gif", ".bmp", ".tif", ".tiff", ".avif", ".heic", ".heif", ".raw", ".cr2", ".nef", ".arw", ".dng",
  ".mp3", ".wav", ".ogg", ".aac", ".flac", ".m4a", ".opus", ".aif", ".aiff",
  ".svg", ".xcf", ".psd", ".kra", ".afdesign", ".blend", ".fbx", ".obj", ".glb", ".stl", ".aep", ".ai", ".eps",
  ".zip", ".7z", ".rar", ".ttf", ".otf", ".woff", ".woff2",
]);
const PATH_KEYS = new Set(["path", "localPath", "local_file", "file_path", "file_Path", "source_path", "sourcePath", "media_path"]);
const FILENAME_KEYS = new Set(["audioFilename", "filename", "audio", "file"]);
const TEXT_METADATA_EXTENSIONS = new Set([".json", ".md"]);

function parseArgs(argv) {
  const values = new Map();
  const flags = new Set();
  for (let index = 0; index < argv.length; index += 1) {
    const key = argv[index];
    if (key === "--dry-run" || key === "--apply") {
      if (flags.has(key)) throw new Error(`Option répétée : ${key}.`);
      flags.add(key);
      continue;
    }
    const value = argv[index + 1];
    if (!key.startsWith("--") || !value || value.startsWith("--") || values.has(key)) {
      throw new Error(`Argument invalide près de ${key || "fin de commande"}.`);
    }
    values.set(key, value);
    index += 1;
  }
  if (flags.size !== 1) throw new Error("Choisis explicitement un seul mode : --dry-run ou --apply.");
  const projectId = values.get("--project");
  const unexpected = [...values.keys()].some((key) => !["--project", "--project-root"].includes(key));
  if (unexpected || values.size < 1 || values.size > 2 || !projectId || !/^\d{8,}$/u.test(projectId)) {
    throw new Error("Utilisation : node tools/migrate-media-hub.mjs --project <folderId> [--project-root <project/>] --dry-run|--apply");
  }
  return { folderId: projectId, dryRun: flags.has("--dry-run"), projectRoot: values.get("--project-root") || PROJECT_ROOT };
}

function isInside(parent, child) {
  const relative = path.relative(path.resolve(parent), path.resolve(child));
  return relative === "" || (!relative.startsWith(`..${path.sep}`) && relative !== ".." && !path.isAbsolute(relative));
}

function normalizePath(value) {
  return path.resolve(value).replaceAll("/", "\\").toLowerCase().replace(/[\\]+$/u, "");
}

function resolveMigrationProjectRoot(requestedRoot) {
  if (typeof requestedRoot !== "string" || !requestedRoot.trim() || !path.isAbsolute(requestedRoot)) {
    throw new Error("--project-root doit être un chemin absolu vers project/.");
  }
  const root = path.resolve(requestedRoot);
  const allowedRoots = [PROJECT_ROOT, path.join(WORKTREE_ROOT, "project")];
  if (path.basename(root).toLowerCase() !== "project" || !allowedRoots.some((allowed) => normalizePath(allowed) === normalizePath(root))) {
    throw new Error("--project-root doit désigner project/ dans le worktree canonique ou le worktree courant.");
  }
  return root;
}

function toPosix(value) {
  return value.replaceAll("\\", "/");
}

function sha256File(filePath) {
  return new Promise((resolve, reject) => {
    const digest = createHash("sha256");
    const stream = createReadStream(filePath);
    stream.on("data", (chunk) => digest.update(chunk));
    stream.once("error", reject);
    stream.once("end", () => resolve(digest.digest("hex")));
  });
}

async function assertPathHasNoSymlinks(filePath, { allowMissing = false } = {}) {
  const absolute = path.resolve(filePath);
  const root = path.parse(absolute).root;
  let current = root;
  for (const segment of path.relative(root, absolute).split(path.sep).filter(Boolean)) {
    current = path.join(current, segment);
    try {
      const info = await lstat(current);
      if (info.isSymbolicLink()) throw new Error(`Lien symbolique interdit dans le chemin : ${current}`);
    } catch (error) {
      if (error?.code === "ENOENT" && allowMissing) return;
      throw error;
    }
  }
}

export async function listMediaFiles(directory) {
  let entries;
  try {
    entries = await readdir(directory, { withFileTypes: true });
  } catch (error) {
    if (error?.code === "ENOENT") return [];
    throw error;
  }
  const files = [];
  for (const entry of entries) {
    const fullPath = path.join(directory, entry.name);
    if (entry.isSymbolicLink()) throw new Error(`Lien symbolique interdit dans les médias historiques : ${fullPath}`);
    if (entry.isDirectory()) files.push(...await listMediaFiles(fullPath));
    else if (entry.isFile() && (MEDIA_EXTENSIONS.has(path.extname(entry.name).toLowerCase()) || entry.name.toLowerCase().endsWith(".tar.gz"))) files.push(fullPath);
  }
  return files.sort((left, right) => left.localeCompare(right, "fr"));
}

function readIdentity(infoText, folderId) {
  const localMatch = infoText.match(/Identifiant local du dossier\s*:\s*`([^`]+)`/u);
  const studioMatch = infoText.match(/\(`projectId`\)\s*:\s*`([^`]+)`/u);
  const draftMatch = infoText.match(/\(`draftId`\)\s*:\s*`([^`]+)`/u);
  const titleMatch = infoText.match(/^- Titre exact du projet\s*:\s*`([^`]+)`/mu);
  if (localMatch?.[1] !== folderId || !studioMatch?.[1] || !draftMatch?.[1] || !titleMatch?.[1]) {
    throw new Error(`Info.md ne confirme pas une identité complète pour project/${folderId}.`);
  }
  return { folderId, projectId: studioMatch[1], draftId: draftMatch[1], title: titleMatch[1] };
}

function slugify(value) {
  return value.normalize("NFD").replace(/[\u0300-\u036f]/gu, "").toLowerCase()
    .replace(/[^a-z0-9]+/gu, "-").replace(/^-+|-+$/gu, "").slice(0, 90) || "media";
}

function stableStem(filePath, kind) {
  const stem = path.basename(filePath, path.extname(filePath));
  if (kind === "image") return `GLOBAL_IMG_${slugify(stem)}_raw`;
  if (kind === "b-roll") return `SC01_BROLL_${slugify(stem)}_raw`;
  if (/^voicebooking-/iu.test(stem)) return `GLOBAL_VOIX_${slugify(stem)}_raw`;
  if (/^narration-v2-duo$/iu.test(stem)) return "GLOBAL_VOIX_narration-duo_v2";
  if (/^narration-complete-duo-25min$/iu.test(stem)) return "GLOBAL_VOIX_narration-complete-duo-25min_v1";
  if (/^voix1-conteur-vivienne$/iu.test(stem)) return "GLOBAL_VOIX_conteur-vivienne_v1";
  if (/^voix2-enqueteur-remy$/iu.test(stem)) return "GLOBAL_VOIX_enqueteur-remy_v1";
  return `GLOBAL_VOIX_${slugify(stem)}_v1`;
}

function fileKind(filePath) {
  const extension = path.extname(filePath).toLowerCase();
  if ([".mp4", ".mov", ".m4v", ".webm", ".mkv", ".avi", ".wmv", ".flv", ".mpeg", ".mpg", ".mts", ".m2ts"].includes(extension)) return "b-roll";
  if ([".png", ".jpg", ".jpeg", ".webp", ".gif", ".bmp", ".tif", ".tiff", ".avif", ".heic", ".heif", ".raw", ".cr2", ".nef", ".arw", ".dng"].includes(extension)) return "image";
  if ([".mp3", ".wav", ".ogg", ".aac", ".flac", ".m4a", ".opus", ".aif", ".aiff"].includes(extension)) return "audio";
  if ([".svg", ".xcf", ".psd", ".kra", ".afdesign", ".blend", ".fbx", ".obj", ".glb", ".stl", ".aep", ".ai", ".eps", ".zip", ".7z", ".rar", ".gz", ".ttf", ".otf", ".woff", ".woff2"].includes(extension)) return "graphic";
  return "unknown";
}

function sceneForMedia(filePath, timelinePlacement) {
  if (path.basename(filePath).toLowerCase() === String(timelinePlacement?.visual?.video?.source?.local_file || "").toLowerCase()) return "SC01";
  return "GLOBAL";
}

export function classifyMediaAsset(sourcePath, projectDirectory, timelinePlacement) {
  const relative = toPosix(path.relative(projectDirectory, sourcePath));
  const normalized = relative.toLowerCase();
  const base = path.basename(sourcePath, path.extname(sourcePath));
  const kind = fileKind(sourcePath);
  if (kind === "unknown") throw new Error(`Type de média non pris en charge : ${sourcePath}`);

  if (kind === "graphic" || normalized.includes("/design-frames/")) {
    return { kind, category: "03_travail_scenes/assets_graphiques", stem: `GLOBAL_GFX_${slugify(base)}_raw` };
  }
  if (normalized.includes("/review/") || /(?:^|\/)(?:preview|previews)(?:\/|$)/u.test(normalized) || /(?:preview|contact-sheet|studio-[a-z0-9-]+-live)/u.test(path.basename(sourcePath).toLowerCase())) {
    return {
      kind,
      category: kind === "b-roll" ? "04_rendus/previews_360p" : "04_rendus/previews_240p",
      stem: kind === "b-roll" ? `REVUE_MASTER_${slugify(base)}_raw` : `REVUE_IMG_${slugify(base)}_raw`,
    };
  }
  if (kind === "b-roll") {
    return {
      kind,
      category: "01_sources/b-roll",
      stem: `${sceneForMedia(sourcePath, timelinePlacement)}_BROLL_${slugify(base)}_raw`,
    };
  }
  if (kind === "image") {
    if (normalized.includes("/flow_images/") || normalized.includes("/google-flow/")) {
      return { kind, category: "02_generations/flow_images", stem: `GLOBAL_IMG_${slugify(base)}_raw` };
    }
    if (normalized.includes("/retouches_gimp/")) {
      return { kind, category: "02_generations/retouches_gimp", stem: `GLOBAL_IMG_${slugify(base)}_clean` };
    }
    return { kind, category: "01_sources/images", stem: stableStem(sourcePath, kind) };
  }
  if (kind === "audio") {
    if (/^production\/audio\/voicebooking-/iu.test(relative)) {
      return { kind, category: "01_sources/audio", stem: stableStem(sourcePath, kind) };
    }
    if (normalized.includes("/auditions-voix/") || /(?:narration|voix|voice)/iu.test(base)) {
      return { kind, category: "02_generations/voix", stem: stableStem(sourcePath, kind) };
    }
    return { kind, category: "01_sources/audio", stem: `GLOBAL_AUDIO_${slugify(base)}_raw` };
  }
  throw new Error(`Classification média incomplète : ${sourcePath}`);
}

async function readPriorManifest(filePath, identity) {
  try {
    const parsed = JSON.parse(await readFile(filePath, "utf8"));
    if (parsed?.format !== "track-content-media-hub-migration-v1" || parsed.projectId !== identity.projectId || parsed.folderId !== identity.folderId) {
      throw new Error("Le manifeste média existant ne correspond pas au projet ciblé.");
    }
    return parsed;
  } catch (error) {
    if (error?.code === "ENOENT") return null;
    throw error;
  }
}

async function collectMetadataFiles(projectDirectory) {
  const result = [];
  async function visit(directory) {
    let entries;
    try {
      entries = await readdir(directory, { withFileTypes: true });
    } catch (error) {
      if (error?.code === "ENOENT") return;
      throw error;
    }
    for (const entry of entries) {
      const fullPath = path.join(directory, entry.name);
      if (entry.isSymbolicLink()) throw new Error(`Lien symbolique interdit dans les métadonnées du projet : ${fullPath}`);
      if (entry.isDirectory()) await visit(fullPath);
      else if (entry.isFile() && TEXT_METADATA_EXTENSIONS.has(path.extname(entry.name).toLowerCase())) result.push(fullPath);
    }
  }
  await visit(projectDirectory);
  return result.sort((left, right) => left.localeCompare(right, "fr"));
}

function assetMappingFromReference(reference, mappings, { allowIdAlias = false } = {}) {
  const normalized = String(reference || "").replaceAll("\\", "/").toLowerCase();
  const basename = path.posix.basename(normalized);
  const exact = mappings.filter((item) => {
    const oldRelative = item.sourceRelative.toLowerCase();
    const oldName = path.posix.basename(oldRelative).toLowerCase();
    const newRelative = item.targetRelative.toLowerCase();
    const newName = item.fileName.toLowerCase();
    return normalized === oldRelative || normalized === oldName
      || normalized === newRelative || normalized === newName
      || normalized.endsWith(`/${oldRelative}`) || normalized.endsWith(`/${oldName}`)
      || normalized.endsWith(`/${newRelative}`) || normalized.endsWith(`/${newName}`);
  });
  if (exact.length === 1) return exact[0];
  if (allowIdAlias && normalized.startsWith("media/")) {
    const token = basename.split(".")[0]?.slice(0, 8);
    const aliases = mappings.filter((item) => path.posix.basename(item.sourceRelative).toLowerCase().includes(token || "\0"));
    if (aliases.length === 1) return aliases[0];
  }
  return null;
}

export function rewriteMetadataValue(value, key, mappings) {
  if (typeof value === "string") {
    if (!PATH_KEYS.has(key) && !FILENAME_KEYS.has(key)) return value;
    const matched = assetMappingFromReference(value, mappings, { allowIdAlias: key === "localPath" || key === "local_file" });
    if (!matched) return value;
    if (FILENAME_KEYS.has(key) && !PATH_KEYS.has(key)) return matched.fileName;
    return `${matched.folderId}/${matched.category}/${matched.fileName}`;
  }
  if (Array.isArray(value)) return value.map((item) => rewriteMetadataValue(item, "", mappings));
  if (!value || typeof value !== "object") return value;
  const next = {};
  const localPath = typeof value.localPath === "string"
    ? assetMappingFromReference(value.localPath, mappings, { allowIdAlias: true })
    : null;
  for (const [childKey, childValue] of Object.entries(value)) {
    if (childKey === "audio" && childValue && typeof childValue === "object" && typeof childValue.path === "string") {
      const mapped = assetMappingFromReference(childValue.path, mappings);
      if (mapped) {
        next.audio = { ...childValue, storage: "media-hub", path: mapped.fileName };
        continue;
      }
    }
    next[childKey] = rewriteMetadataValue(childValue, childKey, mappings);
  }
  if (localPath) {
    next.mediaStorage = "media-hub";
    next.localPath = `${localPath.folderId}/${localPath.category}/${localPath.fileName}`;
  }
  return next;
}

export function rewriteMarkdown(text, mappings) {
  let output = text;
  for (const item of mappings) {
    const hubPath = `medias/${item.folderId}/${item.category}/${item.fileName}`;
    const oldReferences = [
      `project/${item.folderId}/${item.sourceRelative}`,
      `project\\${item.folderId}\\${item.sourceRelative.replaceAll("/", "\\")}`,
      item.sourceRelative,
      item.sourceRelative.replaceAll("/", "\\"),
      item.sourcePath,
      item.sourcePath.replaceAll("/", "\\"),
    ].sort((left, right) => right.length - left.length);
    for (const oldReference of oldReferences) {
      output = output.split(oldReference).join(hubPath);
    }
  }
  const folderId = mappings[0]?.folderId;
  if (folderId) {
    output = output.replace(
      /et assemblage du Master Duo dans `production\/audio\/`/giu,
      `et assemblage du Master Duo sous \`medias/${folderId}/02_generations/voix/\` (rapports et SRT sous \`production/audio/\`)`,
    );
  }
  return output;
}

async function metadataUpdates(projectDirectory, mappings) {
  const files = await collectMetadataFiles(projectDirectory);
  const updates = [];
  for (const filePath of files) {
    await assertPathHasNoSymlinks(filePath);
    const original = await readFile(filePath, "utf8");
    let updated;
    if (path.extname(filePath).toLowerCase() === ".md") {
      updated = rewriteMarkdown(original, mappings);
    } else {
      let parsed;
      try {
        parsed = JSON.parse(original);
      } catch (error) {
        throw new Error(`JSON invalide dans ${filePath} : ${error.message}`);
      }
      const next = rewriteMetadataValue(parsed, "", mappings);
      updated = JSON.stringify(parsed) === JSON.stringify(next) ? original : `${JSON.stringify(next, null, 2)}\n`;
    }
    if (updated !== original) updates.push({ filePath, original, updated });
  }
  return updates;
}

function referencesForCapcut(value, key, mappings) {
  if (Array.isArray(value)) return value.flatMap((item) => referencesForCapcut(item, key, mappings));
  if (!value || typeof value !== "object") {
    if (typeof value !== "string" || !(PATH_KEYS.has(key) || key === "material_name" || key === "extra_info")) return [];
    const normalized = value.replaceAll("/", "\\").toLowerCase();
    return mappings.filter((item) => normalized === normalizePath(item.sourcePath) || normalized === path.basename(item.sourcePath).toLowerCase());
  }
  return Object.entries(value).flatMap(([childKey, childValue]) => referencesForCapcut(childValue, childKey, mappings));
}

function rewriteCapcutValue(value, key, mappings) {
  if (Array.isArray(value)) return value.map((item) => rewriteCapcutValue(item, key, mappings));
  if (!value || typeof value !== "object") {
    if (typeof value !== "string" || !(PATH_KEYS.has(key) || key === "material_name" || key === "extra_info")) return value;
    const normalized = value.replaceAll("/", "\\").toLowerCase();
    const mapped = mappings.filter((item) => normalized === normalizePath(item.sourcePath) || normalized === path.basename(item.sourcePath).toLowerCase());
    if (mapped.length > 1) throw new Error(`Référence CapCut ambiguë : ${value}`);
    return mapped.length === 1 ? mapped[0].targetPath : value;
  }
  return Object.fromEntries(Object.entries(value).map(([childKey, childValue]) => [childKey, rewriteCapcutValue(childValue, childKey, mappings)]));
}

async function capcutProjectForIdentity(identity) {
  const projects = await discoverCapcutProjects(defaultCapcutRoots());
  const matches = projects.filter((project) => project.draftId.toLowerCase() === identity.draftId.toLowerCase());
  if (matches.length !== 1 || matches[0].name !== identity.title) {
    throw new Error(`Le brouillon CapCut ${identity.draftId} n’est pas retrouvé une fois avec le titre exact « ${identity.title} ».`);
  }
  return matches[0];
}

async function inspectCapcut(project, mappings) {
  const files = [];
  for (const filePath of project.timelineFiles) {
    await assertPathHasNoSymlinks(filePath);
    const original = await readFile(filePath, "utf8");
    let parsed;
    try {
      parsed = JSON.parse(original);
    } catch {
      continue;
    }
    const refs = referencesForCapcut(parsed, "", mappings);
    if (!refs.length) continue;
    const updated = rewriteCapcutValue(parsed, "", mappings);
    files.push({ filePath, original, updated: `${JSON.stringify(updated)}\n`, referenceCount: refs.length });
  }
  return files;
}

function compactTimestamp() {
  return new Date().toISOString().replace(/[-:.]/gu, "");
}

async function writeJsonAtomic(filePath, value) {
  const temporaryPath = `${filePath}.migrate-${process.pid}-${randomUUID()}.tmp`;
  await writeFile(temporaryPath, `${JSON.stringify(value, null, 2)}\n`, { flag: "wx" });
  try {
    await rename(temporaryPath, filePath);
  } catch (error) {
    await rm(temporaryPath, { force: true }).catch(() => undefined);
    throw error;
  }
}

async function writeTextAtomic(filePath, content) {
  const temporaryPath = `${filePath}.migrate-${process.pid}-${randomUUID()}.tmp`;
  await writeFile(temporaryPath, content, { flag: "wx" });
  try {
    await rename(temporaryPath, filePath);
  } catch (error) {
    await rm(temporaryPath, { force: true }).catch(() => undefined);
    throw error;
  }
}

async function buildMigrationPlan(folderId, requestedProjectRoot = PROJECT_ROOT) {
  const projectRoot = resolveMigrationProjectRoot(requestedProjectRoot);
  const mediaRoot = getMediaRoot();
  const projectDirectory = path.join(projectRoot, folderId);
  const infoPath = path.join(projectDirectory, "Info.md");
  await assertPathHasNoSymlinks(projectRoot);
  await assertPathHasNoSymlinks(projectDirectory);
  await assertPathHasNoSymlinks(infoPath);
  await assertPathHasNoSymlinks(mediaRoot, { allowMissing: true });
  const identity = readIdentity(await readFile(infoPath, "utf8"), folderId);
  if (normalizePath(projectRoot) !== normalizePath(PROJECT_ROOT)) {
    const canonicalDirectory = path.join(PROJECT_ROOT, folderId);
    const canonicalInfoPath = path.join(canonicalDirectory, "Info.md");
    await assertPathHasNoSymlinks(PROJECT_ROOT);
    await assertPathHasNoSymlinks(canonicalDirectory);
    await assertPathHasNoSymlinks(canonicalInfoPath);
    const canonicalIdentity = readIdentity(await readFile(canonicalInfoPath, "utf8"), folderId);
    if (canonicalIdentity.projectId !== identity.projectId || canonicalIdentity.draftId !== identity.draftId || canonicalIdentity.title !== identity.title) {
      throw new Error(`Le dossier ${projectRoot} ne porte pas la même identité canonique que ${PROJECT_ROOT}.`);
    }
  }
  const priorManifestPath = path.join(mediaRoot, folderId, "manifest.json");
  await assertPathHasNoSymlinks(priorManifestPath, { allowMissing: true });
  const trackedManifestPath = path.join(WORKTREE_ROOT, "medias", folderId, "manifest.json");
  await assertPathHasNoSymlinks(trackedManifestPath, { allowMissing: true });
  const manifestPaths = [...new Map([priorManifestPath, trackedManifestPath].map((filePath) => [normalizePath(filePath), filePath])).values()];
  const priorManifest = await readPriorManifest(priorManifestPath, identity);
  const priorBySource = new Map((priorManifest?.assets || []).map((item) => [item.sourceRelative, item]));
  const timelinePlacementPath = path.join(projectDirectory, "production", "media", "timeline-placement.json");
  let timelinePlacement = null;
  try {
    await assertPathHasNoSymlinks(timelinePlacementPath);
    timelinePlacement = JSON.parse(await readFile(timelinePlacementPath, "utf8"));
  } catch (error) {
    if (error?.code !== "ENOENT") throw new Error(`Lecture de timeline-placement.json impossible : ${error.message}`);
  }
  // Inventory the whole project dossier so a successful migration cannot leave
  // known image, audio, video, or graphics binaries hidden in another folder.
  const sources = await listMediaFiles(projectDirectory);
  const mappings = [];
  const seenTargets = new Set();
  for (const sourcePath of sources) {
    const sourceRelative = toPosix(path.relative(projectDirectory, sourcePath));
    const { category, stem } = classifyMediaAsset(sourcePath, projectDirectory, timelinePlacement);
    const fileName = `${stem}${path.extname(sourcePath).toLowerCase()}`;
    const targetDirectory = getProjectMediaDir(folderId, category);
    const targetPath = path.join(targetDirectory, fileName);
    const targetKey = normalizePath(targetPath);
    if (seenTargets.has(targetKey)) throw new Error(`Deux médias seraient renommés au même endroit : ${targetPath}`);
    seenTargets.add(targetKey);
    const sourceInfo = await lstat(sourcePath);
    await assertPathHasNoSymlinks(sourcePath);
    if (!sourceInfo.isFile() || sourceInfo.isSymbolicLink()) throw new Error(`Source média non régulière : ${sourcePath}`);
    const sourceHash = await sha256File(sourcePath);
    let targetHash = null;
    try {
      await assertPathHasNoSymlinks(targetPath);
      const targetInfo = await lstat(targetPath);
      if (!targetInfo.isFile()) throw new Error(`La destination existe et n’est pas un fichier régulier : ${targetPath}`);
      targetHash = await sha256File(targetPath);
      if (targetHash !== sourceHash) throw new Error(`La destination existe avec un SHA-256 différent : ${targetPath}`);
    } catch (error) {
      if (error?.code !== "ENOENT") throw error;
    }
    const prior = priorBySource.get(sourceRelative);
    const action = targetHash ? "vérifier puis supprimer le doublon source" : "copier, vérifier SHA-256, puis supprimer la source";
    mappings.push({
      folderId,
      sourcePath,
      sourceRelative,
      targetPath,
      targetRelative: `${folderId}/${category}/${fileName}`,
      category,
      fileName,
      bytes: sourceInfo.size,
      sha256: sourceHash,
      prior: Boolean(prior),
      targetExists: Boolean(targetHash),
      action,
    });
  }

  if (priorManifest) {
    for (const item of priorManifest.assets || []) {
      if (mappings.some((mapping) => mapping.sourceRelative === item.sourceRelative)) continue;
      if (typeof item.sourceRelative !== "string" || typeof item.targetRelative !== "string" || typeof item.sha256 !== "string") continue;
      const targetPath = path.resolve(mediaRoot, item.targetRelative);
      if (!isInside(path.join(mediaRoot, folderId), targetPath)) throw new Error(`Une entrée du manifeste sort de medias/${folderId}.`);
      await assertPathHasNoSymlinks(targetPath);
      const info = await lstat(targetPath);
      const digest = await sha256File(targetPath);
      if (!info.isFile() || digest !== item.sha256) throw new Error(`Une destination déjà migrée ne correspond plus à son manifeste : ${targetPath}`);
      mappings.push({
        folderId,
        sourcePath: path.join(projectDirectory, item.sourceRelative),
        sourceRelative: item.sourceRelative,
        targetPath,
        targetRelative: item.targetRelative,
        category: path.relative(path.join(mediaRoot, folderId), path.dirname(targetPath)).replaceAll("\\", "/"),
        fileName: path.basename(targetPath),
        bytes: info.size,
        sha256: digest,
        prior: true,
        targetExists: true,
        alreadyMigrated: true,
        action: "déjà migré; intégrité vérifiée",
      });
    }
  }
  mappings.sort((left, right) => left.sourceRelative.localeCompare(right.sourceRelative, "fr"));
  for (const item of mappings) {
    item.targetPath = path.resolve(mediaRoot, item.targetRelative);
    await assertPathHasNoSymlinks(item.targetPath, { allowMissing: true });
  }
  const metadata = await metadataUpdates(projectDirectory, mappings);
  const capcut = await capcutProjectForIdentity(identity);
  const capcutUpdates = await inspectCapcut(capcut, mappings);
  const references = capcutUpdates.reduce((sum, file) => sum + file.referenceCount, 0);
  return {
    identity,
    projectRoot,
    projectDirectory,
    mediaRoot,
    priorManifestPath,
    manifestPaths,
    priorManifest,
    mappings,
    metadata,
    capcut: { projectPath: capcut.projectPath, name: capcut.name, draftId: capcut.draftId, updates: capcutUpdates, referenceCount: references },
  };
}

async function ensureGitignore(mediaRoot) {
  const destination = path.join(mediaRoot, ".gitignore");
  const source = path.join(WORKTREE_ROOT, "medias", ".gitignore");
  let current;
  try {
    current = await readFile(destination, "utf8");
  } catch (error) {
    if (error?.code !== "ENOENT") throw error;
  }
  const expected = await readFile(source, "utf8");
  if (current && current !== expected) throw new Error(`Le fichier ${destination} existe avec une politique différente; aucun média ne sera déplacé.`);
  if (!current) await writeFile(destination, expected, { flag: "wx" });
}

async function moveAndVerify(item) {
  const currentSourceHash = await sha256File(item.sourcePath);
  if (currentSourceHash !== item.sha256) throw new Error(`La source a changé depuis la prévisualisation : ${item.sourcePath}`);
  await mkdir(path.dirname(item.targetPath), { recursive: true });
  await assertPathHasNoSymlinks(item.targetPath, { allowMissing: true });
  if (item.targetExists) {
    if (await sha256File(item.targetPath) !== item.sha256) throw new Error(`Le SHA-256 de la destination a changé : ${item.targetPath}`);
  } else {
    await copyFile(item.sourcePath, item.targetPath, 0x1); // COPYFILE_EXCL
  }
  if (await sha256File(item.targetPath) !== item.sha256) throw new Error(`Le SHA-256 de la copie ne correspond pas : ${item.targetPath}`);
  if (await sha256File(item.sourcePath) !== item.sha256) throw new Error(`La source a changé avant sa suppression : ${item.sourcePath}`);
  await rm(item.sourcePath);
  if (await sha256File(item.targetPath) !== item.sha256) throw new Error(`Le SHA-256 a changé après le déplacement : ${item.targetPath}`);
}

export async function runRollbackActions(actions) {
  const failures = [];
  for (const { label, run } of actions) {
    try {
      await run();
    } catch (error) {
      failures.push(`${label}: ${error instanceof Error ? error.message : String(error)}`);
    }
  }
  return failures;
}

function sha256Text(value) {
  return createHash("sha256").update(value, "utf8").digest("hex");
}

async function persistMigrationJournal(journalPath, journal) {
  await assertPathHasNoSymlinks(path.dirname(journalPath), { allowMissing: true });
  await mkdir(path.dirname(journalPath), { recursive: true });
  await assertPathHasNoSymlinks(journalPath, { allowMissing: true });
  journal.updatedAt = new Date().toISOString();
  await writeJsonAtomic(journalPath, journal);
}

function makeMigrationJournal(plan, timestamp, metadataOriginals, manifestOriginals) {
  return {
    format: "track-content-media-hub-migration-journal-v1",
    id: `${plan.identity.folderId}-${timestamp}-${randomUUID()}`,
    status: "prepared",
    createdAt: new Date().toISOString(),
    folderId: plan.identity.folderId,
    projectId: plan.identity.projectId,
    draftId: plan.identity.draftId,
    mediaRoot: plan.mediaRoot,
    assets: plan.mappings.filter((item) => !item.alreadyMigrated).map((item) => ({
      sourcePath: item.sourcePath,
      sourceRelative: item.sourceRelative,
      targetPath: item.targetPath,
      targetRelative: item.targetRelative,
      sha256: item.sha256,
      bytes: item.bytes,
      targetExistedBefore: item.targetExists,
      state: "pending",
    })),
    metadata: metadataOriginals.map((item, index) => ({
      filePath: item.filePath,
      original: item.original,
      originalSha256: sha256Text(item.original),
      updatedSha256: sha256Text(plan.metadata[index].updated),
    })),
    capcut: plan.capcut.updates.map((item) => ({
      filePath: item.filePath,
      backupPath: `${item.filePath}.bak.${timestamp}`,
      originalSha256: sha256Text(item.original),
      updatedSha256: sha256Text(item.updated),
      referenceCount: item.referenceCount,
    })),
    manifests: manifestOriginals.map((item) => ({
      filePath: item.filePath,
      original: item.original,
      originalSha256: item.original === null ? null : sha256Text(item.original),
    })),
  };
}

async function applyMigration(plan) {
  await verifyResourceLease({ profile: "write", memoryMiB: 256, cpuThreads: 1, locks: ["capcut-write", "media-hub-migration"] });
  if (capcutRunning().open) throw new Error("CapCut est ouvert; ferme-le avant d’appliquer la migration.");
  const timestamp = compactTimestamp();
  const metadataOriginals = plan.metadata.map(({ filePath, original }) => ({ filePath, original }));
  const capcutBackups = [];
  const manifestOriginals = [];
  const journalPath = path.join(plan.mediaRoot, "_migration-journals", `${plan.identity.folderId}-${timestamp}-${randomUUID()}.json`);
  let journal = null;
  let manifestContents = null;
  try {
    await ensureCommonMediaTree();
    await ensureProjectMediaTree(plan.identity.folderId);
    await ensureGitignore(plan.mediaRoot);
    for (const manifestPath of plan.manifestPaths) {
      await assertPathHasNoSymlinks(manifestPath, { allowMissing: true });
      const original = await readFile(manifestPath, "utf8").catch((error) => {
        if (error?.code === "ENOENT") return null;
        throw error;
      });
      manifestOriginals.push({ filePath: manifestPath, original });
    }
    journal = makeMigrationJournal(plan, timestamp, metadataOriginals, manifestOriginals);
    await persistMigrationJournal(journalPath, journal);
    if (plan.capcut.updates.length) {
      for (let index = 0; index < plan.capcut.updates.length; index += 1) {
        const file = plan.capcut.updates[index];
        const backupPath = journal.capcut[index].backupPath;
        await copyFile(file.filePath, backupPath, 0x1);
        if (await sha256File(backupPath) !== journal.capcut[index].originalSha256) throw new Error(`La sauvegarde CapCut ne correspond pas au fichier original : ${backupPath}`);
        capcutBackups.push({ filePath: file.filePath, backupPath, original: file.original });
      }
    }
    journal.status = "moving-media";
    await persistMigrationJournal(journalPath, journal);
    const pendingMoves = plan.mappings.filter((mapping) => !mapping.alreadyMigrated);
    for (let index = 0; index < pendingMoves.length; index += 1) {
      const item = pendingMoves[index];
      await moveAndVerify(item);
      journal.assets[index].state = "moved-and-verified";
      await persistMigrationJournal(journalPath, journal);
    }
    if (plan.capcut.updates.length) {
      if (capcutRunning().open) throw new Error("CapCut s’est ouvert pendant le déplacement; les changements seront annulés.");
      for (const file of plan.capcut.updates) await writeTextAtomic(file.filePath, file.updated);
      for (const file of plan.capcut.updates) {
        const content = JSON.parse(await readFile(file.filePath, "utf8"));
        if (referencesForCapcut(content, "", plan.mappings).length) throw new Error(`Des chemins historiques restent dans ${file.filePath}.`);
      }
    }
    for (const update of plan.metadata) await writeTextAtomic(update.filePath, update.updated);
    journal.status = "metadata-updated";
    await persistMigrationJournal(journalPath, journal);
    const manifest = {
      format: "track-content-media-hub-migration-v1",
      schemaVersion: 1,
      folderId: plan.identity.folderId,
      projectId: plan.identity.projectId,
      draftId: plan.identity.draftId,
      title: plan.identity.title,
      mediaRoot: plan.mediaRoot,
      migratedAt: new Date().toISOString(),
      capcut: { draftId: plan.capcut.draftId, relinkedReferences: plan.capcut.referenceCount, backups: capcutBackups.map((backup) => path.basename(backup.backupPath)) },
      assets: plan.mappings.map((item) => ({ sourceRelative: item.sourceRelative, targetRelative: item.targetRelative, bytes: item.bytes, sha256: item.sha256 })),
    };
    manifestContents = `${JSON.stringify(manifest, null, 2)}\n`;
    journal.status = "writing-manifests";
    await persistMigrationJournal(journalPath, journal);
    for (const manifestPath of plan.manifestPaths) {
      await mkdir(path.dirname(manifestPath), { recursive: true });
      await assertPathHasNoSymlinks(manifestPath, { allowMissing: true });
      await writeJsonAtomic(manifestPath, manifest);
    }
    const missing = [];
    for (const item of plan.mappings) {
      try {
        const info = await lstat(item.targetPath);
        if (!info.isFile() || await sha256File(item.targetPath) !== item.sha256) missing.push(item.targetPath);
      } catch {
        missing.push(item.targetPath);
      }
    }
    if (missing.length) throw new Error(`Contrôle final d’intégrité échoué : ${missing.join(", ")}`);
    journal.status = "completed";
    journal.completedAt = new Date().toISOString();
    await persistMigrationJournal(journalPath, journal);
    return { status: "migrated", assetCount: plan.mappings.length, metadataUpdated: plan.metadata.length, capcutRelinked: plan.capcut.referenceCount, manifestPath: plan.priorManifestPath, manifestPaths: plan.manifestPaths, backups: capcutBackups.map((backup) => backup.backupPath), journalPath };
  } catch (error) {
    const actions = [
      ...manifestOriginals.map((item) => ({
        label: `manifeste ${item.filePath}`,
        run: async () => {
          const current = await readFile(item.filePath, "utf8").catch((readError) => {
            if (readError?.code === "ENOENT") return null;
            throw readError;
          });
          if (current === item.original) return;
          if (manifestContents === null || current !== manifestContents) throw new Error("le manifeste a changé en dehors de cette migration; version courante conservée");
          if (item.original === null) await rm(item.filePath);
          else await writeTextAtomic(item.filePath, item.original);
        },
      })),
      ...metadataOriginals.map((item, index) => ({
        label: `métadonnée ${item.filePath}`,
        run: async () => {
          const current = await readFile(item.filePath, "utf8");
          if (current === item.original) return;
          if (current !== plan.metadata[index].updated) throw new Error("le fichier a changé en dehors de cette migration; version courante conservée");
          await writeTextAtomic(item.filePath, item.original);
        },
      })),
      ...capcutBackups.map((item) => ({
        label: `brouillon CapCut ${item.filePath}`,
        run: async () => {
          if (capcutRunning().open) throw new Error("CapCut est ouvert; sauvegarde .bak conservée et restauration reportée");
          const current = await readFile(item.filePath, "utf8");
          if (current === item.original) return;
          const planned = plan.capcut.updates.find((update) => update.filePath === item.filePath)?.updated;
          if (current !== planned) throw new Error("le brouillon a changé en dehors de cette migration; fichier courant conservé");
          await writeTextAtomic(item.filePath, item.original);
        },
      })),
      ...plan.mappings.filter((item) => !item.alreadyMigrated).reverse().map((item) => ({
        label: `média ${item.sourceRelative}`,
        run: async () => {
          const sourceHash = await sha256File(item.sourcePath).catch((sourceError) => {
            if (sourceError?.code === "ENOENT") return null;
            throw sourceError;
          });
          if (sourceHash !== null && sourceHash !== item.sha256) throw new Error("la source restaurée existe avec un SHA-256 différent");
          if (sourceHash === null) {
            const targetHash = await sha256File(item.targetPath);
            if (targetHash !== item.sha256) throw new Error("la destination ne permet pas de restaurer la source (SHA-256 différent)");
            await mkdir(path.dirname(item.sourcePath), { recursive: true });
            await copyFile(item.targetPath, item.sourcePath, 0x1);
            if (await sha256File(item.sourcePath) !== item.sha256) throw new Error("le SHA-256 de la source restaurée est différent");
          }
          if (!item.targetExists) {
            const targetHash = await sha256File(item.targetPath).catch((targetError) => {
              if (targetError?.code === "ENOENT") return null;
              throw targetError;
            });
            if (targetHash !== null) {
              if (targetHash !== item.sha256) throw new Error("la destination a changé; elle est conservée sans suppression");
              await rm(item.targetPath);
            }
          }
        },
      })),
    ];
    const rollbackFailures = await runRollbackActions(actions);
    if (journal) {
      journal.status = rollbackFailures.length ? "rollback-incomplete" : "rolled-back";
      journal.rollbackFailures = rollbackFailures;
      journal.failedAt = new Date().toISOString();
      try {
        await persistMigrationJournal(journalPath, journal);
      } catch (journalError) {
        rollbackFailures.push(`journal ${journalPath}: ${journalError instanceof Error ? journalError.message : String(journalError)}`);
      }
    }
    if (rollbackFailures.length) {
      throw new Error(`${error instanceof Error ? error.message : String(error)}; rollback incomplet — journal ${journalPath}; ${rollbackFailures.join("; ")}`, { cause: error });
    }
    throw error;
  }
}

export async function migrateMediaHub({ folderId, dryRun, projectRoot = PROJECT_ROOT }) {
  const plan = await buildMigrationPlan(folderId, projectRoot);
  if (dryRun) {
    return {
      status: "dry-run",
      folderId: plan.identity.folderId,
      projectId: plan.identity.projectId,
      draftId: plan.identity.draftId,
      title: plan.identity.title,
      projectRoot: plan.projectRoot,
      mediaRoot: plan.mediaRoot,
      manifestPaths: plan.manifestPaths,
      files: plan.mappings.map(({ sourceRelative, targetRelative, bytes, sha256, action, prior }) => ({ source: sourceRelative, target: `medias/${targetRelative}`, bytes, sha256, action, prior })),
      metadataFilesToUpdate: plan.metadata.map(({ filePath }) => path.relative(plan.projectDirectory, filePath).replaceAll("\\", "/")),
      capcut: { draftId: plan.capcut.draftId, title: plan.capcut.name, referencesToRelink: plan.capcut.referenceCount, filesToBackup: plan.capcut.updates.map(({ filePath }) => path.basename(filePath)) },
      totals: { files: plan.mappings.length, bytes: plan.mappings.reduce((sum, item) => sum + item.bytes, 0), metadataFiles: plan.metadata.length },
    };
  }
  return {
    ...(await applyMigration(plan)),
    folderId: plan.identity.folderId,
    projectId: plan.identity.projectId,
    mediaRoot: plan.mediaRoot,
  };
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  const result = await migrateMediaHub(args);
  console.log(JSON.stringify(result, null, 2));
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  main().catch((error) => {
    console.error(error instanceof Error ? error.message : String(error));
    process.exitCode = 1;
  });
}
