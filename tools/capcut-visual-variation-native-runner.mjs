import { mkdir, readFile, realpath, rename, stat, statfs, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { createHash, randomUUID } from "node:crypto";
import { spawn, spawnSync } from "node:child_process";
import { DatabaseSync } from "node:sqlite";
import ffmpegStatic from "ffmpeg-static";
import { parseFfmpegFilterNames } from "./ffmpeg-capabilities.mjs";
import { capcutRunning } from "./capcut-control-service.mjs";
import {
  applyHorizontalMirror,
  commitVisualVariationAppend,
  createVisualVariationRender,
  getVisualVariationRender,
  inspectVisualVariationProject,
  readVisualVariationOutput,
  rollbackVisualVariationAppend,
  selectVisualMedia,
  timelineFiles,
} from "./capcut-visual-variation-service.mjs";
import { getResourceSchedulerStatus, withResourceLease } from "./resource-scheduler.mjs";

const MAX_MEDIA_IDS = 500;
const MAX_WAIT_MS = 30 * 60 * 1000;
const RENDER_MEMORY_MIB = 3072;
const RENDER_CPU_THREADS = 2;
const WATCHER_POLL_MS = 5000;
const WATCHER_STOP_POLL_MS = 100;
const WATCHER_RESOURCE_WAIT_MS = 10 * 60 * 1000;
const WATCHER_WRITE_RESOURCES = Object.freeze({ profile: "write", memoryMiB: 768, cpuThreads: 1, locks: ["capcut-write"] });
const RECIPES = new Set(["reframe-soft", "warm", "cool", "soft-contrast"]);
const FILTERS_BY_RECIPE = Object.freeze({
  "reframe-soft": ["scale", "crop"],
  warm: ["scale", "crop", "hue", "colorbalance"],
  cool: ["scale", "crop", "hue", "colorbalance"],
  "soft-contrast": ["scale", "crop", "eq"],
});

const sleep = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds));
const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");

export function parseArgs(argv) {
  const allowed = new Set(["action", "project-id", "draft-id", "project-title", "media-ids", "recipe-id", "desired-horizontal", "target-action"]);
  const values = {};
  for (let index = 0; index < argv.length; index += 2) {
    const flag = argv[index];
    const value = argv[index + 1];
    if (!flag?.startsWith("--") || !allowed.has(flag.slice(2)) || value === undefined || value.startsWith("--")) {
      throw new Error("Options refusées : utilisez uniquement les options déclarées pour visual-variation.");
    }
    const key = flag.slice(2);
    if (Object.hasOwn(values, key)) throw new Error(`Option répétée : ${flag}.`);
    values[key] = value;
  }
  if (!["inspect", "preflight", "mirror", "render", "watch-status", "watch-start", "watch-stop"].includes(values.action)) throw new Error("action doit être inspect, preflight, mirror, render, watch-status, watch-start ou watch-stop.");
  for (const key of ["project-id", "draft-id", "project-title"]) {
    if (!String(values[key] || "").trim()) throw new Error(`${key} est obligatoire.`);
  }
  if (values["project-id"].length > 150 || values["draft-id"].length > 200 || values["project-title"].length > 120) {
    throw new Error("Le contexte du projet dépasse une limite autorisée.");
  }
  if (!Object.hasOwn(values, "recipe-id") && !["watch-status", "watch-start", "watch-stop"].includes(values.action)) values["recipe-id"] = "reframe-soft";
  if (Object.hasOwn(values, "recipe-id") && !RECIPES.has(values["recipe-id"])) throw new Error("Recette de variation inconnue.");
  if (!Object.hasOwn(values, "desired-horizontal") && !["watch-status", "watch-start", "watch-stop"].includes(values.action)) values["desired-horizontal"] = "true";
  if (Object.hasOwn(values, "desired-horizontal") && !["true", "false"].includes(values["desired-horizontal"])) throw new Error("desired-horizontal doit être true ou false.");
  if (!Object.hasOwn(values, "target-action") && values.action === "preflight") values["target-action"] = "render";
  if (Object.hasOwn(values, "target-action") && !["render", "mirror"].includes(values["target-action"])) throw new Error("target-action doit être render ou mirror.");
  if (["watch-status", "watch-stop"].includes(values.action)
    && ["media-ids", "recipe-id", "desired-horizontal", "target-action"].some((key) => Object.hasOwn(values, key))) {
    throw new Error(`${values.action} n’accepte aucun paramètre de traitement visuel.`);
  }
  if (values.action === "watch-start" && ["recipe-id", "desired-horizontal", "target-action"].some((key) => Object.hasOwn(values, key))) {
    throw new Error("watch-start n’accepte que le projet lié et la sélection explicite des médias.");
  }
  values["media-ids"] ||= "[]";
  return values;
}

export function parseMediaIds(raw) {
  let values;
  try { values = JSON.parse(raw); } catch { throw new Error("media-ids doit être un tableau JSON d’identifiants CapCut."); }
  if (!Array.isArray(values) || values.length > MAX_MEDIA_IDS || values.some((value) => typeof value !== "string" || !value.trim() || value.length > 200)) {
    throw new Error(`media-ids doit contenir au plus ${MAX_MEDIA_IDS} identifiants texte valides.`);
  }
  return [...new Set(values.map((value) => value.trim()))];
}

export function desktopDataRoot(env = process.env) {
  const localAppData = String(env.LOCALAPPDATA || "").trim();
  const expected = localAppData ? path.resolve(localAppData, "TrackContent", "Desktop") : "";
  const configured = String(env.TRACK_CONTENT_DESKTOP_DATA_DIR || "").trim();
  if (!configured || !path.isAbsolute(configured)) throw new Error("TRACK_CONTENT_DESKTOP_DATA_DIR doit désigner les données locales Desktop.");
  const resolved = path.resolve(configured);
  if (expected && path.normalize(resolved).toLowerCase() !== path.normalize(expected).toLowerCase()) {
    throw new Error(`Le stockage Desktop configuré doit correspondre à ${expected}.`);
  }
  return resolved;
}

export function verifyNativeProjectLink({ dataRoot, projectId, draftId, projectTitle, ownerProjectId = "" }) {
  if (ownerProjectId && ownerProjectId !== projectId) throw new Error("projectId reçu du registre et projectId de la demande ne correspondent pas.");
  const databasePath = path.join(dataRoot, "track-content.db");
  const database = new DatabaseSync(databasePath, { readOnly: true });
  try {
    const row = database.prepare(`
      SELECT p.project_id, p.title, l.draft_id, l.studio_title, l.capcut_title
      FROM projects p
      JOIN capcut_links l ON l.project_id = p.project_id
      WHERE p.project_id = ? AND p.archived_at_ms IS NULL
    `).get(projectId);
    if (!row) throw new Error(`Le projet natif ${projectId} n’existe pas, est archivé ou ne possède pas de liaison CapCut.`);
    if (row.draft_id !== draftId) throw new Error("draftId refusé : il ne correspond pas à la liaison unique du projet actif.");
    if (row.title !== projectTitle || row.studio_title !== projectTitle || row.capcut_title !== projectTitle) {
      throw new Error("La variation exige le titre Studio et le titre CapCut strictement identiques au contexte natif.");
    }
    return { projectId: row.project_id, draftId: row.draft_id, title: row.title };
  } finally {
    database.close();
  }
}

const WATCHER_SCHEMA = `
  CREATE TABLE IF NOT EXISTS visual_variation_watchers (
    project_id TEXT PRIMARY KEY REFERENCES projects(project_id) ON DELETE CASCADE,
    watcher_id TEXT NOT NULL UNIQUE,
    draft_id TEXT NOT NULL,
    project_title TEXT NOT NULL,
    media_ids_json TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 0 CHECK (enabled IN (0,1)),
    status TEXT NOT NULL DEFAULT 'stopped',
    last_source_fingerprint TEXT NOT NULL DEFAULT '',
    pending_fingerprint TEXT NOT NULL DEFAULT '',
    stable_count INTEGER NOT NULL DEFAULT 0,
    last_operation_id TEXT,
    last_result_json TEXT,
    approval_id TEXT,
    approved_at_ms INTEGER,
    error TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
  );
  CREATE INDEX IF NOT EXISTS visual_variation_watchers_enabled
    ON visual_variation_watchers(enabled, updated_at_ms);
  CREATE TABLE IF NOT EXISTS visual_variation_watcher_service (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    owner_token TEXT NOT NULL,
    worker_pid INTEGER NOT NULL,
    heartbeat_at_ms INTEGER NOT NULL
  );
`;

