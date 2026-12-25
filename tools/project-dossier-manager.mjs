#!/usr/bin/env node

import { randomUUID } from "node:crypto";
import { mkdir, readFile, readdir, rename, rm, stat, writeFile } from "node:fs/promises";
import { existsSync } from "node:fs";
import path from "node:path";
import { makeBlankProductionProject, PRODUCTION_CONTENT_TYPES } from "../app/domain/content-production.ts";
import { createProductionIntent } from "../app/domain/production-intent.ts";
import { withResourceLease } from "./resource-scheduler.mjs";
import { readProjectRegistryAudit } from "./project-registry-audit-service.mjs";
import { ensureProjectServices } from "./project-services.mjs";
import { issueCoordinatorProof } from "./project-coordinator-proof.mjs";
import { runLocalCommand } from "./local-process.mjs";
import { desktopDataRoot, desktopNodeExecutable } from "./desktop-data-root.mjs";
import { localServiceOrigin } from "./local-service-urls.mjs";
import { initializeWorktreeRuntime } from "./worktree-runtime.mjs";

const WORKTREE_RUNTIME = initializeWorktreeRuntime();

const ROOT = WORKTREE_RUNTIME.primaryRoot;
const DOSSIERS = WORKTREE_RUNTIME.projectRoot;
const OPERATIONS = path.join(WORKTREE_RUNTIME.primaryRoot, "work", "project-dossier-operations");
const DEFAULT_APP_URL = process.env.TRACK_APP_URL || "http://localhost:3100";
const CAPCUT_URL = localServiceOrigin("speech");
const PROJECT_REGISTRY_WRITE_RESOURCES = {
  profile: "write",
  memoryMiB: 512,
  cpuThreads: 1,
  locks: ["capcut-write", "project-registry-write", "project-dossier-index"],
};
const PROJECT_INDEX_WRITE_RESOURCES = {
  profile: "write",
  memoryMiB: 512,
  cpuThreads: 1,
  locks: ["project-registry-write", "project-dossier-index"],
};
const UNCLASSIFIED_TYPE_LABEL = "Non classés";
const MISSING_TYPE_VALUES = new Set(["", "à renseigner", "à préciser", "à classer", "à définir"]);
// Seuls ces dossiers non numériques sont tolérés à la racine de project/ sans compter comme dossiers-projets.
const ALLOWED_NON_PROJECT_DIRECTORIES = new Set(["espace-editorial"]);
const TEXT_OPTIONS = new Map([
  ["--category", "category"],
  ["--subject", "subject"],
  ["--niche", "niche"],
  ["--editorial-line", "editorialLine"],
  ["--content-type", "contentType"],
  ["--format", "format"],
  ["--style", "style"],
  ["--audience", "audience"],
  ["--promise", "promise"],
  ["--channel", "channel"],
  ["--generator", "generator"],
  ["--reference-url", "referenceUrl"],
  ["--intent-json", "intentJson"],
  ["--draft-id", "selectedDraftId"],
]);

function fail(message) {
  throw new Error(message);
}

function localBaseUrl(value, label) {
  const url = new URL(value);
  if (!new Set(["localhost", "127.0.0.1", "[::1]", "::1"]).has(url.hostname.toLowerCase())) {
    fail(`${label} doit rester local (localhost, 127.0.0.1 ou ::1).`);
  }
  return url.origin;
}

const APP_URL = localBaseUrl(DEFAULT_APP_URL, "TRACK_APP_URL");

function parseArgs(argv) {
  const [command = "help", ...rest] = argv[0] === "--" ? argv.slice(1) : argv;
  const options = { command, title: "", dryRun: false, desktopNative: false, metadata: {} };
  for (let index = 0; index < rest.length; index += 1) {
    const token = rest[index];
    if (token === "--dry-run") options.dryRun = true;
    else if (token === "--desktop-native") options.desktopNative = true;
    else if (token === "--title" || TEXT_OPTIONS.has(token)) {
      const value = rest[++index];
      if (!value || value.startsWith("--")) fail(`Une valeur est requise après ${token}.`);
      if (token === "--title") options.title = value;
      else options.metadata[TEXT_OPTIONS.get(token)] = value;
    }
    else if (token === "--help" || token === "-h") options.command = "help";
    else fail(`Option inconnue : ${token}`);
  }
  return options;
}

function usage() {
  console.log(`Orchestrateur de projets Track Content — destiné à l’agent LLM du dépôt

Avant toute exécution, lire project/AGENTS.md, project/Index.md et la mémoire pertinente.

Usage:
  pnpm run project:dossiers -- audit
  pnpm run project:dossiers -- index
  pnpm run project:dossiers -- preview --title "Titre exact"
  pnpm run project:dossiers -- create --title "Titre exact" [--category "..."] [--subject "..."] [--format "..."]

audit     Contrôle la parité project/ ↔ Studio ↔ CapCut, sans écriture.
index     Régénère les vues d’Index.md à partir des Info.md et de l’inventaire local.
preview   Vérifie les préconditions et affiche le prochain identifiant.
create    Crée/reprend la paire locale CapCut + Studio, puis son dossier générique.

index est l’étape attendue après tout changement de « Type de contenu » (par
project-content-type-reconcile.mjs) : audit refuse une vue obsolète, index la recalcule.

Informations facultatives : --category, --subject, --niche, --editorial-line,
--content-type, --format, --style, --audience, --promise, --channel, --generator.
L’agent peut les fournir lorsqu’elles sont connues, puis compléter le dossier après création.

L’exécution utilise uniquement les services locaux existants et ne lance pas CapCut.`);
}

function padId(value) {
  return String(value).padStart(8, "0");
}

// Un type est « confirmé » seulement s'il est renseigné et hors valeurs d'attente.
function confirmedType(value) {
  const text = String(value || "").trim();
  return MISSING_TYPE_VALUES.has(text.toLowerCase()) ? "" : text;
}

