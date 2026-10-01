#!/usr/bin/env node

import { createHash, randomUUID } from "node:crypto";
import { createWriteStream } from "node:fs";
import { lstat, mkdir, readFile, realpath, rename, rm, statfs, writeFile } from "node:fs/promises";
import { spawnSync } from "node:child_process";
import { pipeline } from "node:stream/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { capcutMediaStream } from "./capcut-media-source.mjs";
import { createContactSheets } from "./contact-sheet-service.mjs";
import { withResourceLease } from "./resource-scheduler.mjs";

const MAX_SOURCE_BYTES = 250 * 1024 * 1024;
const CAPTURE_DENSITIES = new Set([4, 6, 9]);
const ENGINE_VERSION = 2;

export function parseCaptureRunnerArgs(argv) {
  const values = new Map();
  const allowed = new Set(["--project-id", "--media-id", "--mode", "--interval-seconds", "--captures-per-sheet", "--confirm"]);
  for (let index = 0; index < argv.length; index += 1) {
    const flag = argv[index];
    if (!allowed.has(flag)) throw new Error(`Option inconnue : ${flag}`);
    if (values.has(flag)) throw new Error(`Option répétée : ${flag}`);
    if (flag === "--confirm") {
      values.set(flag, "true");
      continue;
    }
    const value = argv[index + 1];
    if (!value || value.startsWith("--")) throw new Error(`Valeur absente pour ${flag}.`);
    values.set(flag, value);
    index += 1;
  }

  const projectId = values.get("--project-id")?.trim();
  const mediaId = values.get("--media-id")?.trim();
  const mode = values.get("--mode");
  const intervalSeconds = Number(values.get("--interval-seconds"));
  const capturesPerSheet = Number(values.get("--captures-per-sheet"));
  if (!projectId || projectId === "desktop-global") throw new Error("--project-id doit désigner un projet Desktop actif lié à CapCut.");
  if (!mediaId) throw new Error("--media-id doit désigner un média explicitement sélectionné dans le brouillon CapCut lié.");
  if (values.get("--confirm") !== "true") throw new Error("Ajoute --confirm après avoir relu le média CapCut et les réglages.");
  if (!["interval", "scene"].includes(mode)) throw new Error("--mode doit être « interval » ou « scene ».");
  if (!Number.isFinite(intervalSeconds) || intervalSeconds < 0.1 || intervalSeconds > 300) {
    throw new Error("--interval-seconds doit être compris entre 0,1 et 300.");
  }
  if (!CAPTURE_DENSITIES.has(capturesPerSheet)) throw new Error("--captures-per-sheet doit valoir 4, 6 ou 9.");
  return { projectId, mediaId, mode, intervalSeconds, capturesPerSheet };
}

export async function validateCaptureSource(inputPath) {
  const info = await lstat(inputPath);
  if (info.isSymbolicLink() || !info.isFile()) throw new Error("La source doit être un fichier vidéo local ordinaire, pas un lien symbolique.");
  if (info.size <= 0) throw new Error("Le fichier vidéo est vide.");
  if (info.size > MAX_SOURCE_BYTES) throw new Error("La vidéo source dépasse la limite de 250 Mio.");
  return { path: await realpath(inputPath), size: info.size };
}

function desktopDataDirectory() {
  const configured = process.env.TRACK_CONTENT_DESKTOP_DATA_DIR?.trim();
  if (configured) {
    if (!path.isAbsolute(configured)) throw new Error("TRACK_CONTENT_DESKTOP_DATA_DIR doit être un chemin absolu.");
    return path.resolve(configured);
  }
  const localAppData = process.env.LOCALAPPDATA?.trim();
  if (!localAppData || !path.isAbsolute(localAppData)) {
    throw new Error("LOCALAPPDATA est absent ou invalide; impossible de trouver la bibliothèque Track Content Desktop.");
  }
  return path.join(localAppData, "TrackContent", "Desktop");
}

function resolveAuthorizedCaptureSource(options) {
  const executable = process.env.TRACK_CONTENT_DESKTOP_EXECUTABLE?.trim();
  if (!executable || !path.isAbsolute(executable)) {
    throw new Error("Le moteur natif Track Content Desktop doit résoudre la liaison CapCut avant toute capture.");
  }
  const resolved = spawnSync(executable, ["captures", "resolve-source", options.projectId, options.mediaId], {
    encoding: "utf8", windowsHide: true, timeout: 30_000, maxBuffer: 2 * 1024 * 1024,
  });
  if (resolved.error) throw new Error(`Résolution de la source CapCut impossible : ${resolved.error.message}`);
  if (resolved.status !== 0) throw new Error((resolved.stderr || "Le moteur natif a refusé la source CapCut.").trim());
  let source;
  try { source = JSON.parse(resolved.stdout); }
  catch { throw new Error("Le moteur natif n’a pas renvoyé un résultat source JSON valide."); }
  if (source.format !== "track-content-capcut-capture-source" || source.projectId !== options.projectId
    || source.mediaId !== options.mediaId || typeof source.draftId !== "string"
    || typeof source.sourcePath !== "string" || !path.isAbsolute(source.sourcePath)
    || !["plain", "capcut-xor-encrypted"].includes(source.sourceEncoding)) {
    throw new Error("La source renvoyée ne correspond pas au projectId, au mediaId ou à l’encodage CapCut vérifié.");
  }
  return source;
}

