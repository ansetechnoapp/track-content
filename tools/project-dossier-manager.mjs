#!/usr/bin/env node
// Vues et contrôle de project/. La création est native (Desktop) : preview et
// create ne font que transmettre à `projects preview-create` / `projects create`.

import { randomUUID } from "node:crypto";
import { existsSync } from "node:fs";
import { readFile, readdir, rename, writeFile } from "node:fs/promises";
import path from "node:path";
import { PRODUCTION_CONTENT_TYPES } from "../backend/domain/content-production.ts";
import { defaultCapcutRoots, discoverCapcutProjects } from "./capcut-project-service.mjs";
import { runLocalCommand } from "./local-process.mjs";
import { parseProjectInfo, PROJECT_FOLDER_ID } from "./project-canonical-registry.mjs";
import { readProjectRegistryAudit } from "./project-registry-audit-service.mjs";
import { withResourceLease } from "./resource-scheduler.mjs";
import { initializeWorktreeRuntime } from "./worktree-runtime.mjs";

const WORKTREE_RUNTIME = initializeWorktreeRuntime();
const DOSSIERS = WORKTREE_RUNTIME.projectRoot;
const INDEX_PATH = path.join(DOSSIERS, "Index.md");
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
const VIEW_STALE_PREFIX = "Index.md : les vues générées ";

function fail(message) {
  throw new Error(message);
}

function parseArgs(argv) {
  const [command = "help", ...rest] = argv[0] === "--" ? argv.slice(1) : argv;
  const options = { command, title: "" };
  for (let index = 0; index < rest.length; index += 1) {
    const token = rest[index];
    if (token === "--title") options.title = rest[++index] || "";
    else if (token === "--help" || token === "-h") options.command = "help";
    else fail(`Option inconnue : ${token}. La création native ne prend que le titre; complète ensuite Info.md et plan.md.`);
  }
  return options;
}

function usage() {
  console.log(`Vues et contrôle du registre project/

Usage:
  pnpm run project:dossiers -- audit
  pnpm run project:dossiers -- index
  pnpm run project:dossiers -- preview --title "Titre exact"
  pnpm run project:dossiers -- create --title "Titre exact"

audit     Parité project/ ↔ Desktop ↔ CapCut et fraîcheur d’Index.md, sans écriture.
index     Régénère les vues d’Index.md à partir des Info.md et de l’inventaire CapCut.
preview   Transmet à « track-content-desktop projects preview-create ».
create    Transmet à « track-content-desktop projects create --confirm ».

index est l’étape attendue après tout changement de « Type de contenu » (par
project-content-type-reconcile.mjs) : audit refuse une vue obsolète, index la recalcule.`);
}

function padId(value) {
  return String(value).padStart(8, "0");
}

// Un type est « confirmé » seulement s'il est renseigné et hors valeurs d'attente.
function confirmedType(value) {
  const text = String(value || "").trim();
  return MISSING_TYPE_VALUES.has(text.toLowerCase()) ? "" : text;
}

function escapeCell(value) {
  return String(value || "").replaceAll("|", "\\|").replaceAll("\n", " ").trim();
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
  const rank = ([label, group]) => group.type && canonical.has(group.type.toLowerCase()) ? 0 : label === UNCLASSIFIED_TYPE_LABEL ? 2 : 1;
  return [...groups.entries()]
    .sort((left, right) => rank(left) - rank(right) || left[0].localeCompare(right[0], "fr"))
    .map(([label, group]) => `| ${escapeCell(label)} | ${group.type ? "" : "type à confirmer"} | ${group.folders.map((id) => `[${id}](./${id}/Info.md)`).join(", ")} |`);
}

async function scanFolders() {
  const entries = await readdir(DOSSIERS, { withFileTypes: true });
  const unexpectedDirectories = entries
    .filter((entry) => entry.isDirectory() && !PROJECT_FOLDER_ID.test(entry.name) && !ALLOWED_NON_PROJECT_DIRECTORIES.has(entry.name))
    .map((entry) => entry.name);
  const folders = [];
  for (const entry of entries.filter((candidate) => candidate.isDirectory() && PROJECT_FOLDER_ID.test(candidate.name))) {
    const info = await readFile(path.join(DOSSIERS, entry.name, "Info.md"), "utf8").catch(() => "");
    folders.push(parseProjectInfo(entry.name, info));
  }
  folders.sort((left, right) => BigInt(left.folderId) < BigInt(right.folderId) ? -1 : 1);
  return { folders, unexpectedDirectories };
}