export function ensureVisualVariationWatcherSchemaAt(dataRoot) {
  const database = new DatabaseSync(path.join(dataRoot, "track-content.db"));
  try {
    database.exec("PRAGMA foreign_keys=ON;");
    database.exec(WATCHER_SCHEMA);
  } finally {
    database.close();
  }
}

function readWatcherRow(database, projectId) {
  return database.prepare(`
    SELECT project_id,watcher_id,draft_id,project_title,media_ids_json,enabled,status,
           last_source_fingerprint,pending_fingerprint,stable_count,last_operation_id,
           last_result_json,approval_id,approved_at_ms,error,created_at_ms,updated_at_ms
    FROM visual_variation_watchers WHERE project_id=?
  `).get(projectId) || null;
}

function publicWatcherRow(row) {
  if (!row) return null;
  let mediaIds = [];
  let lastResult = null;
  try { mediaIds = JSON.parse(row.media_ids_json); } catch { /* Corruption is surfaced below. */ }
  try { lastResult = row.last_result_json ? JSON.parse(row.last_result_json) : null; } catch { /* Corruption is surfaced below. */ }
  return {
    watcherId: row.watcher_id,
    projectId: row.project_id,
    draftId: row.draft_id,
    projectTitle: row.project_title,
    mediaIds,
    enabled: Boolean(row.enabled),
    status: row.status,
    lastSourceFingerprint: row.last_source_fingerprint,
    pendingFingerprint: row.pending_fingerprint,
    stableCount: Number(row.stable_count) || 0,
    lastOperationId: row.last_operation_id || "",
    lastResult,
    approvalId: row.approval_id || "",
    approvedAtMs: row.approved_at_ms ?? null,
    error: row.error || "",
    createdAtMs: Number(row.created_at_ms) || 0,
    updatedAtMs: Number(row.updated_at_ms) || 0,
  };
}

export function readVisualVariationWatcherAt(dataRoot, projectId) {
  ensureVisualVariationWatcherSchemaAt(dataRoot);
  const database = new DatabaseSync(path.join(dataRoot, "track-content.db"), { readOnly: true });
  try { return publicWatcherRow(readWatcherRow(database, projectId)); }
  finally { database.close(); }
}

export function configureVisualVariationWatcherAt(dataRoot, context, mediaIds, approval) {
  ensureVisualVariationWatcherSchemaAt(dataRoot);
  const database = new DatabaseSync(path.join(dataRoot, "track-content.db"));
  const now = Date.now();
  const watcherId = `visual-watcher-${randomUUID()}`;
  const mediaIdsJson = JSON.stringify([...new Set(mediaIds)].sort());
  try {
    database.exec("BEGIN IMMEDIATE;");
    const previous = readWatcherRow(database, context.projectId);
    if (previous?.enabled && (previous.draft_id !== context.draftId
      || previous.project_title !== context.title
      || previous.media_ids_json !== mediaIdsJson)) {
      throw new Error("Arrête la surveillance visuelle existante avant de modifier sa liaison ou sa sélection de médias.");
    }
    if (previous?.status === "stopping") {
      throw new Error("L’arrêt de la surveillance visuelle est encore en attente; attends sa fin avant de la redémarrer.");
    }
    const unchanged = previous
      && previous.draft_id === context.draftId
      && previous.project_title === context.title
      && previous.media_ids_json === mediaIdsJson;
    if (unchanged && previous.enabled) {
      database.exec("COMMIT;");
      return publicWatcherRow(previous);
    }
    const lastFingerprint = unchanged ? previous.last_source_fingerprint : "";
    const status = unchanged && previous.enabled ? previous.status : "watching";
    database.prepare(`
      INSERT INTO visual_variation_watchers(
        project_id,watcher_id,draft_id,project_title,media_ids_json,enabled,status,
        last_source_fingerprint,pending_fingerprint,stable_count,last_operation_id,
        last_result_json,approval_id,approved_at_ms,error,created_at_ms,updated_at_ms
      ) VALUES(?,?,?,?,?,1,?,?, '',0,?,?,?,?, '',?,?)
      ON CONFLICT(project_id) DO UPDATE SET
        watcher_id=excluded.watcher_id,draft_id=excluded.draft_id,project_title=excluded.project_title,
        media_ids_json=excluded.media_ids_json,enabled=1,status=excluded.status,
        last_source_fingerprint=excluded.last_source_fingerprint,pending_fingerprint='',stable_count=0,
        approval_id=excluded.approval_id,approved_at_ms=excluded.approved_at_ms,error='',updated_at_ms=excluded.updated_at_ms
    `).run(
      context.projectId, previous?.watcher_id || watcherId, context.draftId, context.title, mediaIdsJson,
      status, lastFingerprint, previous?.last_operation_id || null, previous?.last_result_json || null,
      approval.approvalId, approval.approvedAtMs, previous?.created_at_ms || now, now,
    );
    database.exec("COMMIT;");
    return publicWatcherRow(readWatcherRow(database, context.projectId));
  } catch (error) {
    try { database.exec("ROLLBACK;"); } catch { /* Keep the original error. */ }
    throw error;
  } finally {
    database.close();
  }
}

const WATCHER_MUTABLE_FIELDS = Object.freeze({
  enabled: "enabled",
  status: "status",
  lastSourceFingerprint: "last_source_fingerprint",
  pendingFingerprint: "pending_fingerprint",
  stableCount: "stable_count",
  lastOperationId: "last_operation_id",
  lastResult: "last_result_json",
  error: "error",
});

function updateWatcherAt(dataRoot, projectId, updates, { onlyEnabled = false } = {}) {
  const database = new DatabaseSync(path.join(dataRoot, "track-content.db"));
  try {
    const entries = Object.entries(updates).filter(([key]) => Object.hasOwn(WATCHER_MUTABLE_FIELDS, key));
    if (!entries.length) return readWatcherRow(database, projectId);
    const columns = entries.map(([key]) => `${WATCHER_MUTABLE_FIELDS[key]}=?`).join(",");
    const values = entries.map(([key, value]) => key === "lastResult"
      ? value === null ? null : JSON.stringify(value)
      : key === "enabled" ? Number(Boolean(value))
        : value);
    database.prepare(`UPDATE visual_variation_watchers SET ${columns},updated_at_ms=? WHERE project_id=?${onlyEnabled ? " AND enabled=1" : ""}`).run(...values, Date.now(), projectId);
    return readWatcherRow(database, projectId);
  } finally {
    database.close();
  }
}

export function requestVisualVariationWatcherStopAt(dataRoot, context, workerRunning, { allowStaleBinding = false } = {}) {
  ensureVisualVariationWatcherSchemaAt(dataRoot);
  const database = new DatabaseSync(path.join(dataRoot, "track-content.db"));
  try {
    database.exec("BEGIN IMMEDIATE;");
    const row = readWatcherRow(database, context.projectId);
    if (!row) throw new Error("Aucune surveillance visuelle n’est enregistrée pour ce projet Desktop.");
    if (!allowStaleBinding && (row.draft_id !== context.draftId || row.project_title !== context.title)) {
      throw new Error("La surveillance visuelle ne correspond plus au draftId et au titre exacts liés.");
    }
    const inFlight = ["processing", "waiting-resources", "stopping"].includes(row.status);
    const status = workerRunning && inFlight ? "stopping" : "stopped";
    database.prepare(`
      UPDATE visual_variation_watchers SET enabled=0,status=?,pending_fingerprint='',stable_count=0,
        error='',updated_at_ms=? WHERE project_id=?
    `).run(status, Date.now(), context.projectId);
    database.exec("COMMIT;");
    return publicWatcherRow(readWatcherRow(database, context.projectId));
  } catch (error) {
    try { database.exec("ROLLBACK;"); } catch { /* Keep the original error. */ }
    throw error;
  } finally {
    database.close();
  }
}

export function advanceWatcherObservation(state, fingerprint) {
  const nextFingerprint = String(fingerprint || "");
  if (!nextFingerprint) throw new Error("Fingerprint visuel absent.");
  if (state.pendingFingerprint !== nextFingerprint) {
    return { pendingFingerprint: nextFingerprint, stableCount: 1, ready: false };
  }
  const stableCount = Math.min(2, (Number(state.stableCount) || 0) + 1);
  return { pendingFingerprint: nextFingerprint, stableCount, ready: stableCount >= 2 };
}

