#!/usr/bin/env node

import { createHash } from "node:crypto";
import { constants as fsConstants, existsSync } from "node:fs";
import { access, lstat, mkdir, mkdtemp, readFile, realpath, rename, rm, stat, statfs, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath, pathToFileURL } from "node:url";
import ffmpegStatic from "ffmpeg-static";
import { runLocalCommand } from "./local-process.mjs";
import { buildTtsToneFilter, edgeTtsProsodyArgs, resolveTtsSettings } from "./tts-controls.mjs";
import { resolveTtsVoice } from "./tts-voice-catalog.mjs";
import { buildWordSrt, validateWordCues, wordTimingAudit } from "./word-subtitles.mjs";

const PROJECT_ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const MAX_REQUEST_BYTES = 512 * 1024;
const MAX_TTS_CHARACTERS = 20_000;
const MIN_FREE_SPACE_MIB = 96;
const LOCKS = ["voice-tts"];
const PROFILE_IDS = new Set(["natural", "warm", "clear", "dynamic"]);
const LANGUAGE_IDS = new Set(["auto", "fr", "en", "es", "it", "de", "pt"]);
const VOICE_IDS = new Set(["male", "female", "henri"]);
const PROFILE_DEFAULTS = Object.freeze({
  natural: { rate: 2, pitch: 0, volume: 0, bass: 0, presence: 0, brilliance: 0 },
  warm: { rate: 0, pitch: -4, volume: 0, bass: 3, presence: -1, brilliance: -2 },
  clear: { rate: 2, pitch: 2, volume: 0, bass: -1, presence: 3, brilliance: 2 },
  dynamic: { rate: 8, pitch: 3, volume: 2, bass: 0, presence: 2, brilliance: 1 },
});
const RESOURCE_REQUEST = { profile: "light", memoryMiB: 256, cpuThreads: 1, locks: LOCKS };

function dataRoot() {
  const configured = process.env.TRACK_CONTENT_DESKTOP_DATA_DIR;
  if (configured) return path.resolve(configured);
  const localAppData = process.env.LOCALAPPDATA;
  if (!localAppData) throw new Error("LOCALAPPDATA ou TRACK_CONTENT_DESKTOP_DATA_DIR est requis pour enregistrer les voix natives.");
  return path.join(path.resolve(localAppData), "TrackContent", "Desktop");
}

function strictKeys(value, allowed, label) {
  if (!value || typeof value !== "object" || Array.isArray(value)) throw new Error(`${label} doit être un objet JSON.`);
  const unknown = Object.keys(value).find((key) => !allowed.includes(key));
  if (unknown) throw new Error(`${label} contient un champ inconnu : ${unknown}.`);
}

function validId(value, label) {
  if (typeof value !== "string" || !/^[a-zA-Z0-9][a-zA-Z0-9._-]{0,119}$/.test(value)) throw new Error(`${label} natif invalide.`);
}

