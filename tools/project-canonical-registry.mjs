// Lecture seule des identités canoniques de project/.
// Mêmes règles que le lecteur natif (project_registry_sync.rs) : les deux
// doivent rester d'accord sur le titre, les identifiants et l'état d'archive.
import { readFile, readdir } from "node:fs/promises";
import path from "node:path";

export const PROJECT_FOLDER_ID = /^\d{8,}$/;

export function infoValue(contents, prefix) {
  const line = contents.split(/\r?\n/).find((candidate) => candidate.startsWith(prefix));
  const separator = line?.indexOf(" : ") ?? -1;
  if (separator < 0) return "";
  return line.slice(separator + 3).trim().replace(/^`+|`+$/g, "");
}

export function parseProjectInfo(folderId, contents) {
  const linkStatus = infoValue(contents, "- État de la liaison");
  const explicit = infoValue(contents, "- Statut du projet").toLocaleLowerCase("fr-FR");
  const archived = explicit === "actif"
    ? false
    : explicit === "archivé" || linkStatus.toLocaleLowerCase("fr-FR").startsWith("studio archivé");
  return {
    folderId,
    title: infoValue(contents, "- Titre exact du projet"),
    projectId: infoValue(contents, "- Identifiant Studio (`projectId`)"),
    draftId: infoValue(contents, "- Identifiant CapCut (`draftId`)"),
    archived,
    linkStatus,
    contentType: infoValue(contents, "- Type de contenu"),
  };
}

/** Lit chaque dossier numérique; lève si un Info.md manque ou si une identité est incomplète ou dupliquée. */
export async function readCanonicalProjects(root) {
  const entries = await readdir(root, { withFileTypes: true });
  const projects = [];
  const seenProjects = new Set();
  const seenDrafts = new Set();
  for (const entry of entries.filter((item) => item.isDirectory() && PROJECT_FOLDER_ID.test(item.name))) {
    const project = parseProjectInfo(entry.name, await readFile(path.join(root, entry.name, "Info.md"), "utf8"));
    if (!project.title || !project.projectId) throw new Error(`project/${entry.name}/Info.md n’a pas de titre et de projectId.`);
    if (seenProjects.has(project.projectId) || (project.draftId && seenDrafts.has(project.draftId))) {
      throw new Error(`project/${entry.name} réutilise un projectId ou un draftId déjà inscrit.`);
    }
    seenProjects.add(project.projectId);
    if (project.draftId) seenDrafts.add(project.draftId);
    projects.push(project);
  }
  return projects.sort((left, right) => left.folderId.localeCompare(right.folderId, "en", { numeric: true }));
}

/** Confirme dans project/ une liaison CapCut unique avant toute écriture dans un brouillon. */
export async function requireLinkedProject(root, { projectId, title, draftId }) {
  const matches = (await readCanonicalProjects(root)).filter((project) => project.projectId === projectId);
  if (matches.length !== 1 || matches[0].title !== title || matches[0].draftId !== draftId) {
    throw new Error("project/ ne confirme pas l’unique liaison projectId/titre/draftId.");
  }
  return matches[0];
}
