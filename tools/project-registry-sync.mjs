#!/usr/bin/env node
import { createHash } from "node:crypto";
import { lstat, mkdir, mkdtemp, readFile, realpath, rm, writeFile } from "node:fs/promises";
import { existsSync } from "node:fs";
import path from "node:path";
import { desktopDataRoot } from "./desktop-data-root.mjs";
import { ensureProjectServices } from "./project-services.mjs";
import { fileURLToPath } from "node:url";
import { runLocalCommand } from "./local-process.mjs";
import { initializeWorktreeRuntime } from "./worktree-runtime.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const WORKTREE_RUNTIME = initializeWorktreeRuntime({ cwd: ROOT });
const PROJECT_ROOT = WORKTREE_RUNTIME.projectRoot;
const RESOURCES = { profile: "write", memoryMiB: 512, cpuThreads: 1, locks: ["project-registry-write"] };

function requireArrays(snapshot) {
  if (snapshot?.schemaVersion !== 1
    || !Array.isArray(snapshot.canonicalProjects)
    || !Array.isArray(snapshot.studioProjects)
    || !Array.isArray(snapshot.capcutProjects)
    || !snapshot.canonicalProjects.length) {
    throw new Error("Une source de synchronisation est indisponible ou son snapshot n’est pas compatible.");
  }
  return snapshot;
}

function uniqueBy(items, field, label, { allowEmpty = false } = {}) {
  const result = new Map();
  for (const item of items) {
    const value = String(item?.[field] || "").trim();
    if (!value && allowEmpty) continue;
    if (!value || result.has(value)) throw new Error(`${label} contient un ${field} absent ou dupliqué (${value || "vide"}).`);
    result.set(value, item);
  }
  return result;
}

function normalizeNote(value) {
  return String(value || "").normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLocaleLowerCase("fr-FR");
}

function isTrustedInputsRoot(dataRoot, realInputsRoot) {
  if (path.resolve(realInputsRoot) === path.resolve(dataRoot, "agent-inputs")) return true;
  const localAppData = process.env.LOCALAPPDATA?.trim();
  if (!localAppData) return false;
  const packagesRoot = path.join(path.resolve(localAppData), "Packages");
  const relative = path.relative(packagesRoot, realInputsRoot);
  if (!relative || relative.startsWith("..") || path.isAbsolute(relative)) return false;
  const parts = relative.split(path.sep);
  return parts.length === 6
    && /^OpenAI\.Codex_[a-z0-9]+$/i.test(parts[0])
    && parts.slice(1).join(path.sep).toLocaleLowerCase("en-US")
      === path.join("LocalCache", "Local", "TrackContent", "Desktop", "agent-inputs").toLocaleLowerCase("en-US");
}

async function archivedDraftAbsenceDocumented(folderId) {
  const [info, index] = await Promise.all([
    readFile(path.join(PROJECT_ROOT, folderId, "Info.md"), "utf8"),
    readFile(path.join(PROJECT_ROOT, "Index.md"), "utf8"),
  ]);
  const row = index.split(/\r?\n/).find((line) => line.startsWith(`| [${folderId}]`)) || "";
  const docs = normalizeNote(`${info}\n${row}`);
  return docs.includes("studio archive")
    && /brouillon capcut(?: est)? (?:absent|manquant|disparu|introuvable)|aucun brouillon capcut/.test(docs)
    && /remplacement(?: explicite)? en attente/.test(docs);
}