function processIsAlive(pid) {
  if (!Number.isInteger(Number(pid)) || Number(pid) < 1) return false;
  try { process.kill(Number(pid), 0); return true; }
  catch (error) { return error?.code === "EPERM"; }
}

function readWatcherServiceRow(database) {
  return database.prepare("SELECT owner_token,worker_pid,heartbeat_at_ms FROM visual_variation_watcher_service WHERE singleton=1").get() || null;
}

export function visualVariationWatcherServiceStatusAt(dataRoot) {
  ensureVisualVariationWatcherSchemaAt(dataRoot);
  const database = new DatabaseSync(path.join(dataRoot, "track-content.db"), { readOnly: true });
  try {
    const row = readWatcherServiceRow(database);
    const running = Boolean(row && processIsAlive(row.worker_pid));
    return {
      running,
      workerPid: running ? Number(row.worker_pid) : null,
      heartbeatAtMs: row?.heartbeat_at_ms == null ? null : Number(row.heartbeat_at_ms),
    };
  } finally { database.close(); }
}

export function validateVisualVariationDesktopApproval(env, scriptId, projectId, nowMs = Date.now()) {
  const approvalId = String(env.TRACK_AGENT_DESKTOP_APPROVAL_ID || "").trim();
  const approvedScriptId = String(env.TRACK_AGENT_DESKTOP_APPROVED_SCRIPT_ID || "").trim();
  const approvedProjectId = String(env.TRACK_AGENT_DESKTOP_APPROVED_PROJECT_ID || "").trim();
  const parsedApprovedAtMs = Date.parse(String(env.TRACK_AGENT_DESKTOP_APPROVED_AT || ""));
  const approvedAtMs = Number.isFinite(parsedApprovedAtMs) ? parsedApprovedAtMs : null;
  if (!approvalId || approvedScriptId !== scriptId || approvedProjectId !== projectId) {
    throw new Error("Cette action de surveillance exige une confirmation Desktop récente correspondant au script et au projectId exacts.");
  }
  if (["capcut.visual-variation-watch-start", "capcut.visual-variation-watch-stop"].includes(scriptId)
    && (approvedAtMs === null || approvedAtMs > nowMs + 1_000 || nowMs - approvedAtMs > 10 * 60 * 1_000)) {
    throw new Error("La confirmation Desktop de surveillance est absente ou a expiré; confirme de nouveau cette action.");
  }
  return { approvalId, approvedAtMs };
}

function desktopApproval(env, scriptId, projectId) {
  return validateVisualVariationDesktopApproval(env, scriptId, projectId);
}

function watcherWorkerEnvironment(env, dataRoot, token) {
  const allowed = ["SystemRoot", "WINDIR", "LOCALAPPDATA", "APPDATA", "USERPROFILE", "TEMP", "TMP", "PATH",
    "TRACK_RESOURCE_MIN_FREE_MIB", "TRACK_RESOURCE_CPU_THREADS"];
  const childEnv = Object.fromEntries(allowed
    .filter((key) => typeof env[key] === "string")
    .map((key) => [key, env[key]]));
  childEnv.TRACK_CONTENT_DESKTOP_DATA_DIR = path.resolve(dataRoot);
  childEnv.TRACK_CONTENT_VISUAL_WATCHER_WORKER_TOKEN = token;
  return childEnv;
}

async function spawnVisualVariationWatcherWorker(dataRoot, env = process.env) {
  const current = visualVariationWatcherServiceStatusAt(dataRoot);
  if (current.running) return { ...current, started: false };
  const token = randomUUID();
  const runnerPath = fileURLToPath(import.meta.url);
  const child = spawn(process.execPath, [runnerPath, "--action", "watch-worker", "--worker-token", token], {
    cwd: path.resolve(path.dirname(runnerPath), ".."),
    detached: true,
    windowsHide: true,
    stdio: "ignore",
    env: watcherWorkerEnvironment(env, dataRoot, token),
  });
  return await new Promise((resolve, reject) => {
    child.once("error", reject);
    child.once("spawn", () => {
      child.unref();
      resolve({ running: true, workerPid: child.pid || null, heartbeatAtMs: Date.now(), started: true });
    });
  });
}

function watcherReceipt(action, context, watcher, service, extra = {}) {
  return {
    format: "track-content-visual-variation-watch-v1",
    schemaVersion: 1,
    action,
    projectId: context.projectId,
    draftId: context.draftId,
    projectTitle: context.title,
    watcher,
    service,
    ...extra,
  };
}

function ensureWatcherContextMatches(context, watcher) {
  if (!watcher) return;
  if (watcher.draftId !== context.draftId || watcher.projectTitle !== context.title) {
    throw new Error("Le watcher visuel enregistré ne correspond plus au draftId et au titre exacts liés au projet Desktop.");
  }
}

function listEnabledWatchersAt(dataRoot) {
  const database = new DatabaseSync(path.join(dataRoot, "track-content.db"), { readOnly: true });
  try {
    return database.prepare(`
      SELECT project_id,watcher_id,draft_id,project_title,media_ids_json,enabled,status,
             last_source_fingerprint,pending_fingerprint,stable_count,last_operation_id,
             last_result_json,approval_id,approved_at_ms,error,created_at_ms,updated_at_ms
      FROM visual_variation_watchers WHERE enabled=1 ORDER BY created_at_ms,project_id
    `).all().map(publicWatcherRow);
  } finally { database.close(); }
}

function claimWatcherWorker(dataRoot, token) {
  const database = new DatabaseSync(path.join(dataRoot, "track-content.db"));
  try {
    database.exec("BEGIN IMMEDIATE;");
    const current = readWatcherServiceRow(database);
    if (current && Number(current.worker_pid) !== process.pid && processIsAlive(current.worker_pid)) {
      database.exec("ROLLBACK;");
      return false;
    }
    database.prepare(`
      INSERT INTO visual_variation_watcher_service(singleton,owner_token,worker_pid,heartbeat_at_ms)
      VALUES(1,?,?,?)
      ON CONFLICT(singleton) DO UPDATE SET owner_token=excluded.owner_token,
        worker_pid=excluded.worker_pid,heartbeat_at_ms=excluded.heartbeat_at_ms
    `).run(token, process.pid, Date.now());
    database.prepare(`
      UPDATE visual_variation_watchers
      SET status=CASE WHEN enabled=1 THEN 'watching' ELSE 'stopped' END,
          pending_fingerprint='',stable_count=0,
          error=CASE WHEN enabled=1 THEN '' ELSE error END,updated_at_ms=?
      WHERE status IN ('processing','waiting-resources','stopping')
    `).run(Date.now());
    database.prepare(`
      UPDATE operations SET status='failed',error='Le worker de surveillance a été interrompu; la transaction CapCut sera reprise avant le prochain append.',
        completed_at_ms=?,duration_ms=CASE WHEN started_at_ms IS NULL THEN NULL ELSE MAX(0,?-started_at_ms) END
      WHERE tool_id='visual-variation' AND operation_id LIKE 'visual-variation-watcher-%' AND status IN ('queued','running')
    `).run(Date.now(), Date.now());
    database.exec("COMMIT;");
    return true;
  } catch (error) {
    try { database.exec("ROLLBACK;"); } catch { /* Keep the original error. */ }
    throw error;
  } finally { database.close(); }
}

function heartbeatWatcherWorker(dataRoot, token) {
  const database = new DatabaseSync(path.join(dataRoot, "track-content.db"));
  try {
    database.prepare(`UPDATE visual_variation_watcher_service SET heartbeat_at_ms=? WHERE singleton=1 AND owner_token=? AND worker_pid=?`)
      .run(Date.now(), token, process.pid);
  } finally { database.close(); }
}

function releaseWatcherWorker(dataRoot, token) {
  const database = new DatabaseSync(path.join(dataRoot, "track-content.db"));
  try {
    database.prepare("DELETE FROM visual_variation_watcher_service WHERE singleton=1 AND owner_token=? AND worker_pid=?")
      .run(token, process.pid);
  } finally { database.close(); }
}

