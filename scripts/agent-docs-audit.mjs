/**
 * Contrôle des consignes que les agents lisent : liens, ancres, chemins cités, taille et commandes interdites.
 * Appelé par `scripts/doctor.mjs`. Les comptes rendus datés (`memory/YYYY-MM-DD/`) sont exclus : ils décrivent le passé.
 */
import { readFileSync } from "node:fs";
import path from "node:path";

const RULE_FILES = [
  /^(?:AGENTS|CLAUDE|GEMINI)\.md$/,
  /^project\/AGENTS\.md$/,
  /^project\/\d+\/production\/.*(?:AGENTS|CLAUDE|GEMINI)\.md$/,
  /^memory\/agents\/[^/]+\.md$/,
  // Les références HyperFrames sont une copie historique du fournisseur : seul le SKILL.md local fait règle.
  /^\.agents\/skills\/(?!hyperframes\/references\/).+\.md$/,
];

/** Taille maximale en octets (fins de ligne LF). Les plafonds nommés sont calés sur l'existant : ils ne doivent que baisser. */
const SIZED_FILES = /^(?:AGENTS\.md|project\/AGENTS\.md|memory\/agents\/[^/]+\.md)$/;
const DEFAULT_SIZE_LIMIT = 20_480;
const SIZE_LIMITS = {
  "AGENTS.md": 6_144,
  "project/AGENTS.md": 37_000,
  "memory/agents/03-video-capcut-medias.md": 60_500,
  "memory/agents/10-recherche-medias-broll.md": 49_000,
};

const CITED_PATH = /^(?:\.{1,2}\/)*[\w@.-]+(?:\/[\w@.-]+)+(?:\/|\.(?:cjs|css|html|js|json|md|mjs|ps1|py|rs|sql|svelte|toml|ts|tsx))$/;
/** Invérifiable ici : dossiers propres à la machine, dates à remplir et adresses web sans protocole. */
const NOT_IN_REPOSITORY = /^(?:work|medias|media|artifacts|\.cache|\.staging)\/|(?:^|\/)(?:target|runtime|node_modules|YYYY-MM-DD)\/|^www\./;

const FORBIDDEN_COMMANDS = [
  [/\bcargo\b.*\s(?:--jobs[= ]|-j ?)\d/, "bride Cargo (règle 02)"],
  [/Invoke-MaintenanceGate\.ps1\b.*\s-Jobs[: ]\d/i, "bride la porte de maintenance (règle 02)"],
  [/(?:^|[\s;&|])(?:npm|npx|bunx?) [\w@-]/, "n'utilise pas pnpm (règle 02)"],
];

const FENCED_CODE = /^(\s*)(```+|~~~+)[^\n]*\n[\s\S]*?^\s*\2[^\n]*$/gm;
const INLINE_CODE = /(`+)([^`]|[^`][\s\S]*?[^`])\1(?!`)/g;
const LINK = /\]\(\s*<?([^)\s>]+)>?(?:\s+"[^"]*")?\s*\)/g;

/** Même règle que GitHub : minuscules, sans ponctuation, espaces remplacés par des tirets. */
function headingAnchors(markdown) {
  const anchors = new Set();
  for (const [, title] of markdown.replace(FENCED_CODE, "").matchAll(/^#{1,6}\s+(.+?)\s*#*$/gm)) {
    const base = title
      .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
      .toLowerCase()
      .replace(/[^\p{L}\p{M}\p{N}_ -]/gu, "")
      .replaceAll(" ", "-");
    let anchor = base;
    for (let copy = 1; anchors.has(anchor); copy += 1) anchor = `${base}-${copy}`;
    anchors.add(anchor);
  }
  for (const [, id] of markdown.matchAll(/<a\s+(?:id|name)="([^"]+)"/g)) anchors.add(id);
  return anchors;
}

function withParents(files) {
  const known = new Set(files);
  for (const file of files) {
    for (let parent = path.posix.dirname(file); parent !== "." && !known.has(parent); parent = path.posix.dirname(parent)) {
      known.add(parent);
    }
  }
  return known;
}

/**
 * @param {string} root dossier du dépôt
 * @param {string[]} files chemins du dépôt, relatifs et séparés par `/`
 * @returns {string[]} problèmes trouvés
 */
export function auditAgentDocs(root, files) {
  const known = withParents(files);
  const problems = [];
  const texts = new Map();
  const read = (file) => {
    if (!texts.has(file)) texts.set(file, readFileSync(path.join(root, file), "utf8").replaceAll("\r\n", "\n"));
    return texts.get(file);
  };

  function checkLinks(file, prose) {
    for (const [, rawTarget] of prose.matchAll(LINK)) {
      if (/^(?:[a-z][a-z\d+.-]*:|\/)/i.test(rawTarget)) continue;
      const [target, anchor] = decodeURIComponent(rawTarget).split("#");
      const linked = target ? path.posix.join(path.posix.dirname(file), target).replace(/\/$/, "") : file;
      if (!known.has(linked)) {
        problems.push(`${file} : lien mort vers ${rawTarget}.`);
      } else if (anchor && linked.endsWith(".md") && !headingAnchors(read(linked)).has(anchor)) {
        problems.push(`${file} : section introuvable, ${rawTarget}.`);
      }
    }
  }

  /** Un chemin cité part souvent d'un sous-dossier (`src/…` du logiciel, `docs/…` d'un projet) : sa fin suffit. */
  function checkCitedPath(file, code) {
    if (!CITED_PATH.test(code) || NOT_IN_REPOSITORY.test(code)) return;
    const cited = code.replace(/^(?:\.{1,2}\/)+/, "").replace(/\/$/, "");
    const found = known.has(cited) || [...known].some((candidate) => candidate.endsWith(`/${cited}`));
    if (!found) problems.push(`${file} : chemin cité absent du dépôt, ${code}.`);
  }

  function checkCommands(file, code) {
    for (const [pattern, reason] of FORBIDDEN_COMMANDS) {
      const line = code.split("\n").find((candidate) => pattern.test(candidate));
      if (line) problems.push(`${file} : « ${line.trim()} » ${reason}.`);
    }
  }

  for (const file of files.filter((candidate) => RULE_FILES.some((pattern) => pattern.test(candidate)))) {
    const text = read(file);
    const blocks = [...text.matchAll(FENCED_CODE)].map(([block]) => block);
    const withoutBlocks = text.replace(FENCED_CODE, "");
    const spans = [...withoutBlocks.matchAll(INLINE_CODE)].map(([, , code]) => code.trim());

    checkLinks(file, withoutBlocks.replace(INLINE_CODE, ""));
    for (const code of spans) checkCitedPath(file, code);
    for (const code of [...blocks, ...spans]) checkCommands(file, code);

    const limit = SIZE_LIMITS[file] ?? DEFAULT_SIZE_LIMIT;
    const size = Buffer.byteLength(text);
    if (SIZED_FILES.test(file) && size > limit) {
      problems.push(`${file} pèse ${size} octets (maximum ${limit}) : déplacer les faits datés vers memory/YYYY-MM-DD/.`);
    }
  }
  return problems;
}
