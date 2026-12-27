import { access, link, mkdir, rename, rm, stat, writeFile } from "node:fs/promises";
import { randomUUID } from "node:crypto";
import path from "node:path";
import process from "node:process";
import { spawnSync } from "node:child_process";
import ffmpegStatic from "ffmpeg-static";
import { runLocalCommand } from "./local-process.mjs";

export const VOICE_SOURCES = new Set(["generated", "recorded"]);
export const VOICE_PACES = new Set(["normal", "calm", "fast"]);
export const VOICE_HUMS = new Set(["auto", "off", "50", "60"]);

const MAX_AUDIO_BYTES = 200 * 1024 * 1024;

function sameResolvedPath(left, right) {
  const resolvedLeft = path.resolve(left);
  const resolvedRight = path.resolve(right);
  return process.platform === "win32"
    ? resolvedLeft.toLocaleLowerCase("en-US") === resolvedRight.toLocaleLowerCase("en-US")
    : resolvedLeft === resolvedRight;
}

function canRun(command) {
  const probe = spawnSync(command, ["-version"], { stdio: "ignore", windowsHide: true, timeout: 5000 });
  return !probe.error && probe.status === 0;
}

export function resolveFfmpegCommand() {
  if (typeof ffmpegStatic === "string" && ffmpegStatic.trim() && canRun(ffmpegStatic)) return ffmpegStatic;
  if (canRun("ffmpeg")) return "ffmpeg";
  throw new Error("FFmpeg est requis pour traiter la voix. Consultez docs/OUTILS_VIDEO_OPEN_SOURCE.md pour l’installation locale.");
}

function assertChoice(value, choices, label) {
  if (!choices.has(value)) throw new Error(`${label} invalide : ${value}. Valeurs acceptées : ${[...choices].join(", ")}.`);
}

function paceFilter(pace) {
  if (pace === "calm") return "atempo=0.96";
  if (pace === "fast") return "atempo=1.04";
  return null;
}

function humFilters(hum) {
  if (hum === "off" || hum === "auto") return [];
  const base = Number(hum);
  // Notches étroits : ils ciblent la ronflette et ses harmoniques sans creuser toute la voix.
  return [base, base * 2, base * 3, base * 4].map((frequency, index) =>
    `equalizer=f=${frequency}:t=q:w=${index === 0 ? 24 : 30}:g=${index === 0 ? -18 : -10}`);
}

export function buildVoiceFilter({ source = "generated", pace = "normal", declip = false, hum = "off" } = {}) {
  assertChoice(source, VOICE_SOURCES, "--voice-source");
  assertChoice(pace, VOICE_PACES, "--voice-pace");
  assertChoice(hum, VOICE_HUMS, "--hum");

  const filters = ["highpass=f=70", "lowpass=f=18000"];
  filters.push(...humFilters(hum));
  const paceStep = paceFilter(pace);
  if (paceStep) filters.push(paceStep);

  if (source === "recorded") {
    // Nettoyage modéré : le but est de réduire le bruit sans transformer le timbre.
    filters.push("afftdn=nr=8:nf=-52:tn=1");
    filters.push("adeclick=t=2");
    if (declip) filters.push("adeclip=t=10");
    filters.push("deesser=i=0.18:m=0.35:f=0.6");
    filters.push("acompressor=threshold=0.16:ratio=2.3:attack=8:release=120:makeup=1.12:knee=3:mix=1");
    filters.push("loudnorm=I=-16:LRA=7:TP=-1.5:dual_mono=true");
  } else {
    // Une voix TTS est généralement déjà propre : compression et niveau légers.
    filters.push("acompressor=threshold=0.20:ratio=1.8:attack=10:release=140:makeup=1.05:knee=3:mix=1");
    filters.push("loudnorm=I=-16:LRA=5:TP=-1.5:dual_mono=true");
  }

  return filters.join(",");
}

function outputAudioArgs(outputPath) {
  const extension = path.extname(outputPath).toLowerCase();
  if (extension === ".wav") return ["-c:a", "pcm_s24le"];
  if (extension === ".flac") return ["-c:a", "flac"];
  if (extension === ".mp3") return ["-c:a", "libmp3lame", "-q:a", "2"];
  if (extension === ".m4a" || extension === ".mp4") return ["-c:a", "aac", "-b:a", "256k"];
  throw new Error("Le fichier de sortie doit utiliser .wav, .flac, .mp3 ou .m4a.");
}

async function fileExists(filePath, label) {
  try { await access(filePath); } catch { throw new Error(`${label} est introuvable : ${filePath}`); }
}

async function pathExists(filePath) {
  try {
    await access(filePath);
    return true;
  } catch (error) {
    if (error?.code === "ENOENT") return false;
    throw error;
  }
}

