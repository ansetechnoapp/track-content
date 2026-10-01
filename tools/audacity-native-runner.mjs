#!/usr/bin/env node

import { createReadStream } from "node:fs";
import { access, mkdir, readFile, realpath, rename, rm, stat, writeFile } from "node:fs/promises";
import { DatabaseSync } from "node:sqlite";
import { createHash, randomUUID } from "node:crypto";
import { spawn } from "node:child_process";
import { createServer } from "node:net";
import path from "node:path";
import { fileURLToPath } from "node:url";
import {
  audacityPipelineRoot,
  getAudacityRun,
  hydrateAudacityPipeline,
  listAudacityRunFiles,
  readAudacityRunFile,
} from "./audacity-pipeline-service.mjs";
import { preflightAudacityCapcutApply } from "./audacity-capcut-apply.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const START_TIMEOUT_MS = 15_000;

export function parseAudacityArgs(argv) {
  const allowedOptions = new Set([
    "--action", "--project-id", "--project-title", "--project-path", "--app-version", "--fingerprint",
    "--track-id", "--track-name", "--replace-existing", "--expected-current-fingerprint",
    "--run-id", "--variant-profile", "--audio-approved", "--transcription-approved", "--draft-id",
  ]);
  const values = {};
  for (let index = 0; index < argv.length; index += 1) {
    const key = argv[index];
    if (!key.startsWith("--") || index + 1 >= argv.length || argv[index + 1].startsWith("--")) throw new Error(`Argument invalide près de ${key}.`);
    if (!allowedOptions.has(key)) throw new Error(`Argument Audacity inconnu : ${key}.`);
    if (Object.hasOwn(values, key)) throw new Error(`Argument répété : ${key}.`);
    values[key] = argv[++index];
  }
  const action = String(values["--action"] || "");
  if (!["health", "projects", "info", "preflight", "link-status", "link-save", "watch-status", "watch-start", "watch-stop", "run-files", "run-approve", "capcut-preflight", "capcut-apply"].includes(action)) {
    throw new Error("Action Audacity attendue : health, projects, info, preflight, link-status, link-save, watch-status, watch-start, watch-stop, run-files, run-approve, capcut-preflight ou capcut-apply.");
  }
  const projectFileOptions = ["--project-path", "--app-version", "--fingerprint"];
  if (!["info", "preflight", "link-save"].includes(action) && projectFileOptions.some((key) => Object.hasOwn(values, key))) {
    throw new Error(`Les paramètres de fichier .aup3 ne sont pas admis pour l’action ${action}.`);
  }
  const linkSaveOptions = ["--track-id", "--track-name", "--replace-existing", "--expected-current-fingerprint"];
  if (action !== "link-save" && linkSaveOptions.some((key) => Object.hasOwn(values, key))) {
    throw new Error(`Les paramètres de liaison ne sont pas admis pour l’action ${action}.`);
  }
  const runActions = new Set(["run-files", "run-approve", "capcut-preflight", "capcut-apply"]);
  const runOptions = ["--run-id", "--variant-profile", "--audio-approved", "--transcription-approved", "--draft-id"];
  if (!runActions.has(action) && runOptions.some((key) => Object.hasOwn(values, key))) {
    throw new Error(`Les paramètres de run audio ne sont pas admis pour l’action ${action}.`);
  }
  const projectId = required(values, "--project-id");
  const projectTitle = required(values, "--project-title");
  const appVersion = String(values["--app-version"] || "").trim();
  const projectPath = String(values["--project-path"] || "").trim();
  const fingerprint = String(values["--fingerprint"] || "").trim();
  if (["info", "preflight", "link-save"].includes(action) && !projectPath) throw new Error("Le chemin du projet Audacity .aup3 est requis pour cette action.");
  if (["info", "preflight", "link-save"].includes(action) && !appVersion) throw new Error("La version Audacity est requise pour cette action.");
  if (appVersion && !["3.7.x", "4.x"].includes(appVersion)) throw new Error("La version Audacity doit être 3.7.x ou 4.x.");
  if (fingerprint && !/^[a-f0-9]{64}$/i.test(fingerprint)) throw new Error("L’empreinte du projet Audacity doit être un SHA-256 hexadécimal.");
  const trackId = String(values["--track-id"] || "").trim();
  const trackName = String(values["--track-name"] || "").trim();
  const replaceExisting = String(values["--replace-existing"] || "false").trim();
  const expectedCurrentFingerprint = String(values["--expected-current-fingerprint"] || "").trim();
  const runId = runActions.has(action) ? required(values, "--run-id") : "";
  const variantProfile = String(values["--variant-profile"] || "").trim();
  const draftId = String(values["--draft-id"] || "").trim();
  const audioApproved = String(values["--audio-approved"] || "false").trim();
  const transcriptionApproved = String(values["--transcription-approved"] || "false").trim();
  if (["run-approve", "capcut-preflight", "capcut-apply"].includes(action) && !["naturelle", "claire", "secours"].includes(variantProfile)) {
    throw new Error(`${action} exige une variante audio connue : naturelle, claire ou secours.`);
  }
  if (["capcut-preflight", "capcut-apply"].includes(action) && (!draftId || draftId.length > 160)) {
    throw new Error(`${action} exige le draftId CapCut exact du projet lié.`);
  }
  if (["run-approve", "capcut-preflight", "capcut-apply"].includes(action)
    && (!["true", "false"].includes(audioApproved) || !["true", "false"].includes(transcriptionApproved))) {
    throw new Error("Les décisions audio/transcription doivent valoir true ou false.");
  }
  if (action !== "run-approve" && (Object.hasOwn(values, "--audio-approved") || Object.hasOwn(values, "--transcription-approved"))) {
    throw new Error(`Les décisions audio/transcription ne sont admises que pour run-approve.`);
  }
  if (["run-files", "run-approve"].includes(action) && Object.hasOwn(values, "--draft-id")) {
    throw new Error(`Le draftId n’est pas admis pour l’action ${action}.`);
  }
  if (action === "run-files" && Object.hasOwn(values, "--variant-profile")) throw new Error("run-files n’accepte pas de variante.");
  if (action === "link-save" && (!trackId || trackId.length > 160 || !trackName || trackName.length > 160)) {
    throw new Error("link-save exige un track-id et un track-name Audacity.");
  }
  if (action === "link-save" && !["true", "false"].includes(replaceExisting)) throw new Error("replace-existing doit valoir true ou false.");
  if (expectedCurrentFingerprint && !/^[a-f0-9]{64}$/i.test(expectedCurrentFingerprint)) {
    throw new Error("L’empreinte de liaison actuelle doit être un SHA-256 hexadécimal.");
  }
  return { action, projectId, projectTitle, projectPath, appVersion, fingerprint, trackId, trackName, replaceExisting, expectedCurrentFingerprint, runId, variantProfile, audioApproved, transcriptionApproved, draftId };
}