function publicProjectReport(report) {
  return {
    draftId: report.draftId,
    name: report.name,
    duration: report.duration,
    fps: report.fps,
    width: report.width,
    height: report.height,
    sourceFingerprint: report.sourceFingerprint,
    filters: report.filters,
    checkedAt: report.checkedAt,
    media: report.media.map(({ mediaId, name, fileName, available, duration, width, height, occurrenceCount, mirrored, occurrences }) => ({
      mediaId, name, fileName, available, duration, width, height, occurrenceCount, mirrored,
      occurrences: occurrences.map(({ trackIndex, segmentIndex, segmentId, materialId, targetStart, targetDuration, visible, horizontal }) => ({
        trackIndex, segmentIndex, segmentId, materialId, targetStart, targetDuration, visible, horizontal,
      })),
    })),
    catalog: report.catalog.map(({ mediaId, kind, name, fileName, available, duration, width, height, occurrenceCount, mirrored }) => ({
      mediaId, kind, name, fileName, available, duration, width, height, occurrenceCount, mirrored,
    })),
  };
}

function ffmpegPath(env = process.env) {
  const configured = String(env.TRACK_CONTENT_DESKTOP_FFMPEG_PATH || env.FFMPEG_BIN || "").trim();
  return configured || ffmpegStatic || "ffmpeg";
}

export function probeFfmpeg(executable) {
  const version = spawnSync(executable, ["-hide_banner", "-version"], { encoding: "utf8", windowsHide: true, timeout: 10_000 });
  if (version.error || version.status !== 0) return { ready: false, reason: version.error?.message || "FFmpeg ne répond pas à -version." };
  const filters = spawnSync(executable, ["-hide_banner", "-filters"], { encoding: "utf8", windowsHide: true, timeout: 10_000 });
  if (filters.error || filters.status !== 0) return { ready: false, reason: filters.error?.message || "FFmpeg ne répond pas à -filters." };
  const available = parseFfmpegFilterNames(`${filters.stdout || ""}\n${filters.stderr || ""}`);
  const encoders = spawnSync(executable, ["-hide_banner", "-encoders"], { encoding: "utf8", windowsHide: true, timeout: 10_000 });
  if (encoders.error || encoders.status !== 0) return { ready: false, reason: encoders.error?.message || "FFmpeg ne répond pas à -encoders." };
  const encoderOutput = `${encoders.stdout || ""}\n${encoders.stderr || ""}`;
  const encoder = /\blibx264\b/.test(encoderOutput) ? "libx264" : /\blibopenh264\b/.test(encoderOutput) ? "libopenh264" : /\bmpeg4\b/.test(encoderOutput) ? "mpeg4" : /\bh264_mf\b/.test(encoderOutput) ? "h264_mf" : "";
  if (!encoder) return { ready: false, reason: "Aucun encodeur compatible n’est présent (libx264, libopenh264, mpeg4 ou h264_mf)." };
  return {
    ready: true,
    version: `${version.stdout || version.stderr}`.split(/\r?\n/u)[0].trim(),
    filters: [...available],
    encoder,
  };
}

function formatBytes(bytes) {
  const mib = bytes / (1024 * 1024);
  return `${mib.toFixed(1)} Mio`;
}

export async function buildPreflight({ args, env = process.env, report, mediaIds }) {
  const action = args["target-action"];
  const selected = selectVisualMedia({ media: report.media }, "mixed", mediaIds);
  const blockers = [];
  if (!selected.length) blockers.push("Choisis au moins une vidéo visible et classée comme réutilisée pour cette action.");
  if (selected.length !== mediaIds.length) blockers.push("Un ou plusieurs identifiants sélectionnés ne figurent pas dans le brouillon actif.");
  for (const media of selected) {
    if (!media.path || !media.available) blockers.push(`Le média « ${media.name} » est absent ou inaccessible.`);
  }

  const capcut = action === "mirror" ? capcutRunning() : null;
  if (capcut?.open) blockers.push("Ferme CapCut avant d’ajouter une piste miroir au brouillon lié.");

  const ffmpeg = action === "render" ? probeFfmpeg(ffmpegPath(env)) : { ready: true, version: "non requis pour une modification de timeline" };
  if (!ffmpeg.ready) blockers.push(ffmpeg.reason);
  if (action === "render") {
    const required = FILTERS_BY_RECIPE[args["recipe-id"]] || [];
    const available = new Set(ffmpeg.filters || []);
    const missing = required.filter((filter) => !available.has(filter));
    if (missing.length) blockers.push(`Filtres FFmpeg manquants : ${missing.join(", ")}.`);
  }

  const outputDirectory = path.join(desktopDataRoot(env), "capcut-visual-variation", "jobs");
  const volumeTargets = action === "mirror"
    ? [{ id: "desktop", label: "sauvegarde Desktop", path: desktopDataRoot(env) }, { id: "capcut", label: "écritures CapCut", path: report.projectPath }]
    : [{ id: "desktop", label: "sorties Desktop", path: desktopDataRoot(env) }];
  const availableByVolume = {};
  for (const target of volumeTargets) {
    try {
      const disk = await statfs(target.path);
      availableByVolume[target.id] = Number(disk.bavail) * Number(disk.bsize);
    } catch (error) {
      blockers.push(`Espace pour ${target.label} non vérifiable : ${error.message}`);
    }
  }
  let estimatedOutputBytes = 0;
  if (action === "mirror") {
    for (const timelinePath of await timelineFiles(report.projectPath)) {
      const backup = await stat(timelinePath).catch(() => null);
      if (backup?.isFile()) estimatedOutputBytes += backup.size;
    }
    if (!estimatedOutputBytes) blockers.push("Aucune timeline CapCut exploitable n’est disponible pour la sauvegarde.");
  } else {
    for (const media of selected) {
      const source = await stat(media.path).catch(() => null);
      const sourceEstimate = source ? source.size * 1.5 : 0;
      const durationEstimate = Math.max(0, Number(media.duration) || 0) * 2 * 1024 * 1024;
      estimatedOutputBytes += Math.max(32 * 1024 * 1024, sourceEstimate, durationEstimate + 8 * 1024 * 1024);
    }
  }
  for (const target of volumeTargets) {
    const freeBytes = availableByVolume[target.id];
    if (freeBytes !== undefined && freeBytes < estimatedOutputBytes) {
      blockers.push(`Espace insuffisant pour ${target.label} : environ ${formatBytes(estimatedOutputBytes)} requis, ${formatBytes(freeBytes)} disponibles.`);
    }
  }

  let scheduler = null;
  const requiredResources = action === "render"
    ? { memoryMiB: RENDER_MEMORY_MIB, cpuThreads: RENDER_CPU_THREADS, locks: ["heavy-render"] }
    : action === "mirror" ? { memoryMiB: 768, cpuThreads: 1, locks: ["capcut-write"] } : null;
  if (requiredResources) {
    scheduler = await getResourceSchedulerStatus();
    const inherited = (() => { try { return JSON.parse(env.TRACK_CONTENT_RESOURCE_LEASE || "null"); } catch { return null; } })();
    if (inherited?.id && inherited?.resources) {
      const inheritedLocks = new Set(inherited.resources.locks || []);
      if (Number(inherited.resources.memoryMiB || 0) < requiredResources.memoryMiB
        || Number(inherited.resources.cpuThreads || 0) < requiredResources.cpuThreads
        || !requiredResources.locks.every((lock) => inheritedLocks.has(lock))) {
        blockers.push(`Le bail partagé du lanceur ne couvre pas ${action === "mirror" ? "l’écriture CapCut" : "le rendu FFmpeg"}.`);
      }
    } else {
      const active = scheduler.active;
      const reservedMemory = active.reduce((sum, item) => sum + Number(item.resources?.memoryMiB || 0), 0);
      const reservedCpu = active.reduce((sum, item) => sum + Number(item.resources?.cpuThreads || 0), 0);
      const admittedMemory = scheduler.limits.totalMemoryMiB - scheduler.limits.minimumFreeMemoryMiB;
      if (reservedMemory + requiredResources.memoryMiB > admittedMemory
        || scheduler.availableMemoryMiB < scheduler.limits.minimumFreeMemoryMiB + requiredResources.memoryMiB) {
        blockers.push(`La réserve mémoire système ne permet pas d’admettre ${action === "mirror" ? "l’écriture CapCut" : "le rendu FFmpeg"}.`);
      }
      if (reservedCpu + requiredResources.cpuThreads > scheduler.limits.cpuThreads) {
        blockers.push(`Le plafond CPU partagé ne permet pas d’admettre ${action === "mirror" ? "l’écriture CapCut" : "le rendu FFmpeg"}.`);
      }
      if (active.some((item) => (item.resources?.locks || []).some((lock) => requiredResources.locks.includes(lock)))) {
        blockers.push(action === "mirror" ? "Une autre opération détient déjà le verrou capcut-write." : "Un autre rendu détient déjà le verrou heavy-render.");
      }
    }
  }

  return {
    format: "track-content-visual-variation-preflight",
    schemaVersion: 1,
    status: blockers.length ? "blocked" : "ready",
    action,
    projectId: args["project-id"],
    draftId: report.draftId,
    projectTitle: report.name,
    sourceFingerprint: report.sourceFingerprint,
    mediaIds: selected.map((media) => media.mediaId),
    selectedMedia: selected.map((media) => ({ mediaId: media.mediaId, name: media.name, duration: media.duration, occurrences: media.occurrences.filter((occurrence) => occurrence.visible).length })),
    recipeId: args["recipe-id"],
    desiredHorizontal: args["desired-horizontal"] === "true",
    ffmpeg,
    outputDirectory,
    estimatedOutputBytes,
    freeBytes: availableByVolume.desktop ?? null,
    capcutFreeBytes: availableByVolume.capcut ?? null,
    freeBytesByVolume: availableByVolume,
    resources: action === "render" ? { memoryMiB: RENDER_MEMORY_MIB, cpuThreads: RENDER_CPU_THREADS, locks: ["heavy-render"] } : { memoryMiB: 768, cpuThreads: 1, locks: ["capcut-write"] },
    scheduler,
    capcut,
    blockers,
  };
}