function makeProjection(snapshot, canonicalRoot) {
  const canonical = [...snapshot.canonicalProjects].sort((a, b) => a.folderId.localeCompare(b.folderId, "en", { numeric: true }));
  const studio = [...snapshot.studioProjects].sort((a, b) => a.projectId.localeCompare(b.projectId));
  const capcut = [...snapshot.capcutProjects].sort((a, b) => a.draftId.localeCompare(b.draftId));
  const sourceByProject = uniqueBy(canonical, "projectId", "project/");
  const studioByProject = uniqueBy(studio, "projectId", "Studio/D1");
  const capcutByDraft = uniqueBy(capcut, "draftId", "CapCut");
  uniqueBy(canonical, "folderId", "project/");
  uniqueBy(canonical, "draftId", "project/", { allowEmpty: true });
  uniqueBy(studio, "draftId", "Studio/D1", { allowEmpty: true });

  if (sourceByProject.size !== studioByProject.size) throw new Error("Le nombre de projets dans project/ et Studio/D1 diffère; synchronisation suspendue.");
  for (const [projectId, source] of sourceByProject) {
    const remote = studioByProject.get(projectId);
    if (!remote) throw new Error(`Studio/D1 ne contient pas le projectId canonique ${projectId}.`);
    if (source.title !== remote.title || String(source.draftId || "") !== String(remote.draftId || "")) {
      throw new Error(`L’identité ${projectId} diffère entre project/ et Studio/D1 (titre, draftId ou archive).`);
    }
    if (!source.title || (!source.draftId && !remote.archived)) throw new Error(`L’identité ${projectId} n’est pas assez complète pour être projetée.`);
  }

  return Promise.all(canonical.map(async (source) => {
    const remote = studioByProject.get(source.projectId);
    const draftId = source.draftId || null;
    const liveDraft = draftId ? capcutByDraft.get(draftId) : null;
    let linkStatus;
    let linkIssue = null;
    if (!draftId) {
      if (!remote.archived || !await archivedDraftAbsenceDocumented(source.folderId)) {
        linkStatus = "blocked";
        linkIssue = "Brouillon CapCut absent; l’exception d’archive n’est pas documentée à la fois dans Info.md et Index.md.";
      } else {
        linkStatus = "archived_unavailable";
        linkIssue = "Projet Studio archivé sans brouillon CapCut; remplacement documenté en attente.";
      }
    } else if (liveDraft && liveDraft.name === source.title) {
      linkStatus = "verified";
    } else if (liveDraft) {
      linkStatus = "blocked";
      linkIssue = `Le titre CapCut observé « ${liveDraft.name} » ne correspond pas exactement au titre canonique « ${source.title} ».`;
    } else if (remote.archived) {
      const documented = await archivedDraftAbsenceDocumented(source.folderId);
      linkStatus = documented ? "archived_unavailable" : "blocked";
      linkIssue = documented
        ? "Projet Studio archivé; le brouillon lié est absent de l’inventaire CapCut et son remplacement documenté est en attente."
        : "Projet Studio archivé; le brouillon lié est absent de l’inventaire CapCut, mais Info.md et Index.md ne documentent pas encore cette absence. Liaison bloquée.";
    } else {
      linkStatus = "missing";
      linkIssue = "Le draftId Studio est absent de l’inventaire CapCut local.";
    }
    if (remote.archived && !draftId && linkStatus === "blocked") {
      linkIssue = `${linkIssue} Aucun identifiant de liaison ne sera créé automatiquement.`;
    }
    return {
      folder_id: source.folderId,
      project_id: source.projectId,
      title: source.title,
      draft_id: draftId,
      archived: Boolean(remote.archived),
      link_status: linkStatus,
      observed_capcut_title: liveDraft?.name || null,
      link_issue: linkIssue,
    };
  }));
}

async function readAuditSnapshot() {
  const result = await runLocalCommand(process.execPath, ["tools/project-registry-audit.mjs", "--json"], {
    cwd: ROOT,
    timeoutMs: 90_000,
    maxStdoutBytes: 500_000,
    maxStderrBytes: 50_000,
    resources: RESOURCES,
  });
  if (result.code !== 0 && result.code !== 1) throw new Error(`L’audit du registre a échoué : ${result.stderr || result.stdout || `code ${result.code}`}`);
  let report;
  try {
    report = JSON.parse(result.stdout);
  } catch (error) {
    throw new Error(`La sortie JSON de l’audit du registre est illisible : ${error instanceof Error ? error.message : String(error)}.`);
  }
  if (report.canonicalRegistry?.status !== "available" || !report.canonicalRegistry.identitiesReady
    || report.studioD1?.status !== "available" || report.capcut?.status !== "available") {
    throw new Error(`une source requise est indisponible ou incomplète. ${(report.unavailable || []).join(" ")}`);
  }
  const snapshot = requireArrays(report.syncSnapshot);
  const sourceByFolder = new Map(snapshot.canonicalProjects.map((project) => [project.folderId, project]));
  const sourceByProject = new Map(snapshot.canonicalProjects.map((project) => [project.projectId, project]));
  const cachedByProject = new Map((snapshot.desktopProjects || []).map((project) => [project.projectId, project]));
  for (const finding of report.findings || []) {
    const capcutTitleMismatch = finding.match(/^CapCut: le draft (\S+) expose « (.*) », alors que (\d{8,}) indique « (.*) »\.$/);
    if (capcutTitleMismatch) {
      const [, draftId, observed, folderId, expectedTitle] = capcutTitleMismatch;
      const source = sourceByFolder.get(folderId);
      if (source && source.draftId === draftId && source.title === expectedTitle && observed !== expectedTitle) continue;
    }
    const missingCapcutDraft = finding.match(/^CapCut: le draft (\S+) de (\d{8,}) est absent de l’inventaire local\.$/);
    if (missingCapcutDraft) {
      const [, draftId, folderId] = missingCapcutDraft;
      if (sourceByFolder.get(folderId)?.draftId === draftId) continue;
    }
    const missingDesktopIdentity = finding.match(/^SQLite Desktop: projectId (.+) est absent\.$/);
    if (missingDesktopIdentity && sourceByProject.has(missingDesktopIdentity[1])) continue;
    const observedBlockedTitle = finding.match(/^SQLite Desktop: le titre CapCut du projet (.+) diffère\.$/);
    if (observedBlockedTitle) {
      const cached = cachedByProject.get(observedBlockedTitle[1]);
      if (cached && cached.linkStatus !== "verified" && cached.linkIssue) continue;
    }
    const staleLinkStatus = finding.match(/^SQLite Desktop: le statut de liaison du projet (.+) diffère de l’inventaire CapCut observé\.$/);
    if (staleLinkStatus && sourceByProject.has(staleLinkStatus[1]) && cachedByProject.has(staleLinkStatus[1])) continue;
    throw new Error(`Synchronisation suspendue par un écart non réparable comme projection : ${finding}`);
  }
  const canonicalRoot = await realpath(PROJECT_ROOT);
  if (path.resolve(report.canonicalRegistry.path) !== path.resolve(PROJECT_ROOT)) {
    throw new Error("Le rapport d’audit ne désigne pas la racine project/ de ce dépôt.");
  }
  return { report, snapshot, canonicalRoot };
}