// Le type canonique est une vue calculée à partir du champ « Type de contenu »;
// les dossiers ne sont jamais déplacés physiquement selon leur type.
function typeDirectoryRows(folders) {
  const canonical = new Set(PRODUCTION_CONTENT_TYPES.map((type) => type.toLowerCase()));
  const groups = new Map();
  for (const folder of folders) {
    const type = confirmedType(folder.contentType);
    const label = type || UNCLASSIFIED_TYPE_LABEL;
    if (!groups.has(label)) groups.set(label, { type, folders: [] });
    groups.get(label).folders.push(folder.folderId);
  }
  const ordered = [...groups.entries()].sort((left, right) => {
    const leftRank = left[1].type && canonical.has(left[1].type.toLowerCase()) ? 0 : left[0] === UNCLASSIFIED_TYPE_LABEL ? 2 : 1;
    const rightRank = right[1].type && canonical.has(right[1].type.toLowerCase()) ? 0 : right[0] === UNCLASSIFIED_TYPE_LABEL ? 2 : 1;
    if (leftRank !== rightRank) return leftRank - rightRank;
    return left[0].localeCompare(right[0], "fr");
  });
  return ordered.map(([label, group]) => `| ${escapeCell(label)} | ${group.type ? "" : "type à confirmer"} | ${group.folders.map((id) => `[${id}](./${id}/Info.md)`).join(", ")} |`);
}

function escapeCell(value) {
  return String(value || "").replaceAll("|", "\\|").replaceAll("\n", " ").trim();
}

// Une vue d’Index.md obsolète se repare seule : elle doit rester « recoverable »
// pour que create continue d’initialiser un dossier malgré un type fraîchement changé.
const VIEW_STALE_PREFIX = "Index.md : les vues générées ";

function isViewStaleError(error) {
  return String(error).startsWith(VIEW_STALE_PREFIX);
}

// Le contrôle d’état porte une date qui change toute seule chaque jour ;
// la comparaison de la vue doit l’exclure pour ne pas crier faux au lever du jour.
function stripRegistreDate(text) {
  return text.replace(/^## État du registre — .*$/m, "## État du registre — (date)");
}

function sectionTableIds(markdown, heading) {
  const start = markdown.indexOf(heading);
  if (start < 0) return [];
  const end = markdown.indexOf("\n## ", start + heading.length);
  const section = markdown.slice(start, end < 0 ? undefined : end);
  return [...section.matchAll(/^\|\s*(?:\[(\d{8,})\]\([^)]*\)|(\d{8,}))\s*\|/gm)].map((match) => match[1] || match[2]);
}

async function readIndex() {
  const indexPath = path.join(DOSSIERS, "Index.md");
  const text = await readFile(indexPath, "utf8").catch(() => fail("project/Index.md est absent ou illisible."));
  const counter = text.match(/Dernier identifiant attribué\s*:\s*`(\d+)`/i);
  return { path: indexPath, text, lastAssigned: counter ? BigInt(counter[1]) : 0n };
}

async function scanFolders() {
  const entries = await readdir(DOSSIERS, { withFileTypes: true });
  const unexpectedDirectories = entries.filter((entry) => entry.isDirectory() && !/^\d{8,}$/.test(entry.name) && !ALLOWED_NON_PROJECT_DIRECTORIES.has(entry.name)).map((entry) => entry.name);
  const folders = [];
  for (const entry of entries.filter((candidate) => candidate.isDirectory() && /^\d{8,}$/.test(candidate.name))) {
    const folderId = entry.name;
    const infoPath = path.join(DOSSIERS, folderId, "Info.md");
    const info = await readFile(infoPath, "utf8").catch(() => "");
    const value = (label) => {
      const line = info.split(/\r?\n/).find((candidate) => candidate.startsWith(`- ${label} : `));
      return line ? line.slice(line.indexOf(" : ") + 3).trim().replace(/^`|`$/g, "") : "";
    };
    folders.push({
      folderId,
      title: value("Titre exact du projet"),
      projectId: value("Identifiant Studio (`projectId`)"),
      draftId: value("Identifiant CapCut (`draftId`)"),
      contentType: value("Type de contenu"),
      status: info.match(/^- État de la liaison\s*:\s*(.+)$/m)?.[1]?.trim() || "À vérifier",
      info,
    });
  }
  folders.sort((left, right) => BigInt(left.folderId) < BigInt(right.folderId) ? -1 : 1);
  return { folders, unexpectedDirectories };
}

async function jsonRequest(baseUrl, pathname, options = {}) {
  let response;
  try {
    response = await fetch(`${baseUrl}${pathname}`, {
      ...options,
      headers: { ...(options.body ? { "Content-Type": "application/json" } : {}), ...options.headers },
      signal: AbortSignal.timeout(20_000),
      cache: "no-store",
    });
  } catch (error) {
    const service = baseUrl === APP_URL ? "Track Content" : baseUrl === CAPCUT_URL ? "le service CapCut local" : "le service local";
    const detail = error?.cause?.code || error?.message || "erreur réseau inconnue";
    fail(`Impossible de joindre ${service} à ${baseUrl}${pathname}. Démarre la pile locale avec « pnpm run dev », puis relance la commande. Détail : ${detail}`);
  }
  const body = await response.json().catch(() => ({}));
  if (!response.ok) fail(`${options.method || "GET"} ${pathname} a échoué (${response.status}) : ${body.error || response.statusText}`);
  return body;
}

async function loadInventory() {
  const [studio, capcut] = await Promise.all([
    jsonRequest(APP_URL, "/api/content-production/projects?includeArchived=true"),
    jsonRequest(CAPCUT_URL, "/api/capcut/control/projects"),
  ]);
  if (!Array.isArray(studio.projects) || !Array.isArray(capcut.projects) || capcut.inventoryReady !== true) {
    fail("L’inventaire Studio ou CapCut local n’est pas prêt; aucune écriture n’a été lancée.");
  }
  return { studioProjects: studio.projects, capcutProjects: capcut.projects, checkedAt: new Date().toISOString() };
}

function projectLinks(project) {
  const ids = new Set([
    ...(Array.isArray(project.capcutDrafts) ? project.capcutDrafts.map((link) => String(link.draftId || "").trim()) : []),
    String(project.comparison?.capcutDraftId || "").trim(),
  ].filter(Boolean));
  return [...ids];
}

function identifyNextId(index, folderIds) {
  const highestFolder = folderIds.reduce((highest, id) => BigInt(id) > highest ? BigInt(id) : highest, 0n);
  return padId((index.lastAssigned > highestFolder ? index.lastAssigned : highestFolder) + 1n);
}