async function artifactReceipt(dataRoot, projectId, value, name) {
  const storageRef = await saveUniqueJson(dataRoot, projectId, value);
  const bytes = await readFile(storageRef);
  return {
    kind: "report",
    name,
    mimeType: "application/json",
    storageRef,
    sha256: sha256(bytes),
    sizeBytes: bytes.length,
  };
}

async function saveUniqueJson(dataRoot, projectId, value) {
  const projectFolder = String(projectId).replace(/[^a-zA-Z0-9._-]/gu, "_");
  const directory = path.join(dataRoot, "artifacts", "visual-variation", projectFolder);
  await mkdir(directory, { recursive: true });
  const destination = path.join(directory, `visual-variation-${randomUUID()}.json`);
  const temporary = `${destination}.${randomUUID()}.pending`;
  await writeFile(temporary, `${JSON.stringify(value, null, 2)}\n`, { flag: "wx" });
  await rename(temporary, destination);
  return destination;
}

async function verifyDesktopFile(dataRoot, candidatePath) {
  const root = await realpath(dataRoot);
  const resolved = await realpath(candidatePath);
  const relative = path.relative(root, resolved);
  if (!relative || relative.startsWith("..") || path.isAbsolute(relative)) throw new Error("Le rendu ne se trouve pas sous les données Desktop autorisées.");
  const info = await stat(resolved);
  if (!info.isFile() || info.size <= 0) throw new Error("Le MP4 de sortie est vide ou ne correspond pas à un fichier.");
  const bytes = await readFile(resolved);
  if (bytes.length < 12 || bytes.subarray(4, 8).toString("ascii") !== "ftyp") throw new Error("La sortie n’a pas une signature MP4 valide.");
  return { path: resolved, sizeBytes: info.size, sha256: sha256(bytes) };
}

function sanitizedMirrorResult(result) {
  return {
    operationId: result.operationId,
    safeAppend: result.safeAppend,
    alreadyApplied: result.alreadyApplied,
    status: result.status,
    source: { draftId: result.source.draftId, name: result.source.name, fingerprint: result.source.fingerprint },
    target: result.target ? { draftId: result.target.draftId, name: result.target.name } : null,
    mirror: result.mirror,
    audit: result.audit,
  };
}

function requireWatcherRow(dataRoot, context) {
  const watcher = readVisualVariationWatcherAt(dataRoot, context.projectId);
  if (!watcher) throw new Error("Aucun watcher visuel n’est configuré pour le projet Desktop actif.");
  ensureWatcherContextMatches(context, watcher);
  return watcher;
}

function recordWatcherOperationStartAt(dataRoot, watcher, expectedFingerprint) {
  const database = new DatabaseSync(path.join(dataRoot, "track-content.db"));
  const operationId = `visual-variation-watcher-${randomUUID()}`;
  const now = Date.now();
  const inputs = { projectId: watcher.projectId, draftId: watcher.draftId, projectTitle: watcher.projectTitle, mediaIds: watcher.mediaIds, expectedFingerprint };
  const settings = { scriptId: "capcut.visual-variation-watch-start", watcherId: watcher.watcherId, desiredHorizontal: true };
  try {
    database.exec("BEGIN IMMEDIATE;");
    const current = readWatcherRow(database, watcher.projectId);
    if (!current || !current.enabled || current.draft_id !== watcher.draftId || current.project_title !== watcher.projectTitle
      || current.pending_fingerprint !== expectedFingerprint || Number(current.stable_count) < 2) {
      database.exec("ROLLBACK;");
      return null;
    }
    database.prepare("UPDATE visual_variation_watchers SET status='processing',error='',updated_at_ms=? WHERE project_id=? AND enabled=1")
      .run(now, watcher.projectId);
    database.prepare(`
      INSERT INTO operations(operation_id,project_id,draft_id,tool_id,status,settings_json,inputs_json,outputs_json,error,created_at_ms,started_at_ms)
      VALUES(?,?,?,'visual-variation','running',?,?, '{}',NULL,?,?)
    `).run(operationId, watcher.projectId, watcher.draftId, JSON.stringify(settings), JSON.stringify(inputs), now, now);
    database.prepare("UPDATE visual_variation_watchers SET last_operation_id=? WHERE project_id=?")
      .run(operationId, watcher.projectId);
    database.exec("COMMIT;");
    return { operationId, startedAtMs: now };
  } catch (error) {
    try { database.exec("ROLLBACK;"); } catch { /* Keep the original error. */ }
    throw error;
  } finally { database.close(); }
}

function finishWatcherOperationAt(dataRoot, watcher, operation, { status, result = null, error = "", fingerprint = "" }) {
  const database = new DatabaseSync(path.join(dataRoot, "track-content.db"));
  const completedAt = Date.now();
  try {
    database.exec("BEGIN IMMEDIATE;");
    const current = readWatcherRow(database, watcher.projectId);
    const watcherStatus = current?.enabled
      ? status === "completed" ? "up-to-date" : status === "cancelled" ? "watching" : "error"
      : "stopped";
    const pendingFingerprint = status === "completed" ? "" : "";
    const stableCount = 0;
    const outputJson = result === null ? "{}" : JSON.stringify(result);
    database.prepare(`
      UPDATE operations SET status=?,outputs_json=?,error=?,completed_at_ms=?,duration_ms=?
      WHERE operation_id=? AND project_id=? AND tool_id='visual-variation'
    `).run(status, outputJson, error || null, completedAt, Math.max(0, completedAt - operation.startedAtMs), operation.operationId, watcher.projectId);
    database.prepare(`
      UPDATE visual_variation_watchers SET status=?,last_source_fingerprint=CASE WHEN ?<>'' THEN ? ELSE last_source_fingerprint END,
        pending_fingerprint=?,stable_count=?,last_result_json=CASE WHEN ? IS NULL THEN last_result_json ELSE ? END,
        error=?,updated_at_ms=? WHERE project_id=?
    `).run(
      watcherStatus, fingerprint, fingerprint, pendingFingerprint, stableCount,
      result === null ? null : 1, result === null ? null : JSON.stringify(result), error, completedAt, watcher.projectId,
    );
    database.exec("COMMIT;");
  } catch (failure) {
    try { database.exec("ROLLBACK;"); } catch { /* Keep the original error. */ }
    throw failure;
  } finally { database.close(); }
}

function setWatcherStoppedAt(dataRoot, projectId, error = "") {
  return updateWatcherAt(dataRoot, projectId, { status: "stopped", pendingFingerprint: "", stableCount: 0, error });
}

function isResourceWaitBlocker(message) {
  return /bail partagé|réserve mémoire|plafond CPU|verrou capcut-write|budget partagé/i.test(String(message || ""));
}