function replaceSectionTable(markdown, heading, header, rows) {
  const start = markdown.indexOf(heading);
  if (start < 0) return markdown;
  const nextHeading = markdown.indexOf("\n## ", start + heading.length);
  const end = nextHeading < 0 ? markdown.length : nextHeading;
  const section = `${heading}\n\n${header}\n${rows.join("\n")}\n`;
  return markdown.slice(0, start) + section + markdown.slice(end);
}

function isoDate() {
  return new Intl.DateTimeFormat("en-CA", { timeZone: "Africa/Porto-Novo" }).format(new Date());
}

function updateIndex(indexText, folders, capcutDraftCount) {
  const folderTableRows = folders.map((folder) => `| [${folder.folderId}](./${folder.folderId}/Info.md) | \`${escapeCell(folder.title || "À renseigner")}\` | ${escapeCell(confirmedType(folder.contentType) || "Non classé")} | \`${escapeCell(folder.projectId || "À renseigner")}\` | \`${escapeCell(folder.draftId || "À renseigner")}\` | ${escapeCell(folder.linkStatus || "À vérifier")} |`);
  let next = replaceSectionTable(indexText.replace(/\r\n/g, "\n"), "## Dossiers locaux", "| Dossier | Titre de production | Type de contenu | `projectId` Studio | `draftId` CapCut | État |\n|---|---|---|---|---|---|", folderTableRows);
  next = replaceSectionTable(next, "## Répertoire par type", "Vue générée à partir de la colonne « Type de contenu » ci-dessus; elle n’implique aucun déplacement de dossier.\n\n| Type de contenu | Statut | Dossiers |\n|---|---|---|", typeDirectoryRows(folders));
  const values = [
    ["Dossiers-projets à la racine", folders.length],
    ["Projets CapCut trouvés sur le PC", capcutDraftCount],
    ["Dossiers dont la correspondance Studio est documentée", folders.filter((folder) => folder.projectId && folder.title).length],
    ["Dossiers avec un brouillon CapCut lié", folders.filter((folder) => folder.draftId).length],
    ["Dossiers dont le type de contenu est confirmé", folders.filter((folder) => confirmedType(folder.contentType)).length],
  ];
  for (const [label, count] of values) {
    if (count === null) continue;
    next = next.replace(new RegExp(`(\\| ${label.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")} \\|)\\s*\\d+\\s*\\|`), `$1 ${count} |`);
  }
  const counter = next.match(/Dernier identifiant attribué\s*:\s*`(\d+)`/i);
  const last = folders.reduce((highest, folder) => BigInt(folder.folderId) > highest ? BigInt(folder.folderId) : highest, counter ? BigInt(counter[1]) : 0n);
  next = next.replace(/Dernier identifiant attribué\s*:\s*`\d+`/, `Dernier identifiant attribué : \`${padId(last)}\``);
  next = next.replace(/Prochain identifiant\s*:\s*`\d+`/, `Prochain identifiant : \`${padId(last + 1n)}\``);
  next = next.replace(/^## État du registre — .*$/m, `## État du registre — ${isoDate()}`);
  return indexText.includes("\r\n") ? next.replaceAll("\n", "\r\n") : next;
}

// La date change chaque jour et la colonne « État » est rédigée à la création
// native avant d'être recopiée d'Info.md : ni l'une ni l'autre ne périme la vue.
function comparableView(text) {
  return text
    .replace(/\r\n/g, "\n")
    .replace(/^## État du registre — .*$/m, "## État du registre — (date)")
    .replace(/^(\| \[\d{8,}\]\([^)]*\) \|(?:[^|\n]*\|){4}).*$/gm, "$1");
}

async function countCapcutDrafts() {
  const roots = defaultCapcutRoots().filter((root) => existsSync(root));
  if (!roots.length) return null;
  return (await discoverCapcutProjects(roots)).filter((project) => String(project.draftId || "").trim()).length;
}

async function readView() {
  const text = await readFile(INDEX_PATH, "utf8").catch(() => fail("project/Index.md est absent ou illisible."));
  const scan = await scanFolders();
  return { text, scan, expected: updateIndex(text, scan.folders, await countCapcutDrafts()) };
}

async function audit() {
  const view = await readView();
  const errors = [];
  if (view.scan.unexpectedDirectories.length) errors.push(`Dossiers inattendus à la racine : ${view.scan.unexpectedDirectories.join(", ")}`);
  if (comparableView(view.expected) !== comparableView(view.text)) {
    errors.push(`${VIEW_STALE_PREFIX}(table des dossiers, répertoire par type, mesures, compteurs) ne correspondent plus aux Info.md ni à l’inventaire ; relancer pnpm run project:dossiers -- index.`);
  }
  const registry = await readProjectRegistryAudit();
  errors.push(...registry.findings, ...registry.unavailable);
  console.log(JSON.stringify({ checkedAt: registry.checkedAt, localDossierCount: view.scan.folders.length, errors }, null, 2));
  if (errors.length) process.exitCode = 1;
}

async function writeAtomic(target, content) {
  const temporary = `${target}.${randomUUID()}.pending`;
  await writeFile(temporary, content, { flag: "wx", encoding: "utf8" });
  await rename(temporary, target);
}

async function refreshIndex() {
  const view = await readView();
  const broken = view.scan.folders.filter((folder) => !folder.title || !folder.projectId);
  if (view.scan.unexpectedDirectories.length || broken.length) {
    fail(`Registre incomplet; aucune vue écrite : ${[...view.scan.unexpectedDirectories, ...broken.map((folder) => `${folder.folderId}/Info.md`)].join(", ")}`);
  }
  const changed = view.expected !== view.text;
  if (changed) await writeAtomic(INDEX_PATH, view.expected);
  console.log(JSON.stringify({ status: changed ? "index-actualise" : "index-deja-a-jour", folders: view.scan.folders.length }, null, 2));
}

async function delegateCreation({ command, title }) {
  if (!title || title !== title.trim() || title.length > 120) fail("Le titre doit contenir 1 à 120 caractères, sans espace au début ni à la fin.");
  const create = command === "create";
  const nativeCommand = create ? ["projects", "create", title, "--confirm"] : ["projects", "preview-create", title];
  const executable = process.env.TRACK_CONTENT_DESKTOP_EXECUTABLE?.trim();
  if (!executable || !existsSync(executable)) {
    fail(`La création est native. Lance : track-content-desktop --compact ${nativeCommand.map((part) => part === title ? `"${title}"` : part).join(" ")}`);
  }
  const result = await runLocalCommand(executable, ["--compact", ...nativeCommand], {
    cwd: WORKTREE_RUNTIME.primaryRoot,
    timeoutMs: 90_000,
    maxStdoutBytes: 100_000,
    maxStderrBytes: 20_000,
  });
  if (result.code !== 0) fail(result.stderr || result.stdout || `Le bureau a refusé la commande (code ${result.code}).`);
  process.stdout.write(result.stdout);
}

async function main() {
  const options = parseArgs(process.argv.slice(2));
  if (["help", "--help", "-h"].includes(options.command)) return usage();
  if (!WORKTREE_RUNTIME.isPrimary && (options.command === "index" || options.command === "create")) {
    fail("Les écritures d’identité du registre projet doivent être lancées depuis le worktree principal. Les worktrees secondaires partagent cette source canonique en lecture seule.");
  }
  if (options.command === "audit") return audit();
  if (options.command === "index") return withResourceLease(PROJECT_INDEX_WRITE_RESOURCES, refreshIndex);
  if (options.command === "preview" || options.command === "create") return delegateCreation(options);
  fail(`Commande inconnue : ${options.command}`);
}

main().catch((error) => {
  console.error(error instanceof Error ? error.message : String(error));
  process.exitCode = 1;
});
