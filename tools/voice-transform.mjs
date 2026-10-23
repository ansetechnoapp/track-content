#!/usr/bin/env node

import { access, link, mkdir, mkdtemp, rename, rm, stat, writeFile } from "node:fs/promises";
import { createReadStream } from "node:fs";
import { createHash, randomUUID } from "node:crypto";
import os from "node:os";
import path from "node:path";
import process from "node:process";
import { resolveFfmpegCommand } from "./voice-polish-core.mjs";
import { runLocalCommand } from "./local-process.mjs";

const MAX_AUDIO_BYTES = 200 * 1024 * 1024;
const MAX_AUDIO_DURATION_SECONDS = 30 * 60;
const DSP_PACKAGE = "praat-parselmouth==0.4.7";
const DSP_PACKAGE_VERSION = "0.4.7";
const PYTHON_PROBE = "import parselmouth, numpy; print(parselmouth.__version__)";
const RESOURCES = { profile: "audio-processing", memoryMiB: 512, cpuThreads: 1, locks: ["voice-transform"] };
const DSP_RESOURCES = { profile: "audio-processing", memoryMiB: 3072, cpuThreads: 1, locks: ["voice-transform"] };

function parseArgs(argv) {
  const args = {};
  for (let index = 0; index < argv.length; index += 1) {
    const value = argv[index];
    if (value === "--help" || value === "-h") args.help = true;
    else if (value.startsWith("--")) {
      const next = argv[index + 1];
      args[value.slice(2)] = next && !next.startsWith("--") ? argv[++index] : true;
    }
  }
  return args;
}

function requiredPath(value, label) {
  if (typeof value !== "string" || !value.trim()) throw new Error(`${label} est requis.`);
  return path.resolve(value.trim());
}

function samePath(left, right) {
  const a = path.resolve(left);
  const b = path.resolve(right);
  return process.platform === "win32" ? a.toLocaleLowerCase("en-US") === b.toLocaleLowerCase("en-US") : a === b;
}

function pathKey(value) {
  const resolved = path.resolve(value);
  return process.platform === "win32" ? resolved.toLocaleLowerCase("en-US") : resolved;
}

async function ensureAbsent(files) {
  for (const file of files) {
    try {
      await stat(file);
    } catch (error) {
      if (error?.code === "ENOENT") continue;
      throw error;
    }
    throw new Error(`La sortie existe déjà; aucun fichier n’a été remplacé : ${file}`);
  }
}

function parseLoudnorm(stderr, label) {
  const matches = [...stderr.matchAll(/\{\s*"input_i"[\s\S]*?\}/g)];
  const result = matches.length ? JSON.parse(matches.at(-1)[0]) : null;
  if (!result || !Number.isFinite(Number(result.input_i)) || !Number.isFinite(Number(result.input_tp))) {
    throw new Error(`FFmpeg n’a pas pu mesurer le niveau de ${label}. Vérifie qu’il contient bien une voix lisible.`);
  }
  return result;
}

function parseDuration(stderr, label) {
  const match = stderr.match(/Duration:\s*(\d+):(\d+):(\d+(?:\.\d+)?)/);
  if (!match) throw new Error(`La durée de ${label} n’a pas pu être vérifiée.`);
  return Number(match[1]) * 3600 + Number(match[2]) * 60 + Number(match[3]);
}

function makePythonEnvironment(sitePackages) {
  const existing = process.env.PYTHONPATH || "";
  return {
    PYTHONPATH: [sitePackages, existing].filter(Boolean).join(path.delimiter),
    PIP_DISABLE_PIP_VERSION_CHECK: "1",
    PIP_NO_INPUT: "1",
    OMP_NUM_THREADS: "1",
    OPENBLAS_NUM_THREADS: "1",
  };
}

async function hashFile(filePath) {
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(filePath)) hash.update(chunk);
  return hash.digest("hex");
}