function selectedVisibleMedia(report, mediaIds) {
  const selected = selectVisualMedia({ media: report.media }, "mixed", mediaIds);
  if (!selected.length || selected.length !== mediaIds.length) {
    return { selected, visible: [], valid: false };
  }
  const visible = selected.flatMap((media) => media.occurrences.filter((occurrence) => occurrence.visible));
  return { selected, visible, valid: visible.length > 0 && selected.every((media) => media.available && media.path) };
}

async function scanVisualVariationWatcher(dataRoot, initialWatcher, env) {
  let watcher = readVisualVariationWatcherAt(dataRoot, initialWatcher.projectId);
  if (!watcher || !watcher.enabled) {
    if (watcher && watcher.status !== "stopped") setWatcherStoppedAt(dataRoot, watcher.projectId);
    return;
  }
  let operation = null;
  let admissionController = null;
  let stopPoll = null;
  try {
    const context = verifyNativeProjectLink({
      dataRoot, projectId: watcher.projectId, draftId: watcher.draftId, projectTitle: watcher.projectTitle,
    });
    const report = await inspectVisualVariationProject(context.draftId);
    if (report.draftId !== context.draftId || report.name !== context.title) {
      throw new Error("Le projet CapCut n’a plus le draftId et le titre exacts liés au watcher Desktop.");
    }
    const media = selectedVisibleMedia(report, watcher.mediaIds);
    if (!media.valid) {
      updateWatcherAt(dataRoot, watcher.projectId, {
        status: "needs-media-selection", pendingFingerprint: "", stableCount: 0, error: "La sélection explicite n’est plus disponible dans le brouillon lié.",
      }, { onlyEnabled: true });
      return;
    }
    if (media.visible.every((occurrence) => occurrence.horizontal)) {
      updateWatcherAt(dataRoot, watcher.projectId, {
        status: "up-to-date", lastSourceFingerprint: report.sourceFingerprint,
        pendingFingerprint: "", stableCount: 0, error: "",
      }, { onlyEnabled: true });
      return;
    }
    if (report.sourceFingerprint === watcher.lastSourceFingerprint
      && watcher.lastResult?.safeAppend === true
      && watcher.lastResult?.target?.draftId === watcher.draftId
      && watcher.lastResult?.target?.name === watcher.projectTitle) {
      updateWatcherAt(dataRoot, watcher.projectId, {
        status: "up-to-date", pendingFingerprint: "", stableCount: 0, error: "",
      }, { onlyEnabled: true });
      return;
    }

    const observation = advanceWatcherObservation(watcher, report.sourceFingerprint);
    updateWatcherAt(dataRoot, watcher.projectId, {
      pendingFingerprint: observation.pendingFingerprint,
      stableCount: observation.stableCount,
      status: observation.ready ? "waiting-capcut-close" : "waiting-stability",
      error: "",
    }, { onlyEnabled: true });
    if (!observation.ready) return;
    if (capcutRunning().open) {
      updateWatcherAt(dataRoot, watcher.projectId, { status: "waiting-capcut-close" }, { onlyEnabled: true });
      return;
    }

    const preflight = await buildPreflight({
      args: { "target-action": "mirror", "project-id": watcher.projectId, "draft-id": watcher.draftId, "project-title": watcher.projectTitle, "desired-horizontal": "true" },
      env,
      report,
      mediaIds: watcher.mediaIds,
    });
    const nonResourceBlockers = preflight.blockers.filter((blocker) => !isResourceWaitBlocker(blocker));
    if (nonResourceBlockers.length) {
      updateWatcherAt(dataRoot, watcher.projectId, {
        status: capcutRunning().open ? "waiting-capcut-close" : "error",
        error: nonResourceBlockers.join("; "),
      }, { onlyEnabled: true });
      return;
    }

    updateWatcherAt(dataRoot, watcher.projectId, { status: "waiting-resources", error: "" }, { onlyEnabled: true });
    admissionController = new AbortController();
    stopPoll = setInterval(() => {
      try {
        const current = readVisualVariationWatcherAt(dataRoot, watcher.projectId);
        if (!current?.enabled) admissionController.abort();
      } catch { /* A transient SQLite busy response must not revoke an admitted write. */ }
    }, WATCHER_STOP_POLL_MS);
    stopPoll.unref?.();

    await withResourceLease(WATCHER_WRITE_RESOURCES, async () => {
      if (admissionController.signal.aborted) return;
      watcher = readVisualVariationWatcherAt(dataRoot, watcher.projectId);
      if (!watcher?.enabled) {
        setWatcherStoppedAt(dataRoot, initialWatcher.projectId);
        return;
      }
      const lockedContext = verifyNativeProjectLink({
        dataRoot, projectId: watcher.projectId, draftId: watcher.draftId, projectTitle: watcher.projectTitle,
      });
      const lockedReport = await inspectVisualVariationProject(lockedContext.draftId);
      if (lockedReport.draftId !== lockedContext.draftId || lockedReport.name !== lockedContext.title) {
        throw new Error("L’identité CapCut a changé pendant l’attente du bail partagé.");
      }
      if (lockedReport.sourceFingerprint !== observation.pendingFingerprint) {
        const reset = advanceWatcherObservation({ pendingFingerprint: "", stableCount: 0 }, lockedReport.sourceFingerprint);
        updateWatcherAt(dataRoot, watcher.projectId, {
          pendingFingerprint: reset.pendingFingerprint, stableCount: reset.stableCount,
          status: "waiting-stability", error: "",
        }, { onlyEnabled: true });
        return;
      }
      const lockedMedia = selectedVisibleMedia(lockedReport, watcher.mediaIds);
      if (!lockedMedia.valid) {
        updateWatcherAt(dataRoot, watcher.projectId, {
          status: "needs-media-selection", pendingFingerprint: "", stableCount: 0,
          error: "La sélection explicite a changé avant l’ajout de la piste.",
        }, { onlyEnabled: true });
        return;
      }
      if (capcutRunning().open) {
        updateWatcherAt(dataRoot, watcher.projectId, { status: "waiting-capcut-close" }, { onlyEnabled: true });
        return;
      }
      const freshLink = verifyNativeProjectLink({
        dataRoot, projectId: watcher.projectId, draftId: watcher.draftId, projectTitle: watcher.projectTitle,
      });
      if (freshLink.projectId !== context.projectId || freshLink.draftId !== context.draftId || freshLink.title !== context.title) {
        throw new Error("La liaison projectId/draftId/titre ne correspond plus au contexte exact du watcher.");
      }
      if (lockedMedia.visible.every((occurrence) => occurrence.horizontal)) {
        updateWatcherAt(dataRoot, watcher.projectId, {
          status: "up-to-date", lastSourceFingerprint: lockedReport.sourceFingerprint,
          pendingFingerprint: "", stableCount: 0, error: "",
        }, { onlyEnabled: true });
        return;
      }
      operation = recordWatcherOperationStartAt(dataRoot, watcher, observation.pendingFingerprint);
      if (!operation) return;
      clearInterval(stopPoll);
      stopPoll = null;
      const beforeAppend = readVisualVariationWatcherAt(dataRoot, watcher.projectId);
      if (!beforeAppend?.enabled) {
        finishWatcherOperationAt(dataRoot, watcher, operation, {
          status: "cancelled", error: "L’arrêt durable a été demandé avant le début de l’append.",
        });
        operation = null;
        return;
      }

      let firstAuthorization = true;
      let result = null;
      let transactionCommitted = false;
      try {
        result = await applyHorizontalMirror({
          projectId: watcher.projectId,
          draftId: watcher.draftId,
          title: watcher.projectTitle,
          contentOrigin: "mixed",
          reusedMediaIds: watcher.mediaIds,
          desiredHorizontal: true,
          targetMode: "append-current",
          dataRoot,
          appendAuthorization: async () => {
            const currentWatcher = readVisualVariationWatcherAt(dataRoot, watcher.projectId);
            if (!currentWatcher?.enabled) {
              throw new Error(firstAuthorization
                ? "L’arrêt durable de la surveillance a été demandé avant l’ouverture de la transaction CapCut."
                : "L’arrêt durable de la surveillance a été demandé pendant la transaction; la restauration est requise.");
            }
            const authorized = verifyNativeProjectLink({
              dataRoot, projectId: watcher.projectId, draftId: watcher.draftId, projectTitle: watcher.projectTitle,
            });
            if (authorized.projectId !== context.projectId || authorized.draftId !== context.draftId || authorized.title !== context.title) {
              throw new Error("La liaison CapCut a changé avant la validation transactionnelle de l’append.");
            }
            if (firstAuthorization) {
              firstAuthorization = false;
              const authorizedReport = await inspectVisualVariationProject(authorized.draftId);
              if (authorizedReport.draftId !== watcher.draftId || authorizedReport.name !== watcher.projectTitle
                || authorizedReport.sourceFingerprint !== observation.pendingFingerprint) {
                throw new Error("Le fingerprint CapCut n’est plus identique aux deux observations stables; l’append est annulé.");
              }
            }
          },
        });
        if (!readVisualVariationWatcherAt(dataRoot, watcher.projectId)?.enabled) {
          throw new Error("L’arrêt durable a été demandé pendant la préparation de l’append; la transaction sera restaurée.");
        }
        const publicResult = sanitizedMirrorResult(result);
        const alreadyApplied = publicResult.alreadyApplied === true;
        if (publicResult.safeAppend !== true
          || publicResult.target?.draftId !== watcher.draftId
          || publicResult.target?.name !== watcher.projectTitle
          || publicResult.audit?.sameDraft !== true
          || publicResult.audit?.existingTracksPreserved !== true
          || publicResult.audit?.timelinesInSync !== true
          || (!alreadyApplied && publicResult.audit?.appendedTrackVerified !== true)) {
          throw new Error("L’append visuel automatique n’a pas passé les vérifications du brouillon, des pistes et de la timeline.");
        }
        verifyNativeProjectLink({
          dataRoot, projectId: watcher.projectId, draftId: watcher.draftId, projectTitle: watcher.projectTitle,
        });
        const finalReport = await inspectVisualVariationProject(watcher.draftId);
        if (finalReport.draftId !== watcher.draftId || finalReport.name !== watcher.projectTitle) {
          throw new Error("L’append est terminé, mais l’inspection finale ne retrouve plus le brouillon exact.");
        }
        if (!readVisualVariationWatcherAt(dataRoot, watcher.projectId)?.enabled) {
          throw new Error("L’arrêt durable a été demandé avant la validation de la transaction; la restauration est requise.");
        }
        verifyNativeProjectLink({
          dataRoot, projectId: watcher.projectId, draftId: watcher.draftId, projectTitle: watcher.projectTitle,
        });
        if (result.transaction) {
          await commitVisualVariationAppend(dataRoot, result.transaction);
          transactionCommitted = true;
        }
        finishWatcherOperationAt(dataRoot, watcher, operation, {
          status: "completed", result: publicResult, fingerprint: finalReport.sourceFingerprint,
        });
        operation = null;
      } catch (error) {
        if (result?.transaction && !transactionCommitted) {
          try { await rollbackVisualVariationAppend(dataRoot, result.transaction); }
          catch (restoreError) {
            error.message += ` La restauration de la transaction ${result.transaction.transactionId} reste requise : ${restoreError.message}`;
          }
        }
        throw error;
      }
    }, {
      signal: admissionController.signal,
      waitTimeoutMs: WATCHER_RESOURCE_WAIT_MS,
      onWaiting: () => {
        const current = readVisualVariationWatcherAt(dataRoot, initialWatcher.projectId);
        if (current?.enabled) updateWatcherAt(dataRoot, initialWatcher.projectId, { status: "waiting-resources" }, { onlyEnabled: true });
      },
    });
    const afterAdmission = readVisualVariationWatcherAt(dataRoot, initialWatcher.projectId);
    if (!operation && afterAdmission && !afterAdmission.enabled && afterAdmission.status === "stopping") {
      setWatcherStoppedAt(dataRoot, initialWatcher.projectId);
    }
  } catch (error) {
    const message = error instanceof Error ? error.message : "La surveillance visuelle a échoué.";
    if (operation) {
      const current = readVisualVariationWatcherAt(dataRoot, watcher.projectId);
      const cancelled = !current?.enabled || admissionController?.signal.aborted;
      try {
        finishWatcherOperationAt(dataRoot, watcher, operation, {
          status: cancelled ? "cancelled" : "failed", error: message,
        });
      } catch { updateWatcherAt(dataRoot, watcher.projectId, { status: cancelled ? "stopped" : "error", error: message }); }
    } else {
      const current = readVisualVariationWatcherAt(dataRoot, watcher.projectId);
      if (!current?.enabled) setWatcherStoppedAt(dataRoot, watcher.projectId);
      else updateWatcherAt(dataRoot, watcher.projectId, { status: "error", error: message }, { onlyEnabled: true });
    }
  } finally {
    if (stopPoll) clearInterval(stopPoll);
  }
}

