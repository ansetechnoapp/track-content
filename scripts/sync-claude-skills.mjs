#!/usr/bin/env node
/**
 * Rend les skills de `.agents/skills/` visibles dans Claude Code, qui ne lit que `.claude/skills/`.
 * Chaque fichier généré est un simple renvoi : les règles restent dans la source.
 *
 *   node scripts/sync-claude-skills.mjs          met les renvois à jour
 *   node scripts/sync-claude-skills.mjs --check  signale les écarts sans rien écrire
 */
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const SOURCE_DIR = ".agents/skills";
const TARGET_DIR = ".claude/skills";
const MARKER = "<!-- Généré par scripts/sync-claude-skills.mjs : corriger la source, pas ce fichier. -->";

/**
 * `hyperframes` est aussi le nom d'un skill personnel, qui l'emporterait sur celui du dépôt
 * et que `.claude/settings.json` désactive ici.
 */
const RENAMED = { hyperframes: "track-content-video" };

const normalize = (text) => text.replaceAll("\r\n", "\n");

function skillNames(directory) {
  if (!existsSync(directory)) return [];
  return readdirSync(directory, { withFileTypes: true })
    .filter((entry) => entry.isDirectory() && existsSync(path.join(directory, entry.name, "SKILL.md")))
    .map((entry) => entry.name)
    .sort();
}

function pointerFor(root, name, target) {
  const source = `${SOURCE_DIR}/${name}/SKILL.md`;
  const frontmatter = normalize(readFileSync(path.join(root, source), "utf8")).match(/^---\n([\s\S]*?)\n---\n/)?.[1];
  if (!frontmatter || !/^name:/m.test(frontmatter) || !/^description:/m.test(frontmatter)) {
    throw new Error(`${source} : en-tête incomplet, « name » et « description » sont requis.`);
  }
  return [
    "---",
    frontmatter.replace(/^name:.*$/m, `name: ${target}`),
    "---",
    "",
    MARKER,
    "",
    `Lire \`${source}\` depuis la racine du dépôt, puis l'appliquer. Ses liens relatifs partent de son propre dossier.`,
    "",
  ].join("\n");
}

/** Écarts entre les skills du dépôt et leurs renvois. */
export function pendingSkillPointers(root) {
  const expected = new Map(skillNames(path.join(root, SOURCE_DIR)).map((name) => {
    const target = RENAMED[name] ?? name;
    return [target, pointerFor(root, name, target)];
  }));
  const pending = [];
  for (const [target, content] of expected) {
    const file = path.join(root, TARGET_DIR, target, "SKILL.md");
    if (!existsSync(file) || normalize(readFileSync(file, "utf8")) !== content) {
      pending.push({ target, content });
    }
  }
  for (const target of skillNames(path.join(root, TARGET_DIR))) {
    const content = readFileSync(path.join(root, TARGET_DIR, target, "SKILL.md"), "utf8");
    if (!expected.has(target) && content.includes(MARKER)) pending.push({ target, content: null });
  }
  return pending;
}

function applyPointers(root, pending) {
  for (const { target, content } of pending) {
    const directory = path.join(root, TARGET_DIR, target);
    if (content === null) {
      rmSync(path.join(directory, "SKILL.md"));
      continue;
    }
    mkdirSync(directory, { recursive: true });
    writeFileSync(path.join(directory, "SKILL.md"), content);
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
  const pending = pendingSkillPointers(root);
  if (process.argv.includes("--check")) {
    for (const { target } of pending) console.error(`À synchroniser : ${TARGET_DIR}/${target}/SKILL.md`);
    process.exitCode = pending.length > 0 ? 1 : 0;
  } else {
    applyPointers(root, pending);
    console.log(`${pending.length} renvoi(s) mis à jour dans ${TARGET_DIR}/.`);
  }
}
