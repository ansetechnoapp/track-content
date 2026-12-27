#!/usr/bin/env node

/**
 * Normalise le « type de contenu » d'un dossier-projet : la ligne canonique
 * `- Type de contenu :` de son Info.md, qui fait autorité.
 *
 * Le type reste une vue : aucun dossier n'est déplacé, renommé ou recréé, et
 * l'identifiant numérique du dossier ne change jamais.
 *
 * Usage:
 *   node tools/project-content-type-reconcile.mjs preview --folder 00000003
 *   node tools/project-content-type-reconcile.mjs apply --folder 00000003 \
 *     --type "Transformation avant / après" --from "Type de contenu"
 */

import { readFile, rename, writeFile } from "node:fs/promises";
import path from "node:path";
import { initializeWorktreeRuntime } from "./worktree-runtime.mjs";

const WORKTREE_RUNTIME = initializeWorktreeRuntime();

const DOSSIERS = WORKTREE_RUNTIME.projectRoot;
const FOLDER_ID = /^\d{8,}$/;
const CANONICAL_TYPES = [
  "Tutoriel",
  "Démonstration",
  "Transformation avant / après",
  "Récit documentaire",
  "Test comparatif",
  "Réaction documentée",
];
// Valeurs d'attente : le type n'est pas encore un fait confirmé.
const PENDING_TYPES = new Set(["", "à renseigner", "à préciser", "à classer", "à définir", "non classé"]);
const CANONICAL_TYPE_LABEL = "Type de contenu";
const MAX_LINE_VALUE = 300;

function fail(message) {
  throw new Error(message);
}

function parseArgs(argv) {
  const [command = "help", ...rest] = argv[0] === "--" ? argv.slice(1) : argv;
  const options = { command, folder: "", type: "", from: CANONICAL_TYPE_LABEL, subjectTo: "", subjectValue: "" };
  for (let index = 0; index < rest.length; index += 1) {
    const token = rest[index];
    if (!["--folder", "--type", "--from", "--subject-to", "--subject-value"].includes(token)) fail(`Option inconnue : ${token}`);
    const value = rest[++index];
    if (!value || value.startsWith("--")) fail(`Une valeur est requise après ${token}.`);
    const key = token.slice(2).replace(/-([a-z])/g, (_, letter) => letter.toUpperCase());
    options[key] = value.trim();
  }
  return options;
}

function usage() {
  console.log(`Normaliseur de type de contenu — ligne « ${CANONICAL_TYPE_LABEL} » d'Info.md

Usage:
  node tools/project-content-type-reconcile.mjs preview --folder <identifiant>
  node tools/project-content-type-reconcile.mjs apply --folder <identifiant> --type "<type>" [--from "<libellé actuel d'Info.md>"] [--subject-to "<libellé>" --subject-value "<description à préserver>"]

preview  Lit Info.md, n'écrit rien et signale les écarts.
apply    Réécrit la ligne canonique d'Info.md.

Le type doit être l'un des six types canoniques, ou reprendre exactement le type
personnalisé déjà inscrit dans Info.md. La description libre actuelle n'est
jamais supprimée : elle est déplacée vers le champ sujet indiqué.
Aucun dossier n'est déplacé ni renommé.`);
}

function singleLine(label, value) {
  const text = String(value || "").trim();
  if (!text) fail(`${label} est vide.`);
  if (/[\r\n]/.test(text)) fail(`${label} doit tenir sur une ligne.`);
  if (text.length > MAX_LINE_VALUE) fail(`${label} dépasse ${MAX_LINE_VALUE} caractères.`);
  return text;
}

async function readLocalFolder(folderId) {
  if (!FOLDER_ID.test(String(folderId))) fail("L'identifiant de dossier doit être numérique (au moins 8 chiffres).");
  const folderPath = path.join(DOSSIERS, folderId);
  if (!folderPath.startsWith(`${DOSSIERS}${path.sep}`)) fail("Chemin de dossier hors du registre project/.");
  const infoPath = path.join(folderPath, "Info.md");
  const info = await readFile(infoPath, "utf8").catch(() => fail(`project/${folderId}/Info.md est absent ou illisible.`));
  const field = (label) => {
    const line = info.split(/\r?\n/).find((candidate) => candidate.startsWith(`- ${label} : `));
    return line ? line.slice(line.indexOf(" : ") + 3).trim().replace(/^`|`$/g, "") : "";
  };
  return {
    folderId,
    infoPath,
    info,
    title: field("Titre exact du projet"),
    projectId: field("Identifiant Studio (`projectId`)"),
    draftId: field("Identifiant CapCut (`draftId`)"),
    declaredType: field(CANONICAL_TYPE_LABEL),
  };
}

// Le type canonique est vérifié contre la liste du domaine ; un type
// personnalisé n'est accepté que s'il est déjà la valeur confirmée du projet.
function validateTargetType(value, declaredType) {
  const type = singleLine("--type", value);
  if (CANONICAL_TYPES.includes(type)) return { type, custom: false };
  if (!PENDING_TYPES.has(String(declaredType || "").trim().toLowerCase()) && declaredType === type) {
    return { type, custom: true };
  }
  fail(`« ${type} » n'est pas un type canonique. Un type personnalisé doit reprendre exactement la valeur déjà inscrite dans Info.md (${declaredType || "aucune"}).`);
  return { type, custom: true };
}

