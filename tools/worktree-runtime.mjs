import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { desktopDataRoot } from "./desktop-data-root.mjs";

const MODULE_ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));

const PORT_DEFAULTS = Object.freeze({
  TRACK_APP_PORT: 3100,
  TRACK_VIDEO_PORT: 8788,
  TRACK_SPEECH_PORT: 8789,
  PROJECT_DOSSIER_PORT: 8790,
});
const PORT_KEYS = Object.keys(PORT_DEFAULTS);
const REQUIRED_SECONDARY_KEYS = [...PORT_KEYS, "TRACK_HYPERFRAMES_PORT_OFFSET"];
const WORKTREE_ENV_KEYS = [
  ...REQUIRED_SECONDARY_KEYS,
  "TRACK_CONTENT_DESKTOP_DATA_DIR",
  "TRACK_CONTENT_MEDIA_ROOT",
  "TRACK_CONTENT_TEMPLATES_ROOT",
];

function normalizePath(value) {
  const resolved = path.resolve(value);
  return process.platform === "win32" ? resolved.toLowerCase() : resolved;
}

function samePath(left, right) {
  return normalizePath(left) === normalizePath(right);
}

function readDotEnv(filePath, cache = null) {
  const key = normalizePath(filePath);
  if (cache?.has(key)) return cache.get(key);
  if (!existsSync(filePath)) {
    const empty = new Map();
    cache?.set(key, empty);
    return empty;
  }
  const values = new Map();
  const contents = readFileSync(filePath, "utf8").replace(/^\uFEFF/u, "");
  for (const sourceLine of contents.split(/\r?\n/u)) {
    const line = sourceLine.trim();
    if (!line || line.startsWith("#")) continue;
    const match = line.match(/^(?:export\s+)?([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(.*)$/u);
    if (!match) continue;
    let value = match[2].trim();
    if ((value.startsWith("\"") && value.endsWith("\"")) || (value.startsWith("'") && value.endsWith("'"))) {
      value = value.slice(1, -1);
    } else {
      value = value.replace(/\s+#.*$/u, "").trim();
    }
    values.set(match[1], value);
  }
  cache?.set(key, values);
  return values;
}

function loadRootEnvironment(root, env, dotEnvCache = null) {
  const envPath = path.join(root, ".env");
  if (env === process.env && existsSync(envPath) && typeof process.loadEnvFile === "function") process.loadEnvFile(envPath);
  const values = readDotEnv(envPath, dotEnvCache);
  // The root .env is the per-worktree source of truth for ports and local paths.
  for (const key of WORKTREE_ENV_KEYS) {
    if (values.has(key) && env[key] === undefined) env[key] = values.get(key);
  }
  return values;
}

function git(cwd, args) {
  return execFileSync("git", ["-C", cwd, ...args], {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
    windowsHide: true,
  }).trim();
}

function parseWorktrees(output) {
  const entries = [];
  let entry = null;
  for (const line of output.split(/\r?\n/u)) {
    if (line.startsWith("worktree ")) {
      if (entry) entries.push(entry);
      entry = { path: line.slice("worktree ".length), prunable: false };
    } else if (entry && line.startsWith("prunable ")) {
      entry.prunable = true;
    }
  }
  if (entry) entries.push(entry);
  return entries.filter((candidate) => !candidate.prunable && existsSync(candidate.path));
}

const CHECKOUT_CONTEXT_CACHE = new Map();

export function clearWorktreeContextCache() {
  CHECKOUT_CONTEXT_CACHE.clear();
}

function checkoutContext(cwd) {
  const cacheKey = normalizePath(cwd);
  if (CHECKOUT_CONTEXT_CACHE.has(cacheKey)) {
    return CHECKOUT_CONTEXT_CACHE.get(cacheKey);
  }
  let root;
  let entries;
  try {
    const listedWorktrees = git(cwd, ["worktree", "list", "--porcelain"]);
    entries = parseWorktrees(listedWorktrees);
    const matchedRoot = entries.find((entry) => samePath(entry.path, cwd))?.path;
    root = path.resolve(matchedRoot || git(cwd, ["rev-parse", "--show-toplevel"]));
  } catch (error) {
    // Packaged installs do not carry .git metadata and act as a single checkout.
    // A source tree with .git metadata must fail closed if Git cannot identify it.
    if (existsSync(path.join(MODULE_ROOT, ".git"))) {
      throw new Error(`Impossible d’identifier les worktrees Git; vérifie que Git est disponible. ${error.message}`);
    }
    const fallback = { root: MODULE_ROOT, primaryRoot: MODULE_ROOT, entries: [{ path: MODULE_ROOT, prunable: false }] };
    CHECKOUT_CONTEXT_CACHE.set(cacheKey, fallback);
    return fallback;
  }
  if (!entries.some((entry) => samePath(entry.path, root))) entries.push({ path: root, prunable: false });
  const primaryRoot = path.resolve(entries[0]?.path || root);
  const resolved = { root, primaryRoot, entries };
  CHECKOUT_CONTEXT_CACHE.set(cacheKey, resolved);
  return resolved;
}

export function resolvePrimaryWorktreeRoot(cwd = process.cwd()) {
  return checkoutContext(cwd).primaryRoot;
}

function stableWorktreeId(root) {
  // FNV-1a is deliberately used here so Rust and Node can derive the same
  // short identity without adding a shared runtime dependency.
  let hash = 0xcbf29ce484222325n;
  for (const byte of Buffer.from(normalizePath(root), "utf8")) {
    hash ^= BigInt(byte);
    hash = BigInt.asUintN(64, hash * 0x100000001b3n);
  }
  return hash.toString(16).padStart(16, "0");
}

function parsePort(value, name) {
  const port = Number(value);
  if (!Number.isInteger(port) || port < 1 || port > 65535) {
    throw new Error(`${name} doit être un port entier entre 1 et 65535.`);
  }
  return port;
}

function portsFromEnv(env) {
  const ports = Object.fromEntries(PORT_KEYS.map((key) => [key, parsePort(env[key] ?? PORT_DEFAULTS[key], key)]));
  if (new Set(Object.values(ports)).size !== PORT_KEYS.length) {
    throw new Error("TRACK_APP_PORT, TRACK_VIDEO_PORT, TRACK_SPEECH_PORT et PROJECT_DOSSIER_PORT doivent être distincts.");
  }
  return ports;
}

function portsFromFile(root, { required = false, isPrimary = false } = {}, dotEnvCache = null) {
  const values = readDotEnv(path.join(root, ".env"), dotEnvCache);
  const configured = PORT_KEYS.filter((key) => values.has(key));
  if (required) {
    const missing = REQUIRED_SECONDARY_KEYS.filter((key) => !values.has(key));
    if (missing.length) {
      throw new Error(`Ce worktree secondaire doit définir dans son .env racine : ${missing.join(", ")}. Aucun port ne sera attribué automatiquement.`);
    }
  } else if (isPrimary && configured.length > 0 && configured.length !== PORT_KEYS.length) {
    throw new Error(`Le profil de ports dans ${path.join(root, ".env")} est incomplet; renseigne les quatre ports ensemble.`);
  }
  if (configured.length === 0 || (!isPrimary && !required && configured.length !== PORT_KEYS.length)) {
    return { ports: { ...PORT_DEFAULTS }, offset: 0, configured: false };
  }
  if (!isPrimary && !values.has("TRACK_HYPERFRAMES_PORT_OFFSET") && required) {
    throw new Error(`TRACK_HYPERFRAMES_PORT_OFFSET manque dans ${path.join(root, ".env")}.`);
  }
  if (!isPrimary && !values.has("TRACK_HYPERFRAMES_PORT_OFFSET")) {
    return { ports: { ...PORT_DEFAULTS }, offset: 0, configured: false };
  }
  const ports = portsFromEnv(Object.fromEntries([...values.entries()]));
  const rawOffset = values.get("TRACK_HYPERFRAMES_PORT_OFFSET") ?? "0";
  const offset = Number(rawOffset);
  if (!/^(?:0|10000|20000|30000|40000)$/u.test(rawOffset)) {
    throw new Error(`TRACK_HYPERFRAMES_PORT_OFFSET doit être 0, 10000, 20000, 30000 ou 40000 dans ${path.join(root, ".env")}.`);
  }
  return { ports, offset, configured: isPrimary || required || configured.length === PORT_KEYS.length };
}

function checkPortAndOffsetConflicts(context, currentPorts, currentOffset, dotEnvCache = null) {
  const profiles = [];
  for (const entry of context.entries) {
    const root = path.resolve(entry.path);
    const isPrimary = samePath(root, context.primaryRoot);
    const isCurrent = samePath(root, context.root);
    const profile = portsFromFile(root, { required: isCurrent && !isPrimary, isPrimary }, dotEnvCache);
    profiles.push({
      root,
      isCurrent,
      configured: profile.configured || isPrimary || isCurrent,
      ports: isCurrent ? currentPorts : profile.ports,
      offset: isCurrent ? currentOffset : profile.offset,
    });
  }
  const hyperframesRange = (offset) => ({ first: 13002 + offset, last: 23001 + offset });
  const overlapsHyperframes = (port, offset) => {
    const range = hyperframesRange(offset);
    return port >= range.first && port <= range.last;
  };
  for (const profile of profiles) {
    if (!profile.configured) continue;
    for (const [name, port] of Object.entries(profile.ports)) {
      if (overlapsHyperframes(port, profile.offset)) {
        throw new Error(`Le port ${port} de ${name} dans ${profile.root} recoupe la plage HyperFrames ${hyperframesRange(profile.offset).first}-${hyperframesRange(profile.offset).last}; choisis un port hors de cette plage.`);
      }
    }
  }
  for (let index = 0; index < profiles.length; index += 1) {
    const current = profiles[index];
    if (!current.configured) continue;
    for (const other of profiles.slice(index + 1)) {
      if (!other.configured) continue;
      for (const [name, port] of Object.entries(current.ports)) {
        const conflict = Object.entries(other.ports).find(([, otherPort]) => otherPort === port);
        if (conflict) {
          throw new Error(`Le port ${port} de ${name} dans ${current.root} est déjà réservé par ${other.root} (${conflict[0]}). Modifie les ports dans le .env racine de l’un des worktrees.`);
        }
        if (overlapsHyperframes(port, other.offset)) {
          const range = hyperframesRange(other.offset);
          throw new Error(`Le port ${port} de ${name} dans ${current.root} recoupe la plage HyperFrames ${range.first}-${range.last} de ${other.root}; choisis un port hors de cette plage.`);
        }
      }
      for (const [name, port] of Object.entries(other.ports)) {
        if (overlapsHyperframes(port, current.offset)) {
          const range = hyperframesRange(current.offset);
          throw new Error(`Le port ${port} de ${name} dans ${other.root} recoupe la plage HyperFrames ${range.first}-${range.last} de ${current.root}; choisis un port hors de cette plage.`);
        }
      }
      if (current.offset === other.offset) {
        throw new Error(`TRACK_HYPERFRAMES_PORT_OFFSET=${current.offset} est déjà utilisé par ${other.root}; choisis un offset distinct dans .env.`);
      }
    }
  }
}

function desktopDataPath(id, isPrimary, env) {
  if (isPrimary) return desktopDataRoot(env);
  const home = env.USERPROFILE || os.homedir();
  return desktopDataRoot({ ...env, TRACK_CONTENT_DESKTOP_DATA_DIR: path.join(home, ".track-content", "worktrees", id, "TrackContent", "Desktop") });
}

function canonicalSharedMediaRoot(checkout, env, isPrimary, dotEnvCache = null) {
  const primaryConfigured = String(readDotEnv(path.join(checkout.primaryRoot, ".env"), dotEnvCache).get("TRACK_CONTENT_MEDIA_ROOT") || "").trim();
  const currentConfigured = String(env.TRACK_CONTENT_MEDIA_ROOT || "").trim();
  const canonicalConfigured = primaryConfigured || (isPrimary ? currentConfigured : "");
  if (canonicalConfigured && !path.isAbsolute(canonicalConfigured)) {
    throw new Error("TRACK_CONTENT_MEDIA_ROOT du worktree principal doit être un chemin absolu partagé.");
  }
  const mediaRoot = path.resolve(canonicalConfigured || path.join(checkout.primaryRoot, "medias"));
  if (currentConfigured) {
    if (!path.isAbsolute(currentConfigured)) {
      throw new Error("TRACK_CONTENT_MEDIA_ROOT doit être un chemin absolu identique dans tous les worktrees.");
    }
    if (!samePath(path.resolve(currentConfigured), mediaRoot)) {
      throw new Error("TRACK_CONTENT_MEDIA_ROOT doit utiliser la même racine partagée que le worktree principal.");
    }
  }
  return mediaRoot;
}

function canonicalSharedTemplatesRoot(checkout, env, isPrimary, dotEnvCache = null) {
  const primaryConfigured = String(readDotEnv(path.join(checkout.primaryRoot, ".env"), dotEnvCache).get("TRACK_CONTENT_TEMPLATES_ROOT") || "").trim();
  const currentConfigured = String(env.TRACK_CONTENT_TEMPLATES_ROOT || "").trim();
  const canonicalConfigured = primaryConfigured || (isPrimary ? currentConfigured : "");
  if (canonicalConfigured && !path.isAbsolute(canonicalConfigured)) {
    throw new Error("TRACK_CONTENT_TEMPLATES_ROOT du worktree principal doit être un chemin absolu partagé.");
  }
  const templatesRoot = path.resolve(canonicalConfigured || path.join(checkout.primaryRoot, "templates-hub"));
  if (currentConfigured) {
    if (!path.isAbsolute(currentConfigured)) {
      throw new Error("TRACK_CONTENT_TEMPLATES_ROOT doit être un chemin absolu identique dans tous les worktrees.");
    }
    if (!samePath(path.resolve(currentConfigured), templatesRoot)) {
      throw new Error("TRACK_CONTENT_TEMPLATES_ROOT doit utiliser la même racine partagée que le worktree principal.");
    }
  }
  return templatesRoot;
}

export function initializeWorktreeRuntime({ cwd = process.cwd(), env = process.env } = {}) {
  const dotEnvCache = new Map();
  const checkout = checkoutContext(cwd);
  const inheritedSchedulerDir = env.TRACK_RESOURCE_SCHEDULER_DIR;
  const rootEnv = loadRootEnvironment(checkout.root, env, dotEnvCache);
  const isPrimary = samePath(checkout.root, checkout.primaryRoot);
  if (!isPrimary) {
    const missing = REQUIRED_SECONDARY_KEYS.filter((key) => !rootEnv.has(key));
    if (missing.length) throw new Error(`Ajoute ces valeurs explicites au .env de ${checkout.root} : ${missing.join(", ")}. Aucun port libre ne sera choisi automatiquement.`);
  }

  const ports = portsFromEnv(env);
  const rawOffset = String(env.TRACK_HYPERFRAMES_PORT_OFFSET ?? "0");
  const offset = Number(rawOffset);
  if (!/^(?:0|10000|20000|30000|40000)$/u.test(rawOffset)) {
    throw new Error("TRACK_HYPERFRAMES_PORT_OFFSET doit être 0, 10000, 20000, 30000 ou 40000.");
  }
  if (!isPrimary && offset === 0) throw new Error("Un worktree secondaire doit avoir son propre TRACK_HYPERFRAMES_PORT_OFFSET dans son .env.");
  checkPortAndOffsetConflicts(checkout, ports, offset, dotEnvCache);

  const id = stableWorktreeId(checkout.root);
  const desktopDataDir = desktopDataPath(id, isPrimary, env);
  const projectRoot = path.join(checkout.primaryRoot, "project");
  const mediaRoot = canonicalSharedMediaRoot(checkout, env, isPrimary, dotEnvCache);
  const templatesRoot = canonicalSharedTemplatesRoot(checkout, env, isPrimary, dotEnvCache);
  const primarySchedulerDir = readDotEnv(path.join(checkout.primaryRoot, ".env"), dotEnvCache).get("TRACK_RESOURCE_SCHEDULER_DIR");
  const configuredSchedulerDir = primarySchedulerDir || (isPrimary ? inheritedSchedulerDir : undefined);
  const schedulerDir = configuredSchedulerDir
    ? path.resolve(checkout.primaryRoot, configuredSchedulerDir)
    : path.join(checkout.primaryRoot, "work", "resource-scheduler");
  Object.assign(env, {
    TRACK_WORKTREE_ID: id,
    TRACK_WORKTREE_IS_PRIMARY: isPrimary ? "1" : "0",
    TRACK_CONTENT_DESKTOP_DATA_DIR: desktopDataDir,
    TRACK_CONTENT_PROJECT_ROOT: projectRoot,
    TRACK_CONTENT_MEDIA_ROOT: mediaRoot,
    TRACK_CONTENT_TEMPLATES_ROOT: templatesRoot,
    TRACK_RESOURCE_SCHEDULER_DIR: schedulerDir,
    TRACK_HYPERFRAMES_PORT_OFFSET: String(offset),
    TRACK_APP_PORT: String(ports.TRACK_APP_PORT),
    TRACK_VIDEO_PORT: String(ports.TRACK_VIDEO_PORT),
    TRACK_SPEECH_PORT: String(ports.TRACK_SPEECH_PORT),
    PROJECT_DOSSIER_PORT: String(ports.PROJECT_DOSSIER_PORT),
    VITE_TRACK_SPEECH_PORT: String(ports.TRACK_SPEECH_PORT),
    VITE_TRACK_APP_PORT: String(ports.TRACK_APP_PORT),
    TRACK_APP_URL: `http://127.0.0.1:${ports.TRACK_APP_PORT}`,
    TRACK_ALLOWED_ORIGINS: `http://localhost:${ports.TRACK_APP_PORT},http://127.0.0.1:${ports.TRACK_APP_PORT}`,
  });
  return {
    root: checkout.root,
    primaryRoot: checkout.primaryRoot,
    isPrimary,
    id,
    ports,
    projectRoot,
    mediaRoot,
    templatesRoot,
    hyperframesPortOffset: offset,
    desktopDataDir,
    schedulerDir,
  };
}