export function normalizeTtsRequest(value, expectedProjectId = "") {
  strictKeys(value, ["schema_version", "request_id", "project_id", "purpose", "approved_audition_request_id", "text", "language", "voice", "profile", "settings"], "Demande de narration");
  if (value.schema_version !== 1) throw new Error("schema_version doit être égal à 1.");
  if (typeof value.request_id !== "string" || !/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i.test(value.request_id)) throw new Error("request_id doit être un UUID v4.");
  validId(value.project_id, "project_id");
  if (expectedProjectId && value.project_id !== expectedProjectId) throw new Error("project_id ne correspond pas au projet approuvé par le pont Desktop.");
  const purpose = value.purpose ?? "audition";
  if (!new Set(["audition", "narration"]).has(purpose)) throw new Error("purpose doit être audition ou narration.");
  const approvedAuditionRequestId = value.approved_audition_request_id;
  if (purpose === "narration" && (typeof approvedAuditionRequestId !== "string" || !/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i.test(approvedAuditionRequestId))) {
    throw new Error("La narration doit référencer une audition validée dans Track Content Desktop.");
  }
  if (purpose === "audition" && approvedAuditionRequestId !== undefined) throw new Error("Une audition ne peut pas référencer une audition antérieure.");
  if (typeof value.text !== "string" || !value.text.trim() || [...value.text].length > MAX_TTS_CHARACTERS) {
    throw new Error(`Le texte doit contenir de 1 à ${MAX_TTS_CHARACTERS.toLocaleString("fr-FR")} caractères.`);
  }
  const text = value.text.replace(/\r\n/g, "\n").trim();
  if (purpose === "audition") {
    const paragraphs = text.split(/\n+/u).map((paragraph) => paragraph.trim()).filter(Boolean);
    if ([...text].length > 1_500) throw new Error("Une audition est limitée à 1 500 caractères; elle doit rester un extrait court.");
    if (paragraphs.length < 2 || ![...paragraphs[1]].some((character) => /\p{N}/u.test(character))) {
      throw new Error("L’audition doit contenir une ouverture, puis un second paragraphe avec un nombre écrit en chiffres.");
    }
  }
  if (!LANGUAGE_IDS.has(value.language)) throw new Error("Langue invalide : choisissez auto, fr, en, es, it, de ou pt.");
  if (!VOICE_IDS.has(value.voice)) throw new Error("Voix invalide : choisissez male, female ou henri.");
  if (!PROFILE_IDS.has(value.profile)) throw new Error("Profil vocal invalide : choisissez natural, warm, clear ou dynamic.");
  strictKeys(value.settings, ["rate", "pitch", "volume", "bass", "presence", "brilliance"], "Réglages de narration");
  const defaults = PROFILE_DEFAULTS[value.profile];
  const settings = resolveTtsSettings({ ...defaults, ...value.settings });
  const selectedVoice = resolveTtsVoice(value.voice, value.language, text);
  return { ...value, purpose, approved_audition_request_id: approvedAuditionRequestId || null, text, settings, selectedVoice };
}

async function safeDirectory(root, segments, { create = false } = {}) {
  const canonicalRoot = await realpath(root);
  let current = canonicalRoot;
  for (const segment of segments) {
    if (!segment || segment === "." || segment === ".." || path.basename(segment) !== segment) throw new Error("Chemin de bibliothèque invalide.");
    current = path.join(current, segment);
    if (create) await mkdir(current).catch((error) => { if (error.code !== "EEXIST") throw error; });
    const info = await lstat(current);
    if (info.isSymbolicLink() || !info.isDirectory()) throw new Error(`Un dossier Desktop est un lien ou un élément inattendu : ${current}`);
    const canonical = await realpath(current);
    const relative = path.relative(canonicalRoot, canonical);
    if (!relative || relative === ".." || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)) throw new Error("Le chemin sort de la bibliothèque de données Desktop.");
    current = canonical;
  }
  return current;
}

async function readRequest(requestPath, expectedSha256, root, expectedProjectId = "") {
  if (typeof expectedSha256 !== "string" || !/^[a-f0-9]{64}$/i.test(expectedSha256)) throw new Error("requestSha256 doit être une empreinte SHA-256 à 64 caractères.");
  const inputRoot = await safeDirectory(root, ["agent-inputs"]);
  const unresolved = path.resolve(requestPath);
  const before = await lstat(unresolved);
  if (!before.isFile() || before.isSymbolicLink() || before.size > MAX_REQUEST_BYTES) throw new Error("La demande doit être un fichier JSON ordinaire de 512 Kio au plus.");
  const [canonicalInputRoot, canonicalPath] = await Promise.all([realpath(inputRoot), realpath(unresolved)]);
  if (!canonicalPath.startsWith(canonicalInputRoot + path.sep)) throw new Error("La demande doit se trouver dans le dossier Desktop agent-inputs.");
  const finalInfo = await lstat(canonicalPath);
  if (!finalInfo.isFile() || finalInfo.isSymbolicLink() || finalInfo.size > MAX_REQUEST_BYTES) throw new Error("La demande Desktop est invalide ou trop volumineuse.");
  const bytes = await readFile(canonicalPath);
  if (sha256(bytes).toLowerCase() !== expectedSha256.toLowerCase()) throw new Error("La demande vocale a changé depuis sa préparation ou son approbation Desktop.");
  return normalizeTtsRequest(JSON.parse(bytes.toString("utf8")), expectedProjectId);
}