function fingerprintMaterial({ canonicalRoot, snapshot, projection }) {
  return JSON.stringify({
    schema_version: 1,
    canonical_project_root: canonicalRoot,
    canonical_projects: [...snapshot.canonicalProjects].sort((a, b) => a.folderId.localeCompare(b.folderId, "en", { numeric: true })),
    studio_projects: [...snapshot.studioProjects].sort((a, b) => a.projectId.localeCompare(b.projectId)),
    capcut_projects: [...snapshot.capcutProjects].sort((a, b) => a.draftId.localeCompare(b.draftId)),
    projection,
  });
}

async function applyProjection(request) {
  const executable = process.env.TRACK_CONTENT_DESKTOP_EXECUTABLE?.trim();
  if (!executable || !existsSync(executable)) throw new Error("L’exécutable Desktop courant n’est pas transmis au synchroniseur; lancez projects sync depuis le bureau ou son CLI intégré.");
  const dataRoot = desktopDataRoot();
  if (!dataRoot || dataRoot === path.join("", "TrackContent", "Desktop")) throw new Error("Le répertoire local Desktop n’est pas défini.");
  const resolvedDataRoot = path.resolve(dataRoot);
  const inputsRoot = path.resolve(resolvedDataRoot, "agent-inputs");
  if (path.relative(resolvedDataRoot, inputsRoot) !== "agent-inputs") {
    throw new Error("Le dossier d’entrées temporaire ne correspond pas au sous-dossier Desktop fixe.");
  }
  await mkdir(inputsRoot, { recursive: true });
  const inputRootInfo = await lstat(inputsRoot);
  if (!inputRootInfo.isDirectory() || inputRootInfo.isSymbolicLink()) {
    throw new Error("Le sous-dossier agent-inputs de Desktop est absent, n’est pas un dossier ou est un lien symbolique.");
  }
  const realInputsRoot = await realpath(inputsRoot);
  if (!isTrustedInputsRoot(resolvedDataRoot, realInputsRoot)) {
    throw new Error(`Le sous-dossier agent-inputs Desktop résout vers un emplacement non autorisé : ${realInputsRoot}.`);
  }
  const tempDir = await mkdtemp(path.join(inputsRoot, "project-registry-sync-"));
  const requestPath = path.join(tempDir, "projection.json");
  let primaryError = null;
  let commandCompleted = false;
  let receiptReturned = false;
  try {
    const realTempDir = await realpath(tempDir);
    const relativeTemp = path.relative(realInputsRoot, realTempDir);
    if (relativeTemp.startsWith("..") || path.isAbsolute(relativeTemp)) {
      throw new Error(`Le reçu temporaire est sorti du sous-dossier agent-inputs Desktop (racine réelle : ${realInputsRoot}; temporaire : ${realTempDir}).`);
    }
    await writeFile(requestPath, JSON.stringify(request), { encoding: "utf8", flag: "wx" });
    const result = await runLocalCommand(executable, ["--compact", "projects", "sync-apply", requestPath], {
      cwd: ROOT,
      timeoutMs: 90_000,
      maxStdoutBytes: 50_000,
      maxStderrBytes: 20_000,
      resources: RESOURCES,
    });
    if (result.code !== 0) throw new Error(`Le bureau a refusé la projection : ${result.stderr || result.stdout || `code ${result.code}`}`);
    commandCompleted = true;
    try {
      const receipt = JSON.parse(result.stdout);
      receiptReturned = true;
      return receipt;
    } catch (error) {
      throw new Error(`Projection Desktop appliquée (commande terminée avec le code 0), mais reçu Desktop illisible : ${error instanceof Error ? error.message : String(error)}.`);
    }
  } catch (error) {
    primaryError = error instanceof Error ? error : new Error(String(error));
    throw primaryError;
  } finally {
    try {
      await rm(tempDir, { recursive: true, force: true });
    } catch (cleanupError) {
      const detail = cleanupError instanceof Error ? cleanupError.message : String(cleanupError);
      if (primaryError) {
        primaryError.message += ` Le nettoyage du dossier temporaire a aussi échoué : ${detail}`;
      } else if (receiptReturned || commandCompleted) {
        throw new Error(`Projection Desktop appliquée, mais nettoyage du dossier temporaire impossible : ${detail}`);
      } else {
        throw new Error(`Nettoyage du dossier temporaire impossible : ${detail}`);
      }
    }
  }
}