async function runVisualVariationWatcherWorker(dataRoot, token, env = process.env) {
  ensureVisualVariationWatcherSchemaAt(dataRoot);
  if (!claimWatcherWorker(dataRoot, token)) return { started: false, alreadyRunning: true };
  const heartbeat = setInterval(() => {
    try { heartbeatWatcherWorker(dataRoot, token); } catch { /* A later tick retries the durable heartbeat. */ }
  }, 2000);
  heartbeat.unref?.();
  try {
    while (true) {
      heartbeatWatcherWorker(dataRoot, token);
      const watchers = listEnabledWatchersAt(dataRoot);
      if (!watchers.length) {
        await new Promise((resolve) => setTimeout(resolve, WATCHER_POLL_MS));
        if (!listEnabledWatchersAt(dataRoot).length) break;
        continue;
      }
      await Promise.all(watchers.map((watcher) => scanVisualVariationWatcher(dataRoot, watcher, env)));
      await new Promise((resolve) => setTimeout(resolve, WATCHER_POLL_MS));
    }
    for (const watcher of listEnabledWatchersAt(dataRoot)) setWatcherStoppedAt(dataRoot, watcher.projectId);
    return { started: true, stopped: true };
  } finally {
    clearInterval(heartbeat);
    releaseWatcherWorker(dataRoot, token);
  }
}

function parseInternalAction(argv, action, tokenFlag, env) {
  if (argv.length !== 4 || argv[0] !== "--action" || argv[1] !== action || argv[2] !== tokenFlag || !argv[3]) {
    throw new Error(`Commande interne ${action} invalide.`);
  }
  const token = String(argv[3]);
  const expected = String(env.TRACK_CONTENT_VISUAL_WATCHER_WORKER_TOKEN || "");
  if (!expected || expected !== token) throw new Error(`L’action interne ${action} n’a pas son jeton local.`);
  return token;
}

async function resumeVisualVariationWatchers(dataRoot, env) {
  ensureVisualVariationWatcherSchemaAt(dataRoot);
  const enabled = listEnabledWatchersAt(dataRoot);
  if (!enabled.length) return { resumed: false, activeWatchers: 0, service: visualVariationWatcherServiceStatusAt(dataRoot) };
  const service = await spawnVisualVariationWatcherWorker(dataRoot, env);
  return { resumed: true, activeWatchers: enabled.length, service };
}