function required(values, key) {
  const value = String(values[key] || "").trim();
  if (!value || value.length > 160) throw new Error(`${key} est obligatoire et doit contenir au plus 160 caractères.`);
  return value;
}

export function verifyDesktopProjectAt(dataDir, projectId, projectTitle) {
  const database = new DatabaseSync(path.join(dataDir, "track-content.db"), { readOnly: true });
  try {
    const project = database.prepare("SELECT project_id,title,archived_at_ms,current_revision FROM projects WHERE project_id=?").get(projectId);
    if (!project) throw new Error(`Projet Desktop introuvable : ${projectId}.`);
    if (project.archived_at_ms !== null) throw new Error("Le projet Desktop archivé ne peut pas piloter Audacity.");
    if (project.title !== projectTitle) throw new Error("Le titre Audacity doit correspondre exactement au titre du projet Desktop actif.");
    if (!Number.isInteger(project.current_revision) || project.current_revision < 1) throw new Error("La révision du projet Desktop est invalide.");
    return { projectId: project.project_id, projectTitle: project.title, expectedRevision: project.current_revision };
  } finally {
    database.close();
  }
}

export function verifyAudacityCapcutTargetAt(dataDir, context, audacityLink) {
  if (!audacityLink || audacityLink.projectId !== context.projectId || audacityLink.projectTitle !== context.projectTitle) {
    throw new Error("La liaison Audacity active ne correspond plus au projet Desktop.");
  }
  const database = new DatabaseSync(path.join(dataDir, "track-content.db"), { readOnly: true });
  try {
    const row = database.prepare(`
      SELECT p.title,p.archived_at_ms,c.draft_id,c.studio_title,c.capcut_title
      FROM projects p LEFT JOIN capcut_links c ON c.project_id=p.project_id WHERE p.project_id=?
    `).get(context.projectId);
    if (!row || row.archived_at_ms !== null) throw new Error("Le projet Desktop est introuvable ou archivé.");
    if (row.title !== context.projectTitle || row.studio_title !== context.projectTitle || row.capcut_title !== context.projectTitle) {
      throw new Error("Le titre Studio et le titre CapCut doivent rester exactement identiques pour ce pipeline.");
    }
    if (!row.draft_id || row.draft_id !== audacityLink.draftId || row.draft_id !== context.draftId) {
      throw new Error("Le draftId courant ne correspond plus à la liaison Audacity confirmée; relie le projet avant de continuer.");
    }
    return { projectId: context.projectId, projectTitle: row.title, draftId: row.draft_id };
  } finally {
    database.close();
  }
}

function audacityPathKey(projectPath) {
  return path.normalize(path.resolve(projectPath)).replaceAll("/", path.sep).toLowerCase();
}

function serializeAudacityLink(row) {
  if (!row) return null;
  return {
    projectId: row.project_id,
    draftId: row.draft_id,
    projectTitle: row.project_title,
    projectPath: row.project_path,
    pathKey: row.path_key,
    fingerprint: row.fingerprint,
    appVersion: row.app_version,
    selectedTrackId: row.selected_track_id,
    selectedTrackName: row.selected_track_name,
    watcherEnabled: Boolean(row.watcher_enabled),
    linkedAtMs: row.linked_at_ms,
    updatedAtMs: row.updated_at_ms,
  };
}

export function getAudacityLinkAt(dataDir, projectId, projectTitle) {
  const database = new DatabaseSync(path.join(dataDir, "track-content.db"), { readOnly: true });
  try {
    const project = database.prepare("SELECT project_id,title,archived_at_ms FROM projects WHERE project_id=?").get(projectId);
    if (!project || project.archived_at_ms !== null || project.title !== projectTitle) throw new Error("Le projectId, le titre exact ou l’état actif du projet Desktop ne correspond pas.");
    const row = database.prepare("SELECT project_id,draft_id,project_title,project_path,path_key,fingerprint,app_version,selected_track_id,selected_track_name,watcher_enabled,linked_at_ms,updated_at_ms FROM audacity_links WHERE project_id=?").get(projectId) || null;
    return { format: "track-content-audacity-link-status-v1", schemaVersion: 1, projectId, projectTitle, link: serializeAudacityLink(row) };
  } finally {
    database.close();
  }
}