function requireVoiceLease() {
  let lease;
  try { lease = JSON.parse(process.env.TRACK_CONTENT_RESOURCE_LEASE || ""); } catch { throw new Error("La génération vocale doit passer par l’ordonnanceur partagé."); }
  const resources = lease?.resources;
  const heldLocks = new Set(resources?.locks || []);
  if (typeof lease?.id !== "string" || (Number(resources?.memoryMiB) || 0) < 512 || (Number(resources?.cpuThreads) || 0) < 1 || !LOCKS.every((lock) => heldLocks.has(lock))) {
    throw new Error("Le bail partagé doit réserver au moins 512 Mio, un thread CPU et le verrou voice-tts.");
  }
  return { id: lease.id, resources };
}

function runVersionCheck(command, args) {
  const result = spawnSync(command, args, { cwd: PROJECT_ROOT, encoding: "utf8", windowsHide: true, timeout: 20_000, maxBuffer: 512 * 1024 });
  if (result.error || result.status !== 0) return null;
  return String(result.stdout || result.stderr || "").trim().split(/\r?\n/, 1)[0];
}

function resolvePython() {
  const candidates = [];
  if (process.env.TTS_PYTHON) candidates.push({ command: process.env.TTS_PYTHON, prefix: [] });
  candidates.push(
    { command: path.join(PROJECT_ROOT, ".venv-tts", "Scripts", "python.exe"), prefix: [] },
    { command: path.join(PROJECT_ROOT, ".venv-tts", "bin", "python"), prefix: [] },
    { command: "python", prefix: [] },
    { command: "py", prefix: ["-3"] },
  );
  for (const candidate of candidates) {
    if (path.isAbsolute(candidate.command) && !existsSync(candidate.command)) continue;
    const version = runVersionCheck(candidate.command, [...candidate.prefix, "-m", "edge_tts", "--version"]);
    if (version) return { ...candidate, version };
  }
  return null;
}

function queryEdgeTtsVoiceCatalog(python, voiceId) {
  const result = spawnSync(python.command, [...python.prefix, "-m", "edge_tts", "--list-voices"], {
    cwd: PROJECT_ROOT, encoding: "utf8", windowsHide: true, timeout: 20_000, maxBuffer: 8 * 1024 * 1024,
  });
  if (result.error || result.status !== 0) {
    throw new Error("Le service Edge TTS n’a pas répondu au précontrôle. Aucun texte n’a été transmis et aucun moteur de remplacement ne sera lancé.");
  }
  const catalog = `${result.stdout || ""}\n${result.stderr || ""}`;
  if (!catalog.includes(voiceId)) throw new Error(`Le service Edge TTS ne propose pas la voix demandée (${voiceId}). Aucun audio n’a été généré.`);
  return (catalog.match(/Neural/giu) || []).length;
}

function ffmpegCommand() {
  return process.env.FFMPEG_PATH || ffmpegStatic || "ffmpeg";
}

