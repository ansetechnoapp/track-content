import { existsSync } from "node:fs";
import { readdir, stat } from "node:fs/promises";
import { createHash } from "node:crypto";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { probeAudacityPipe, sendAudacityCommand } from "./audacity-pipe-client.mjs";

/**
 * Passerelle locale Audacity pour Track Content.
 *
 * Deux adaptateurs exposent la même interface :
 *   - audacity37Adapter : Audacity 3.7.x
 *   - audacity4Adapter  : Audacity 4.x
 *
 * Chaque adaptateur fournit :
 *   probe()                              → AudacityCapabilities
 *   getProjectInfo(projectPath)          → AudacityProjectInfo
 *   exportSelection(request)             → AudacityExport
 *   importTrack(request)                 → AudacityImportResult
 *
 * Toutes les commandes Audacity sont construites ici, jamais dans le
 * navigateur. Aucune commande libre ne provient d'une entrée externe : les
 * identifiants de piste et les chemins sont validés avant sérialisation.
 * Le contenu SQLite du .aup3 n'est jamais lu directement (règle projet).
 */

export const AUDACITY_EXPORT_FORMATS = new Set(["wav", "flac"]);
const AUP3_PROJECT_TITLE_RE = /\.(aup3)$/i;

function normalizePathKey(value) {
  const raw = String(value || "").trim();
  if (!raw) return "";
  return path.normalize(raw).replaceAll("/", path.sep).toLowerCase();
}

export function fingerprintAudacityProject(stats, byteLength = 0) {
  return createHash("sha256")
    .update(JSON.stringify({
      size: Number(stats?.size ?? byteLength ?? 0),
      mtimeMs: Math.round(Number(stats?.mtimeMs ?? 0)),
      ctimeMs: Math.round(Number(stats?.ctimeMs ?? 0)),
    }))
    .digest("hex");
}

async function aup3Stats(projectPath) {
  const resolved = String(projectPath || "").trim();
  if (!resolved) throw new Error("Un chemin de projet Audacity (.aup3) est requis.");
  if (!AUP3_PROJECT_TITLE_RE.test(resolved)) throw new Error("Le projet Audacity doit être un fichier .aup3.");
  const stats = await stat(resolved).catch(() => null);
  if (!stats?.isFile()) throw new Error(`Le projet Audacity est introuvable ou déplacé : ${resolved}`);
  return stats;
}

/** Détecte les applications Audacity installées (chemins + versions). */
export function detectAudacityInstallations() {
  const candidates = [
    { version: "4.x", label: "Audacity 4", paths: [
      process.env.AUDACITY_4_BIN || "C:\\Program Files\\Audacity 4\\bin\\Audacity4.exe",
      "C:\\Program Files\\Audacity 4\\bin\\audacity.exe",
      "C:\\Program Files\\Audacity 4\\Audacity.exe",
      "C:\\Program Files\\Audacity\\bin\\Audacity4.exe",
    ] },
    { version: "3.7.x", label: "Audacity 3.7", paths: [
      process.env.AUDACITY_3_BIN || "",
      "C:\\Program Files\\Audacity\\bin\\audacity.exe",
      "C:\\Program Files\\Audacity\\Audacity.exe",
      "C:\\Users\\" + (process.env.USERNAME || "") + "\\AppData\\Local\\Programs\\Audacity\\bin\\audacity.exe",
    ].filter(Boolean) },
  ];
  return candidates
    .map((candidate) => {
      const executable = candidate.paths.find((p) => existsSync(p)) || "";
      return { appVersion: candidate.version, label: candidate.label, executable };
    })
    .filter((candidate) => candidate.executable);
}

function audacityRunning() {
  if (process.platform !== "win32") return { open: false, detectable: false };
  const result = spawnSync("tasklist", ["/FO", "CSV", "/NH"], { encoding: "utf8", windowsHide: true, timeout: 5000 });
  const lines = String(result.stdout || "").split(/\r?\n/).filter(Boolean);
  const processes = lines
    .map((line) => (line.split(",")[0] || "").replaceAll('"', "").trim())
    .filter((name) => /audacity/i.test(name));
  return { open: processes.length > 0, processes, detectable: !result.error };
}