export function persistAudacityWatcherStateAt(dataDir, context, watcher, enabled) {
  if (!watcher || watcher.projectId !== context.projectId || watcher.title !== context.projectTitle
    || !path.isAbsolute(String(watcher.projectPath || "")) || !watcher.selectedTrackId || !watcher.selectedTrackName
    || !["3.7.x", "4.x"].includes(watcher.appVersion)) {
    throw new Error("L’état du watcher Audacity ne correspond pas au projet Desktop actif.");
  }
  const database = new DatabaseSync(path.join(dataDir, "track-content.db"));
  let transactionOpen = false;
  try {
    database.exec("BEGIN IMMEDIATE");
    transactionOpen = true;
    const project = database.prepare(`
      SELECT p.title,p.current_revision,p.archived_at_ms,c.draft_id,c.studio_title,c.capcut_title,
        l.project_path,l.project_title,l.app_version,l.selected_track_id,l.selected_track_name,l.watcher_enabled
      FROM projects p LEFT JOIN capcut_links c ON c.project_id=p.project_id
      LEFT JOIN audacity_links l ON l.project_id=p.project_id WHERE p.project_id=?
    `).get(context.projectId);
    if (!project || project.archived_at_ms !== null || project.current_revision !== context.expectedRevision) {
      throw new Error("Le projet Desktop a changé, est absent ou archivé depuis le précontrôle Audacity.");
    }
    if (project.title !== context.projectTitle || project.studio_title !== context.projectTitle || project.capcut_title !== context.projectTitle || !project.draft_id) {
      throw new Error("La surveillance exige les titres Desktop/Studio/CapCut exactement identiques et un brouillon lié.");
    }
    if (!project.project_path || audacityPathKey(project.project_path) !== audacityPathKey(watcher.projectPath)
      || project.project_title !== watcher.title || project.app_version !== watcher.appVersion
      || project.selected_track_id !== watcher.selectedTrackId || project.selected_track_name !== watcher.selectedTrackName) {
      throw new Error("Le watcher ne correspond pas au fichier, à la version et à la piste Audacity déjà liés.");
    }
    const currentlyEnabled = Boolean(project.watcher_enabled);
    if (currentlyEnabled === Boolean(enabled)) {
      database.exec("COMMIT");
      transactionOpen = false;
      return { format: "track-content-audacity-watcher-state-v1", schemaVersion: 1, projectId: context.projectId, saved: false, alreadyInState: true, watcherEnabled: currentlyEnabled };
    }
    const now = Date.now();
    database.prepare("UPDATE audacity_links SET watcher_enabled=?,updated_at_ms=? WHERE project_id=?")
      .run(enabled ? 1 : 0, now, context.projectId);
    const operationId = `audacity-watcher-${randomUUID()}`;
    const approvalId = String(process.env.TRACK_AGENT_DESKTOP_APPROVAL_ID || "").trim();
    const inputs = { projectPath: watcher.projectPath, appVersion: watcher.appVersion, selectedTrackId: watcher.selectedTrackId, selectedTrackName: watcher.selectedTrackName, approvalId };
    const outputs = { watcherId: watcher.watcherId, watcherEnabled: Boolean(enabled), state: watcher.state };
    database.prepare(`
      INSERT INTO operations(operation_id,project_id,draft_id,tool_id,status,settings_json,inputs_json,outputs_json,error,created_at_ms,started_at_ms,completed_at_ms,duration_ms)
      VALUES(?,?,?,'audio','completed',?,?,?,?,?,?,?,NULL)
    `).run(operationId, context.projectId, project.draft_id,
      JSON.stringify({ action: enabled ? "audacity-watch-start" : "audacity-watch-stop" }),
      JSON.stringify(inputs), JSON.stringify(outputs), null, now, now, now);
    database.exec("COMMIT");
    transactionOpen = false;
    return { format: "track-content-audacity-watcher-state-v1", schemaVersion: 1, projectId: context.projectId, operationId, saved: true, alreadyInState: false, watcherEnabled: Boolean(enabled), watcher };
  } catch (error) {
    if (transactionOpen) database.exec("ROLLBACK");
    throw error;
  } finally {
    database.close();
  }
}