async function makePreflight(request, root, requestHash) {
  const lease = requireVoiceLease();
  const python = resolvePython();
  if (!python) throw new Error("Edge TTS est indisponible : Python doit trouver le paquet edge-tts. Aucun autre moteur vocal ne sera lancé.");
  const serviceVoiceCount = queryEdgeTtsVoiceCatalog(python, request.selectedVoice.id);
  const script = path.join(PROJECT_ROOT, "tools", "edge-tts-word-sync.py");
  await access(script).catch(() => { throw new Error("Le script Edge TTS avec repères mot par mot est absent de cette installation."); });
  const ffmpeg = ffmpegCommand();
  const ffmpegVersion = runVersionCheck(ffmpeg, ["-version"]);
  if (!ffmpegVersion) throw new Error("FFmpeg est indisponible; aucune synthèse n’a commencé.");
  await mkdir(root, { recursive: true });
  const canonicalRoot = await realpath(root);
  await access(canonicalRoot, fsConstants.W_OK).catch(() => { throw new Error("Le dossier de données Desktop n’est pas accessible en écriture."); });
  const projectHash = createHash("sha256").update(request.project_id, "utf8").digest("hex").slice(0, 24);
  const outputParent = await safeDirectory(canonicalRoot, ["artifacts", "voice", projectHash], { create: true });
  const outputDir = path.join(outputParent, `tts-${request.request_id}`);
  try { await lstat(outputDir); throw new Error("Cette demande Edge TTS a déjà produit un dossier de sortie. Crée une nouvelle demande pour la relancer."); }
  catch (error) { if (error.code !== "ENOENT") throw error; }
  const filesystem = await statfs(canonicalRoot);
  const availableBytes = Number(filesystem.bavail) * Number(filesystem.bsize);
  const availableMiB = Math.floor(availableBytes / (1024 * 1024));
  if (availableMiB < MIN_FREE_SPACE_MIB) throw new Error(`Espace libre insuffisant : ${availableMiB} Mio disponibles, ${MIN_FREE_SPACE_MIB} Mio réservés par l’estimation d’admission.`);
  return {
    format: "track-content-voice-tts-preflight-v1",
    schemaVersion: 1,
    ready: true,
    projectId: request.project_id,
    requestId: request.request_id,
    requestSha256: requestHash,
    engine: "edge-tts",
    python: python.version,
    edgeServiceVoiceCount: serviceVoiceCount,
    ffmpeg: ffmpegVersion,
    voiceId: request.selectedVoice.id,
    language: request.selectedVoice.language,
    profile: request.profile,
    purpose: request.purpose,
    approvedAuditionRequestId: request.approved_audition_request_id,
    settings: request.settings,
    outputDir,
    disk: { availableMiB, requiredFreeMiB: MIN_FREE_SPACE_MIB, estimate: true },
    resources: lease.resources,
    note: "Le précontrôle n’envoie pas le texte à Edge TTS et ne génère aucun fichier audio.",
  };
}