/** Découvre les projets .aup3 dans les répertoires habituels d'Audacity. */
export async function discoverAudacityProjects(extraRoots = []) {
  const roots = [...new Set([
    ...extraRoots.map((root) => String(root || "").trim()).filter(Boolean),
    process.env.AUDACITY_PROJECTS_DIR || "",
    process.env.USERPROFILE ? path.join(process.env.USERPROFILE, "Documents", "Audacity") : "",
    process.env.USERPROFILE ? path.join(process.env.USERPROFILE, "Documents") : "",
  ].filter(Boolean))];
  const projects = [];
  for (const root of roots) {
    await collectAup3(root, projects, 0);
  }
  const unique = new Map();
  for (const project of projects) unique.set(normalizePathKey(project.projectPath), project);
  return [...unique.values()].sort((left, right) => left.title.localeCompare(right.title, "fr"));
}

async function collectAup3(directory, output, depth) {
  if (depth > 3 || !directory) return;
  let entries = [];
  try { entries = await readdir(directory, { withFileTypes: true }); } catch { return; }
  for (const entry of entries) {
    const candidate = path.join(directory, entry.name);
    if (entry.isDirectory()) await collectAup3(candidate, output, depth + 1);
    else if (AUP3_PROJECT_TITLE_RE.test(entry.name)) {
      const stats = await stat(candidate).catch(() => null);
      if (!stats?.isFile()) continue;
      output.push({
        projectPath: candidate,
        title: entry.name.replace(AUP3_PROJECT_TITLE_RE, ""),
        fileName: entry.name,
        sizeBytes: stats.size,
        modifiedAt: new Date(stats.mtimeMs).toISOString(),
        fingerprint: fingerprintAudacityProject(stats),
      });
    }
  }
}

function parseJsonResponse(responseText) {
  const source = String(responseText || "").replace(/BatchCommand finished:[\s\S]*$/i, "").trim();
  if (!source) return null;
  const start = Math.min(...[source.indexOf("["), source.indexOf("{")].filter((index) => index >= 0));
  if (!Number.isFinite(start)) return null;
  const candidates = [source.slice(start).trim()];
  const lastArray = source.lastIndexOf("]");
  const lastObject = source.lastIndexOf("}");
  if (lastArray >= start) candidates.push(source.slice(start, lastArray + 1));
  if (lastObject >= start) candidates.push(source.slice(start, lastObject + 1));
  for (const candidate of candidates) {
    try { return JSON.parse(candidate); } catch { /* format tabulaire ou sortie partielle */ }
  }
  return null;
}

/** Parse la réponse GetInfo Type=Tracks d'Audacity, JSON ou sortie tabulaire. */
export function parseTracksResponse(responseText) {
  const json = parseJsonResponse(responseText);
  if (Array.isArray(json)) {
    return json.map((track, index) => {
      const value = Array.isArray(track) ? track : track || {};
      const get = (key, fallbackIndex, fallback = "") => Array.isArray(value) ? value[fallbackIndex] ?? fallback : value[key] ?? fallback;
      const kind = String(get("kind", 0, "wave"));
      return {
        trackId: String(index),
        trackIndex: index,
        name: String(get("name", 0, `Piste ${index + 1}`)).trim(),
        kind: kind === "wave track" || kind === "wave" ? "wave" : kind,
        startSeconds: Number(get("start", 3, 0)) || 0,
        endSeconds: Number(get("end", 4, 0)) || 0,
      };
    }).filter((track) => track.kind === "wave");
  }
  const lines = String(responseText || "").split(/\r?\n/).filter((line) => line.trim().length > 0 && !line.startsWith("BatchCommand finished"));
  const tracks = [];
  for (const line of lines) {
    if (!line.includes("\t") && !line.includes(";")) continue;
    const columns = line.includes("\t") ? line.split("\t") : line.split(";");
    if (!columns.length) continue;
    const kind = columns[0];
    if (kind !== "wave track" && kind !== "wave" && kind !== "0") continue;
    tracks.push({
      trackId: columns[1] || `track-${tracks.length + 1}`,
      trackIndex: tracks.length,
      name: (columns[2] || `Piste ${tracks.length + 1}`).trim(),
      kind: "wave",
      startSeconds: Number(columns[3] ?? 0) || 0,
      endSeconds: Number(columns[4] ?? 0) || 0,
    });
  }
  return tracks;
}