export function persistAudacityLinkAt(dataDir, context, preflight, projectInfo) {
  if (!preflight || preflight.title !== context.projectTitle || path.resolve(preflight.projectPath || "") !== path.resolve(context.projectPath)
    || preflight.appVersion !== context.appVersion || !/^[a-f0-9]{64}$/i.test(String(preflight.fingerprint || ""))
    || preflight.capabilities?.scriptPipeAvailable !== true) {
    throw new Error("Le précontrôle Audacity ne prouve pas le titre, le chemin, l’empreinte, la version et le pipe attendus.");
  }
  if (!projectInfo || path.resolve(projectInfo.projectPath || "") !== path.resolve(context.projectPath)
    || projectInfo.title !== context.projectTitle || projectInfo.appVersion !== context.appVersion
    || projectInfo.fingerprint !== preflight.fingerprint || !Array.isArray(projectInfo.tracks)) {
    throw new Error("La lecture de projet Audacity ne correspond plus au précontrôle.");
  }
  const trackMatches = projectInfo.tracks.filter((track) => String(track.trackId ?? "") === context.trackId && String(track.name ?? "") === context.trackName);
  if (trackMatches.length !== 1) throw new Error("La piste sélectionnée n’est pas unique dans le projet Audacity précontrôlé.");
  const resolvedPath = path.resolve(context.projectPath);
  if (path.extname(resolvedPath).toLowerCase() !== ".aup3") throw new Error("La liaison doit cibler un fichier Audacity .aup3.");
  const pathKey = audacityPathKey(resolvedPath);
  const database = new DatabaseSync(path.join(dataDir, "track-content.db"));
  let transactionOpen = false;
  try {
    database.exec("BEGIN IMMEDIATE");
    transactionOpen = true;
    const project = database.prepare(`
      SELECT p.title,p.current_revision,p.archived_at_ms,l.draft_id,l.studio_title,l.capcut_title
      FROM projects p LEFT JOIN capcut_links l ON l.project_id=p.project_id WHERE p.project_id=?
    `).get(context.projectId);
    if (!project || project.archived_at_ms !== null) throw new Error("Le projet Desktop est introuvable ou archivé.");
    if (project.title !== context.projectTitle || project.studio_title !== context.projectTitle || project.capcut_title !== context.projectTitle || !project.draft_id) {
      throw new Error("La liaison Audacity exige un projet Desktop et un brouillon CapCut lié portant exactement le même titre.");
    }
    if (project.current_revision !== context.expectedRevision) throw new Error("La révision du projet a changé pendant le précontrôle; relance l’action.");
    const existingRow = database.prepare(`
      SELECT project_id,draft_id,project_title,project_path,path_key,fingerprint,app_version,selected_track_id,selected_track_name,watcher_enabled,linked_at_ms,updated_at_ms
      FROM audacity_links WHERE project_id=?
    `).get(context.projectId) || null;
    const existing = serializeAudacityLink(existingRow);
    const duplicate = database.prepare("SELECT project_id FROM audacity_links WHERE path_key=? AND project_id<>?").get(pathKey, context.projectId);
    if (duplicate) throw new Error(`Ce projet Audacity est déjà lié au projet Desktop ${duplicate.project_id}.`);
    if (existing && existing.pathKey !== pathKey) {
      if (context.replaceExisting !== "true" || !context.expectedCurrentFingerprint || context.expectedCurrentFingerprint !== existing.fingerprint) {
        throw new Error("Un autre projet Audacity est déjà lié ici. Pour remplacer la liaison, confirme explicitement Remplacer et fournis son empreinte actuelle exacte.");
      }
    }
    if (context.expectedCurrentFingerprint && existing?.fingerprint !== context.expectedCurrentFingerprint) {
      throw new Error("L’empreinte de la liaison a changé; relis son état avant de la remplacer.");
    }
    const now = Date.now();
    const link = {
      projectId: context.projectId,
      draftId: project.draft_id,
      projectTitle: context.projectTitle,
      projectPath: resolvedPath,
      pathKey,
      fingerprint: preflight.fingerprint,
      appVersion: context.appVersion,
      selectedTrackId: context.trackId,
      selectedTrackName: context.trackName,
      watcherEnabled: false,
      linkedAtMs: Number(existing?.linkedAtMs || now),
      updatedAtMs: now,
    };
    const unchanged = existing && existing.pathKey === link.pathKey && existing.fingerprint === link.fingerprint
      && existing.appVersion === link.appVersion && existing.selectedTrackId === link.selectedTrackId
      && existing.selectedTrackName === link.selectedTrackName && existing.draftId === link.draftId;
    if (unchanged) {
      database.exec("COMMIT");
      transactionOpen = false;
      return { format: "track-content-audacity-link-save-v1", schemaVersion: 1, projectId: context.projectId, saved: false, alreadyLinked: true, link: existing };
    }
    database.prepare(`
      INSERT INTO audacity_links(project_id,draft_id,project_title,project_path,path_key,fingerprint,app_version,selected_track_id,selected_track_name,watcher_enabled,linked_at_ms,updated_at_ms)
      VALUES(?,?,?,?,?,?,?,?,?,0,?,?)
      ON CONFLICT(project_id) DO UPDATE SET draft_id=excluded.draft_id,project_title=excluded.project_title,
        project_path=excluded.project_path,path_key=excluded.path_key,fingerprint=excluded.fingerprint,
        app_version=excluded.app_version,selected_track_id=excluded.selected_track_id,
        selected_track_name=excluded.selected_track_name,watcher_enabled=0,updated_at_ms=excluded.updated_at_ms
    `).run(link.projectId, link.draftId, link.projectTitle, link.projectPath, link.pathKey, link.fingerprint,
      link.appVersion, link.selectedTrackId, link.selectedTrackName, link.linkedAtMs, link.updatedAtMs);
    const operationId = `audacity-link-${randomUUID()}`;
    const approvalId = String(process.env.TRACK_AGENT_DESKTOP_APPROVAL_ID || "").trim();
    const outputs = { saved: true, link, approvalId };
    database.prepare(`
      INSERT INTO operations(operation_id,project_id,draft_id,tool_id,status,settings_json,inputs_json,outputs_json,error,created_at_ms,started_at_ms,completed_at_ms,duration_ms)
      VALUES(?,?,?,'audio','completed',?,?,?,?,?,?,?,NULL)
    `).run(operationId, context.projectId, project.draft_id,
      JSON.stringify({ action: "audacity-link-save", appVersion: context.appVersion }),
      JSON.stringify({ projectPath: resolvedPath, fingerprint: preflight.fingerprint, selectedTrackId: context.trackId, selectedTrackName: context.trackName, approvalId }),
      JSON.stringify(outputs), null, now, now, now);
    database.exec("COMMIT");
    transactionOpen = false;
    return { format: "track-content-audacity-link-save-v1", schemaVersion: 1, projectId: context.projectId, operationId, saved: true, alreadyLinked: false, link };
  } catch (error) {
    if (transactionOpen) database.exec("ROLLBACK");
    throw error;
  } finally {
    database.close();
  }
}