async function runCommand(command, args, options = {}) {
  let result;
  try {
    result = await runLocalCommand(command, args, {
      cwd: path.resolve("."),
      resources: options.resources ?? RESOURCES,
      timeoutMs: options.timeoutMs ?? 10 * 60 * 1000,
      additionalEnv: options.env ?? {},
      maxStdoutBytes: options.maxStdoutBytes ?? 200_000,
      maxStderrBytes: options.maxStderrBytes ?? 30_000,
    });
  } catch (error) {
    throw new Error(`${command} n’a pas pu démarrer : ${error instanceof Error ? error.message : String(error)}`);
  }
  if (result.code !== 0) {
    const detail = result.stderr.trim() || result.stdout.trim() || `code ${result.code}`;
    throw new Error(`${command} a échoué : ${detail}`);
  }
  return result;
}

async function findPython() {
  const candidates = process.env.TRACK_CONTENT_PYTHON
    ? [{ command: process.env.TRACK_CONTENT_PYTHON, prefix: [] }]
    : process.platform === "win32"
      ? [{ command: "py", prefix: ["-3"] }, { command: "python", prefix: [] }]
      : [{ command: process.env.PYTHON || "python3", prefix: [] }, { command: "python", prefix: [] }];

  for (const candidate of candidates) {
    try {
      const result = await runCommand(candidate.command, [...candidate.prefix, "-c", "import sys; print(f'{sys.version_info.major}.{sys.version_info.minor}')"], {
        timeoutMs: 15_000,
        resources: { profile: "light", memoryMiB: 128, cpuThreads: 1, locks: [] },
      });
      const version = result.stdout.trim().split("\n").at(-1);
      if (/^3\.\d+$/.test(version)) return { ...candidate, version };
    } catch {
      // Try the next interpreter name available on this Windows installation.
    }
  }
  throw new Error("Python 3 est requis pour préparer les profils de timbre. Installe Python 3 puis relance le traitement.");
}

async function ensurePraatDsp() {
  const python = await findPython();
  const dataRoot = process.env.TRACK_CONTENT_DESKTOP_DATA_DIR
    ? path.resolve(process.env.TRACK_CONTENT_DESKTOP_DATA_DIR)
    : path.join(process.env.LOCALAPPDATA || path.join(os.homedir(), "AppData", "Local"), "TrackContent", "Desktop");
  const runtimeRoot = path.join(dataRoot, "voice-dsp", `python-${python.version}`);
  const sitePackages = path.join(runtimeRoot, "site-packages");
  const env = makePythonEnvironment(sitePackages);

  try {
    await runCommand(python.command, [...python.prefix, "-c", PYTHON_PROBE], { env, timeoutMs: 30_000, resources: { profile: "light", memoryMiB: 256, cpuThreads: 1, locks: [] } });
    return { ...python, env };
  } catch {
    // A pinned, isolated, open-source wheel is installed on first use below.
  }

  await mkdir(runtimeRoot, { recursive: true });
  try {
    await access(sitePackages);
    throw new Error(`Le moteur de voix local est présent mais illisible : ${sitePackages}.`);
  } catch (error) {
    if (error instanceof Error && error.message.startsWith("Le moteur de voix local")) throw error;
    if (error?.code !== "ENOENT") throw error;
  }

  const temporaryInstall = await mkdtemp(path.join(runtimeRoot, `.install-${randomUUID()}-`));
  try {
    console.log(`Première utilisation : préparation automatique du moteur libre ${DSP_PACKAGE}.`);
    await runCommand(python.command, [
      ...python.prefix,
      "-m", "pip", "install", "--disable-pip-version-check", "--no-warn-script-location",
      "--only-binary=:all:", "--target", temporaryInstall, DSP_PACKAGE,
    ], { timeoutMs: 10 * 60 * 1000, env: { PIP_DISABLE_PIP_VERSION_CHECK: "1", PIP_NO_INPUT: "1" }, maxStdoutBytes: 100_000, maxStderrBytes: 30_000 });
    const temporaryEnv = makePythonEnvironment(temporaryInstall);
    await runCommand(python.command, [...python.prefix, "-c", PYTHON_PROBE], { env: temporaryEnv, timeoutMs: 30_000, resources: { profile: "light", memoryMiB: 256, cpuThreads: 1, locks: [] } });
    await rename(temporaryInstall, sitePackages);
  } catch (error) {
    await rm(temporaryInstall, { recursive: true, force: true });
    throw new Error(`Le moteur gratuit de transformation n’a pas pu être préparé. Vérifie la connexion Internet et relance l’action. ${error instanceof Error ? error.message : String(error)}`);
  }

  const installedEnv = makePythonEnvironment(sitePackages);
  await runCommand(python.command, [...python.prefix, "-c", PYTHON_PROBE], { env: installedEnv, timeoutMs: 30_000, resources: { profile: "light", memoryMiB: 256, cpuThreads: 1, locks: [] } });
  return { ...python, env: installedEnv };
}