function requireDesktopApproval(options) {
  const runId = process.env.TRACK_AGENT_SCRIPT_RUN_ID?.trim();
  const approvalId = process.env.TRACK_AGENT_DESKTOP_APPROVAL_ID?.trim();
  if (!runId || !approvalId || process.env.TRACK_AGENT_SCRIPT_ID !== "video.contact-sheets"
    || process.env.TRACK_AGENT_DESKTOP_APPROVED_SCRIPT_ID !== "video.contact-sheets"
    || process.env.TRACK_AGENT_SCRIPT_PROJECT_ID !== options.projectId
    || process.env.TRACK_AGENT_DESKTOP_APPROVED_PROJECT_ID !== options.projectId) {
    throw new Error("Le rendu Captures doit être lancé par Track Content Desktop après une confirmation liée au projet et aux paramètres.");
  }
}

async function fingerprintSource(filePath, encoding) {
  const hash = createHash("sha256");
  for await (const chunk of capcutMediaStream(filePath, encoding)) hash.update(chunk);
  return hash.digest("hex");
}

async function readCachedReport(reportPath, expected) {
  try {
    const info = await lstat(reportPath);
    if (info.isSymbolicLink() || !info.isFile() || info.size > 8 * 1024 * 1024) return null;
    const report = JSON.parse(await readFile(reportPath, "utf8"));
    if (report.format !== "track-content-contact-sheets" || report.sourceFingerprint !== expected.sourceFingerprint
      || report.settings?.mode !== expected.mode || report.settings?.intervalSeconds !== expected.intervalSeconds
      || report.settings?.capturesPerSheet !== expected.capturesPerSheet
      || report.source?.projectId !== expected.projectId || report.source?.draftId !== expected.draftId
      || report.source?.mediaId !== expected.mediaId || !Array.isArray(report.sheets)) return null;
    for (const sheet of report.sheets) {
      if (typeof sheet.path !== "string") return null;
      const sheetInfo = await lstat(sheet.path);
      if (sheetInfo.isSymbolicLink() || !sheetInfo.isFile() || path.dirname(sheet.path) !== path.dirname(reportPath)) return null;
    }
    return report;
  } catch {
    return null;
  }
}