function auditInventory(index, folders, studioProjects, capcutProjects, { permitOneUnregistered = false } = {}) {
  const errors = [];
  if (folders.unexpectedDirectories.length) errors.push(`Dossiers inattendus à la racine : ${folders.unexpectedDirectories.join(", ")}`);
  const folderIds = folders.folders.map((folder) => folder.folderId);
  const listedIds = sectionTableIds(index.text, "## Dossiers locaux");
  if (new Set(listedIds).size !== listedIds.length) errors.push("Index.md contient des dossiers en double.");
  for (const folderId of folderIds) if (!listedIds.includes(folderId)) errors.push(`${folderId} manque dans la table des dossiers de Index.md.`);
  for (const listedId of listedIds) if (!folderIds.includes(listedId)) errors.push(`${listedId} est listé dans Index.md mais son dossier est absent.`);

  const studioById = new Map(studioProjects.map((project) => [project.projectId, project]));
  const capcutById = new Map(capcutProjects.map((project) => [project.draftId, project]));
  const seenStudio = new Set();
  const seenDraft = new Set();
  for (const folder of folders.folders) {
    if (!folder.projectId || !folder.title || !folder.draftId) {
      errors.push(`${folder.folderId}/Info.md n’a pas encore les trois identifiants/titre de liaison.`);
      continue;
    }
    if (seenStudio.has(folder.projectId)) errors.push(`${folder.projectId} apparaît dans plusieurs dossiers.`);
    if (seenDraft.has(folder.draftId)) errors.push(`${folder.draftId} apparaît dans plusieurs dossiers.`);
    seenStudio.add(folder.projectId);
    seenDraft.add(folder.draftId);
    const project = studioById.get(folder.projectId);
    if (!project) {
      errors.push(`${folder.folderId} référence un projet Studio absent (${folder.projectId}).`);
      continue;
    }
    if (project.title !== folder.title) errors.push(`${folder.folderId}: le titre exact diffère entre Info.md et Studio.`);
    // Le type de contenu reste une vue: la seule autorité est le projet Studio.
    // Info.md doit la refléter dès qu'un des deux côtés est confirmé.
    const folderType = confirmedType(folder.contentType);
    const studioType = confirmedType(project.contentType);
    if (folderType && studioType && folderType !== studioType) {
      errors.push(`${folder.folderId}: le type de contenu diffère entre Info.md (${folderType}) et Studio (${studioType}).`);
    }
    const links = projectLinks(project);
    if (links.length !== 1 || links[0] !== folder.draftId) errors.push(`${folder.folderId}: le draftId Info.md ne correspond pas à l’unique liaison Studio.`);
    const link = project.capcutDrafts?.[0];
    if (!link || link.label !== project.title) errors.push(`${folder.folderId}: le titre Studio/CapCut n’est pas strictement identique.`);
    const capcut = capcutById.get(folder.draftId);
    if (!capcut && !project.archivedAt) errors.push(`${folder.folderId}: le brouillon CapCut n’est pas dans l’inventaire local.`);
    if (capcut && capcut.name !== project.title) errors.push(`${folder.folderId}: le nom CapCut diffère du titre Studio.`);
  }

  const expectedIndex = updateIndex(index.text, folders.folders, studioProjects, capcutProjects, index.lastAssigned);
  if (stripRegistreDate(expectedIndex) !== stripRegistreDate(index.text)) {
    errors.push(`${VIEW_STALE_PREFIX}(table des dossiers, répertoire par type, mesures, compteurs) ne correspondent plus aux Info.md ni à l’inventaire ; relancer pnpm run project:dossiers -- index.`);
  }
  const unregistered = studioProjects.filter((project) => !seenStudio.has(project.projectId));
  const duplicateTitles = [...new Set(studioProjects.map((project) => project.title))]
    .filter((title) => studioProjects.filter((project) => project.title === title).length > 1);
  if (duplicateTitles.length) errors.push(`Titres Studio ambigus : ${duplicateTitles.join(", ")}`);
  if (unregistered.length && !(permitOneUnregistered && unregistered.length === 1)) {
    errors.push(`${unregistered.length} projet(s) Studio n’ont pas encore de dossier local.`);
  }
  if (folders.folders.length > studioProjects.length) errors.push("Il existe plus de dossiers que de projets Studio.");
  const linkedStudioIds = new Map();
  for (const project of studioProjects) {
    for (const draftId of projectLinks(project)) {
      const previous = linkedStudioIds.get(draftId);
      if (previous && previous !== project.projectId) errors.push(`${draftId} est lié à plusieurs projets Studio.`);
      linkedStudioIds.set(draftId, project.projectId);
    }
  }
  return { errors, unregistered, nextId: identifyNextId(index, folderIds) };
}

function isoDate() {
  return new Intl.DateTimeFormat("en-CA", { timeZone: "Africa/Porto-Novo" }).format(new Date());
}

function buildInfo({ folderId, project, capcut, relation, metadata = {} }) {
  const linkedAt = project.capcutDrafts?.[0]?.linkedAt || "";
  const safe = (value) => String(value || "").replaceAll("|", "\\|").replaceAll("\n", " ").trim();
  const value = (metadataKey, projectValue, fallback = "À préciser") => safe(metadata[metadataKey] || projectValue || fallback);
  return `# Informations du projet — dossier \`${folderId}\`\n\n## Identité et liaison\n\n- Identifiant local du dossier : \`${folderId}\`\n- Titre exact du projet : \`${project.title}\`\n- Identifiant Studio (\`projectId\`) : \`${project.projectId}\`\n- Identifiant CapCut (\`draftId\`) : \`${capcut.draftId}\`\n- Titre CapCut vérifié : \`${capcut.name}\`\n- État de la liaison : Studio ↔ CapCut vérifiée; ${relation}\n- Date de liaison connue : ${linkedAt || "À renseigner"}\n- Dernier contrôle : ${isoDate()}\n\n## Production\n\n- Catégorie : ${value("category", project.niche, "À classer")}\n- Sujet : ${value("subject", project.promise)}\n- Type de contenu : ${value("contentType", project.contentType)}\n- Niche : ${value("niche", project.niche)}\n- Ligne éditoriale : ${value("editorialLine", project.editorialLine)}\n- Format : ${value("format", project.format)}\n- Durée cible : ${project.productionIntent?.targetDurationSeconds ? `${project.productionIntent.targetDurationSeconds} secondes` : "À définir"}\n- Outil de génération image/vidéo : ${value("generator", "", "À choisir")}\n- Éditeur final : CapCut\n- Destination / canal : ${value("channel", project.publicationChannel)}\n\n## Direction et précisions\n\n- Style : ${value("style", project.style)}\n- Public : ${value("audience", project.audience)}\n- Promesse : ${value("promise", project.promise)}\n- Prompt pack : [Prompts.md](./Prompts.md)\n- Progression : [plan.md](./plan.md)\n- Avis de l’utilisateur : [users.md](./users.md)\n`;
}

