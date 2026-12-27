#!/usr/bin/env node
import { existsSync, readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { desktopDataRoot } from "./desktop-data-root.mjs";
import { initializeWorktreeRuntime } from "./worktree-runtime.mjs";
import { DatabaseSync } from "node:sqlite";
import { defaultCapcutRoots, discoverCapcutProjects } from "./capcut-project-service.mjs";
import { PROJECT_FOLDER_ID, parseProjectInfo } from "./project-canonical-registry.mjs";
import { resolveProjectRegistryAuditStatus } from "./project-registry-contract.mjs";

const WORKTREE_RUNTIME = initializeWorktreeRuntime();

const SOURCE_PROJECTS = WORKTREE_RUNTIME.projectRoot;
const args = process.argv.slice(2);
const jsonOutput = args.includes("--json");
if (args.some((argument) => argument !== "--json")) {
  console.error("Usage: node tools/project-registry-audit.mjs [--json]");
  process.exit(2);
}

const findings = [];
const unavailable = [];

function readIdentity(directory, folderId) {
  const infoPath = path.join(directory, "Info.md");
  let text;
  try {
    text = readFileSync(infoPath, "utf8");
  } catch (error) {
    if (error?.code === "ENOENT") findings.push(`${folderId}/Info.md est absent.`);
    else {
      const reason = error instanceof Error ? error.message : String(error);
      unavailable.push(`${folderId}/Info.md illisible: ${reason}.`);
    }
    return { folderId, projectId: "", title: "", draftId: "", archived: false, linkStatus: "", contentType: "" };
  }
  const identity = parseProjectInfo(folderId, text);
  for (const key of ["title", "projectId"]) {
    if (!identity[key]) findings.push(`${folderId}/Info.md ne contient pas ${key}.`);
  }
  return identity;
}

function readFolderInventory(root, label, allowedNonProjectDirectories = ["espace-editorial"]) {
  let entries;
  try {
    entries = readdirSync(root, { withFileTypes: true });
  } catch (error) {
    const reason = error instanceof Error ? error.message : String(error);
    unavailable.push(error?.code === "ENOENT"
      ? `${label}: dossier absent (${root}).`
      : `${label}: lecture impossible (${reason}).`);
    return null;
  }
  const unexpected = entries
    .filter((entry) => entry.isDirectory() && !PROJECT_FOLDER_ID.test(entry.name) && !allowedNonProjectDirectories.includes(entry.name))
    .map((entry) => entry.name);
  if (unexpected.length) findings.push(`${label}: dossiers inattendus ${unexpected.join(", ")}.`);
  return entries
    .filter((entry) => entry.isDirectory() && PROJECT_FOLDER_ID.test(entry.name))
    .sort((left, right) => left.name.localeCompare(right.name, "en", { numeric: true }))
    .map((entry) => readIdentity(path.join(root, entry.name), entry.name));
}

function readIndexProjectRows() {
  const indexPath = path.join(SOURCE_PROJECTS, "Index.md");
  try {
    const index = readFileSync(indexPath, "utf8");
    const rows = [...index.matchAll(/^\|\s*\[(\d{8,})\]\(\.\/\d+\/Info\.md\)\s*\|([^\r\n]*)$/gm)];
    const statusByFolderId = new Map();
    for (const match of rows) {
      const columns = match[2].split("|").map((value) => value.trim());
      statusByFolderId.set(match[1], columns[4] || "");
    }
    return { folderIds: rows.map((match) => match[1]), statusByFolderId };
  } catch (error) {
    const reason = error instanceof Error ? error.message : String(error);
    unavailable.push(error?.code === "ENOENT"
      ? `Index source absent (${indexPath}).`
      : `Index source illisible: ${reason}.`);
    return null;
  }
}

function documentsArchivedMissingCapcutDraft(status) {
  const normalized = String(status || "")
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLocaleLowerCase("fr-FR");
  return normalized.includes("studio archive")
    && (/(?:brouillon capcut(?: est)? (?:absent|manquant|disparu|introuvable)|aucun brouillon capcut)/.test(normalized))
    && /remplacement(?: explicite)? en attente/.test(normalized);
}

function reportDuplicateKeys(label, projects, keys) {
  if (!projects) return false;
  let hasDuplicates = false;
  for (const key of keys) {
    const seen = new Set();
    const duplicates = new Set();
    for (const project of projects) {
      const value = String(project[key] || "").trim();
      if (!value) continue;
      if (seen.has(value)) duplicates.add(value);
      seen.add(value);
    }
    for (const value of duplicates) {
      findings.push(`${label}: ${key} « ${value} » apparaît plusieurs fois.`);
      hasDuplicates = true;
    }
  }
  return hasDuplicates;
}

function compareFolders(label, expected, actual) {
  if (!actual) return;
  const expectedIds = new Set(expected.map((project) => project.folderId));
  const actualIds = new Set(actual.map((project) => project.folderId));
  for (const id of expectedIds) if (!actualIds.has(id)) findings.push(`${label}: dossier ${id} est absent.`);
  for (const id of actualIds) if (!expectedIds.has(id)) findings.push(`${label}: dossier inattendu ${id}.`);
  const byId = new Map(actual.map((project) => [project.folderId, project]));
  for (const project of expected) {
    const other = byId.get(project.folderId);
    if (!other) continue;
    for (const key of ["projectId", "title"]) {
      if (project[key] && other[key] && project[key] !== other[key]) findings.push(`${label}: ${project.folderId}, ${key} diffère de la source.`);
    }
    if (project.draftId !== other.draftId) findings.push(`${label}: ${project.folderId}, draftId diffère de la source.`);
  }
}

function compareProjects(label, expected, actual) {
  if (!actual) return;
  const expectedById = new Map(expected.filter((project) => project.projectId).map((project) => [project.projectId, project]));
  const actualById = new Map(actual.map((project) => [project.projectId, project]));
  for (const id of expectedById.keys()) if (!actualById.has(id)) findings.push(`${label}: projectId ${id} est absent.`);
  for (const id of actualById.keys()) if (!expectedById.has(id)) findings.push(`${label}: projectId inattendu ${id}.`);
  for (const [id, project] of expectedById) {
    const other = actualById.get(id);
    if (!other) continue;
    if (project.title !== other.title) findings.push(`${label}: le titre du projet ${id} diffère (registre « ${project.title} », projection « ${other.title} »).`);
    if (project.draftId !== String(other.draftId || "")) findings.push(`${label}: le draftId du projet ${id} diffère.`);
    if (project.archived !== Boolean(other.archived)) findings.push(`${label}: l’état actif/archivé du projet ${id} diffère d’Info.md.`);
    if (other.capcutTitle && other.capcutTitle !== project.title) findings.push(`${label}: le titre CapCut du projet ${id} diffère.`);
  }
}

function readNativeProjects() {
  const databasePath = path.join(desktopDataRoot(), "track-content.db");
  if (!existsSync(databasePath)) {
    unavailable.push(`Desktop SQLite absent (${databasePath}).`);
    return null;
  }
  let database;
  try {
    database = new DatabaseSync(databasePath, { readOnly: true });
    return database.prepare(`
      SELECT folder_id AS folderId, project_id AS projectId, title, draft_id AS draftId,
             archived, link_status AS linkStatus,
             observed_capcut_title AS capcutTitle, link_issue AS linkIssue
      FROM project_registry ORDER BY folder_id
    `).all().map((row) => ({ ...row, archived: Boolean(row.archived) }));
  } catch (error) {
    const reason = error instanceof Error ? error.message : String(error);
    unavailable.push(`Desktop SQLite ne peut pas être lu en lecture seule: ${reason}.`);
    return null;
  } finally {
    database?.close();
  }
}

function readNativeCanonicalRoot() {
  const databasePath = path.join(desktopDataRoot(), "track-content.db");
  if (!existsSync(databasePath)) return null;
  let database;
  try {
    database = new DatabaseSync(databasePath, { readOnly: true });
    const row = database.prepare("SELECT value_json FROM app_settings WHERE setting_key='canonical_project_root'").get();
    const configuredRoot = row ? JSON.parse(row.value_json) : "";
    if (typeof configuredRoot !== "string" || !configuredRoot) {
      unavailable.push("Dossiers Desktop: le chemin du registre canonique n’a pas encore été confirmé par la synchronisation.");
      return null;
    }
    return path.resolve(configuredRoot);
  } catch (error) {
    const reason = error instanceof Error ? error.message : String(error);
    unavailable.push(`Dossiers Desktop: la source canonique ne peut pas être vérifiée: ${reason}.`);
    return null;
  } finally {
    database?.close();
  }
}

const sourceInventory = readFolderInventory(SOURCE_PROJECTS, "project/");
const source = sourceInventory || [];
const indexProjectRows = sourceInventory ? readIndexProjectRows() : null;
const indexFolderIds = indexProjectRows?.folderIds || null;
if (sourceInventory && indexProjectRows) {
  const sourceIds = source.map((project) => project.folderId);
  if (new Set(indexFolderIds).size !== indexFolderIds.length) findings.push("Index.md contient des dossiers-projets en double.");
  for (const id of sourceIds) if (!indexFolderIds.includes(id)) findings.push(`Index.md ne référence pas le dossier ${id}.`);
  for (const id of indexFolderIds) if (!sourceIds.includes(id)) findings.push(`Index.md référence le dossier absent ${id}.`);
}
const sourceHasDuplicateIds = reportDuplicateKeys("project/", sourceInventory, ["projectId", "draftId"]);
const sourceIdentityFieldsReady = Boolean(sourceInventory)
  && source.every((project) => project.projectId && project.title)
  && !sourceHasDuplicateIds;

const desktopRoot = desktopDataRoot();
const desktopCanonicalRoot = readNativeCanonicalRoot();
const desktopDossiers = desktopCanonicalRoot
  ? readFolderInventory(desktopCanonicalRoot, "Dossiers Desktop")
  : null;
if (!desktopCanonicalRoot && desktopRoot) unavailable.push("Dossiers Desktop: le registre canonique n’est pas configuré dans SQLite Desktop.");
if (!desktopRoot) unavailable.push("Dossiers Desktop: LOCALAPPDATA n’est pas défini.");
reportDuplicateKeys("Dossiers Desktop", desktopDossiers, ["projectId", "draftId"]);
if (sourceInventory) compareFolders("Dossiers Desktop", source, desktopDossiers);

const nativeProjects = readNativeProjects();
const nativeProjectsHaveDuplicateIds = reportDuplicateKeys("SQLite Desktop", nativeProjects, ["projectId", "draftId"]);

async function readCapcutInventory() {
  const roots = defaultCapcutRoots().filter((root) => existsSync(root));
  if (!roots.length) {
    unavailable.push("Inventaire CapCut: aucun dossier de brouillons trouvé sur ce poste.");
    return null;
  }
  try {
    return (await discoverCapcutProjects(roots)).filter((project) => String(project.draftId || "").trim());
  } catch (error) {
    unavailable.push(`Inventaire CapCut: lecture impossible (${error instanceof Error ? error.message : String(error)}).`);
    return null;
  }
}

const capcutProjects = await readCapcutInventory();
const capcutHasDuplicateIds = reportDuplicateKeys("CapCut", capcutProjects, ["draftId"]);
const nativeIdentityReady = Boolean(nativeProjects)
  && nativeProjects.every((project) => project.projectId && project.title)
  && !nativeProjectsHaveDuplicateIds;

// Une création native n'a pas de brouillon CapCut : c'est un état normal. Seule
// l'archive d'un projet sans brouillon présent demande une mention écrite.
function archivedAbsenceDocumented(project) {
  return documentsArchivedMissingCapcutDraft(project.linkStatus)
    && documentsArchivedMissingCapcutDraft(indexProjectRows?.statusByFolderId.get(project.folderId));
}

if (sourceIdentityFieldsReady && nativeIdentityReady) compareProjects("SQLite Desktop", source, nativeProjects);

if (sourceIdentityFieldsReady && capcutProjects && !capcutHasDuplicateIds) {
  const capcutById = new Map(capcutProjects.map((project) => [String(project.draftId), project]));
  const nativeById = new Map((nativeProjects || []).map((project) => [project.projectId, project]));
  for (const project of source) {
    const liveDraft = project.draftId ? capcutById.get(project.draftId) : null;
    let expectedLinkStatus;
    if (liveDraft) {
      expectedLinkStatus = liveDraft.name === project.title ? "verified" : "blocked";
      if (liveDraft.name !== project.title) findings.push(`CapCut: le draft ${project.draftId} expose « ${liveDraft.name} », alors que ${project.folderId} indique « ${project.title} ».`);
    } else if (project.archived) {
      expectedLinkStatus = archivedAbsenceDocumented(project) ? "archived_unavailable" : "blocked";
    } else {
      expectedLinkStatus = "missing";
      if (project.draftId) findings.push(`CapCut: le draft ${project.draftId} de ${project.folderId} est absent de l’inventaire local.`);
    }
    const native = nativeById.get(project.projectId);
    if (!native) continue;
    if (native.linkStatus !== expectedLinkStatus) {
      findings.push(`SQLite Desktop: le statut de liaison du projet ${project.projectId} diffère de l’inventaire CapCut observé.`);
    } else if (project.draftId && expectedLinkStatus !== "verified" && !native.linkIssue) {
      findings.push(`SQLite Desktop: le projet ${project.projectId} est bloqué sans motif de liaison.`);
    }
  }
}

const count = (projects, hasArchiveState = false) => projects ? {
  total: projects.length,
  active: hasArchiveState ? projects.filter((project) => !project.archived).length : null,
  archived: hasArchiveState ? projects.filter((project) => project.archived).length : null,
} : { total: null, active: null, archived: null };
const report = {
  schemaVersion: 3,
  checkedAt: new Date().toISOString(),
  canonicalRegistry: {
    path: SOURCE_PROJECTS,
    status: sourceInventory ? "available" : "unavailable",
    total: sourceInventory ? source.length : null,
    active: sourceInventory ? source.filter((project) => !project.archived).length : null,
    archived: sourceInventory ? source.filter((project) => project.archived).length : null,
    identitiesReady: sourceInventory ? sourceIdentityFieldsReady : null,
  },
  index: { folderCount: indexProjectRows?.folderIds.length ?? null },
  desktopDossiers: { path: desktopCanonicalRoot, ...count(desktopDossiers) },
  desktopSqlite: { path: desktopRoot ? path.join(desktopRoot, "track-content.db") : null, ...count(nativeProjects, true) },
  capcut: {
    status: capcutProjects ? "available" : "unavailable",
    serviceVersion: null,
    allDrafts: capcutProjects?.length ?? null,
    linkedRegisteredDrafts: sourceIdentityFieldsReady && capcutProjects && !capcutHasDuplicateIds
      ? source.filter((project) => capcutProjects.some((draft) => String(draft.draftId) === project.draftId)).length
      : null,
  },
  syncSnapshot: {
    schemaVersion: 2,
    canonicalProjects: sourceInventory,
    capcutProjects: capcutProjects?.map((project) => ({
      draftId: String(project.draftId || ""),
      name: String(project.name || ""),
    })) ?? null,
    desktopProjects: nativeProjects,
  },
  // A finding proves a concrete mismatch even when another participant is
  // unavailable. Only reports without findings can be classified as merely
  // unverified.
  status: resolveProjectRegistryAuditStatus({ findings, unavailable }),
  findings,
  unavailable,
};

if (jsonOutput) {
  console.log(JSON.stringify(report, null, 2));
} else {
  console.log(`Registre canonique: ${report.canonicalRegistry.total ?? "indisponible"} dossier(s)-projet(s).`);
  const summarize = (label, value) => {
    if (!value || value.total === null) return `${label}: indisponible`;
    return value.active === null
      ? `${label}: ${value.total}`
      : `${label}: ${value.total} (actifs ${value.active}, archivés ${value.archived})`;
  };
  console.log([
    `Index.md: ${report.index.folderCount ?? "indisponible"}`,
    summarize("Desktop Dossiers", report.desktopDossiers),
    summarize("SQLite Desktop", report.desktopSqlite),
    `CapCut: ${report.capcut.linkedRegisteredDrafts ?? "indisponible"} brouillon(s) référencé(s) sur ${report.capcut.allDrafts ?? "?"}`,
  ].join("; "));
  for (const item of findings) console.error(`ÉCART: ${item}`);
  for (const item of unavailable) console.error(`NON VÉRIFIÉ: ${item}`);
  const statusLabel = {
    in_sync: "État: synchronisé.",
    divergent: "État: divergence; mutations d’identité bloquées.",
    unverified: "État: non vérifié; mutations d’identité bloquées.",
  }[report.status];
  console.log(statusLabel);
}

if (report.status !== "in_sync") process.exitCode = 1;
