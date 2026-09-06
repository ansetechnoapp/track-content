#!/usr/bin/env node

import { existsSync } from "node:fs";
import { mkdir, readFile, readdir, rename, rm, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { createHash } from "node:crypto";

const PROJECT_ROOT = process.cwd();
const SPEECH_ROOT = path.join(PROJECT_ROOT, "work", "speech-projects");
const CAPCUT_CONTROL_ROOT = path.join(PROJECT_ROOT, "work", "capcut-control");
const HISTORY_FILE = path.join(CAPCUT_CONTROL_ROOT, "history.json");
const REPORT_FILE = path.join(CAPCUT_CONTROL_ROOT, `speech-migration-report-${new Date().toISOString().slice(0, 10)}.json`);
const BACKUP_PATH = path.join(process.env.LOCALAPPDATA || "", "CapCut", "User Data", "CapCut-Draft-Backups", "0826.capcut-backup-20260826-204650");

function isSpeechDirectory(name) {
  return /^speech-[a-z0-9-]+$/i.test(name);
}

async function readJson(file) {
  try { return JSON.parse(await readFile(file, "utf8")); } catch { return null; }
}

async function directoryBytes(directory) {
  let total = 0;
  async function visit(current) {
    let entries = [];
    try { entries = await readdir(current, { withFileTypes: true }); } catch { return; }
    for (const entry of entries) {
      const candidate = path.join(current, entry.name);
      if (entry.isDirectory()) await visit(candidate);
      else {
        try { total += (await stat(candidate)).size; } catch { /* best effort for the report */ }
      }
    }
  }
  await visit(directory);
  return total;
}

async function loadHistory() {
  const history = await readJson(HISTORY_FILE);
  return Array.isArray(history) ? history : [];
}

async function writeJsonAtomic(file, value) {
  await mkdir(path.dirname(file), { recursive: true });
  const temporary = `${file}.migration-${process.pid}.tmp`;
  await writeFile(temporary, `${JSON.stringify(value, null, 2)}\n`, "utf8");
  await rename(temporary, file);
}

async function main() {
  const apply = process.argv.includes("--apply");
  if (!existsSync(SPEECH_ROOT)) {
    const report = { version: 1, mode: apply ? "apply" : "dry-run", speechRoot: SPEECH_ROOT, directories: [], extractedOperations: [], deleted: [], activePointerDeleted: false, backupPreserved: existsSync(BACKUP_PATH), note: "Aucun espace speech autonome à migrer." };
    await writeJsonAtomic(REPORT_FILE, report);
    console.log(JSON.stringify(report, null, 2));
    return;
  }
  const entries = await readdir(SPEECH_ROOT, { withFileTypes: true });
  const directories = [];
  const extractedOperations = [];
  const seenOperationIds = new Set();
  for (const entry of entries) {
    if (!entry.isDirectory() || !isSpeechDirectory(entry.name)) continue;
    const directory = path.join(SPEECH_ROOT, entry.name);
    const project = await readJson(path.join(directory, "project.json"));
    const history = Array.isArray(project?.capcutHistory) ? project.capcutHistory : [];
    const verified = history.filter((item) => item?.type === "apply" && item?.status === "verified");
    for (const operation of verified) {
      const operationId = String(operation.operationId || "");
      const dedupeKey = operationId || createHash("sha256").update(JSON.stringify(operation)).digest("hex");
      if (seenOperationIds.has(dedupeKey)) continue;
      seenOperationIds.add(dedupeKey);
      extractedOperations.push({
        tool: "speech-human",
        orphaned: true,
        legacyProjectId: project?.projectId || entry.name,
        legacyProjectName: project?.projectName || null,
        draftId: null,
        ...operation,
      });
    }
    directories.push({ name: entry.name, path: directory, bytes: await directoryBytes(directory), verifiedOperationCount: verified.length, capcutPath: project?.capcutPath || null });
  }
  const activePointer = path.join(SPEECH_ROOT, "active-project.json");
  const report = {
    version: 1,
    mode: apply ? "apply" : "dry-run",
    generatedAt: new Date().toISOString(),
    speechRoot: SPEECH_ROOT,
    directories,
    extractedOperations,
    backupPreserved: existsSync(BACKUP_PATH),
    backupPath: BACKUP_PATH,
    deleted: apply ? directories.map((item) => item.path) : [],
    activePointerDeleted: apply && existsSync(activePointer),
    radicalCleanup: "Suppression limitée à work/speech-projects; aucune archive supplémentaire créée.",
  };
  if (apply) {
    const history = await loadHistory();
    const existing = new Set(history.filter((item) => item?.tool === "speech-human").map((item) => String(item.operationId || item.id || "")));
    const merged = [...history, ...extractedOperations.filter((item) => !existing.has(String(item.operationId || "")))].slice(-200);
    await writeJsonAtomic(HISTORY_FILE, merged);
    for (const directory of directories) await rm(directory.path, { recursive: true, force: true });
    await rm(activePointer, { force: true });
  }
  await writeJsonAtomic(REPORT_FILE, report);
  console.log(JSON.stringify(report, null, 2));
}

await main();