async function runFfmpeg(ffmpeg, args, label) {
  return runCommand(ffmpeg, ["-hide_banner", "-nostdin", "-threads", "1", "-filter_threads", "1", ...args], {
    timeoutMs: 15 * 60 * 1000,
    maxStderrBytes: 60_000,
  }).catch((error) => {
    throw new Error(`${label} : ${error instanceof Error ? error.message : String(error)}`);
  });
}

async function measureAudio(ffmpeg, filePath, label, preFilter = "") {
  const analysis = "loudnorm=I=-22:TP=-1.5:LRA=20:print_format=json";
  const result = await runFfmpeg(ffmpeg, [
    "-i", filePath, "-map", "0:a:0",
    "-af", preFilter ? `${preFilter},${analysis}` : analysis,
    "-f", "null", "-",
  ], `Mesure de ${label}`);
  return {
    loudness: parseLoudnorm(result.stderr, label),
    durationSeconds: parseDuration(result.stderr, label),
  };
}

function eqFor(profile) {
  return profile === "grave"
    ? "equalizer=f=160:t=q:w=0.8:g=1.0,equalizer=f=3000:t=q:w=0.8:g=-0.7"
    : "equalizer=f=250:t=q:w=0.8:g=-0.7,equalizer=f=1800:t=q:w=0.8:g=0.8";
}

async function outputProfile({ ffmpeg, rawPath, stagedPath, finalPath, profile, sourceMeasurement }) {
  const measured = await measureAudio(ffmpeg, rawPath, `du profil ${profile}`, eqFor(profile));
  if (Math.abs(measured.durationSeconds - sourceMeasurement.durationSeconds) > 0.03) {
    throw new Error(`La durée du profil ${profile} ne correspond pas à celle de la source.`);
  }
  const requestedGainDb = Number(sourceMeasurement.loudness.input_i) - Number(measured.loudness.input_i);
  const peakLimitedGainDb = -1.8 - Number(measured.loudness.input_tp);
  const gainDb = Math.min(requestedGainDb, peakLimitedGainDb);
  if (!Number.isFinite(gainDb)) throw new Error(`Le gain de sortie du profil ${profile} n’a pas pu être calculé.`);
  const expectedInputI = Number(measured.loudness.input_i) + gainDb;
  await runFfmpeg(ffmpeg, [
    "-y", "-i", rawPath, "-map", "0:a:0",
    "-af", `${eqFor(profile)},volume=${gainDb.toFixed(4)}dB`,
    "-ar", "48000", "-ac", "1", "-c:a", "libmp3lame", "-b:a", "192k", stagedPath,
  ], `Export du profil ${profile}`);
  const checked = await measureAudio(ffmpeg, stagedPath, `du MP3 ${profile}`);
  if (Math.abs(checked.durationSeconds - sourceMeasurement.durationSeconds) > 0.12) {
    throw new Error(`La durée du MP3 ${profile} s’écarte de plus de 120 ms de la source.`);
  }
  if (Number(checked.loudness.input_tp) > -1.0) {
    throw new Error(`Le niveau de crête du MP3 ${profile} dépasse le plafond de sécurité.`);
  }
  if (!Number.isFinite(Number(checked.loudness.input_i))
    || Math.abs(Number(checked.loudness.input_i) - expectedInputI) > 0.7) {
    throw new Error(`Le niveau sonore mesuré du MP3 ${profile} s’écarte du niveau prévu.`);
  }
  const metadata = await stat(stagedPath);
  if (!metadata.isFile() || metadata.size < 1024) throw new Error(`Le MP3 ${profile} est vide ou incomplet.`);
  return {
    name: profile,
    file: finalPath,
    bytes: metadata.size,
    equalizer: eqFor(profile),
    gain_db: Number(gainDb.toFixed(4)),
    expected_input_i: Number(expectedInputI.toFixed(2)),
    duration_seconds: checked.durationSeconds,
    measurements: checked.loudness,
  };
}

