import { lstat, readFile, readdir, realpath } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const REPOSITORY_ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const PROJECTS_ROOT = path.join(REPOSITORY_ROOT, "project");
const FOLDER_ID_PATTERN = /^\d{8,}$/u;

function field(contents, label) {
  const prefix = `- ${label} : `;
  const line = contents.split(/\r?\n/u).find((candidate) => candidate.startsWith(prefix));
  return line ? line.slice(prefix.length).trim().replace(/^`|`$/gu, "") : "";
}

async function safeCompositionPath(projectDirectory, folderId) {
  const directoryInfo = await lstat(projectDirectory);
  if (!directoryInfo.isDirectory() || directoryInfo.isSymbolicLink()) {
    throw new Error(`Le dossier canonique ${folderId} n’est pas un dossier local régulier.`);
  }
  const realProjectDirectory = await realpath(projectDirectory);
  const productionRoot = path.join(projectDirectory, "production");
  const compositionRoot = path.join(productionRoot, "hyperframes");
  let current = projectDirectory;
  for (const segment of ["production", "hyperframes"]) {
    current = path.join(current, segment);
    let info;
    try {
      info = await lstat(current);
    } catch (error) {
      if (error?.code === "ENOENT") break;
      throw error;
    }
    if (!info.isDirectory() || info.isSymbolicLink()) {
      throw new Error(`Le chemin de composition du projet contient un élément non autorisé : ${current}`);
    }
    const resolved = await realpath(current);
    const relative = path.relative(realProjectDirectory, resolved);
    if (!relative || relative === ".." || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)) {
      throw new Error("Le chemin HyperFrames sort du dossier canonique du projet.");
    }
  }
  return compositionRoot;
}

/** Resolve one HyperFrames composition from the canonical numeric project dossier. */
export async function resolveCanonicalHyperFramesProject(projectId, { projectsRoot = PROJECTS_ROOT } = {}) {
  const requestedId = String(projectId || "").trim();
  if (!requestedId || /[\r\n\0]/u.test(requestedId)) {
    throw new Error("Un projectId canonique est obligatoire pour trouver la composition HyperFrames.");
  }
  const rootInfo = await lstat(projectsRoot).catch((error) => {
    if (error?.code === "ENOENT") throw new Error(`Le registre canonique project/ est absent : ${projectsRoot}`);
    throw error;
  });
  if (!rootInfo.isDirectory() || rootInfo.isSymbolicLink()) {
    throw new Error("Le registre canonique project/ n’est pas un dossier local régulier.");
  }
  const matches = [];
  for (const entry of await readdir(projectsRoot, { withFileTypes: true })) {
    if (!entry.isDirectory() || entry.isSymbolicLink() || !FOLDER_ID_PATTERN.test(entry.name)) continue;
    const projectDirectory = path.join(projectsRoot, entry.name);
    const infoPath = path.join(projectDirectory, "Info.md");
    let contents;
    try {
      const info = await lstat(infoPath);
      if (!info.isFile() || info.isSymbolicLink()) continue;
      contents = await readFile(infoPath, "utf8");
    } catch (error) {
      if (error?.code === "ENOENT") continue;
      throw error;
    }
    if (field(contents, "Identifiant Studio (`projectId`)") !== requestedId) continue;
    matches.push({
      folderId: entry.name,
      projectId: requestedId,
      title: field(contents, "Titre exact du projet"),
      draftId: field(contents, "Identifiant CapCut (`draftId`)"),
      projectDirectory,
    });
  }
  if (matches.length !== 1) {
    throw new Error(matches.length === 0
      ? `Aucun dossier canonique project/ ne porte exactement le projectId ${requestedId}.`
      : `Le projectId ${requestedId} apparaît dans plusieurs dossiers canoniques; le rendu est bloqué.`);
  }
  const project = matches[0];
  if (!project.title) throw new Error(`Le dossier ${project.folderId}/Info.md n’a pas de titre de projet exact.`);
  project.compositionRoot = await safeCompositionPath(project.projectDirectory, project.folderId);
  return project;
}