function requireDesktopApproval(context) {
  const scriptId = `audacity.${context.action}`;
  if (!process.env.TRACK_AGENT_SCRIPT_RUN_ID?.trim() || !process.env.TRACK_AGENT_DESKTOP_APPROVAL_ID?.trim()
    || process.env.TRACK_AGENT_SCRIPT_ID !== scriptId
    || process.env.TRACK_AGENT_DESKTOP_APPROVED_SCRIPT_ID !== scriptId
    || process.env.TRACK_AGENT_SCRIPT_PROJECT_ID !== context.projectId
    || process.env.TRACK_AGENT_DESKTOP_APPROVED_PROJECT_ID !== context.projectId) {
    throw new Error("Cette action Audacity doit être lancée par Track Content Desktop après une approbation liée au projet.");
  }
}

async function reserveLoopbackPort() {
  const server = createServer();
  await new Promise((resolve, reject) => { server.once("error", reject); server.listen(0, "127.0.0.1", resolve); });
  const port = server.address().port;
  await new Promise((resolve, reject) => server.close((error) => error ? reject(error) : resolve()));
  return port;
}

async function startLocalService(dataDir) {
  const port = await reserveLoopbackPort();
  const errors = [];
  const child = spawn(process.execPath, [path.join(ROOT, "tools", "speech-removal-server.mjs")], {
    cwd: ROOT,
    windowsHide: true,
    stdio: ["ignore", "ignore", "pipe"],
    env: { ...process.env, TRACK_SPEECH_PORT: String(port), TRACK_SPEECH_NATIVE_WORKER: "1", TRACK_CONTENT_DESKTOP_DATA_DIR: dataDir },
  });
  child.stderr.setEncoding("utf8");
  child.stderr.on("data", (chunk) => { if (errors.join("").length < 10_000) errors.push(String(chunk).slice(0, 10_000)); });
  const baseUrl = `http://127.0.0.1:${port}`;
  const deadline = Date.now() + START_TIMEOUT_MS;
  while (Date.now() < deadline) {
    if (child.exitCode !== null) throw new Error(`Le service local Audacity s’est arrêté au démarrage. ${errors.join("").trim()}`);
    try {
      const response = await fetch(`${baseUrl}/api/audacity/health`, { cache: "no-store", signal: AbortSignal.timeout(2000) });
      if (response.status !== 404) return { child, baseUrl };
    } catch { /* attend l’ouverture de la route locale */ }
    await new Promise((resolve) => setTimeout(resolve, 150));
  }
  child.kill();
  throw new Error(`La passerelle locale Audacity n’a pas répondu à temps. ${errors.join("").trim()}`);
}

async function stopLocalService(child) {
  if (child.exitCode !== null) return;
  child.kill();
  await Promise.race([new Promise((resolve) => child.once("exit", resolve)), new Promise((resolve) => setTimeout(resolve, 4000))]);
}

function nativeServiceManifestPath(dataDir) {
  return path.join(dataDir, "services", "audacity-pipeline.json");
}

async function readNativeServiceManifest(dataDir) {
  try {
    const manifest = JSON.parse(await readFile(nativeServiceManifestPath(dataDir), "utf8"));
    if (manifest?.format !== "track-content-audacity-service-v1" || manifest.schemaVersion !== 1
      || !Number.isInteger(manifest.port) || manifest.port < 1 || manifest.port > 65535
      || typeof manifest.token !== "string" || manifest.token.length < 48
      || path.resolve(String(manifest.dataDir || "")) !== path.resolve(dataDir)) {
      throw new Error("Le manifeste du service Audacity Desktop est invalide; aucun processus ne sera contrôlé.");
    }
    return manifest;
  } catch (error) {
    if (error?.code === "ENOENT") return null;
    throw error;
  }
}

function serviceUnavailable(error) {
  return error?.cause?.code === "ECONNREFUSED" || error?.cause?.code === "ETIMEDOUT" || error?.cause?.code === "ECONNRESET";
}

async function writeNativeServiceManifest(dataDir, manifest) {
  const target = nativeServiceManifestPath(dataDir);
  await mkdir(path.dirname(target), { recursive: true });
  const temporary = `${target}.${randomUUID()}.tmp`;
  try {
    await writeFile(temporary, `${JSON.stringify(manifest, null, 2)}\n`, { encoding: "utf8", flag: "wx" });
    await rename(temporary, target);
  } catch (error) {
    await rm(temporary, { force: true }).catch(() => undefined);
    throw error;
  }
}

async function removeNativeServiceManifest(dataDir) {
  await rm(nativeServiceManifestPath(dataDir), { force: true });
}

async function requestJson(baseUrl, pathname, { method = "GET", body, token } = {}) {
  const headers = body === undefined ? {} : { "Content-Type": "application/json" };
  if (token) headers.Authorization = `Bearer ${token}`;
  const response = await fetch(new URL(pathname, baseUrl), {
    method, cache: "no-store", headers,
    body: body === undefined ? undefined : JSON.stringify(body), signal: AbortSignal.timeout(30_000),
  });
  const payload = await response.json().catch(() => ({}));
  if (!response.ok) throw new Error(payload.error || payload.message || `La passerelle Audacity a répondu ${response.status}.`);
  return payload;
}

async function withAudacityService(dataDir, callback) {
  const persistent = await readPersistentServiceStatus(dataDir);
  if (persistent?.running) {
    return callback(`http://127.0.0.1:${persistent.manifest.port}`, persistent.manifest.token);
  }
  const local = await startLocalService(dataDir);
  try { return await callback(local.baseUrl, ""); }
  finally { await stopLocalService(local.child); }
}