export async function runVisualVariation(argv, env = process.env) {
  const args = parseArgs(argv);
  const dataRoot = desktopDataRoot(env);
  const mediaIds = parseMediaIds(args["media-ids"]);
  const context = verifyNativeProjectLink({
    dataRoot,
    projectId: args["project-id"],
    draftId: args["draft-id"],
    projectTitle: args["project-title"],
    ownerProjectId: env.TRACK_AGENT_ARTIFACT_PROJECT_ID || "",
  });

  if (args.action.startsWith("watch-")) {
    ensureVisualVariationWatcherSchemaAt(dataRoot);
    if (args.action === "watch-status") {
      const watcher = readVisualVariationWatcherAt(dataRoot, context.projectId);
      return watcherReceipt(args.action, context, watcher, visualVariationWatcherServiceStatusAt(dataRoot), {
        watcherConfigured: Boolean(watcher),
        staleBinding: Boolean(watcher && (watcher.draftId !== context.draftId || watcher.projectTitle !== context.title)),
      });
    }
    if (args.action === "watch-stop") {
      desktopApproval(env, "capcut.visual-variation-watch-stop", context.projectId);
      const service = visualVariationWatcherServiceStatusAt(dataRoot);
      const previous = readVisualVariationWatcherAt(dataRoot, context.projectId);
      const pendingAppend = previous?.status === "processing";
      const pendingResourceAdmission = previous?.status === "waiting-resources";
      const watcher = requestVisualVariationWatcherStopAt(dataRoot, context, service.running, { allowStaleBinding: true });
      return watcherReceipt(args.action, context, watcher, service, {
        stopRequested: true,
        pendingAppend: watcher.status === "stopping" && pendingAppend,
        pendingResourceAdmission: watcher.status === "stopping" && pendingResourceAdmission,
      });
    }

    const approval = desktopApproval(env, "capcut.visual-variation-watch-start", context.projectId);
    if (!mediaIds.length) throw new Error("Sélectionne explicitement au moins une vidéo visible avant de démarrer la surveillance.");
    const report = await inspectVisualVariationProject(context.draftId);
    if (report.draftId !== context.draftId || report.name !== context.title) {
      throw new Error("Le projet CapCut n’a pas le draftId et le titre exacts de la liaison Desktop.");
    }
    const media = selectedVisibleMedia(report, mediaIds);
    if (!media.valid) throw new Error("La sélection contient un média absent, inaccessible ou sans occurrence vidéo visible dans le brouillon lié.");

    const previous = readVisualVariationWatcherAt(dataRoot, context.projectId);
    const previousBindingMatches = Boolean(previous && previous.draftId === context.draftId && previous.projectTitle === context.title);
    if (previous?.enabled && !previousBindingMatches) {
      throw new Error("Arrête la surveillance visuelle liée à l’ancien brouillon avant d’en configurer une nouvelle.");
    }
    const serviceBeforeStart = visualVariationWatcherServiceStatusAt(dataRoot);
    if (previous?.status === "stopping" && serviceBeforeStart.running) {
      throw new Error("L’arrêt de la surveillance visuelle est encore en attente; attends la fin de l’append avant de redémarrer.");
    }
    if (previous?.status === "stopping") setWatcherStoppedAt(dataRoot, context.projectId);
    const configurationApproval = desktopApproval(env, "capcut.visual-variation-watch-start", context.projectId);
    const watcher = configureVisualVariationWatcherAt(dataRoot, context, mediaIds, configurationApproval);
    const service = watcher.enabled
      ? await spawnVisualVariationWatcherWorker(dataRoot, env)
      : visualVariationWatcherServiceStatusAt(dataRoot);
    return watcherReceipt(args.action, context, watcher, service, {
      alreadyEnabled: Boolean(previous?.enabled),
      selectedSourceFingerprint: report.sourceFingerprint,
    });
  }

  const report = await inspectVisualVariationProject(context.draftId);
  if (report.draftId !== context.draftId || report.name !== context.title) {
    throw new Error("Le projet CapCut n’a pas le draftId et le titre exacts de la liaison Desktop.");
  }

  if (args.action === "inspect") {
    const result = {
      format: "track-content-visual-variation-inspect",
      schemaVersion: 1,
      projectId: context.projectId,
      report: publicProjectReport(report),
    };
    return { ...result, artifacts: [await artifactReceipt(dataRoot, context.projectId, result, `Inspection · ${context.title}`)] };
  }

  if (args.action === "preflight") {
    const preflight = await buildPreflight({ args, env, report, mediaIds });
    const result = { ...preflight, report: publicProjectReport(report) };
    return { ...result, artifacts: [await artifactReceipt(dataRoot, context.projectId, result, `Précontrôle · ${context.title}`)] };
  }

  if (!mediaIds.length) throw new Error("Sélectionne explicitement au moins un média vidéo classé réutilisé/hybride.");
  const preflight = await buildPreflight({ args: { ...args, "target-action": args.action }, env, report, mediaIds });
  if (preflight.status !== "ready") throw new Error(`Précontrôle bloqué : ${preflight.blockers.join("; ")}`);

  if (args.action === "mirror") {
    let result = null;
    try {
      return await withResourceLease(
        { profile: "write", memoryMiB: 768, cpuThreads: 1, locks: ["capcut-write"] },
        async () => {
          result = await applyHorizontalMirror({
            projectId: context.projectId,
            draftId: context.draftId,
            title: context.title,
            contentOrigin: "mixed",
            reusedMediaIds: mediaIds,
            desiredHorizontal: args["desired-horizontal"] === "true",
            targetMode: "append-current",
            dataRoot,
            appendAuthorization: () => verifyNativeProjectLink({
              dataRoot,
              projectId: context.projectId,
              draftId: context.draftId,
              projectTitle: context.title,
              ownerProjectId: env.TRACK_AGENT_ARTIFACT_PROJECT_ID || "",
            }),
          });
          const publicResult = sanitizedMirrorResult(result);
          const reportPath = await saveUniqueJson(dataRoot, context.projectId, publicResult);
          const response = {
            format: "track-content-visual-variation-result",
            schemaVersion: 1,
            action: "mirror",
            projectId: context.projectId,
            draftId: context.draftId,
            status: "completed",
            result: publicResult,
            artifacts: [{ kind: "report", name: `Miroir · ${result.target?.name || context.title}`, mimeType: "application/json", storageRef: reportPath, sha256: sha256(await readFile(reportPath)), sizeBytes: (await stat(reportPath)).size }],
          };
          if (result.transaction) await commitVisualVariationAppend(dataRoot, result.transaction);
          return response;
        },
      );
    } catch (error) {
      if (result?.transaction) {
        try { await rollbackVisualVariationAppend(dataRoot, result.transaction); }
        catch (restoreError) { error.message += ` La restauration de la transaction ${result.transaction.transactionId} reste requise : ${restoreError.message}`; }
      }
      throw error;
    }
  }

  const job = await createVisualVariationRender(context.draftId, {
    projectId: context.projectId,
    contentOrigin: "mixed",
    reusedMediaIds: mediaIds,
    mediaIds,
    recipeId: args["recipe-id"],
  });
  const startedAt = Date.now();
  let current = job;
  while (["queued", "running"].includes(current.status)) {
    if (Date.now() - startedAt > MAX_WAIT_MS) throw new Error("Le rendu de variation a dépassé 30 minutes.");
    await sleep(500);
    current = getVisualVariationRender(job.jobId) || current;
  }
  if (current.status !== "completed") throw new Error(current.error || "Le moteur de variations n’a pas terminé le rendu.");

  const artifacts = [];
  for (const output of current.outputs) {
    const stored = await readVisualVariationOutput(job.jobId, output.fileName);
    if (!stored) throw new Error(`Le MP4 ${output.fileName} ne figure pas parmi les sorties du rendu.`);
    const verified = await verifyDesktopFile(dataRoot, stored.path);
    artifacts.push({
      kind: "video",
      name: output.fileName,
      mimeType: "video/mp4",
      storageRef: verified.path,
      sha256: verified.sha256,
      sizeBytes: verified.sizeBytes,
      metadata: { jobId: job.jobId, recipeId: args["recipe-id"], sourceMediaId: output.mediaId, sourceName: output.sourceName, draftId: context.draftId },
    });
  }
  if (!artifacts.length) throw new Error("Le rendu est terminé, mais aucun MP4 n’a été déclaré.");
  return {
    format: "track-content-visual-variation-result",
    schemaVersion: 1,
    action: "render",
    projectId: context.projectId,
    draftId: context.draftId,
    status: "completed",
    jobId: job.jobId,
    recipeId: args["recipe-id"],
    sourceFingerprint: report.sourceFingerprint,
    artifacts,
  };
}

export async function runCli(argv = process.argv.slice(2), env = process.env) {
  let result;
  if (argv[0] === "--action" && argv[1] === "watch-worker") {
    const token = parseInternalAction(argv, "watch-worker", "--worker-token", env);
    result = await runVisualVariationWatcherWorker(desktopDataRoot(env), token, env);
  } else if (argv.length === 2 && argv[0] === "--action" && argv[1] === "watch-resume") {
    if (env.TRACK_CONTENT_VISUAL_WATCHER_STARTUP !== "desktop-main-v1") {
      throw new Error("L’action interne watch-resume est réservée au démarrage confirmé de Track Content Desktop.");
    }
    result = await resumeVisualVariationWatchers(desktopDataRoot(env), env);
  } else {
    result = await runVisualVariation(argv, env);
  }
  process.stdout.write(`${JSON.stringify(result)}\n`);
  return result;
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  runCli().catch((error) => {
    process.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`);
    process.exitCode = 1;
  });
}
