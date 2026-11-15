import { lstat, mkdir } from "node:fs/promises";
import path from "node:path";
import { resolvePrimaryWorktreeRoot } from "./worktree-runtime.mjs";

export const MEDIA_TREE_DIRECTORIES = Object.freeze([
  "_communs/audio_musiques",
  "_communs/audio_sfx",
  "_communs/graphismes",
  "_communs/polices",
  "01_sources/b-roll",
  "01_sources/images",
  "01_sources/audio",
  "02_generations/voix",
  "02_generations/flow_images",
  "02_generations/retouches_gimp",
  "03_travail_scenes/scene_01",
  "03_travail_scenes/scene_02",
  "03_travail_scenes/assets_graphiques",
  "04_rendus/animatics_144p",
  "04_rendus/previews_240p",
  "04_rendus/previews_360p",
  "04_rendus/master_1080p",
]);

const MEDIA_CATEGORIES = new Set([
  "01_sources",
  "01_sources/b-roll",
  "01_sources/images",
  "01_sources/audio",
  "02_generations",
  "02_generations/voix",
  "02_generations/flow_images",
  "02_generations/retouches_gimp",
  "03_travail_scenes",
  "03_travail_scenes/assets_graphiques",
  "04_rendus",
  "04_rendus/animatics_144p",
  "04_rendus/previews_240p",
  "04_rendus/previews_360p",
  "04_rendus/master_1080p",
]);

function isInside(parent, child) {
  const relative = path.relative(path.resolve(parent), path.resolve(child));
  return relative === "" || (!relative.startsWith(`..${path.sep}`) && relative !== ".." && !path.isAbsolute(relative));
}

function normalizedCategory(category) {
  if (typeof category !== "string" || !category.trim()) throw new Error("La catégorie média est obligatoire.");
  const normalized = category.trim().replaceAll("\\", "/").replace(/^\/+|\/+$/gu, "");
  const sceneCategory = /^03_travail_scenes\/scene_(?:0[1-9]|[1-9]\d)$/u.test(normalized);
  if (!MEDIA_CATEGORIES.has(normalized) && !sceneCategory) {
    throw new Error(`Catégorie média inconnue ou interdite : ${category}.`);
  }
  return normalized;
}

export function getMediaRoot({ env = process.env, cwd = process.cwd(), primaryWorktreeRoot } = {}) {
  const configured = String(env.TRACK_CONTENT_MEDIA_ROOT || "").trim();
  const configuredProjectRoot = String(env.TRACK_CONTENT_PROJECT_ROOT || "").trim();
  let projectRoot;
  if (configuredProjectRoot) {
    if (!path.isAbsolute(configuredProjectRoot)) throw new Error("TRACK_CONTENT_PROJECT_ROOT doit être un chemin absolu.");
    if (path.basename(path.resolve(configuredProjectRoot)).toLowerCase() !== "project") {
      throw new Error("TRACK_CONTENT_PROJECT_ROOT doit désigner le dossier project/ canonique.");
    }
    projectRoot = path.resolve(configuredProjectRoot);
  } else {
    const primaryRoot = primaryWorktreeRoot ? path.resolve(primaryWorktreeRoot) : resolvePrimaryWorktreeRoot(cwd);
    projectRoot = path.join(primaryRoot, "project");
  }

  let mediaRoot;
  if (configured) {
    if (!path.isAbsolute(configured)) throw new Error("TRACK_CONTENT_MEDIA_ROOT doit être un chemin absolu partagé.");
    mediaRoot = path.resolve(configured);
  } else {
    mediaRoot = path.join(path.dirname(projectRoot), "medias");
  }

  const worktreeRoot = path.dirname(projectRoot);
  for (const name of ["project", "work", "analysis", "public"]) {
    if (isInside(path.join(worktreeRoot, name), mediaRoot)) {
      throw new Error(`TRACK_CONTENT_MEDIA_ROOT ne peut pas résider dans ${name}/.`);
    }
  }
  return mediaRoot;
}

export function getProjectMediaDir(folderId, category, options = {}) {
  if (typeof folderId !== "string" || !/^\d{8,}$/u.test(folderId)) {
    throw new Error("L’identifiant local du projet doit contenir au moins huit chiffres.");
  }
  const normalized = normalizedCategory(category);
  const root = getMediaRoot(options);
  const target = path.resolve(root, folderId, ...normalized.split("/"));
  if (!isInside(root, target) || target === path.resolve(root)) {
    throw new Error("Le chemin du média sort du hub partagé.");
  }
  return target;
}

async function ensureDirectoryPath(directory, label) {
  const absolute = path.resolve(directory);
  const filesystemRoot = path.parse(absolute).root;
  let current = filesystemRoot;
  for (const segment of path.relative(filesystemRoot, absolute).split(path.sep).filter(Boolean)) {
    current = path.join(current, segment);
    try {
      await mkdir(current);
    } catch (error) {
      if (error?.code !== "EEXIST") throw error;
    }
    const info = await lstat(current);
    if (info.isSymbolicLink() || !info.isDirectory()) {
      throw new Error(`${label} contient un chemin qui n’est pas un dossier régulier sans lien symbolique.`);
    }
  }
}

export async function ensureProjectMediaTree(folderId, options = {}) {
  if (typeof folderId !== "string" || !/^\d{8,}$/u.test(folderId)) {
    throw new Error("L’identifiant local du projet doit contenir au moins huit chiffres.");
  }
  const root = getMediaRoot(options);
  await ensureDirectoryPath(root, "La racine medias");
  const projectDirectory = path.join(root, folderId);
  await ensureDirectoryPath(projectDirectory, `medias/${folderId}`);
  const directories = [];
  for (const category of MEDIA_TREE_DIRECTORIES.filter((item) => !item.startsWith("_communs/"))) {
    const target = getProjectMediaDir(folderId, category, { ...options, primaryWorktreeRoot: path.dirname(root) });
    if (!isInside(projectDirectory, target)) throw new Error(`La catégorie ${category} sort du dossier medias/${folderId}.`);
    await ensureDirectoryPath(target, category);
    directories.push(target);
  }
  return { mediaRoot: root, projectDirectory, directories };
}

export async function ensureCommonMediaTree(options = {}) {
  const root = getMediaRoot(options);
  await ensureDirectoryPath(root, "La racine medias");
  const directories = [];
  for (const category of MEDIA_TREE_DIRECTORIES.filter((item) => item.startsWith("_communs/"))) {
    const target = path.resolve(root, category);
    if (!isInside(root, target)) throw new Error(`La catégorie ${category} sort du dossier medias/.`);
    await ensureDirectoryPath(target, category);
    directories.push(target);
  }
  return { mediaRoot: root, directories };
}