async function sha256File(filePath) {
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(filePath)) hash.update(chunk);
  return hash.digest("hex");
}

function pathIsWithin(root, target) {
  const relative = path.relative(root, target);
  return relative === "" || (relative !== ".." && !relative.startsWith(`..${path.sep}`) && !path.isAbsolute(relative));
}

async function readPersistentServiceStatus(dataDir) {
  const manifest = await readNativeServiceManifest(dataDir);
  if (!manifest) return null;
  try {
    const status = await requestJson(`http://127.0.0.1:${manifest.port}`, "/api/native/audacity/service-status", { token: manifest.token });
    return { running: true, manifest, status };
  } catch (error) {
    if (serviceUnavailable(error)) return { running: false, manifest, status: null };
    throw error;
  }
}

async function startPersistentService(dataDir) {
  const existing = await readPersistentServiceStatus(dataDir);
  if (existing?.running) return { ...existing, alreadyRunning: true };
  if (existing?.manifest) await removeNativeServiceManifest(dataDir);

  const port = await reserveLoopbackPort();
  const token = `${randomUUID()}${randomUUID()}`;
  const child = spawn(process.execPath, [path.join(ROOT, "tools", "speech-removal-server.mjs")], {
    cwd: ROOT,
    detached: true,
    windowsHide: true,
    stdio: "ignore",
    env: {
      ...process.env,
      TRACK_SPEECH_PORT: String(port),
      TRACK_SPEECH_NATIVE_WORKER: "1",
      TRACK_AUDACITY_PIPELINE_SERVICE: "1",
      TRACK_AUDACITY_PIPELINE_TOKEN: token,
      TRACK_CONTENT_DESKTOP_DATA_DIR: dataDir,
    },
  });
  child.unref();
  const manifest = {
    format: "track-content-audacity-service-v1",
    schemaVersion: 1,
    port,
    pid: child.pid || null,
    token,
    dataDir: path.resolve(dataDir),
    startedAt: new Date().toISOString(),
  };
  const baseUrl = `http://127.0.0.1:${port}`;
  const deadline = Date.now() + START_TIMEOUT_MS;
  let lastError = null;
  while (Date.now() < deadline) {
    try {
      const status = await requestJson(baseUrl, "/api/native/audacity/service-status", { token });
      await writeNativeServiceManifest(dataDir, manifest);
      return { running: true, alreadyRunning: false, manifest, status };
    } catch (error) {
      lastError = error;
      if (!serviceUnavailable(error) && error?.cause?.code !== "ECONNREFUSED" && !(error instanceof TypeError)) {
        child.kill();
        throw error;
      }
      await new Promise((resolve) => setTimeout(resolve, 200));
    }
  }
  child.kill();
  throw new Error(`Le service Audacity natif n’a pas démarré à temps.${lastError ? ` ${lastError.message}` : ""}`);
}

async function stopPersistentService(dataDir, knownManifest = null) {
  const manifest = knownManifest || await readNativeServiceManifest(dataDir);
  if (!manifest) return { stopped: true, alreadyStopped: true };
  const baseUrl = `http://127.0.0.1:${manifest.port}`;
  try {
    await requestJson(baseUrl, "/api/native/audacity/service-stop", { method: "POST", body: {}, token: manifest.token });
  } catch (error) {
    if (!serviceUnavailable(error)) throw error;
  }
  const deadline = Date.now() + 8000;
  while (Date.now() < deadline) {
    try {
      await requestJson(baseUrl, "/api/native/audacity/service-status", { token: manifest.token });
    } catch (error) {
      if (serviceUnavailable(error)) {
        await removeNativeServiceManifest(dataDir);
        return { stopped: true, alreadyStopped: false };
      }
      throw error;
    }
    await new Promise((resolve) => setTimeout(resolve, 150));
  }
  throw new Error("Le service Audacity a accepté l’arrêt mais répond toujours après huit secondes.");
}

function audacityWatcherStatus(dataDir, project, service) {
  const linkStatus = getAudacityLinkAt(dataDir, project.projectId, project.projectTitle);
  const watcher = service?.status?.watchers?.find((item) => item.projectId === project.projectId) || null;
  const runs = (service?.status?.runs || []).filter((run) => run.projectId === project.projectId);
  return {
    format: "track-content-audacity-watch-status-v1",
    schemaVersion: 1,
    ...project,
    link: linkStatus.link,
    serviceRunning: Boolean(service?.running),
    serviceStartedAt: service?.manifest?.startedAt || null,
    watcher,
    runs,
    warning: linkStatus.link?.watcherEnabled && !service?.running ? "La surveillance est enregistrée mais le service local est arrêté." : null,
  };
}

async function configureNativeWatcher(dataDir, project, enabled, service = null) {
  const linkStatus = getAudacityLinkAt(dataDir, project.projectId, project.projectTitle);
  const link = linkStatus.link;
  if (!link) throw new Error("Liez d’abord le projet Audacity et sa piste exacte au projet Desktop.");
  const existingService = service || await startPersistentService(dataDir);
  const { manifest } = existingService;
  const pathName = enabled
    ? "/api/audacity/watchers"
    : `/api/audacity/watchers/${encodeURIComponent(project.projectId)}/state`;
  const watcherResponse = await requestJson(`http://127.0.0.1:${manifest.port}`, pathName, {
    method: "POST",
    token: manifest.token,
    body: enabled ? {
      projectId: project.projectId,
      projectPath: link.projectPath,
      title: project.projectTitle,
      appVersion: link.appVersion,
      selectedTrackId: link.selectedTrackId,
      selectedTrackName: link.selectedTrackName,
      watcherEnabled: true,
    } : { enabled: false },
  });
  const watcher = watcherResponse.watcher;
  const persisted = persistAudacityWatcherStateAt(dataDir, { ...project, expectedRevision: project.expectedRevision }, watcher, enabled);
  return { service: existingService, watcher, persisted };
}