async function main() {
  await ensureProjectServices();
  const first = await readAuditSnapshot();
  const projection = await makeProjection(first.snapshot, first.canonicalRoot);
  const firstMaterial = fingerprintMaterial({ ...first, projection });
  const second = await readAuditSnapshot();
  const secondProjection = await makeProjection(second.snapshot, second.canonicalRoot);
  const material = fingerprintMaterial({ ...second, projection: secondProjection });
  if (firstMaterial !== material) throw new Error("Une source du registre a changé pendant le précontrôle; relance automatique au prochain cycle.");
  const sourceFingerprint = createHash("sha256").update(material).digest("hex");
  const receipt = await applyProjection({
    schema_version: 1,
    canonical_project_root: second.canonicalRoot,
    source_fingerprint: sourceFingerprint,
    fingerprint_material: material,
    projects: secondProjection,
  });
  if (receipt?.source_fingerprint !== sourceFingerprint || receipt?.project_count !== secondProjection.length) {
    throw new Error("Le reçu Desktop ne confirme pas l’empreinte et le nombre de projets précontrôlés.");
  }
  let after;
  try {
    after = await readAuditSnapshot();
    const actual = after.snapshot.desktopProjects;
    if (!Array.isArray(actual) || actual.length !== secondProjection.length) {
      throw new Error("le registre Desktop ne contient pas tous les projets.");
    }
    const actualByProject = uniqueBy(actual, "projectId", "SQLite Desktop");
    for (const expected of secondProjection) {
      const found = actualByProject.get(expected.project_id);
      if (!found || found.folderId !== expected.folder_id || found.title !== expected.title
        || String(found.draftId || "") !== String(expected.draft_id || "")
        || Boolean(found.archived) !== expected.archived
        || found.linkStatus !== expected.link_status
        || (found.capcutTitle || null) !== expected.observed_capcut_title
        || (found.linkIssue || null) !== expected.link_issue) {
        throw new Error(`le projet ${expected.folder_id} ne correspond pas au reçu.`);
      }
    }
  } catch (error) {
    const detail = error instanceof Error ? error.message : String(error);
    throw new Error(`Projection Desktop appliquée avec reçu validé (${sourceFingerprint}, ${receipt.project_count} projets), mais audit post-écriture indisponible ou divergent : ${detail}. La projection n’a pas été annulée; le prochain passage peut rejouer la même empreinte.`);
  }
  console.log(JSON.stringify({
    ...receipt,
    audit_status_after: after.report.status,
    audit_findings_after: after.report.findings,
    links: secondProjection.filter((project) => project.link_status !== "verified").map((project) => ({
      folder_id: project.folder_id,
      project_id: project.project_id,
      status: project.link_status,
      issue: project.link_issue,
    })),
  }));
}

main().catch((error) => {
  console.error(error instanceof Error ? error.message : String(error));
  process.exitCode = 1;
});