function infoLines(folder, type, { from, subjectTo, subjectValue }) {
  const lines = folder.info.split(/\r?\n/);
  const sourceLabel = from || CANONICAL_TYPE_LABEL;
  // Les rédactions historiques portent des libellés variés (« Type confirmé »,
  // « Type de contenu / sujet ») ; un seul est remplacé pour éviter tout écrasement silencieux.
  const matches = lines
    .map((line, index) => ({ line, index }))
    .filter(({ line }) => line.startsWith(`- ${sourceLabel} : `));
  if (matches.length > 1) fail(`Plusieurs lignes « - ${sourceLabel} : » dans Info.md; préciser le libellé avec --from.`);
  const description = matches[0]?.line.slice(matches[0].line.indexOf(" : ") + 3).trim() || (sourceLabel === CANONICAL_TYPE_LABEL ? folder.declaredType : "") || "";
  const keptSubject = subjectTo ? singleLine("--subject-value ou description libre d'Info.md", subjectValue || description) : "";

  if (!matches.length) {
    // Aucun libellé trouvé : on ajoute la ligne canonique sous la section Production,
    // sans toucher aux autres lignes.
    const productionIndex = lines.findIndex((line) => /^## Production(\s|$| confirmée)/.test(line.trim()));
    if (productionIndex < 0) fail("Info.md ne contient pas de section « Production » où inscrire le type.");
    lines.splice(productionIndex + 1, 0, `- ${CANONICAL_TYPE_LABEL} : ${type}`);
  } else {
    lines[matches[0].index] = `- ${CANONICAL_TYPE_LABEL} : ${type}`;
    if (sourceLabel !== CANONICAL_TYPE_LABEL && !folder.declaredType) {
      console.error(`Attention: la ligne « ${sourceLabel} » est renommée en « ${CANONICAL_TYPE_LABEL} », et la description précédente n'est conservée que si --subject-to est fourni.`);
    }
  }

  if (subjectTo) {
    const subjectIndex = lines.findIndex((line) => line.startsWith(`- ${subjectTo} : `));
    if (subjectIndex < 0) fail(`La ligne « - ${subjectTo} : » n'existe pas dans Info.md.`);
    const current = lines[subjectIndex].slice(lines[subjectIndex].indexOf(" : ") + 3).trim();
    if (!current || PENDING_TYPES.has(current.toLowerCase())) {
      lines[subjectIndex] = `- ${subjectTo} : ${keptSubject}`;
    } else if (!current.includes(keptSubject)) {
      lines[subjectIndex] = `- ${subjectTo} : ${current} · ${keptSubject}`;
    }
  }
  return lines.join("\n");
}

async function main() {
  const options = parseArgs(process.argv.slice(2));
  if (["help", "--help", "-h"].includes(options.command)) return usage();
  if (!["preview", "apply"].includes(options.command)) fail(`Commande inconnue : ${options.command}`);
  if (options.command === "apply" && !WORKTREE_RUNTIME.isPrimary) {
    fail("La modification des identités de projet doit être lancée depuis le worktree principal.");
  }

  const folder = await readLocalFolder(options.folder);
  if (!folder.title || !folder.projectId) fail("Info.md n’a pas de titre et de projectId confirmés; aucune écriture.");

  const target = options.command === "preview" && !options.type
    ? { type: "", custom: false }
    : validateTargetType(options.type, folder.declaredType);
  const report = {
    folderId: folder.folderId,
    title: folder.title,
    projectId: folder.projectId,
    infoType: folder.declaredType || "(absente)",
    target: target.type || "(à préciser avec --type)",
    canonique: target.type ? CANONICAL_TYPES.includes(target.type) : false,
    typePersonnalise: Boolean(target.custom),
    action: !target.type
      ? "Fournir --type pour demander une normalisation."
      : target.type === folder.declaredType
        ? "Déjà conforme : Info.md porte cette valeur, rien à écrire."
        : "Réécrire la ligne canonique d'Info.md.",
  };
  if (options.command === "preview") {
    console.log(JSON.stringify({ ...report, mode: "prévisualisation; aucune écriture" }, null, 2));
    return;
  }
  if (!target.type) fail("La commande apply exige --type.");
  if (target.type === folder.declaredType) {
    console.log(JSON.stringify({ status: "already-conform", ...report }, null, 2));
    return;
  }

  await writeInfo(folder.infoPath, infoLines(folder, target.type, options));
  console.log(JSON.stringify({
    status: "completed",
    ...report,
    note: "Contrôle final attendu : pnpm run project:dossiers -- index, puis audit (l’audit refuse une vue Index.md obsolète).",
  }, null, 2));
}

async function writeInfo(target, content) {
  const temporary = `${target}.pending`;
  await writeFile(temporary, content, { encoding: "utf8", flag: "wx" });
  await rename(temporary, target);
}

main().catch((error) => {
  console.error(error instanceof Error ? error.message : String(error));
  process.exitCode = 1;
});