function sha256(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

function artifactReceipt(outputPath, name, kind, mimeType, bytes, metadata) {
  const storageRef = path.resolve(outputPath);
  return { storageRef, name, kind, mimeType, sizeBytes: bytes.length, sha256: sha256(bytes), metadata };
}

function textAudit(text) {
  return {
    characterCount: [...text].length,
    wordCount: text.match(/\S+/gu)?.length || 0,
    paragraphCount: text.split(/\n+/u).filter((paragraph) => paragraph.trim()).length,
    textHash: sha256(Buffer.from(text, "utf8")),
  };
}

export function createVoiceTtsReport({ request, requestHash, audioBytes, cues, durationSeconds, startedAt, completedAt }) {
  if (!request || request.format || typeof request.project_id !== "string" || !request.selectedVoice) {
    throw new Error("La demande Edge TTS ne contient pas son identité de projet et de voix validée.");
  }
  if (typeof requestHash !== "string" || !/^[a-f0-9]{64}$/i.test(requestHash)) {
    throw new Error("L’empreinte de la demande Edge TTS est invalide.");
  }
  if (!Buffer.isBuffer(audioBytes) || audioBytes.length === 0) throw new Error("Le rapport Edge TTS exige le MP3 vérifié.");
  if (!Number.isFinite(durationSeconds) || durationSeconds <= 0) throw new Error("La durée du MP3 Edge TTS doit être mesurée.");
  const normalizedCues = validateWordCues(cues, Math.round(durationSeconds * 1_000_000));
  const audit = textAudit(request.text);
  if (normalizedCues.length !== audit.wordCount) {
    throw new Error(`Edge TTS a fourni ${normalizedCues.length} repères mot par mot pour ${audit.wordCount} mots. Le rapport ne peut pas être enregistré.`);
  }
  if (typeof startedAt !== "string" || typeof completedAt !== "string") throw new Error("Les horodatages du rapport Edge TTS sont obligatoires.");
  return {
    format: "track-content-voice-tts-report-v1",
    schemaVersion: 1,
    projectId: request.project_id,
    requestId: request.request_id,
    requestSha256: requestHash.toLowerCase(),
    engine: "edge-tts",
    voice: request.selectedVoice,
    profile: request.profile,
    purpose: request.purpose,
    approvedAuditionRequestId: request.approved_audition_request_id,
    settings: request.settings,
    textAudit: audit,
    audioAudit: { byteCount: audioBytes.length, durationSeconds: Number(durationSeconds.toFixed(3)), sha256: sha256(audioBytes) },
    wordTimingAudit: wordTimingAudit(normalizedCues, durationSeconds),
    wordCues: normalizedCues,
    startedAt,
    completedAt,
  };
}

async function generate(request, preflight, root, requestHash) {
  if (preflight.requestSha256 !== requestHash.toLowerCase()) throw new Error("La demande a changé entre le précontrôle et la génération.");
  const startedAt = new Date().toISOString();
  const python = resolvePython();
  if (!python) throw new Error("Edge TTS est devenu indisponible après le précontrôle. Aucun moteur de remplacement ne sera lancé.");
  const outputParent = await safeDirectory(root, ["artifacts", "voice", createHash("sha256").update(request.project_id).digest("hex").slice(0, 24)], { create: true });
  if (path.dirname(preflight.outputDir) !== outputParent) throw new Error("Le dossier de sortie a changé depuis le précontrôle.");
  const outputDir = path.join(outputParent, path.basename(preflight.outputDir));
  await mkdir(outputDir, { recursive: false });
  const tempRoot = await mkdtemp(path.join(os.tmpdir(), "track-content-edge-tts-"));
  const textPath = path.join(tempRoot, "narration.txt");
  const rawAudioPath = path.join(tempRoot, "narration-source.mp3");
  const cuePath = path.join(tempRoot, "word-cues.json");
  const finalAudioPath = path.join(outputDir, "narration.mp3");
  const subtitlePath = path.join(outputDir, "narration-mot-par-mot.srt");
  const reportPath = path.join(outputDir, "rapport.json");
  try {
    await writeFile(textPath, request.text, { encoding: "utf8", flag: "wx" });
    const syncScript = path.join(PROJECT_ROOT, "tools", "edge-tts-word-sync.py");
    const synthesized = await runLocalCommand(python.command, [
      ...python.prefix, syncScript, "--file", textPath, "--voice", request.selectedVoice.id,
      ...edgeTtsProsodyArgs(request.settings), "--write-media", rawAudioPath, "--write-metadata", cuePath,
    ], { cwd: PROJECT_ROOT, timeoutMs: 5 * 60 * 1000, resources: RESOURCE_REQUEST });
    if (synthesized.code !== 0) throw new Error((synthesized.stderr || synthesized.stdout || "Edge TTS a échoué.").trim().slice(-1800));

    const tone = buildTtsToneFilter(request.settings);
    if (tone) {
      const filtered = await runLocalCommand(ffmpegCommand(), [
        "-hide_banner", "-loglevel", "error", "-y", "-i", rawAudioPath, "-vn", "-af", tone,
        "-c:a", "libmp3lame", "-q:a", "2", finalAudioPath,
      ], { cwd: PROJECT_ROOT, timeoutMs: 2 * 60 * 1000, resources: RESOURCE_REQUEST });
      if (filtered.code !== 0) throw new Error((filtered.stderr || filtered.stdout || "Le réglage tonal FFmpeg a échoué.").trim().slice(-1800));
    } else {
      await rename(rawAudioPath, finalAudioPath);
    }

    const audioInfo = await stat(finalAudioPath);
    if (!audioInfo.isFile() || audioInfo.size <= 0) throw new Error("Edge TTS a produit un fichier audio vide.");
    const decoded = await runLocalCommand(ffmpegCommand(), ["-hide_banner", "-nostats", "-i", finalAudioPath, "-f", "null", "-"], {
      cwd: PROJECT_ROOT, timeoutMs: 2 * 60 * 1000, resources: RESOURCE_REQUEST,
    });
    if (decoded.code !== 0) throw new Error("Le MP3 de narration ne peut pas être décodé par FFmpeg.");
    const durationMatch = `${decoded.stderr}\n${decoded.stdout}`.match(/Duration:\s*(\d+):(\d+):(\d+(?:\.\d+)?)/);
    const durationSeconds = durationMatch
      ? Number(durationMatch[1]) * 3600 + Number(durationMatch[2]) * 60 + Number(durationMatch[3])
      : 0;
    if (!Number.isFinite(durationSeconds) || durationSeconds <= 0) throw new Error("FFmpeg n’a pas mesuré la durée du MP3.");

    const metadata = JSON.parse(await readFile(cuePath, "utf8"));
    const cues = validateWordCues(metadata, Math.round(durationSeconds * 1_000_000));
    const audit = textAudit(request.text);
    if (cues.length !== audit.wordCount) throw new Error(`Edge TTS a fourni ${cues.length} repères mot par mot pour ${audit.wordCount} mots. La narration ne passe pas l’audit strict.`);
    await writeFile(subtitlePath, `${buildWordSrt(cues)}\n`, { encoding: "utf8", flag: "wx" });
    const audioBytes = await readFile(finalAudioPath);
    const subtitleBytes = await readFile(subtitlePath);
    const report = createVoiceTtsReport({ request, requestHash, audioBytes, cues, durationSeconds, startedAt, completedAt: new Date().toISOString() });
    await writeFile(reportPath, `${JSON.stringify(report, null, 2)}\n`, { encoding: "utf8", flag: "wx" });
    const reportBytes = await readFile(reportPath);
    return {
      format: "track-content-voice-tts-result-v1",
      schemaVersion: 1,
      status: "completed",
      projectId: request.project_id,
      requestId: request.request_id,
      requestSha256: requestHash,
      engine: "edge-tts",
      language: request.selectedVoice.language,
      voiceId: request.selectedVoice.id,
      voiceLabel: request.selectedVoice.label,
      profile: request.profile,
      purpose: request.purpose,
      approvedAuditionRequestId: request.approved_audition_request_id,
      settings: request.settings,
      outputDir,
      durationSeconds: Number(durationSeconds.toFixed(3)),
      wordTimingAudit: timing,
      textAudit: audit,
      startedAt,
      completedAt: report.completedAt,
      artifacts: [
        artifactReceipt(finalAudioPath, "Narration Edge TTS", "audio", "audio/mpeg", audioBytes, { profile: request.profile, language: request.selectedVoice.language }),
        artifactReceipt(subtitlePath, "Sous-titres mot par mot", "subtitle", "application/x-subrip", subtitleBytes, { profile: request.profile }),
        artifactReceipt(reportPath, "Rapport de narration", "report", "application/json", reportBytes, { profile: request.profile, textHash: audit.textHash }),
      ],
    };
  } catch (error) {
    await rm(outputDir, { recursive: true, force: true }).catch(() => undefined);
    throw error;
  } finally {
    await rm(tempRoot, { recursive: true, force: true }).catch(() => undefined);
  }
}

export async function runCli(argv = process.argv.slice(2)) {
  const preflightOnly = argv[0] === "--preflight-only";
  const offset = preflightOnly ? 1 : 0;
  if (argv.length !== offset + 4 || argv[offset] !== "--request" || argv[offset + 2] !== "--sha256") throw new Error("Usage : native-tts-runner.mjs [--preflight-only] --request <fichier-json> --sha256 <empreinte>");
  const root = dataRoot();
  const expectedProjectId = process.env.TRACK_AGENT_ARTIFACT_PROJECT_ID || "";
  const requestHash = argv[offset + 3].toLowerCase();
  const request = await readRequest(argv[offset + 1], requestHash, root, expectedProjectId);
  const preflight = await makePreflight(request, root, requestHash);
  if (preflight.requestSha256 !== requestHash.toLowerCase()) throw new Error("L’empreinte de la demande vocale ne correspond pas au précontrôle.");
  if (preflightOnly) {
    console.log(JSON.stringify(preflight));
    return;
  }
  const receipt = await generate(request, preflight, root, requestHash);
  console.log(JSON.stringify(receipt));
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  runCli().catch((error) => {
    console.error(error instanceof Error ? error.message : String(error));
    process.exitCode = 1;
  });
}