async function rollbackFailedWatcherStart(dataDir, project, service, watcherWasEnabled) {
  if (watcherWasEnabled || !service?.running || !service.manifest) return;
  try {
    const current = await requestJson(`http://127.0.0.1:${service.manifest.port}`, "/api/native/audacity/service-status", { token: service.manifest.token });
    const watcher = current.watchers.find((item) => item.projectId === project.projectId);
    if (watcher) {
      const response = await requestJson(`http://127.0.0.1:${service.manifest.port}`, `/api/audacity/watchers/${encodeURIComponent(project.projectId)}/state`, {
        method: "POST", body: { enabled: false }, token: service.manifest.token,
      });
      try {
        persistAudacityWatcherStateAt(dataDir, { ...project, expectedRevision: project.expectedRevision }, response.watcher, false);
      } catch { /* Le watcher est désactivé même si le projet a changé pendant la compensation. */ }
    }
    const after = await requestJson(`http://127.0.0.1:${service.manifest.port}`, "/api/native/audacity/service-status", { token: service.manifest.token });
    if (!after.watchers.some((item) => item.watcherEnabled) && after.activeRunIds.length === 0) {
      await stopPersistentService(dataDir, service.manifest);
    }
  } catch { /* L’erreur de démarrage initiale reste prioritaire. */ }
}

async function loadPipelineRun(context) {
  await hydrateAudacityPipeline({ startWatcher: false });
  const run = await getAudacityRun(context.runId);
  if (!run) throw new Error("Le run audio est introuvable.");
  if (run.projectId !== context.projectId) throw new Error("Le run audio n’appartient pas au projet Desktop actif.");
  return run;
}

async function audacityRunFiles(context) {
  const run = await loadPipelineRun(context);
  const root = await realpath(audacityPipelineRoot());
  const definitions = await listAudacityRunFiles(run.runId) || [];
  const files = [];
  for (const definition of definitions) {
    const resolved = readAudacityRunFile(run.runId, definition.kind);
    if (!resolved) {
      files.push({ ...definition, available: false, error: "Fichier de sortie indisponible pour cet état du run." });
      continue;
    }
    const filePath = await realpath(resolved.file);
    if (!pathIsWithin(root, filePath)) throw new Error("Une sortie Audacity pointe hors du stockage Desktop autorisé.");
    const metadata = await stat(filePath);
    if (!metadata.isFile()) throw new Error("Une sortie Audacity n’est pas un fichier régulier.");
    files.push({
      kind: definition.kind,
      name: resolved.name,
      mimeType: resolved.mime,
      storageRef: filePath,
      sizeBytes: metadata.size,
      sha256: await sha256File(filePath),
      available: true,
    });
  }
  return { format: "track-content-audacity-run-files-v1", schemaVersion: 1, projectId: run.projectId, runId: run.runId, files };
}

async function approvePipelineRun(dataDir, context) {
  requireDesktopApproval(context);
  const run = await loadPipelineRun(context);
  if (context.audioApproved !== "true") throw new Error("L’approbation Desktop doit confirmer explicitement l’écoute et la validation de l’audio.");
  return withAudacityService(dataDir, async (baseUrl, token) => {
    const result = await requestJson(baseUrl, `/api/audio-pipeline/runs/${encodeURIComponent(run.runId)}/approve`, {
      method: "POST",
      body: {
        variantProfile: context.variantProfile,
        audioApproved: true,
        transcriptionApproved: context.transcriptionApproved === "true",
      },
      token,
    });
    return { format: "track-content-audacity-run-approval-v1", schemaVersion: 1, projectId: run.projectId, run: result.run };
  });
}

async function preflightPipelineCapcut(dataDir, context) {
  const run = await loadPipelineRun(context);
  const audacityLink = getAudacityLinkAt(dataDir, context.projectId, context.projectTitle).link;
  verifyAudacityCapcutTargetAt(dataDir, context, audacityLink);
  const plan = await preflightAudacityCapcutApply({
    runId: run.runId,
    projectId: context.projectId,
    title: context.projectTitle,
    draftId: context.draftId,
    variantProfile: context.variantProfile,
  });
  return { format: "track-content-audacity-capcut-preflight-v1", schemaVersion: 1, projectId: run.projectId, plan };
}

async function applyPipelineCapcut(dataDir, context) {
  requireDesktopApproval(context);
  const run = await loadPipelineRun(context);
  const audacityLink = getAudacityLinkAt(dataDir, context.projectId, context.projectTitle).link;
  verifyAudacityCapcutTargetAt(dataDir, context, audacityLink);
  return withAudacityService(dataDir, async (baseUrl, token) => {
    const response = await requestJson(baseUrl, `/api/audio-pipeline/runs/${encodeURIComponent(run.runId)}/capcut/apply`, {
      method: "POST",
      body: {
        projectId: context.projectId,
        title: context.projectTitle,
        draftId: context.draftId,
        variantProfile: context.variantProfile,
      },
      token,
    });
    return { format: "track-content-audacity-capcut-apply-v1", schemaVersion: 1, projectId: run.projectId, result: response.result };
  });
}