function parsePythonReport(stdout) {
  const lines = stdout.trim().split(/\r?\n/);
  const value = JSON.parse(lines.at(-1) || "{}");
  if (value.parselmouth_version !== DSP_PACKAGE_VERSION || !Array.isArray(value.variants)) {
    throw new Error("Le moteur de timbre a renvoyé un rapport de version ou de profils invalide.");
  }
  return value;
}

async function publishNewFile(stagedPath, finalPath, createdFiles) {
  try {
    await link(stagedPath, finalPath);
  } catch (error) {
    if (error?.code === "EEXIST") throw new Error(`Une sortie vient d’apparaître; aucun fichier n’a été remplacé : ${finalPath}`);
    throw new Error(`Impossible de publier la nouvelle sortie ${finalPath} : ${error instanceof Error ? error.message : String(error)}`);
  }
  createdFiles.push(finalPath);
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  if (args.help) {
    console.log("Usage: node tools/voice-transform.mjs --input <audio> [--output-grave <mp3>] [--output-claire <mp3>] --report <json>\nCrée localement un ou deux profils de timbre validés, jusqu’à 30 minutes, et garde la source intacte.");
    return;
  }

  const inputPath = requiredPath(args.input, "--input");
  const gravePath = args["output-grave"] ? requiredPath(args["output-grave"], "--output-grave") : null;
  const clairePath = args["output-claire"] ? requiredPath(args["output-claire"], "--output-claire") : null;
  const reportPath = requiredPath(args.report, "--report");
  if (!gravePath && !clairePath) throw new Error("Sélectionne au moins un profil.");

  const inputStat = await stat(inputPath).catch(() => null);
  if (!inputStat?.isFile() || inputStat.size < 1024 || inputStat.size > MAX_AUDIO_BYTES) {
    throw new Error("La source doit être un fichier audio lisible de 1 Kio à 200 Mio.");
  }
  const outputPaths = [gravePath, clairePath, reportPath].filter(Boolean);
  const outputKeys = outputPaths.map(pathKey);
  if (new Set(outputKeys).size !== outputKeys.length) throw new Error("Deux sorties pointent vers le même fichier.");
  if (outputPaths.some((output) => samePath(inputPath, output))) throw new Error("La source ne peut pas être utilisée comme chemin de sortie.");
  const outputDirectory = path.dirname(reportPath);
  if (!outputPaths.every((output) => pathKey(path.dirname(output)) === pathKey(outputDirectory))) {
    throw new Error("Les deux profils et le rapport doivent être écrits dans le même dossier de sortie.");
  }
  for (const output of outputPaths) {
    if (path.extname(output).toLowerCase() !== (output === reportPath ? ".json" : ".mp3")) {
      throw new Error("Les sorties doivent être deux MP3 et un rapport JSON.");
    }
  }
  const outputDirectoryStat = await stat(outputDirectory).catch(() => null);
  if (!outputDirectoryStat?.isDirectory()) throw new Error("Le dossier de sortie n’existe pas.");
  await ensureAbsent(outputPaths);
  const sourceSha256 = await hashFile(inputPath);

  const ffmpeg = resolveFfmpegCommand();
  const sourceMeasurement = await measureAudio(ffmpeg, inputPath, "de la prise originale");
  if (sourceMeasurement.durationSeconds > MAX_AUDIO_DURATION_SECONDS) {
    throw new Error("La prise dépasse la limite de 30 minutes. Découpe-la en passages plus courts avant de lancer les profils.");
  }
  const python = await ensurePraatDsp();
  const temporaryDirectory = await mkdtemp(path.join(outputDirectory, ".track-content-voice-transform-"));
  const createdFiles = [];
  try {
    const baseWav = path.join(temporaryDirectory, "source-mono-48000.wav");
    await runFfmpeg(ffmpeg, [
      "-y", "-i", inputPath, "-map", "0:a:0", "-vn", "-ac", "1", "-ar", "48000", "-c:a", "pcm_s24le", baseWav,
    ], "Préparation de la prise");
    const rawGrave = path.join(temporaryDirectory, "grave-raw.wav");
    const rawClaire = path.join(temporaryDirectory, "claire-raw.wav");
    const transformArgs = [
      ...python.prefix,
      path.resolve("tools/voice-transform.py"), "--input", baseWav,
    ];
    if (gravePath) transformArgs.push("--grave", rawGrave);
    if (clairePath) transformArgs.push("--claire", rawClaire);
    const transform = await runCommand(python.command, transformArgs, { env: python.env, resources: DSP_RESOURCES, timeoutMs: 45 * 60 * 1000, maxStdoutBytes: 200_000, maxStderrBytes: 20_000 });
    const transformation = parsePythonReport(transform.stdout);
    const variants = [];
    const stagedOutputs = [];
    if (gravePath) {
      const stagedPath = path.join(temporaryDirectory, "grave.mp3");
      variants.push(await outputProfile({ ffmpeg, rawPath: rawGrave, stagedPath, finalPath: gravePath, profile: "grave", sourceMeasurement }));
      stagedOutputs.push([stagedPath, gravePath]);
    }
    if (clairePath) {
      const stagedPath = path.join(temporaryDirectory, "claire.mp3");
      variants.push(await outputProfile({ ffmpeg, rawPath: rawClaire, stagedPath, finalPath: clairePath, profile: "claire", sourceMeasurement }));
      stagedOutputs.push([stagedPath, clairePath]);
    }

    if (await hashFile(inputPath) !== sourceSha256) {
      throw new Error("La source a changé pendant le traitement; aucun résultat n’a été publié.");
    }

    const report = {
      format: "track-content-voice-transform-report-v1",
      generatedAt: new Date().toISOString(),
      source: { path: inputPath, bytes: inputStat.size, sha256: sourceSha256, duration_seconds: sourceMeasurement.durationSeconds, measurements: sourceMeasurement.loudness },
      processing: { engine: transformation.engine, parselmouth_version: transformation.parselmouth_version, sample_rate_hz: 48000, channels: 1, pitch_floor_hz: 60, pitch_ceiling_hz: 400, formant_factor: 1, pitch_range_factor: 1, duration_factor: 1, source_pitch: transformation.pitch_before, profiles: transformation.variants },
      outputs: variants,
    };
    const stagedReport = path.join(temporaryDirectory, "report.json");
    await writeFile(stagedReport, `${JSON.stringify(report, null, 2)}\n`, { flag: "wx" });

    await ensureAbsent(outputPaths);
    for (const [stagedPath, finalPath] of stagedOutputs) await publishNewFile(stagedPath, finalPath, createdFiles);
    await publishNewFile(stagedReport, reportPath, createdFiles);
    console.log(`Profils prêts : ${variants.map((variant) => `${variant.name}=${variant.file}`).join(" · ")}`);
    console.log(`Rapport : ${reportPath}`);
  } catch (error) {
    await Promise.all(createdFiles.map((file) => rm(file, { force: true }).catch(() => undefined)));
    throw error;
  } finally {
    await rm(temporaryDirectory, { recursive: true, force: true });
  }
}

main().catch((error) => {
  console.error(`Erreur : ${error instanceof Error ? error.message : String(error)}`);
  process.exitCode = 1;
});
