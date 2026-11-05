#!/usr/bin/env node

import { lstat, mkdir, realpath, rename, rm, writeFile } from "node:fs/promises";
import { createHash } from "node:crypto";
import path from "node:path";
import {
  analyzeCompositionSpeechFile,
  DEFAULT_COMPOSITION_SPEECH_OPTIONS,
  MAX_SOURCE_BYTES,
  resolveCompositionSpeechOptions,
} from "./speech-composition-analysis.mjs";

const MAX_REQUEST_BYTES = 128 * 1024;
const MAX_REPORT_BYTES = 64 * 1024 * 1024;

function parseArgs(argv) {
  if (argv.length !== 2 || argv[0] !== "--request-json") {
    throw new Error("Utilisation : speech-composition-runner.mjs --request-json <json>");
  }
  const bytes = Buffer.byteLength(argv[1], "utf8");
  if (bytes < 2 || bytes > MAX_REQUEST_BYTES) throw new Error("La demande d’analyse est vide ou trop volumineuse.");
  let request;
  try { request = JSON.parse(argv[1]); } catch { throw new Error("La demande d’analyse n’est pas un JSON valide."); }
  if (!request || typeof request !== "object" || Array.isArray(request)) throw new Error("La demande d’analyse doit être un objet JSON.");
  const requiredText = ["operationId", "projectId", "compositionId", "clipId", "assetId", "sourcePath", "sourceSha256"];
  for (const key of requiredText) {
    if (typeof request[key] !== "string" || !request[key].trim() || request[key].length > 2_000) {
      throw new Error(`La valeur ${key} est absente ou invalide.`);
    }
  }
  if (!/^composition-speech-[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.test(request.operationId)) {
    throw new Error("L’identifiant de l’opération d’analyse est invalide.");
  }
  if (!/^[a-f0-9]{64}$/i.test(request.sourceSha256)) throw new Error("Le SHA-256 du média est invalide.");
  if (!request.clip || typeof request.clip !== "object") throw new Error("Les bornes du clip sélectionné sont absentes.");
  for (const key of ["startUs", "sourceInUs", "durationUs", "assetDurationUs"]) {
    if (!Number.isSafeInteger(request.clip[key]) || request.clip[key] < 0) throw new Error(`La borne ${key} du clip est invalide.`);
  }
  if (request.clip.durationUs <= 0 || request.clip.assetDurationUs <= 0) throw new Error("La durée du clip doit être positive.");
  if (!Number.isFinite(request.clip.playbackRate) || request.clip.playbackRate < 0.25 || request.clip.playbackRate > 4) {
    throw new Error("La vitesse du clip doit être comprise entre 0,25× et 4×.");
  }
  const options = resolveCompositionSpeechOptions({
    sensitivity: request.sensitivity || DEFAULT_COMPOSITION_SPEECH_OPTIONS.sensitivity,
    keepAmbiguous: request.keepAmbiguous ?? DEFAULT_COMPOSITION_SPEECH_OPTIONS.keepAmbiguous,
    mergeShortGaps: request.mergeShortGaps ?? DEFAULT_COMPOSITION_SPEECH_OPTIONS.mergeShortGaps,
  });
  return { ...request, ...options };
}

function requiredDesktopDataDir() {
  const value = String(process.env.TRACK_CONTENT_DESKTOP_DATA_DIR || "").trim();
  if (!value || !path.isAbsolute(value)) throw new Error("Le dossier local de données Desktop n’est pas configuré.");
  return path.resolve(value);
}

function sourceRangeIsValid(request, actualDurationSeconds) {
  const sourceDurationUs = Math.round(request.clip.durationUs * request.clip.playbackRate);
  if (!Number.isSafeInteger(sourceDurationUs) || sourceDurationUs <= 0) {
    throw new Error("La durée source du clip sélectionné dépasse les limites temporelles gérables.");
  }
  const sourceStart = request.clip.sourceInUs / 1_000_000;
  const sourceEnd = sourceStart + sourceDurationUs / 1_000_000;
  // FFmpeg reports Duration to centiseconds on some files. Keep a small
  // metadata tolerance, but never silently classify a substantial tail that
  // the speech analyzer could not inspect.
  const tolerance = 0.05;
  if (sourceEnd > actualDurationSeconds + tolerance) {
    throw new Error("Le clip sélectionné dépasse la durée réelle du fichier vidéo. Actualise les bornes du média avant de classer.");
  }
  const durationSeconds = Math.min(sourceDurationUs / 1_000_000, actualDurationSeconds - sourceStart);
  if (!Number.isFinite(durationSeconds) || durationSeconds <= 0) {
    throw new Error("La portion source du clip sélectionné est vide ou hors du fichier vidéo.");
  }
  const analyzedDurationUs = Math.round(durationSeconds * 1_000_000);
  if (!Number.isSafeInteger(analyzedDurationUs) || analyzedDurationUs <= 0) {
    throw new Error("La durée réellement analysée dépasse les limites temporelles gérables.");
  }
  return { sourceStartUs: request.clip.sourceInUs, sourceDurationUs: analyzedDurationUs, startSeconds: sourceStart, durationSeconds };
}

async function run(request) {
  const dataDir = requiredDesktopDataDir();
  const desktopRoot = await realpath(dataDir).catch((error) => {
    throw new Error(`Le dossier Desktop est inaccessible : ${error.message}`);
  });
  const sourceInfo = await lstat(request.sourcePath).catch((error) => {
    throw new Error(`Le média sélectionné n’est plus accessible : ${error.message}`);
  });
  if (!sourceInfo.isFile() || sourceInfo.isSymbolicLink() || sourceInfo.size < 1) {
    throw new Error("Le média sélectionné doit être un fichier vidéo local ordinaire.");
  }
  if (sourceInfo.size > MAX_SOURCE_BYTES) {
    throw new Error("Le média sélectionné dépasse la limite de 20 Gio autorisée pour l’analyse locale.");
  }
  const sourcePath = await realpath(request.sourcePath);

  const operationId = request.operationId;
  const projectKey = createHash("sha256").update(request.projectId).digest("hex").slice(0, 24);
  const projectOperationsDir = path.join(desktopRoot, "artifacts", "composition-speech", projectKey);
  const operationDir = path.join(projectOperationsDir, operationId);
  const workingDirectory = path.join(operationDir, "working");
  const reportPath = path.join(operationDir, "analysis.json");
  const temporaryPath = `${reportPath}.tmp`;
  await mkdir(projectOperationsDir, { recursive: true });
  await mkdir(operationDir);
  let keepReport = false;
  try {
    process.stderr.write("Analyse locale de la portion sélectionnée dans le clip.\n");
    const analysis = await analyzeCompositionSpeechFile({
      sourcePath,
      sourceSha256: request.sourceSha256,
      sourceStartUs: request.clip.sourceInUs,
      sourceDurationUs: Math.round(request.clip.durationUs * request.clip.playbackRate),
      workingDirectory,
      sensitivity: request.sensitivity,
      keepAmbiguous: request.keepAmbiguous,
      mergeShortGaps: request.mergeShortGaps,
    });
    const sourceRange = sourceRangeIsValid(request, Number(analysis.duration));
    const sourceHash = String(analysis.sourceHash || "").toLowerCase();
    if (sourceHash !== request.sourceSha256.toLowerCase()) {
      throw new Error("Le fichier vidéo a changé pendant l’analyse; aucun résultat ne peut être appliqué.");
    }
    const report = {
      format: "track-content-composition-speech-analysis-v1",
      schemaVersion: 1,
      operationId,
      request: {
        projectId: request.projectId,
        compositionId: request.compositionId,
        clipId: request.clipId,
        assetId: request.assetId,
        sourceSha256: sourceHash,
        clip: request.clip,
        sourceRange: { startUs: sourceRange.sourceStartUs, durationUs: sourceRange.sourceDurationUs },
        sensitivity: request.sensitivity,
        keepAmbiguous: request.keepAmbiguous,
        mergeShortGaps: request.mergeShortGaps,
      },
      analysis,
    };
    const bytes = Buffer.from(`${JSON.stringify(report, null, 2)}\n`, "utf8");
    if (bytes.length > MAX_REPORT_BYTES) throw new Error("Le rapport contient trop de segments pour être chargé dans le Studio.");
    await writeFile(temporaryPath, bytes, { flag: "wx" });
    await rename(temporaryPath, reportPath);
    keepReport = true;
    process.stderr.write(`Analyse terminée · ${analysis.segments.length} plages parlées à vérifier.\n`);
    return {
      format: "track-content-composition-speech-output-v1",
      schemaVersion: 1,
      operationId,
      reportPath,
      reportSha256: createHash("sha256").update(bytes).digest("hex"),
      sourceSha256: sourceHash,
      durationSeconds: analysis.duration,
      segmentCount: analysis.segments.length,
    };
  } finally {
    if (!keepReport) await rm(operationDir, { recursive: true, force: true }).catch(() => undefined);
  }
}

async function main() {
  try {
    const request = parseArgs(process.argv.slice(2));
    const result = await run(request);
    process.stdout.write(`${JSON.stringify(result)}\n`);
  } catch (error) {
    process.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`);
    process.exitCode = 1;
  }
}

await main();