function buildGenericPlan({ folderId, project, metadata = {} }) {
  const safe = (value) => String(value || "").replaceAll("|", "\\|").replaceAll("\n", " ").trim();
  const brief = safe(metadata.subject || project.promise || "À préciser avec l’utilisateur");
  return `# Plan de production — dossier \`${folderId}\`\n\n> Canevas adaptable créé par script. Ce plan ne fixe ni format, ni durée, ni style, ni nombre de scènes, ni technique. Après lecture du brief et classification, conserver seulement les étapes nécessaires à ce projet; ne marquer une étape terminée qu’après vérification observable.\n\n## Objectif\n\n- Projet : ${project.title}\n- Brief connu : ${brief}\n- Livrable : ${safe(project.contentType) || "À préciser"}\n- Public / destination : ${safe(project.audience) || "À préciser"} / ${safe(project.publicationChannel) || "À préciser"}\n- Format : ${safe(project.format) || "À préciser"}\n- Prompt pack : [Prompts.md](./Prompts.md)\n\n## Profil à définir selon le projet\n\n- Classification éditoriale et approche de production : À établir à partir du brief et des sources.\n- Forme narrative et direction visuelle : À proposer seulement si elles sont utiles au livrable.\n- Ressources, scènes, voix, prompts et outils : retenir uniquement ceux qu’exige l’approche choisie.\n\n## Étapes à retenir et adapter\n\n- [ ] 1. Lire le brief et \`users.md\`; relever les faits, les propositions et les inconnues.\n- [ ] 2. Classer le contenu et choisir un profil adapté avant de préparer les médias ou le montage.\n- [ ] 3. Définir les étapes réellement nécessaires : structure, recherche, écriture, prompts, médias, voix ou animation sont conditionnels.\n- [ ] 4. Réaliser puis contrôler uniquement les ressources prévues par ce profil.\n- [ ] 5. Monter et vérifier le livrable dans CapCut selon le format demandé.\n- [ ] 6. Confirmer l’export et la destination seulement lorsqu’ils sont connus et demandés.\n\n## Points d’arrêt et décisions\n\n- Décisions ouvertes : À préciser avec l’utilisateur.\n- Lire les retours dans [users.md](./users.md) avant chaque nouvelle passe.\n- Dernière mise à jour : ${isoDate()}\n`;
}

function buildPromptPlaceholder(folderId, project, metadata = {}) {
  const generator = String(metadata.generator || "À choisir").replaceAll("\n", " ").trim();
  return `# Prompts — dossier \`${folderId}\`\n\nProjet : ${project.title}\nGénérateur envisagé : ${generator}\n\n> Canevas conditionnel. Lire le brief et les retours utilisateur, puis remplir cette page uniquement si le profil de production retient un générateur ou un prompt. Si le projet n’en a pas besoin, indiquer « Non requis » et ne pas inventer de prompts.\n\n## Références et continuité (si nécessaires)\n\nÀ préciser selon le projet.\n\n## Prompts image (si nécessaires)\n\nÀ rédiger uniquement si la méthode choisie utilise la génération d’images.\n\n## Prompts vidéo (si nécessaires)\n\nÀ rédiger uniquement si la méthode choisie utilise la génération vidéo.\n`;
}

function replaceSectionTable(markdown, heading, header, rows) {
  const start = markdown.indexOf(heading);
  if (start < 0) return markdown;
  const nextHeading = markdown.indexOf("\n## ", start + heading.length);
  const end = nextHeading < 0 ? markdown.length : nextHeading;
  const section = `${heading}\n\n${header}\n${rows.join("\n")}\n`;
  return markdown.slice(0, start) + section + markdown.slice(end);
}

