#!/usr/bin/env node
import { existsSync, readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { desktopDataRoot } from "./desktop-data-root.mjs";
import { fileURLToPath } from "node:url";
import { DatabaseSync } from "node:sqlite";
import { isCompatibleDesktopSession } from "./desktop-session-protocol.mjs";
import { defaultCapcutRoots, normalizePath } from "./capcut-project-service.mjs";
import { resolveProjectRegistryAuditStatus } from "./project-registry-contract.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const SOURCE_PROJECTS = path.join(ROOT, "project");
const DEFAULT_APP_URL = process.env.TRACK_APP_URL || `http://127.0.0.1:${process.env.TRACK_APP_PORT || "3100"}`;
const parsedAppUrl = new URL(DEFAULT_APP_URL);
if (parsedAppUrl.protocol !== "http:" || !new Set(["localhost", "127.0.0.1", "[::1]", "::1"]).has(parsedAppUrl.hostname.toLowerCase())) {
  throw new Error("TRACK_APP_URL doit désigner une origine HTTP loopback locale.");
}
const APP_URL = parsedAppUrl.origin;
const WEB_SESSION_URL = new URL("/api/desktop/session", APP_URL).toString();
const STUDIO_URL = new URL("/api/content-production/projects?includeArchived=true", APP_URL).toString();
const CAPCUT_URL = "http://127.0.0.1:8789/api/capcut/control/projects";
const CAPCUT_HEALTH_URL = "http://127.0.0.1:8789/health/liveness";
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
    return { folderId, projectId: "", title: "", draftId: "" };
  }
  const value = (prefix) => {
    const line = text.split(/\r?\n/).find((candidate) => candidate.startsWith(prefix));
    return line?.match(/:\s*`([^`]+)`\s*$/)?.[1] || "";
  };
  const identity = {
    folderId,
    title: value("- Titre exact du projet"),
    projectId: value("- Identifiant Studio"),
    draftId: value("- Identifiant CapCut"),
    linkStatus: text.match(/^- État de la liaison\s*:\s*(.+)$/m)?.[1]?.trim() || "",
  };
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
    .filter((entry) => entry.isDirectory() && !/^\d{8,}$/.test(entry.name) && !allowedNonProjectDirectories.includes(entry.name))
    .map((entry) => entry.name);
  if (unexpected.length) findings.push(`${label}: dossiers inattendus ${unexpected.join(", ")}.`);
  return entries
    .filter((entry) => entry.isDirectory() && /^\d{8,}$/.test(entry.name))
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

function compareProjects(label, expected, actual, { allowArchivedMissingDraft = false } = {}) {
  if (!actual) return;
  const expectedById = new Map(expected.filter((project) => project.projectId).map((project) => [project.projectId, project]));
  const actualById = new Map(actual.map((project) => [project.projectId, project]));
  for (const id of expectedById.keys()) if (!actualById.has(id)) findings.push(`${label}: projectId ${id} est absent.`);
  for (const id of actualById.keys()) if (!expectedById.has(id)) findings.push(`${label}: projectId inattendu ${id}.`);
  for (const [id, project] of expectedById) {
    const other = actualById.get(id);
    if (!other) continue;
    if (project.title !== other.title) findings.push(`${label}: le titre du projet ${id} diffère (registre « ${project.title} », projection « ${other.title} »).`);
    const archivedWithoutDraft = allowArchivedMissingDraft && other.archived && !project.draftId && !other.draftId;
    if (project.draftId !== other.draftId && !archivedWithoutDraft) findings.push(`${label}: le draftId du projet ${id} diffère.`);
    if (other.capcutTitle && other.capcutTitle !== project.title) findings.push(`${label}: le titre CapCut du projet ${id} diffère.`);
    if (!other.draftId && !archivedWithoutDraft) findings.push(`${label}: le projet ${id} n’a pas de liaison CapCut.`);
  }
}

function compareArchiveStates(studioProjects, nativeProjects) {
  if (!studioProjects || !nativeProjects) return;
  const nativeById = new Map(nativeProjects.map((project) => [project.projectId, project]));
  for (const studio of studioProjects) {
    const native = nativeById.get(studio.projectId);
    if (native && Boolean(studio.archived) !== Boolean(native.archived)) {
      findings.push(`SQLite Desktop: l’état actif/archivé du projet ${studio.projectId} diffère de Studio/D1.`);
    }
  }
}

async function readApi(url, label, validate) {
  try {
    const response = await fetch(url, { signal: AbortSignal.timeout(8_000), cache: "no-store" });
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    const body = await response.json();
    const value = validate(body);
    if (!value) throw new Error("réponse incompatible avec le contrat attendu");
    return { status: "available", value };
  } catch (error) {
    const reason = error instanceof Error ? error.message : String(error);
    unavailable.push(`${label}: ${reason}.`);
    return { status: "unavailable", value: null };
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

function readArchiveStatus(project) {
  return Boolean(project.archivedAt || project.archived_at_ms);
}

function studioIdentity(project) {
  const capcutDrafts = Array.isArray(project.capcutDrafts) ? project.capcutDrafts : [];
  const links = new Set([
    ...capcutDrafts.map((link) => String(link.draftId || "").trim()),
    String(project.comparison?.capcutDraftId || "").trim(),
  ].filter(Boolean));
  const archived = readArchiveStatus(project);
  if (!String(project.projectId || "").trim()) findings.push("Studio: un projet n’a pas de projectId.");
  if (!String(project.title || "").trim()) findings.push(`Studio: ${project.projectId || "projet sans identifiant"} n’a pas de titre.`);
  if (capcutDrafts.length !== 1 && !(archived && capcutDrafts.length === 0)) {
    findings.push(`Studio: ${project.projectId} a ${capcutDrafts.length} liaison(s) CapCut au lieu d’une.`);
  }
  if (links.size > 1) findings.push(`Studio: ${project.projectId} référence plusieurs draftId différents.`);
  return {
    projectId: String(project.projectId || ""),
    title: String(project.title || ""),
    draftId: links.size === 1 ? [...links][0] : "",
    capcutTitle: capcutDrafts[0]?.label || "",
    archived,
  };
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
const [sessionResult, capcutHealthResult] = await Promise.all([
  readApi(WEB_SESSION_URL, "Session Tools/D1", (body) => isCompatibleDesktopSession(body) ? body : null),
  readApi(CAPCUT_HEALTH_URL, "Service CapCut local", (body) => (
    body.service === "speech-removal" && body.processReady === true && body.capabilities?.includes("capcut.project-inventory.v1")
  ) ? body : null),
]);
const capcutRoots = defaultCapcutRoots().map(normalizePath).filter(Boolean);
const [studioResult, capcutResult] = await Promise.all([
  sessionResult.value
    ? readApi(STUDIO_URL, "Studio/D1", (body) => Array.isArray(body.projects) ? body.projects.map(studioIdentity) : null)
    : Promise.resolve({ status: "unavailable", value: null }),
  capcutHealthResult.value
    ? readApi(CAPCUT_URL, "Inventaire CapCut", (body) => {
    if (body.inventoryReady !== true || !Array.isArray(body.projects)) return null;
    const outsideRoot = body.projects.find((project) => {
      const projectPath = normalizePath(project.projectPath);
      return !capcutRoots.some((root) => projectPath === root || projectPath.startsWith(`${root}\\`));
    });
    return outsideRoot ? null : body.projects;
  })
    : Promise.resolve({ status: "unavailable", value: null }),
]);
if (!sessionResult.value) unavailable.push("Studio/D1 non interrogé: la session Tools n’a pas confirmé le protocole local attendu.");
if (!capcutHealthResult.value) unavailable.push("Inventaire CapCut non interrogé: son service n’a pas confirmé son identité et ses capacités.");
if (capcutHealthResult.value && capcutResult.status === "unavailable") unavailable.push("Inventaire CapCut non vérifié: sa réponse ne correspond pas aux racines de brouillons gérées.");
const studioProjects = studioResult.value;
const capcutProjects = capcutResult.value;
const studioHasDuplicateIds = reportDuplicateKeys("Studio/D1", studioProjects, ["projectId", "draftId"]);
const capcutHasDuplicateIds = reportDuplicateKeys("CapCut", capcutProjects, ["draftId"]);
const studioIdentityReady = Boolean(studioProjects)
  && studioProjects.every((project) => project.projectId && project.title)
  && !studioHasDuplicateIds;
const nativeIdentityReady = Boolean(nativeProjects)
  && nativeProjects.every((project) => project.projectId && project.title)
  && !nativeProjectsHaveDuplicateIds;
const studioById = new Map((studioProjects || []).map((project) => [project.projectId, project]));
let archivedMissingDraftsDocumented = true;
if (sourceIdentityFieldsReady) {
  for (const project of source.filter((item) => !item.draftId)) {
    const studio = studioById.get(project.projectId);
    if (!studioProjects) {
      archivedMissingDraftsDocumented = false;
      continue;
    }
    if (!studio) {
      findings.push(`CapCut: ${project.folderId} n’a pas de draftId; le projet Studio ${project.projectId} n’a pas pu confirmer l’exception archivée.`);
      archivedMissingDraftsDocumented = false;
      continue;
    }
    if (!studio.archived || studio.draftId || studio.title !== project.title) {
      findings.push(`CapCut: ${project.folderId} n’a pas de draftId, mais Studio ne confirme pas un projet archivé sans liaison CapCut pour le même titre.`);
      archivedMissingDraftsDocumented = false;
      continue;
    }
    const indexStatus = indexProjectRows?.statusByFolderId.get(project.folderId) || "";
    if (!indexProjectRows) {
      archivedMissingDraftsDocumented = false;
      continue;
    }
    if (!documentsArchivedMissingCapcutDraft(project.linkStatus) || !documentsArchivedMissingCapcutDraft(indexStatus)) {
      findings.push(`CapCut: l’absence du brouillon pour ${project.folderId} doit être documentée dans Info.md et Index.md comme projet Studio archivé avec remplacement en attente.`);
      archivedMissingDraftsDocumented = false;
    }
  }
}
const sourceIdentitiesReady = sourceIdentityFieldsReady && archivedMissingDraftsDocumented;
if (sourceIdentityFieldsReady && studioIdentityReady) compareProjects("Studio/D1", source, studioProjects);
if (sourceIdentityFieldsReady && nativeIdentityReady) compareProjects("SQLite Desktop", source, nativeProjects, { allowArchivedMissingDraft: true });
if (studioIdentityReady && nativeIdentityReady) {
  compareArchiveStates(studioProjects, nativeProjects);
}

if (sourceIdentitiesReady && capcutProjects && !capcutHasDuplicateIds && studioIdentityReady) {
  const capcutById = new Map(capcutProjects.map((project) => [String(project.draftId), project]));
  const studioById = new Map((studioProjects || []).map((project) => [project.projectId, project]));
  for (const project of source) {
    const studio = studioById.get(project.projectId);
    const capcut = capcutById.get(project.draftId);
    if (!capcut && !studio?.archived) findings.push(`CapCut: le draft ${project.draftId} de ${project.folderId} est absent de l’inventaire local.`);
    if (capcut && capcut.name !== project.title) findings.push(`CapCut: le draft ${project.draftId} expose « ${capcut.name} », alors que ${project.folderId} indique « ${project.title} ».`);
  }
  if (nativeProjects) {
    const nativeById = new Map(nativeProjects.map((project) => [project.projectId, project]));
    for (const project of source) {
      const native = nativeById.get(project.projectId);
      if (!native) continue;
      const studio = studioById.get(project.projectId);
      const liveDraft = project.draftId ? capcutById.get(project.draftId) : null;
      let expectedLinkStatus = "blocked";
      if (liveDraft) expectedLinkStatus = liveDraft.name === project.title ? "verified" : "blocked";
      else if (studio?.archived && project.draftId) {
        const documented = documentsArchivedMissingCapcutDraft(project.linkStatus)
          && documentsArchivedMissingCapcutDraft(indexProjectRows?.statusByFolderId.get(project.folderId));
        expectedLinkStatus = documented ? "archived_unavailable" : "blocked";
      } else if (project.draftId) expectedLinkStatus = "missing";
      if (native.linkStatus !== expectedLinkStatus) {
        findings.push(`SQLite Desktop: le statut de liaison du projet ${project.projectId} diffère de l’inventaire CapCut observé.`);
      }
      if (expectedLinkStatus !== "verified" && !native.linkIssue) {
        findings.push(`SQLite Desktop: le projet ${project.projectId} est bloqué sans motif de liaison.`);
      }
    }
  }
}

const count = (projects, hasArchiveState = false) => projects ? {
  total: projects.length,
  active: hasArchiveState ? projects.filter((project) => !project.archived).length : null,
  archived: hasArchiveState ? projects.filter((project) => project.archived).length : null,
} : { total: null, active: null, archived: null };
const report = {
  schemaVersion: 2,
  checkedAt: new Date().toISOString(),
  canonicalRegistry: {
    path: SOURCE_PROJECTS,
    status: sourceInventory ? "available" : "unavailable",
    total: sourceInventory ? source.length : null,
    active: null,
    archived: null,
    identitiesReady: sourceInventory ? sourceIdentitiesReady : null,
  },
  index: { folderCount: indexProjectRows?.folderIds.length ?? null },
  desktopDossiers: { path: desktopCanonicalRoot, ...count(desktopDossiers) },
  desktopSqlite: { path: desktopRoot ? path.join(desktopRoot, "track-content.db") : null, ...count(nativeProjects, true) },
  studioD1: { status: studioResult.status, ...count(studioProjects, true) },
  capcut: {
    status: capcutResult.status,
    serviceVersion: capcutHealthResult.value?.capabilities?.includes("capcut.project-inventory.v1") ? "capcut.project-inventory.v1" : null,
    allDrafts: capcutProjects?.length ?? null,
    linkedRegisteredDrafts: sourceIdentitiesReady && capcutProjects && !capcutHasDuplicateIds
      ? source.filter((project) => capcutProjects.some((draft) => String(draft.draftId) === project.draftId)).length
      : null,
  },
  syncSnapshot: {
    schemaVersion: 1,
    canonicalProjects: sourceInventory,
    studioProjects,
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
    summarize("Studio/D1", report.studioD1),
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