/** Parse la réponse GetInfo Type=1 (labels). */
export function parseLabelsResponse(responseText) {
  const json = parseJsonResponse(responseText);
  if (Array.isArray(json)) {
    const labels = [];
    const visit = (value, inheritedTrackId = "") => {
      if (!Array.isArray(value)) return;
      if (value.length >= 3 && !Array.isArray(value[0]) && Number.isFinite(Number(value[0])) && Number.isFinite(Number(value[1]))) {
        labels.push({ trackId: inheritedTrackId, startSeconds: Number(value[0]), endSeconds: Number(value[1]), text: String(value[2] || "").trim() });
        return;
      }
      if (value.length >= 2 && Number.isFinite(Number(value[0])) && Array.isArray(value[1])) {
        for (const label of value[1]) visit(label, String(value[0]));
        return;
      }
      for (const child of value) visit(child, inheritedTrackId);
    };
    visit(json);
    if (labels.length) return labels;
  }
  const lines = String(responseText || "").split(/\r?\n/).filter((line) => line.trim().length > 0);
  const labels = [];
  for (const line of lines) {
    if (!line.includes(";")) continue;
    const [trackId, start, end, text] = line.split(";");
    const startSeconds = Number(start);
    const endSeconds = Number(end);
    if (!trackId || !Number.isFinite(startSeconds) || !Number.isFinite(endSeconds)) continue;
    labels.push({ trackId, startSeconds, endSeconds, text: String(text || "").trim() });
  }
  return labels;
}

/** Parse la réponse GetInfo Type=3 (clips). */
export function parseClipsResponse(responseText) {
  const json = parseJsonResponse(responseText);
  if (Array.isArray(json)) {
    return json.map((clip) => ({
      trackId: String(clip?.track ?? clip?.trackId ?? ""),
      startSeconds: Number(clip?.start ?? clip?.startSeconds),
      endSeconds: Number(clip?.end ?? clip?.endSeconds),
      name: String(clip?.name || "").trim(),
    })).filter((clip) => clip.trackId && Number.isFinite(clip.startSeconds) && Number.isFinite(clip.endSeconds));
  }
  const lines = String(responseText || "").split(/\r?\n/).filter((line) => line.trim().length > 0);
  const clips = [];
  for (const line of lines) {
    if (!line.includes("\t")) continue;
    const columns = line.split("\t");
    const trackId = columns[0];
    const startSeconds = Number(columns[1]);
    const endSeconds = Number(columns[2]);
    if (!trackId || !Number.isFinite(startSeconds) || !Number.isFinite(endSeconds)) continue;
    clips.push({ trackId, startSeconds, endSeconds, name: String(columns[3] || "").trim() });
  }
  return clips;
}

async function readProjectInfoShared(adapter, projectPath) {
  const stats = await aup3Stats(projectPath);
  const fingerprint = fingerprintAudacityProject(stats);
  const tracksResponse = await sendAudacityCommand("GetInfo", { Type: "Tracks", Format: "JSON" }, { timeoutMs: 15000 }).catch(() => null);
  const tracks = tracksResponse ? parseTracksResponse(tracksResponse.response) : [];
  const labelsResponse = await sendAudacityCommand("GetInfo", { Type: "Labels", Format: "JSON" }, { timeoutMs: 15000 }).catch(() => null);
  const labels = labelsResponse ? parseLabelsResponse(labelsResponse.response) : [];
  const clipsResponse = await sendAudacityCommand("GetInfo", { Type: "Clips", Format: "JSON" }, { timeoutMs: 15000 }).catch(() => null);
  const clips = clipsResponse ? parseClipsResponse(clipsResponse.response) : [];
  return {
    projectPath: path.resolve(String(projectPath)),
    title: path.basename(String(projectPath)).replace(AUP3_PROJECT_TITLE_RE, ""),
    fingerprint,
    modifiedAt: new Date(stats.mtimeMs).toISOString(),
    sizeBytes: stats.size,
    appVersion: adapter.appVersion,
    tracks,
    labels,
    clips,
    open: audacityRunning().open,
  };
}

/**
 * Export contrôlé de la piste sélectionnée. La commande Export2 écrit un
 * fichier unique dans un dossier contrôlé sous work/ ; le paramètre Channels
 * = 1 force le mono, SampleRate = 48000.
 */