function updateIndex(indexText, folders, studioProjects, capcutProjects, previousLastAssigned = 0n) {
  const folderTableRows = folders.map((folder) => `| [${folder.folderId}](./${folder.folderId}/Info.md) | \`${escapeCell(folder.title || "À renseigner")}\` | ${escapeCell(confirmedType(folder.contentType) || "Non classé")} | \`${escapeCell(folder.projectId || "À renseigner")}\` | \`${escapeCell(folder.draftId || "À renseigner")}\` | ${escapeCell(folder.status)} |`);
  const projectRows = [...studioProjects]
    .sort((left, right) => String(left.title).localeCompare(String(right.title), "fr"))
    .map((project) => {
      const link = project.capcutDrafts?.[0];
      return `| \`${escapeCell(project.title)}\` | \`${escapeCell(project.projectId)}\` | \`${escapeCell(link?.draftId || "À renseigner")}\` | ${project.archivedAt ? "Archivé" : "Actif"} |`;
    });
  let next = replaceSectionTable(indexText, "## Dossiers locaux", "| Dossier | Titre de production | Type de contenu | `projectId` Studio | `draftId` CapCut | État |\n|---|---|---|---|---|---|", folderTableRows);
  next = replaceSectionTable(next, "## Projets Studio et CapCut observés dans la base locale", "| Titre Studio = titre CapCut | `projectId` Studio | `draftId` CapCut | État |\n|---|---|---|---|", projectRows);
  next = replaceSectionTable(next, "## Répertoire par type", "Vue générée à partir de la colonne « Type de contenu » ci-dessus; elle n’implique aucun déplacement de dossier.\n\n| Type de contenu | Statut | Dossiers |\n|---|---|---|", typeDirectoryRows(folders));
  const values = [
    ["Dossiers-projets à la racine", folders.length],
    ["Projets Studio dans la base D1 locale", studioProjects.length],
    ["Projets CapCut trouvés sur le PC", capcutProjects.length],
    ["Dossiers dont la correspondance Studio est documentée", folders.filter((folder) => folder.projectId && folder.draftId).length],
    ["Dossiers dont le type de contenu est confirmé", folders.filter((folder) => confirmedType(folder.contentType)).length],
  ];
  for (const [label, count] of values) {
    next = next.replace(new RegExp(`(\\| ${label.replace(/[.*+?^${}()|[\\]\\]/g, "\\$&")} \\|)\\s*\\d+\\s*\\|`), `$1 ${count} |`);
  }
  const ids = folders.map((folder) => BigInt(folder.folderId));
  const maxFolder = ids.reduce((value, candidate) => candidate > value ? candidate : value, 0n);
  const last = previousLastAssigned > maxFolder ? previousLastAssigned : maxFolder;
  next = next.replace(/Dernier identifiant attribué\s*:\s*`\d+`/, `Dernier identifiant attribué : \`${padId(last)}\``);
  next = next.replace(/Prochain identifiant\s*:\s*`\d+`/, `Prochain identifiant : \`${padId(last + 1n)}\``);
  next = next.replace(/^## État du registre — .*$/m, `## État du registre — ${isoDate()}`);
  return next;
}

async function writeAtomic(target, content) {
  const temporary = `${target}.${randomUUID()}.pending`;
  await writeFile(temporary, content, { flag: "wx", encoding: "utf8" });
  await rename(temporary, target);
}

async function writeOperation(localId, value) {
  await mkdir(OPERATIONS, { recursive: true });
  const target = path.join(OPERATIONS, `${localId}.json`);
  await writeAtomic(target, `${JSON.stringify(value, null, 2)}\n`);
  return target;
}

async function readOperation(localId) {
  try {
    return JSON.parse(await readFile(path.join(OPERATIONS, `${localId}.json`), "utf8"));
  } catch (error) {
    if (error?.code === "ENOENT") return null;
    throw error;
  }
}

async function makeProject(title, projectId, draft, relation, metadata = {}) {
  const project = makeBlankProductionProject(projectId, title);
  project.productionIntent = null;
  if (metadata.intentJson) project.productionIntent = JSON.parse(metadata.intentJson);
  project.referenceUrl = metadata.referenceUrl || "";
  project.niche = metadata.niche || metadata.category || "";
  project.editorialLine = metadata.editorialLine || "";
  project.contentType = metadata.contentType || "";
  project.format = metadata.format || "";
  project.style = metadata.style || "";
  project.audience = metadata.audience || "";
  project.promise = metadata.promise || metadata.subject || "";
  project.publicationChannel = metadata.channel || "";
  project.capcutNote = "Le montage final sera réalisé dans ce projet CapCut lié.";
  project.storyboardNote = "Compléter le plan de production du dossier local project/ après création.";
  project.animationNote = metadata.generator ? `Outil prévu : ${metadata.generator}` : "";
  project.capcutDrafts = [{ draftId: draft.draftId, label: title, linkedAt: new Date().toISOString(), relation }];
  return project;
}

function normalizeMetadata(metadata) {
  const normalized = {};
  for (const [key, rawValue] of Object.entries(metadata || {})) {
    const value = String(rawValue || "").trim();
    if (!value) continue;
    if (/[\r\n]/.test(value) || value.length > (key === "intentJson" ? 8000 : 500)) fail(`La valeur --${key.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`)} est trop longue ou contient plusieurs lignes.`);
    if (key === "intentJson") createProductionIntent(JSON.parse(value));
    normalized[key] = value;
  }
  return Object.fromEntries(Object.entries(normalized).sort(([left], [right]) => left.localeCompare(right)));
}

function validateTitle(title) {
  if (!title || title !== title.trim() || title.length > 120) fail("Le titre doit contenir 1 à 120 caractères, sans espace au début ni à la fin.");
  if (/[\r\n]/.test(title)) fail("Le titre ne peut pas contenir de saut de ligne.");
}

function isStubInfo(folder, title) {
  // Un dossier précréé mais non initialisé : titre confirmé, aucun identifiant de liaison.
  return folder.title === title && !folder.projectId && !folder.draftId;
}

function audit({ failOnMismatch = true, acceptableErrors = null } = {}) {
  const run = async () => {
    const index = await readIndex();
    const folders = await scanFolders();
    const inventory = await loadInventory();
    const result = auditInventory(index, folders, inventory.studioProjects, inventory.capcutProjects);
    const output = {
      checkedAt: inventory.checkedAt,
      localDossierCount: folders.folders.length,
      studioProjectCount: inventory.studioProjects.length,
      capcutInventoryCount: inventory.capcutProjects.length,
      nextId: result.nextId,
      errors: result.errors,
    };
    return { index, folders, inventory, result, output };
  };
  return run().then((state) => {
    if (!state.result.errors.length) return state;
    if (acceptableErrors && state.result.errors.every(acceptableErrors)) return state;
    if (failOnMismatch) fail(`Audit bloqué :\n- ${state.result.errors.join("\n- ")}`);
    return state;
  });
}

// Recalcule les vues d’Index.md (tables, répertoire par type, mesures, compteurs)
// à partir des Info.md et de l’inventaire local. Les seuls écarts tolérés sont
// ceux que create résorbe lui-même (dossier stub, ligne Index manquante) : un
// écart d’identité bloque, pour ne jamais publier une vue sortie d’un registre cassé.
async function refreshIndex() {
  const state = await audit({ acceptableErrors: (error) => isRecoverableByCreate(error) || isObservedCapcutTitleDivergence(error) });
  const expected = updateIndex(state.index.text, state.folders.folders, state.inventory.studioProjects, state.inventory.capcutProjects, state.index.lastAssigned);
  const changed = expected !== state.index.text;
  if (changed) await writeAtomic(state.index.path, expected);
  const confirmed = await audit({ failOnMismatch: false });
  if (confirmed.result.errors.some(isViewStaleError)) {
    fail("La vue régénérée reste obsolète après écriture ; inspecter project/Index.md avant toute création.");
  }
  console.log(JSON.stringify({
    status: changed ? "index-actualise" : "index-deja-a-jour",
    checkedAt: state.inventory.checkedAt,
    written: changed,
    sections: ["## Dossiers locaux", "## Répertoire par type", "## Projets Studio et CapCut observés dans la base locale", "## État du registre", "## Compteur de dossiers"],
    ecartsToleres: confirmed.result.errors,
    audit: confirmed.output,
  }, null, 2));
}

// Écarts que create est censé résorber lui-même : dossier précréé non initialisé
// (ligne Index manquante, stub sans identifiants, plus de dossiers que de projets)
// ou projet Studio unique sans dossier local.
function isRecoverableByCreate(error) {
  return /manque dans la table des dossiers de Index\.md\.$/.test(error)
    || /\/Info\.md n’a pas encore les trois identifiants\/titre de liaison\.$/.test(error)
    || error === "Il existe plus de dossiers que de projets Studio."
    || /^1 projet\(s\) Studio n’ont pas encore de dossier local\.$/.test(error)
    || isViewStaleError(error);
}

async function synchronizeDesktop() {
  const candidates = [process.env.TRACK_CONTENT_DESKTOP_EXECUTABLE,
    path.join(ROOT, "track-content-desktop.exe"),
    path.join(ROOT, "native/track-content-desktop/target/debug/track-content-desktop.exe"),
    path.join(ROOT, "native/track-content-desktop/target/release/track-content-desktop.exe")].filter(Boolean);
  const executable = candidates.find(candidate => existsSync(candidate));
  if (!executable) fail("Le binaire Desktop est absent; aucune parité Desktop ne peut être confirmée.");
  const result = await runLocalCommand(desktopNodeExecutable(), [path.join(ROOT, "tools/project-registry-sync.mjs")], {
    cwd: ROOT, timeoutMs: 240_000,
    resources: { profile: "write", memoryMiB: 512, cpuThreads: 1, locks: ["project-registry-write"] },
    additionalEnv: { TRACK_CONTENT_DESKTOP_EXECUTABLE: executable, TRACK_CONTENT_DESKTOP_DATA_DIR: desktopDataRoot() },
  });
  if (result.code !== 0) fail(`Projet conservé; projection Desktop à reprendre avec la même demande : ${result.stderr}`);
  return JSON.parse(result.stdout);
}

function isObservedCapcutTitleDivergence(error) {
  return /^\d{8,}: le nom CapCut diffère du titre Studio\.$/.test(error);
}

function createPlan(title, state, metadata = {}) {
  const appTitles = state.inventory.studioProjects.filter((project) => project.title === title);
  const capcutTitles = state.inventory.capcutProjects.filter((project) => project.name === title);
  const registeredFolder = appTitles.length === 1
    ? state.folders.folders.find((folder) => folder.projectId === appTitles[0].projectId)
    : null;
  const stubFolder = registeredFolder
    ? null
    : state.folders.folders.find((folder) => isStubInfo(folder, title)) || null;
  return {
    title,
    localId: registeredFolder?.folderId || stubFolder?.folderId || state.result.nextId,
    registeredStudioMatches: appTitles.length,
    exactCapCutMatches: capcutTitles.map(({ name, draftId, projectPath }) => ({ name, draftId, projectPath })),
    action: registeredFolder
      ? `La paire et le dossier ${registeredFolder.folderId} existent déjà; ne rien créer.`
      : stubFolder
        ? `Reprendre le dossier précréé ${stubFolder.folderId} (titre confirmé, liaison absente): ${capcutTitles.length === 1 ? `réutiliser le brouillon CapCut exact ${capcutTitles[0].draftId}` : "créer un brouillon CapCut vide du même titre exact"}, créer le projet Studio lié, puis initialiser le dossier.`
        : appTitles.length === 1
          ? "Compléter le dossier manquant depuis le projet Studio déjà lié."
          : "Créer ou reprendre un brouillon CapCut vide, créer son projet Studio lié, puis créer le dossier local.",
    linkRule: "Titre Studio = titre CapCut, et projectId/draftId uniques.",
    knownInformation: Object.keys(metadata).length ? metadata : "Aucune information facultative fournie; l’agent pourra compléter le dossier après création.",
    writes: registeredFolder ? [] : ["CapCut local (si aucun brouillon exact n’existe)", "API locale Studio", `project/${registeredFolder?.folderId || stubFolder?.folderId || state.result.nextId}/Info.md`, "plan.md", "users.md", "Prompts.md", "project/Index.md"],
  };
}

async function createDossier({ title, metadata = {}, dryRun = false }) {
  validateTitle(title);
  metadata = normalizeMetadata(metadata);
  if (!dryRun) {
    let registry;
    try {
      registry = await readProjectRegistryAudit({ appUrl: APP_URL });
    } catch (error) {
      fail(`Précontrôle global du registre impossible; aucune création lancée. ${error instanceof Error ? error.message : String(error)}`);
    }
    if (registry.canonicalRegistry.status !== "available" || registry.studioD1.status !== "available" || registry.capcut.status !== "available") {
      fail(`Création non vérifiée : ${registry.unavailable.join("\n- ")}`);
    }
  }
  const state = await audit({ failOnMismatch: false, acceptableErrors: isRecoverableByCreate });
  const plan = createPlan(title, state, metadata);
  const exactStudio = state.inventory.studioProjects.filter((project) => project.title === title);
  if (exactStudio.length > 1) fail(`Plusieurs projets Studio portent déjà le titre exact « ${title} »; aucune modification n’a été faite.`);
  if (state.result.errors.length) {
    const missing = state.result.unregistered;
    const stubAdopt = exactStudio.length === 0 && state.folders.folders.some((folder) => isStubInfo(folder, title) && folder.folderId === plan.localId);
    const mayAdopt = (exactStudio.length === 1 && missing.length === 1 && missing[0].projectId === exactStudio[0].projectId
      || stubAdopt)
      && state.result.errors.every(isRecoverableByCreate);
    if (!mayAdopt) fail(`Préconditions non réunies :\n- ${state.result.errors.join("\n- ")}`);
  }
  if (dryRun) {
    console.log(JSON.stringify({ ...plan, mode: "prévisualisation; aucune écriture" }, null, 2));
    return;
  }

  const localId = plan.localId;
  if (exactStudio.length === 1) {
    const alreadyRecorded = state.folders.folders.find((folder) => folder.projectId === exactStudio[0].projectId);
    if (alreadyRecorded) {
      const existingProject = exactStudio[0];
      const linkedDraftIds = projectLinks(existingProject);
      const existingCapcut = linkedDraftIds.length === 1
        ? state.inventory.capcutProjects.find((candidate) => candidate.draftId === linkedDraftIds[0])
        : null;
      if (metadata.selectedDraftId && existingCapcut?.draftId !== metadata.selectedDraftId) fail("Le titre existe déjà sous une autre liaison que le brouillon choisi.");
      if (alreadyRecorded.title !== title || existingProject.title !== title || alreadyRecorded.draftId !== existingCapcut?.draftId || existingCapcut?.name !== title) {
        fail(`Le titre « ${title} » est déjà enregistré sous une correspondance différente; aucune nouvelle paire ne sera créée.`);
      }
      const repairableIndexErrors = state.result.errors.filter((error) => !error.includes("Index.md"));
      if (repairableIndexErrors.length) fail(`Le projet existe déjà mais l’audit a trouvé d’autres incohérences :\n- ${repairableIndexErrors.join("\n- ")}`);
      if (state.result.errors.length) {
        const repairedText = updateIndex(state.index.text, state.folders.folders, state.inventory.studioProjects, state.inventory.capcutProjects, state.index.lastAssigned);
        await writeAtomic(state.index.path, repairedText);
      }
      const finalAudit = await audit();
      const desktopSync = await synchronizeDesktop();
      const pendingOperation = await readOperation(alreadyRecorded.folderId);
      if (pendingOperation) {
        if (pendingOperation.projectId !== existingProject.projectId || pendingOperation.draftId !== existingCapcut.draftId || pendingOperation.title !== title) fail("Le journal de reprise ne correspond pas au projet déjà enregistré.");
        pendingOperation.stage = "committed";
        pendingOperation.completedAt = new Date().toISOString();
        pendingOperation.desktopSync = desktopSync;
        await writeOperation(alreadyRecorded.folderId, pendingOperation);
      }
      console.log(JSON.stringify({
        status: "already-complete",
        folderId: alreadyRecorded.folderId,
        title,
        projectId: existingProject.projectId,
        draftId: existingCapcut.draftId,
        audit: finalAudit.output,
        desktopSync,
        note: "Aucune nouvelle paire ni aucun nouveau dossier n’a été créé.",
      }, null, 2));
      return;
    }
  }

  const statePath = path.join(OPERATIONS, `${localId}.json`);
  let operation = await readOperation(localId);
  if (operation && (operation.title !== title || operation.localId !== localId)) {
    fail(`Une opération inachevée existe pour ${localId} sous un autre titre; vérifie ${statePath}.`);
  }
  if (operation && JSON.stringify(operation.metadata || {}) !== JSON.stringify(metadata)) {
    fail(`L’opération inachevée pour ${localId} a un brief différent. Reprends-la avec les mêmes informations ou vérifie ${statePath}.`);
  }
  if (!operation && exactStudio.length === 1 && Object.keys(metadata).length) {
    fail("Ce projet Studio existe déjà. Le script ne modifiera pas ses informations; complète-les séparément dans Studio et Info.md.");
  }
  if (!operation) {
    const projectId = `projet-${randomUUID()}`;
    operation = {
      version: 1,
      localId,
      title,
      projectId,
      capcutRequestId: `project-dossier-${projectId}`,
      metadata,
      stage: "prepared",
      createdAt: new Date().toISOString(),
    };
    await writeOperation(localId, operation);
  }

  let project;
  let capcut;
  let relation = "created";
  if (exactStudio.length) {
    project = exactStudio[0];
    const links = projectLinks(project);
    if (links.length !== 1 || project.capcutDrafts?.[0]?.label !== title) {
      fail(`Le projet Studio existant « ${title} » n’a pas une liaison CapCut unique au titre exact; aucune correction automatique.`);
    }
    capcut = state.inventory.capcutProjects.find((candidate) => candidate.draftId === links[0]);
    if (!capcut || capcut.name !== title) fail("Le brouillon CapCut lié au projet Studio existant n’a pas pu être vérifié dans l’inventaire.");
    relation = project.capcutDrafts[0].relation || "linked";
    operation.projectId = project.projectId;
    operation.draftId = capcut.draftId;
    operation.stage = "studio-already-linked";
  } else {
    if (operation.draftId) capcut = state.inventory.capcutProjects.find((candidate) => candidate.draftId === operation.draftId);
    if (operation.draftId && !capcut) fail(`Le brouillon CapCut déjà enregistré pour la reprise (${operation.draftId}) est absent de l’inventaire; aucune nouvelle création ne sera tentée.`);
    if (!capcut) {
      const exactCapcut = state.inventory.capcutProjects.filter((candidate) => candidate.name === title
        && (!metadata.selectedDraftId || candidate.draftId === metadata.selectedDraftId));
      if (metadata.selectedDraftId && exactCapcut.length !== 1) fail("Le brouillon explicitement choisi est absent ou son titre diffère.");
      if (exactCapcut.length > 1) fail(`Plusieurs brouillons CapCut portent déjà le titre exact « ${title} »; sélection manuelle nécessaire.`);
      if (exactCapcut.length === 1) {
        const draft = exactCapcut[0];
        const linkedProject = state.inventory.studioProjects.find((candidate) => projectLinks(candidate).includes(draft.draftId));
        if (linkedProject) fail(`Le brouillon CapCut « ${title} » est déjà lié au projet Studio ${linkedProject.projectId}.`);
        capcut = draft;
        relation = "linked";
      } else {
        const created = await jsonRequest(CAPCUT_URL, "/api/capcut/control/projects/create-empty", {
          method: "POST",
          body: JSON.stringify({ title, requestId: operation.capcutRequestId, launch: false }),
        });
        capcut = created.project;
        if (!capcut?.draftId || capcut.name !== title) fail("CapCut a répondu sans confirmer le titre exact et le draftId; conserve l’opération pour reprise.");
      }
      operation.draftId = capcut.draftId;
      operation.stage = "capcut-ready";
      await writeOperation(localId, operation);
    }

    if (capcut.name !== title) fail("Le brouillon CapCut retenu ne porte pas exactement le titre demandé.");
    const alreadyLinked = state.inventory.studioProjects.find((candidate) => projectLinks(candidate).includes(capcut.draftId));
    if (alreadyLinked) fail(`Le brouillon CapCut ${capcut.draftId} est déjà lié à ${alreadyLinked.projectId}.`);

    const alreadySaved = state.inventory.studioProjects.find((candidate) => candidate.projectId === operation.projectId);
    if (alreadySaved) {
      if (alreadySaved.title !== title || projectLinks(alreadySaved).length !== 1 || projectLinks(alreadySaved)[0] !== capcut.draftId) {
        fail("Une création Studio partielle existe, mais son titre ou sa liaison ne correspond pas à cette reprise.");
      }
      project = alreadySaved;
    } else {
      project = await makeProject(title, operation.projectId, capcut, relation, metadata);
      const saved = await jsonRequest(APP_URL, "/api/content-production/projects", {
        method: "POST",
        body: JSON.stringify({ project, requestId: `project-dossier-${operation.projectId}`, coordinatorProof: await issueCoordinatorProof(localId, project) }),
      });
      project = saved.project;
    }
    operation.stage = "studio-saved";
    operation.draftId = capcut.draftId;
    await writeOperation(localId, operation);
  }

  const verified = await loadInventory();
  const persisted = verified.studioProjects.filter((candidate) => candidate.projectId === project.projectId);
  const persistedCapcut = verified.capcutProjects.find((candidate) => candidate.draftId === capcut.draftId);
  if (persisted.length !== 1 || persisted[0].title !== title || projectLinks(persisted[0]).length !== 1 || projectLinks(persisted[0])[0] !== capcut.draftId || persisted[0].capcutDrafts?.[0]?.label !== title || !persistedCapcut || persistedCapcut.name !== title) {
    fail("La relecture Studio/CapCut n’a pas confirmé la liaison exacte; l’état partiel est conservé pour reprise.");
  }

  const dossierPath = path.join(DOSSIERS, localId);
  await mkdir(dossierPath, { recursive: true });
  const infoPath = path.join(dossierPath, "Info.md");
  const infoPresent = await stat(infoPath).then(() => true, () => false);
  const rescanFolder = (await scanFolders()).folders.find((folder) => folder.folderId === localId);
  const stubToInitialize = rescanFolder && isStubInfo(rescanFolder, title) && rescanFolder.folderId === localId;
  if (infoPresent && !stubToInitialize) {
    const existing = await readFile(infoPath, "utf8");
    if (!existing.includes(`\`${project.projectId}\``) || !existing.includes(`\`${capcut.draftId}\``)) {
      fail(`Info.md dans ${localId} existe déjà avec d’autres identifiants; aucun fichier utilisateur n’a été remplacé.`);
    }
  } else if (!infoPresent || stubToInitialize) {
    await writeAtomic(infoPath, buildInfo({ folderId: localId, project, capcut: persistedCapcut, relation: relation === "created" ? "création locale par script" : "brouillon CapCut exact préexistant réutilisé", metadata }));
  }
  for (const [name, contents] of [["plan.md", buildGenericPlan({ folderId: localId, project, metadata })], ["Prompts.md", buildPromptPlaceholder(localId, project, metadata)], ["users.md", ""]]) {
    const target = path.join(dossierPath, name);
    const present = await stat(target).then(() => true, () => false);
    if (!present) await writeAtomic(target, contents);
  }

  const index = await readIndex();
  const rescanned = await scanFolders();
  const refreshed = await loadInventory();
  const indexText = updateIndex(index.text, rescanned.folders, refreshed.studioProjects, refreshed.capcutProjects, index.lastAssigned);
  await writeAtomic(index.path, indexText);
  const completed = await audit();
  operation.stage = "desktop-sync-pending";
  await writeOperation(localId, operation);
  const desktopSync = await synchronizeDesktop();
  operation.stage = "committed";
  operation.completedAt = new Date().toISOString();
  operation.desktopSync = desktopSync;
  await writeOperation(localId, operation);
  console.log(JSON.stringify({
    status: "completed",
    folderId: localId,
    title,
    projectId: project.projectId,
    draftId: capcut.draftId,
    capcutPath: capcut.projectPath,
    audit: completed.output,
    desktopSync,
    next: `project/${localId}/Info.md, plan.md et Prompts.md peuvent maintenant être spécialisés; users.md reste vierge.`,
  }, null, 2));
}