async function writeCaptureReport(options, resolveSource = resolveAuthorizedCaptureSource) {
  const selected = await resolveSource(options);
  if (selected.projectId !== options.projectId || selected.mediaId !== options.mediaId
    || typeof selected.draftId !== "string" || !selected.draftId.trim()
    || !["plain", "capcut-xor-encrypted"].includes(selected.sourceEncoding)) {
    throw new Error("Le média résolu ne correspond pas au projet et à la sélection CapCut demandés.");
  }
  const outputRoot = path.join(desktopDataDirectory(), "artifacts", "captures");
  await mkdir(outputRoot, { recursive: true });
  const disk = await statfs(outputRoot);
  const freeBytes = Number(disk.bavail) * Number(disk.bsize);
  if (!Number.isFinite(freeBytes) || freeBytes < 128 * 1024 * 1024) {
    throw new Error("Le dossier de destination n’a pas au moins 128 Mio d’espace disponible pour les captures et le rapport.");
  }
  const source = await validateCaptureSource(selected.sourcePath);
  if (selected.sizeBytes !== source.size) throw new Error("Le fichier source a changé depuis l’inspection des médias CapCut; actualise la liste avant de réessayer.");
  const sourceFingerprint = await fingerprintSource(source.path, selected.sourceEncoding);
  const settings = {
    mode: options.mode,
    intervalSeconds: options.mode === "interval" ? options.intervalSeconds : null,
    capturesPerSheet: options.capturesPerSheet,
  };
  const sourceIdentity = { projectId: selected.projectId, draftId: selected.draftId, mediaId: selected.mediaId };
  const cacheKey = createHash("sha256").update(JSON.stringify({ engineVersion: ENGINE_VERSION, sourceFingerprint, sourceIdentity, settings })).digest("hex");
  const outputDirectory = path.join(outputRoot, cacheKey);
  const reportPath = path.join(outputDirectory, "report.json");
  const expected = { sourceFingerprint, ...sourceIdentity, mode: settings.mode, intervalSeconds: settings.intervalSeconds, capturesPerSheet: settings.capturesPerSheet };
  const cached = await readCachedReport(reportPath, expected);
  if (cached) return { ...cached, cacheHit: true };

  const requiredFreeBytes = 128 * 1024 * 1024 + (selected.sourceEncoding === "capcut-xor-encrypted" ? source.size : 0);
  if (freeBytes < requiredFreeBytes) {
    throw new Error("Le dossier Desktop ne dispose pas de l’espace requis pour décoder temporairement le stock CapCut et enregistrer les captures.");
  }

  await mkdir(outputRoot, { recursive: true });
  const temporaryDirectory = path.join(outputRoot, `.pending-${randomUUID()}`);
  await mkdir(temporaryDirectory, { recursive: false });
  try {
    let renderPath = source.path;
    let decodedSourcePath = null;
    if (selected.sourceEncoding === "capcut-xor-encrypted") {
      renderPath = path.join(temporaryDirectory, "decoded-capcut-source.mp4");
      decodedSourcePath = renderPath;
      await pipeline(capcutMediaStream(source.path, selected.sourceEncoding), createWriteStream(renderPath, { flags: "wx" }));
      const decoded = await validateCaptureSource(renderPath);
      if (decoded.size !== source.size) throw new Error("Le décodage temporaire du stock CapCut n’a pas conservé sa taille attendue.");
    }
    const result = await createContactSheets({
      inputPath: renderPath,
      mode: settings.mode,
      intervalSeconds: options.intervalSeconds,
      capturesPerSheet: settings.capturesPerSheet,
      sourceName: selected.fileName || path.basename(source.path),
    });
    if (decodedSourcePath) await rm(decodedSourcePath, { force: true });
    const sheets = [];
    for (const sheet of result.sheets) {
      const filename = `captures-${String(sheet.index).padStart(2, "0")}.jpg`;
      const imageData = sheet.dataUrl?.match(/^data:image\/jpeg;base64,([\s\S]+)$/u)?.[1];
      if (!imageData) throw new Error(`La planche ${sheet.index} ne contient pas une image JPEG valide.`);
      const imagePath = path.join(temporaryDirectory, filename);
      await writeFile(imagePath, Buffer.from(imageData, "base64"), { flag: "wx" });
      const metadata = { ...sheet };
      delete metadata.dataUrl;
      sheets.push({ ...metadata, filename, path: path.join(outputDirectory, filename) });
    }
    const report = {
      ...result,
      sheets,
      source: {
        ...result.source,
        name: selected.name || selected.fileName || path.basename(source.path),
        sizeBytes: source.size,
        projectId: selected.projectId,
        draftId: selected.draftId,
        mediaId: selected.mediaId,
        sourceEncoding: selected.sourceEncoding,
      },
      sourceFingerprint,
      engineVersion: ENGINE_VERSION,
      settings,
      cacheHit: false,
    };
    await writeFile(path.join(temporaryDirectory, "report.json"), `${JSON.stringify(report, null, 2)}\n`, { flag: "wx" });
    try {
      await rename(temporaryDirectory, outputDirectory);
    } catch (error) {
      if (error?.code !== "EEXIST" && error?.code !== "ENOTEMPTY") throw error;
      await rm(temporaryDirectory, { recursive: true, force: true });
      const concurrent = await readCachedReport(reportPath, expected);
      if (concurrent) return { ...concurrent, cacheHit: true };
      throw new Error("Une sortie de captures portant cette empreinte existe mais elle est incomplète; aucune donnée n’a été remplacée.");
    }
    return { ...report, reportPath, cacheHit: false };
  } catch (error) {
    await rm(temporaryDirectory, { recursive: true, force: true }).catch(() => undefined);
    throw error;
  }
}

async function main(argv = process.argv.slice(2), dependencies = {}) {
  const options = parseCaptureRunnerArgs(argv);
  if (!dependencies.resolveSource) requireDesktopApproval(options);
  const report = await withResourceLease(
    { profile: "render", memoryMiB: 3072, cpuThreads: 2, locks: ["heavy-render"] },
    () => writeCaptureReport(options, dependencies.resolveSource),
  );
  const sourceIdentity = { projectId: report.source.projectId, draftId: report.source.draftId, mediaId: report.source.mediaId };
  const reportPath = report.reportPath || path.join(desktopDataDirectory(), "artifacts", "captures", createHash("sha256").update(JSON.stringify({ engineVersion: report.engineVersion, sourceFingerprint: report.sourceFingerprint, sourceIdentity, settings: report.settings })).digest("hex"), "report.json");
  const output = {
    format: "track-content-contact-sheets-output",
    reportPath,
    sourceFingerprint: report.sourceFingerprint,
    cacheHit: report.cacheHit,
    captureCount: report.captureCount,
    sheetCount: report.sheetCount,
  };
  process.stdout.write(`${JSON.stringify(output)}\n`);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    process.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`);
    process.exitCode = 1;
  });
}

export { main as runContactSheetCli };