async function run(context) {
  const configuredDataDir = String(process.env.TRACK_CONTENT_DESKTOP_DATA_DIR || "").trim();
  const localAppData = String(process.env.LOCALAPPDATA || "").trim();
  const dataDir = path.resolve(configuredDataDir || path.join(localAppData, "TrackContent", "Desktop"));
  await access(dataDir);
  const project = verifyDesktopProjectAt(dataDir, context.projectId, context.projectTitle);
  if (context.action === "run-files") return audacityRunFiles(context);
  if (context.action === "run-approve") return approvePipelineRun(dataDir, context);
  if (context.action === "capcut-preflight") return preflightPipelineCapcut(dataDir, context);
  if (context.action === "capcut-apply") return applyPipelineCapcut(dataDir, context);
  if (context.action === "link-status") return getAudacityLinkAt(dataDir, context.projectId, context.projectTitle);
  if (context.action === "watch-status") {
    return audacityWatcherStatus(dataDir, project, await readPersistentServiceStatus(dataDir));
  }
  if (context.action === "watch-start") {
    requireDesktopApproval(context);
    const link = getAudacityLinkAt(dataDir, context.projectId, context.projectTitle).link;
    if (!link) throw new Error("Liez d’abord le projet Audacity et sa piste exacte au projet Desktop.");
    const service = await startPersistentService(dataDir);
    const watcherWasEnabled = Boolean(link.watcherEnabled || service.status.watchers.some((item) => item.projectId === context.projectId && item.watcherEnabled));
    try {
      const configured = await configureNativeWatcher(dataDir, project, true, service);
      const status = await requestJson(`http://127.0.0.1:${service.manifest.port}`, "/api/native/audacity/service-status", { token: service.manifest.token });
      return { ...configured.persisted, watcher: configured.watcher, serviceRunning: true, activeWatchers: status.watchers.filter((item) => item.watcherEnabled).length };
    } catch (error) {
      await rollbackFailedWatcherStart(dataDir, project, service, watcherWasEnabled);
      throw error;
    }
  }
  if (context.action === "watch-stop") {
    requireDesktopApproval(context);
    const link = getAudacityLinkAt(dataDir, context.projectId, context.projectTitle).link;
    if (!link) throw new Error("Aucune liaison Audacity n’est enregistrée pour le projet Desktop actif.");
    let service = await readPersistentServiceStatus(dataDir);
    if (!service?.running) {
      const { child, baseUrl } = await startLocalService(dataDir);
      try {
        const response = await requestJson(baseUrl, `/api/audacity/watchers/${encodeURIComponent(context.projectId)}/state`, { method: "POST", body: { enabled: false } });
        const persisted = persistAudacityWatcherStateAt(dataDir, { ...project, expectedRevision: project.expectedRevision }, response.watcher, false);
        return { ...persisted, serviceRunning: false, watcher: response.watcher };
      } finally { await stopLocalService(child); }
    }
    const configured = await configureNativeWatcher(dataDir, project, false, service);
    service = await readPersistentServiceStatus(dataDir);
    const activeWatchers = service.status.watchers.filter((item) => item.watcherEnabled).length;
    let serviceStopped = false;
    if (activeWatchers === 0 && service.status.activeRunIds.length === 0) {
      await stopPersistentService(dataDir, service.manifest);
      serviceStopped = true;
    }
    return { ...configured.persisted, watcher: configured.watcher, serviceRunning: !serviceStopped, serviceStopped, activeWatchers };
  }
  const { child, baseUrl } = await startLocalService(dataDir);
  try {
    if (context.action === "health") {
      const payload = await requestJson(baseUrl, "/api/audacity/health");
      return { format: "track-content-audacity-health-v1", schemaVersion: 1, ...project, health: payload };
    }
    if (context.action === "projects") {
      const payload = await requestJson(baseUrl, "/api/audacity/projects");
      return { format: "track-content-audacity-projects-v1", schemaVersion: 1, ...project, projects: payload.projects || [] };
    }
    const query = new URLSearchParams({ projectPath: context.projectPath, appVersion: context.appVersion });
    if (context.fingerprint) query.set("fingerprint", context.fingerprint);
    if (context.action === "info") {
      const payload = await requestJson(baseUrl, `/api/audacity/projects/info?${query}`);
      return { format: "track-content-audacity-project-info-v1", schemaVersion: 1, ...project, project: payload.project };
    }
    const payload = await requestJson(baseUrl, "/api/audacity/link/preflight", {
      method: "POST",
      body: { projectPath: context.projectPath, title: context.projectTitle, fingerprint: context.fingerprint, appVersion: context.appVersion },
    });
    if (context.action === "link-save") {
      requireDesktopApproval(context);
      const projectInfo = await requestJson(baseUrl, `/api/audacity/projects/info?${query}`);
      const result = persistAudacityLinkAt(dataDir, { ...context, expectedRevision: project.expectedRevision }, payload, projectInfo.project);
      return { ...result, preflight: payload, selectedTrack: { id: context.trackId, name: context.trackName } };
    }
    return { format: "track-content-audacity-link-preflight-v1", schemaVersion: 1, ...project, preflight: payload };
  } finally {
    await stopLocalService(child);
  }
}

async function main() {
  try {
    const context = parseAudacityArgs(process.argv.slice(2));
    if (["link-save", "watch-start", "watch-stop", "run-approve", "capcut-apply"].includes(context.action)) requireDesktopApproval(context);
    process.stdout.write(`${JSON.stringify(await run(context))}\n`);
  }
  catch (error) { process.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`); process.exitCode = 1; }
}

if (path.resolve(process.argv[1] || "") === fileURLToPath(import.meta.url)) await main();