async function main() {
  const options = parseArgs(process.argv.slice(2));
  if (["help", "--help", "-h"].includes(options.command)) return usage();
  if (!WORKTREE_RUNTIME.isPrimary
    && (options.command === "index" || (options.command === "create" && !options.dryRun))) {
    fail("Les écritures d’identité du registre projet doivent être lancées depuis le worktree principal. Les worktrees secondaires partagent cette source canonique en lecture seule.");
  }
  await ensureProjectServices();
  if (options.desktopNative) {
    fail("La création native autonome est suspendue : elle produisait une identité SQLite distincte du registre project/. Utilise le parcours de projet partagé lorsqu’il sera activé après validation de la parité.");
  }
  if (options.command === "audit") {
    const state = await audit();
    console.log(JSON.stringify(state.output, null, 2));
    return;
  }
  if (options.command === "index") return withResourceLease(PROJECT_INDEX_WRITE_RESOURCES, refreshIndex);
  if (options.command === "preview") {
    validateTitle(options.title);
    const state = await audit({ acceptableErrors: isRecoverableByCreate });
    console.log(JSON.stringify({ ...createPlan(options.title, state, normalizeMetadata(options.metadata)), mode: "prévisualisation; aucune écriture" }, null, 2));
    return;
  }
  if (options.command === "create") {
    if (options.dryRun) return createDossier(options);
    return withResourceLease(PROJECT_REGISTRY_WRITE_RESOURCES, () => createDossier(options));
  }
  fail(`Commande inconnue : ${options.command}`);
}

main().catch((error) => {
  console.error(error instanceof Error ? error.message : String(error));
  process.exitCode = 1;
});
