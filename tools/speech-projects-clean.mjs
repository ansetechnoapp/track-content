#!/usr/bin/env node

import { access, readFile, readdir, rm, stat } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const DEFAULT_SPEECH_PROJECTS_ROOT = path.join(ROOT, "work", "speech-projects");
const DEFAULT_TTL_DAYS = 14;

export function formatBytes(bytes) {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 Mo";
  const gib = bytes / (1024 ** 3);
  if (gib >= 1) return `${gib.toFixed(2)} Go`;
  return `${(bytes / (1024 ** 2)).toFixed(1)} Mo`;
}

async function directoryStats(dirPath) {
  let bytes = 0;
  let latestMtimeMs = (await stat(dirPath)).mtimeMs;
  const entries = await readdir(dirPath, { withFileTypes: true });
  for (const entry of entries) {
    const fullPath = path.join(dirPath, entry.name);
    if (entry.isDirectory()) {
      const child = await directoryStats(fullPath);
      bytes += child.bytes;
      if (child.latestMtimeMs > latestMtimeMs) latestMtimeMs = child.latestMtimeMs;
    } else if (entry.isFile()) {
      const info = await stat(fullPath);
      bytes += info.size;
      if (info.mtimeMs > latestMtimeMs) latestMtimeMs = info.mtimeMs;
    }
  }
  return { bytes, latestMtimeMs };
}

async function readActiveProjectId(projectsRoot) {
  try {
    const raw = await readFile(path.join(projectsRoot, "active-project.json"), "utf8");
    const parsed = JSON.parse(raw);
    return typeof parsed?.projectId === "string" ? parsed.projectId : null;
  } catch {
    return null;
  }
}

export async function cleanSpeechProjects(options = {}) {
  const projectsRoot = options.root ? path.resolve(options.root) : DEFAULT_SPEECH_PROJECTS_ROOT;
  const ttlDays = Number.isFinite(options.ttlDays) && options.ttlDays >= 0 ? options.ttlDays : DEFAULT_TTL_DAYS;
  const dryRun = Boolean(options.dryRun);
  const nowMs = Number.isFinite(options.nowMs) ? options.nowMs : Date.now();
  const cutoffMs = nowMs - ttlDays * 86_400_000;

  const exists = await access(projectsRoot).then(() => true).catch(() => false);
  if (!exists) {
    return {
      projectsRoot,
      totalBytes: 0,
      reclaimableBytes: 0,
      activeProjectId: null,
      deleted: [],
      kept: [],
      dryRun,
      ttlDays,
    };
  }

  const activeProjectId = await readActiveProjectId(projectsRoot);
  const entries = await readdir(projectsRoot, { withFileTypes: true });
  let totalBytes = 0;
  let reclaimableBytes = 0;
  const deleted = [];
  const kept = [];

  for (const entry of entries) {
    if (!entry.isDirectory()) continue;
    const projectDir = path.join(projectsRoot, entry.name);
    const { bytes, latestMtimeMs } = await directoryStats(projectDir);
    totalBytes += bytes;
    const isActive = activeProjectId !== null && entry.name === activeProjectId;
    const isExpired = latestMtimeMs < cutoffMs;
    if (!isActive && isExpired) {
      reclaimableBytes += bytes;
      deleted.push({ projectId: entry.name, path: projectDir, bytes, latestMtimeMs });
      if (!dryRun) {
        await rm(projectDir, { recursive: true, force: true });
      }
    } else {
      kept.push({ projectId: entry.name, bytes, reason: isActive ? "active" : "fresh" });
    }
  }

  return {
    projectsRoot,
    totalBytes,
    reclaimableBytes,
    activeProjectId,
    deleted,
    kept,
    dryRun,
    ttlDays,
  };
}

function parseCliArgs(argv) {
  let dryRun = false;
  let ttlDays = DEFAULT_TTL_DAYS;
  let root = DEFAULT_SPEECH_PROJECTS_ROOT;
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--dry-run") dryRun = true;
    else if (arg === "--ttl-days" && argv[index + 1]) {
      ttlDays = Number(argv[index + 1]);
      index += 1;
    } else if (arg.startsWith("--ttl-days=")) {
      ttlDays = Number(arg.slice("--ttl-days=".length));
    } else if (arg === "--root" && argv[index + 1]) {
      root = argv[index + 1];
      index += 1;
    } else if (arg.startsWith("--root=")) {
      root = arg.slice("--root=".length);
    }
  }
  return { dryRun, ttlDays, root };
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const args = parseCliArgs(process.argv.slice(2));
  const summary = await cleanSpeechProjects(args);
  const modeLabel = summary.dryRun ? "[DRY-RUN]" : "[PURGE]";
  console.log(`${modeLabel} Dossier : ${summary.projectsRoot} (TTL ${summary.ttlDays} j)`);
  console.log(`Volume total : ${formatBytes(summary.totalBytes)} | Récupérable : ${formatBytes(summary.reclaimableBytes)}`);
  if (summary.activeProjectId) {
    console.log(`Projet actif protégé : ${summary.activeProjectId}`);
  }
  for (const item of summary.deleted) {
    console.log(`- ${summary.dryRun ? "Ciblé" : "Supprimé"} : ${item.projectId} (${formatBytes(item.bytes)})`);
  }
  if (!summary.deleted.length) {
    console.log("Aucun projet expiré à purger.");
  }
}