export async function publishVoiceOutput(temporaryPath, destinationPath, { force = false } = {}) {
  if (force) {
    await rm(destinationPath, { force: true });
    await rename(temporaryPath, destinationPath);
    return;
  }
  // The temporary file is created beside its destination, so a hard link
  // publishes it atomically and fails with EEXIST if a file appeared meanwhile.
  await link(temporaryPath, destinationPath);
  await rm(temporaryPath, { force: true }).catch(() => undefined);
}

async function runFfmpeg(command, args) {
  const result = await runLocalCommand(command, args, { timeoutMs: 15 * 60 * 1000, maxStderrBytes: 12_000 });
  if (result.code !== 0) throw new Error(`FFmpeg a échoué avec le code ${result.code ?? "inconnu"}. ${result.stderr.trim()}`);
}

async function validateOutput(command, outputPath) {
  const outputStats = await stat(outputPath);
  if (!outputStats.size || outputStats.size > MAX_AUDIO_BYTES) throw new Error("Le fichier audio produit est vide ou dépasse la limite autorisée.");
  const result = await runLocalCommand(command, ["-hide_banner", "-v", "error", "-i", outputPath, "-f", "null", "-"], { timeoutMs: 60_000, maxStderrBytes: 8_000 });
  if (result.code !== 0) throw new Error(`Le fichier audio produit n’est pas valide. ${result.stderr.trim()}`);
}

function nullOutputPath() {
  return process.platform === "win32" ? "NUL" : "/dev/null";
}

function parseVolume(stderr) {
  const maxMatch = stderr.match(/max_volume:\s*(-?\d+(?:\.\d+)?)\s*dB/i);
  const meanMatch = stderr.match(/mean_volume:\s*(-?\d+(?:\.\d+)?)\s*dB/i);
  return {
    maxVolumeDb: maxMatch ? Number(maxMatch[1]) : null,
    meanVolumeDb: meanMatch ? Number(meanMatch[1]) : null,
  };
}

async function measureVolume(command, inputPath) {
  const result = await runLocalCommand(command, [
    "-hide_banner", "-i", inputPath, "-af", "volumedetect", "-f", "null", nullOutputPath(),
  ], { timeoutMs: 90_000, maxStderrBytes: 12_000 });
  if (result.code !== 0) return { maxVolumeDb: null, meanVolumeDb: null };
  const volume = parseVolume(result.stderr);
  return { ...volume, clippingLikely: volume.maxVolumeDb !== null && volume.maxVolumeDb >= -0.1 };
}

async function measureHumBand(command, inputPath, frequency) {
  const result = await runLocalCommand(command, [
    "-hide_banner", "-i", inputPath,
    "-af", `bandpass=f=${frequency}:t=q:w=16,volumedetect`,
    "-f", "null", nullOutputPath(),
  ], { timeoutMs: 90_000, maxStderrBytes: 12_000 });
  if (result.code !== 0) return null;
  return parseVolume(result.stderr).meanVolumeDb;
}

async function detectHum(command, inputPath) {
  const [fifty, sixty] = await Promise.all([
    measureHumBand(command, inputPath, 50),
    measureHumBand(command, inputPath, 60),
  ]);
  const candidates = [{ frequency: "50", level: fifty }, { frequency: "60", level: sixty }]
    .filter((item) => item.level !== null)
    .sort((left, right) => right.level - left.level);
  const winner = candidates[0];
  const runnerUp = candidates[1];
  if (!winner || winner.level < -55 || (runnerUp && winner.level - runnerUp.level < 3)) return "off";
  return winner.frequency;
}