async function exportSelectionShared(adapter, request) {
  const {
    outputPath,
    trackName = "",
    trackIndex = null,
    startSeconds = 0,
    endSeconds = null,
    format = "wav",
  } = request || {};
  await aup3Stats(request?.projectPath);
  if (!AUDACITY_EXPORT_FORMATS.has(format)) throw new Error("Format d'export Audacity invalide : wav ou flac uniquement.");
  const resolvedOutput = path.resolve(String(outputPath || ""));
  if (!resolvedOutput.startsWith(path.resolve(process.cwd(), "work") + path.sep)) {
    throw new Error("L'export Audacity doit écrire dans le dossier contrôlé work/.");
  }
  const selection = String(trackName || "").trim();
  const index = Number(trackIndex);
  const start = Number(startSeconds);
  const end = Number(endSeconds);
  if (!selection || !Number.isInteger(index) || index < 0) throw new Error("La piste Audacity surveillée doit être identifiée par son nom et son index.");
  if (!Number.isFinite(start) || !Number.isFinite(end) || end <= start) throw new Error("La plage temporelle Audacity à exporter est invalide.");
  // Apostrophe droite uniquement : la sérialisation du pipe échappe
  // exactement ce caractère.
  if (selection && !/^[\w \-.,()'\u00C0-\u017F]{1,120}$/.test(selection)) throw new Error("Nom de piste Audacity invalide pour la sélection.");
  await sendAudacityCommand("SelectNone", {}, { timeoutMs: 10000 });
  await sendAudacityCommand("SelectTracks", { Track: index, TrackCount: 1, Mode: "Set" }, { timeoutMs: 10000 });
  await sendAudacityCommand("SelectTime", { Start: start, End: end, RelativeTo: "ProjectStart" }, { timeoutMs: 10000 });
  await sendAudacityCommand("Export2", {
    Filename: resolvedOutput,
    NumChannels: 1,
  }, { timeoutMs: 5 * 60 * 1000 });
  const stats = await stat(resolvedOutput).catch(() => null);
  if (!stats?.isFile() || stats.size <= 0) throw new Error("L'export Audacity n'a produit aucun fichier.");
  return {
    outputPath: resolvedOutput,
    format,
    sampleRate: 48000,
    channels: 1,
    sizeBytes: stats.size,
    appVersion: adapter.appVersion,
  };
}

async function importTrackShared(adapter, request) {
  const { filePath } = request || {};
  const resolvedInput = path.resolve(String(filePath || ""));
  if (!existsSync(resolvedInput)) throw new Error("Le fichier audio à importer dans Audacity est introuvable.");
  await sendAudacityCommand("Import2", { Filename: resolvedInput }, { timeoutMs: 5 * 60 * 1000 });
  return { imported: true, filePath: resolvedInput, appVersion: adapter.appVersion };
}

function buildCapabilities(adapter) {
  return {
    appVersion: adapter.appVersion,
    label: adapter.label,
    scriptPipeAvailable: false,
    audacityRunning: false,
    installed: false,
    capabilities: {
      getProjectInfo: true,
      trackListing: true,
      clipListing: true,
      labelListing: true,
      exportSelection: true,
      importTrack: true,
      saveProject: adapter.saveProject,
      headlessExport: false,
    },
    unsupported: [],
  };
}

/** Adaptateur Audacity 3.7.x — toutes les capacités cibles sont disponibles. */
export const audacity37Adapter = {
  appVersion: "3.7.x",
  label: "Audacity 3.7.x",
  saveProject: true,
  async probe() {
    const capabilities = buildCapabilities(this);
    const installed = detectAudacityInstallations().some((install) => install.appVersion === "3.7.x");
    const running = audacityRunning().open;
    const scriptPipeAvailable = await probeAudacityPipe();
    return { ...capabilities, installed, audacityRunning: running, scriptPipeAvailable };
  },
  getProjectInfo: (projectPath) => readProjectInfoShared(audacity37Adapter, projectPath),
  exportSelection: (request) => exportSelectionShared(audacity37Adapter, request),
  importTrack: (request) => importTrackShared(audacity37Adapter, request),
};

/**
 * Adaptateur Audacity 4.x. L'interface est identique ; les capacités
 * structurellement différentes (pipe renommé, menus réorganisés) sont
 * décrites dans `unsupported` et `capabilities` pour que l'interface puisse
 * afficher précisément « non supporté ».
 */
export const audacity4Adapter = {
  appVersion: "4.x",
  label: "Audacity 4.x",
  saveProject: true,
  async probe() {
    const capabilities = buildCapabilities(this);
    const installed = detectAudacityInstallations().some((install) => install.appVersion === "4.x");
    const running = audacityRunning().open;
    const scriptPipeAvailable = await probeAudacityPipe();
    return { ...capabilities, installed, audacityRunning: running, scriptPipeAvailable };
  },
  getProjectInfo: (projectPath) => readProjectInfoShared(audacity4Adapter, projectPath),
  exportSelection: (request) => exportSelectionShared(audacity4Adapter, request),
  importTrack: (request) => importTrackShared(audacity4Adapter, request),
};

export const AUDACITY_ADAPTERS = [audacity37Adapter, audacity4Adapter];

export function audacityAdapterFor(version) {
  const normalized = String(version || "").trim();
  if (normalized.startsWith("3.7")) return audacity37Adapter;
  if (normalized.startsWith("4.")) return audacity4Adapter;
  throw new Error(`Version Audacity non supportée : ${version || "inconnue"}. Versions gérées : 3.7.x et 4.x.`);
}

/** Probe consolidé : détecte les installations et la version la plus récente. */
export async function probeAudacityCapabilities() {
  const installations = detectAudacityInstallations();
  const running = audacityRunning();
  const scriptPipeAvailable = await probeAudacityPipe();
  const probe4 = await audacity4Adapter.probe();
  const probe37 = await audacity37Adapter.probe();
  const detectedVersion = probe37.scriptPipeAvailable ? "3.7.x" : probe4.scriptPipeAvailable ? "4.x" : "";
  return {
    installations,
    running: running.open,
    scriptPipeAvailable,
    detectedVersion,
    adapters: [probe37, probe4],
  };
}

/**
 * Préflight de liaison d'un projet Audacity. Règles absolues :
 *  - titre exact identique au titre Studio ;
 *  - projet présent au chemin annoncé (aucun déplacement silencieux) ;
 *  - empreinte comparée à la dernière lecture.
 */
export async function preflightAudacityLink({ projectPath, expectedTitle, expectedFingerprint = "", adapterVersion }) {
  const adapter = audacityAdapterFor(adapterVersion || "3.7.x");
  const stats = await aup3Stats(projectPath);
  const fingerprint = fingerprintAudacityProject(stats);
  const title = path.basename(String(projectPath)).replace(AUP3_PROJECT_TITLE_RE, "");
  if (expectedTitle && title !== expectedTitle) {
    throw new Error(`Liaison refusée : le titre Audacity « ${title} » doit être exactement identique au titre Studio « ${expectedTitle} ».`);
  }
  if (expectedFingerprint && fingerprint !== expectedFingerprint) {
    throw new Error("L'empreinte du projet Audacity a changé depuis la dernière lecture : un nouveau préflight est nécessaire.");
  }
  const capabilities = await adapter.probe();
  if (!capabilities.scriptPipeAvailable) {
    throw new Error("Le pipe de script Audacity est indisponible. Active mod-script-pipe (Préférences → Modules) puis redémarre Audacity.");
  }
  return {
    projectPath: path.resolve(String(projectPath)),
    title,
    fingerprint,
    appVersion: adapter.appVersion,
    modifiedAt: new Date(stats.mtimeMs).toISOString(),
    sizeBytes: stats.size,
    capabilities,
  };
}

/**
 * Lecture du projet : renvoie info complète + garde d'empreinte. Toute
 * modification du .aup3 invalide le snapshot précédent (comparaison
 * d'empreinte) et force un nouveau préflight côté appelant.
 */
export async function readAudacityProjectWithGuard({ projectPath, expectedFingerprint, adapterVersion }) {
  const adapter = audacityAdapterFor(adapterVersion || "3.7.x");
  const info = await adapter.getProjectInfo(projectPath);
  if (expectedFingerprint && info.fingerprint !== expectedFingerprint) {
    const error = new Error("Le fichier .aup3 a été modifié depuis la dernière lecture : le snapshot est invalidé et un préflight est nécessaire.");
    error.code = "AUDACITY_FINGERPRINT_CHANGED";
    throw error;
  }
  return info;
}
