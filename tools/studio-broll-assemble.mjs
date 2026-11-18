#!/usr/bin/env node
import path from "node:path";
import { fileURLToPath } from "node:url";
import { findExecutable, submit } from "../native/track-content-desktop/agent-control/core.mjs";

const VALUE_FLAGS = new Set([
  "--project-id",
  "--composition-id",
  "--target-track",
  "--duration-seconds",
  "--strategy",
  "--cadence-seconds",
  "--start-seconds",
  "--scaling-mode",
  "--under-supply",
  "--source-media-paths",
]);

export function parseArgs(argv) {
  const values = new Map();
  for (let index = 0; index < argv.length; index += 1) {
    const flag = argv[index];
    if (!VALUE_FLAGS.has(flag) || values.has(flag)) {
      throw new Error(`Option inconnue ou répétée : ${flag}`);
    }
    const value = argv[index + 1];
    if (typeof value !== "string" || value.startsWith("--")) {
      throw new Error(`Valeur manquante : ${flag}`);
    }
    values.set(flag, value);
    index += 1;
  }
  for (const flag of ["--project-id", "--composition-id", "--target-track", "--duration-seconds", "--strategy"]) {
    if (!values.has(flag) || !values.get(flag).trim()) throw new Error(`Valeur requise : ${flag}`);
  }

  const durationSeconds = parseFinite(values.get("--duration-seconds"), "durationSeconds", 0.1, 21_600);
  const startSeconds = values.has("--start-seconds")
    ? parseFinite(values.get("--start-seconds"), "startSeconds", 0, 21_600)
    : null;
  const strategyName = values.get("--strategy");
  let strategy;
  if (strategyName === "voice_sync") strategy = { mode: "voice_sync" };
  else if (strategyName === "fill_selection") strategy = { mode: "fill_selection" };
  else if (strategyName === "cadence_us") {
    const cadenceSeconds = parseFinite(values.get("--cadence-seconds"), "cadenceSeconds", 0.6, 5);
    strategy = { mode: "cadence_us", cadence_us: Math.round(cadenceSeconds * 1_000_000) };
  } else {
    throw new Error("strategy doit être voice_sync, cadence_us ou fill_selection.");
  }

  const scalingMode = values.get("--scaling-mode") || "center_crop";
  if (!new Set(["center_crop", "fit_blur_backdrop"]).has(scalingMode)) {
    throw new Error("scalingMode doit être center_crop ou fit_blur_backdrop.");
  }
  const underSupply = values.get("--under-supply") || "loop";
  if (!new Set(["loop", "partial"]).has(underSupply)) {
    throw new Error("underSupply doit être loop ou partial.");
  }

  const sourceMediaPaths = (values.get("--source-media-paths") || "")
    .split(/\r?\n/u)
    .map((value) => value.trim())
    .filter(Boolean);
  if (sourceMediaPaths.length > 200) throw new Error("200 sources vidéo maximum par commande.");

  return {
    projectId: values.get("--project-id"),
    compositionId: values.get("--composition-id"),
    targetTrackId: values.get("--target-track"),
    durationUs: Math.round(durationSeconds * 1_000_000),
    startUs: startSeconds === null ? -1 : Math.round(startSeconds * 1_000_000),
    strategy,
    scalingMode,
    underSupply,
    sourceMediaPaths,
  };
}

function parseFinite(raw, label, minimum, maximum) {
  const value = Number(raw);
  if (!Number.isFinite(value) || value < minimum || value > maximum) {
    throw new Error(`${label} doit être compris entre ${minimum} et ${maximum}.`);
  }
  return value;
}

export function buildRequest(input) {
  return {
    expected_project_id: input.projectId,
    command: {
      action: "studio_assemble_broll",
      project_id: input.projectId,
      composition_id: input.compositionId,
      target_track_id: input.targetTrackId,
      source_media_paths: input.sourceMediaPaths,
      start_us: input.startUs,
      duration_us: input.durationUs,
      strategy: input.strategy,
      scaling_mode: input.scalingMode,
      under_supply: input.underSupply,
    },
  };
}

export function validateReceipt(desktopReceipt, input) {
  const receipt = desktopReceipt?.result;
  if (desktopReceipt?.status !== "completed" || !receipt || typeof receipt !== "object") {
    throw new Error("Desktop n’a pas confirmé l’assemblage B-roll.");
  }
  if (receipt.status !== "applied"
    || receipt.project_id !== input.projectId
    || receipt.composition_id !== input.compositionId
    || receipt.target_track_id !== input.targetTrackId
    || !Array.isArray(receipt.clips)
    || receipt.inserted_clip_count !== receipt.clips.length
    || receipt.inserted_clip_count < 1
    || receipt.undo_available !== true
    || receipt.clips.some((clip) => !Number.isSafeInteger(clip.start_us)
      || !Number.isSafeInteger(clip.source_in_us)
      || !Number.isSafeInteger(clip.duration_us)
      || clip.duration_us < 1
      || clip.start_us < receipt.start_us
      || clip.start_us + clip.duration_us > receipt.end_us
      || typeof clip.asset_id !== "string"
      || typeof clip.clip_id !== "string")) {
    throw new Error("Le reçu B-roll ne décrit pas une transaction timeline valide.");
  }
  return desktopReceipt;
}

export async function run(argv = process.argv.slice(2)) {
  const input = parseArgs(argv);
  const executable = await findExecutable();
  const receipt = await submit(executable, buildRequest(input), {
    timeoutMs: 180_000,
    agentId: "studio-broll-assembler",
  });
  return validateReceipt(receipt, input);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  run().then((receipt) => {
    process.stdout.write(`${JSON.stringify(receipt)}\n`);
  }).catch((error) => {
    process.stderr.write(`${JSON.stringify({ ok: false, error: error.message, receipt: error.receipt })}\n`);
    process.exitCode = 1;
  });
}