export async function polishVoiceFile({
  inputPath,
  outputPath,
  source = "generated",
  pace = "normal",
  declip = false,
  hum = source === "recorded" ? "auto" : "off",
  force = false,
  reportPath = null,
} = {}) {
  if (typeof inputPath !== "string" || !inputPath.trim()) throw new Error("--input est requis.");
  if (typeof outputPath !== "string" || !outputPath.trim()) throw new Error("--output est requis.");
  assertChoice(source, VOICE_SOURCES, "--voice-source");
  assertChoice(pace, VOICE_PACES, "--voice-pace");
  assertChoice(hum, VOICE_HUMS, "--hum");

  const resolvedInput = path.resolve(inputPath);
  const resolvedOutput = path.resolve(outputPath);
  const resolvedReport = reportPath ? path.resolve(reportPath) : null;
  if (sameResolvedPath(resolvedInput, resolvedOutput)) throw new Error("L’entrée et la sortie doivent être deux fichiers différents pour éviter une perte irréversible.");
  if (resolvedReport && (sameResolvedPath(resolvedReport, resolvedInput) || sameResolvedPath(resolvedReport, resolvedOutput))) {
    throw new Error("Le rapport doit utiliser un chemin différent de l’entrée audio et de la sortie.");
  }
  await fileExists(resolvedInput, "L’audio d’entrée");
  await mkdir(path.dirname(resolvedOutput), { recursive: true });
  if (resolvedReport) await mkdir(path.dirname(resolvedReport), { recursive: true });
  if (!force) {
    if (await pathExists(resolvedOutput)) {
      throw new Error(`Le fichier de sortie existe déjà : ${resolvedOutput}. Utilisez --force pour le remplacer.`);
    }
    if (resolvedReport && await pathExists(resolvedReport)) {
      throw new Error(`Le rapport existe déjà : ${resolvedReport}. Choisissez un nouveau chemin ou utilisez --force pour le remplacer.`);
    }
  }

  const command = resolveFfmpegCommand();
  const before = await measureVolume(command, resolvedInput);
  const detectedHum = source === "recorded" && hum === "auto" ? await detectHum(command, resolvedInput) : hum;
  const filter = buildVoiceFilter({ source, pace, declip, hum: detectedHum });
  const temporaryOutput = `${resolvedOutput}.${randomUUID()}.tmp${path.extname(resolvedOutput)}`;
  const temporaryReport = resolvedReport ? `${resolvedReport}.${randomUUID()}.tmp` : null;
  const notes = source === "recorded"
    ? ["Réduction de bruit adaptative modérée", "Suppression prudente des clics impulsifs", "Compression légère et normalisation à -16 LUFS"]
    : ["Filtrage passe-haut/passe-bas léger", "Compression légère pour stabiliser le niveau", "Normalisation à -16 LUFS"];
  if (pace === "calm") notes.push("Cadence ralentie très légèrement (4 %) ; la prosodie originale reste inchangée.");
  if (pace === "fast") notes.push("Cadence accélérée très légèrement (4 %) ; la prosodie originale reste inchangée.");
  if (declip) notes.push("Réparation de clipping activée : contrôler le résultat, car aucun filtre ne recrée parfaitement une information saturée.");
  if (detectedHum !== "off") notes.push(`Ronflette ${detectedHum} Hz détectée ou demandée ; filtres étroits appliqués sur ses harmoniques.`);
  if (before.clippingLikely && !declip) notes.push("Crête proche de 0 dB détectée : relancer avec --declip après écoute comparative.");

  try {
    await runFfmpeg(command, [
      "-hide_banner",
      "-y",
      "-i", resolvedInput,
      "-map", "0:a:0",
      "-vn",
      "-af", filter,
      "-ar", "48000",
      "-ac", "1",
      ...outputAudioArgs(resolvedOutput),
      temporaryOutput,
    ]);
    await validateOutput(command, temporaryOutput);
    const after = await measureVolume(command, temporaryOutput);
    await publishVoiceOutput(temporaryOutput, resolvedOutput, { force });

    const report = {
      format: "track-content-voice-polish-report",
      version: 2,
      processedAt: new Date().toISOString(),
      input: resolvedInput,
      output: resolvedOutput,
      source,
      pace,
      hum: { requested: hum, applied: detectedHum },
      ffmpeg: command,
      filter,
      target: { loudness: "-16 LUFS", truePeak: "-1.5 dBTP", sampleRate: 48000, channels: 1 },
      analysis: { before, after },
      coverage: {
        deClick: source === "recorded" ? "adeclick actif" : "non nécessaire par défaut pour une voix générée",
        deClip: declip ? "adeclip actif" : "optionnel : activer avec --declip",
        deHum: detectedHum === "off" ? "aucune ronflette confirmée" : `filtrage étroit ${detectedHum} Hz + harmoniques`,
        voiceDeNoise: source === "recorded" ? "afftdn adaptatif actif" : "non nécessaire par défaut",
        repairAssistant: "analyse du niveau avant/après et recommandations de saturation",
        deReverb: "non disponible dans le profil FFmpeg actuel",
      },
      notes,
      limitations: [
        "Le traitement ne remplace pas une bonne diction, une bonne prise de son ou un bon modèle TTS.",
        "Il ne crée pas réellement une émotion, une voix plus grave ou une interprétation plus naturelle.",
        "La dés-réverbération avancée et l’isolement vocal IA ne sont pas activés par défaut pour éviter de dégrader la voix sur cette machine.",
      ],
    };
    if (resolvedReport && temporaryReport) {
      await writeFile(temporaryReport, `${JSON.stringify(report, null, 2)}\n`, { encoding: "utf8", flag: "wx" });
      await publishVoiceOutput(temporaryReport, resolvedReport, { force });
    }
    return report;
  } finally {
    await rm(temporaryOutput, { force: true }).catch(() => undefined);
    if (temporaryReport) await rm(temporaryReport, { force: true }).catch(() => undefined);
  }
}
