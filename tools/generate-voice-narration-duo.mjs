#!/usr/bin/env node

import { createHash, randomUUID } from "node:crypto";
import { localServiceOrigin } from "./local-service-urls.mjs";
import { spawn } from "node:child_process";
import { copyFile, mkdir, mkdtemp, readFile, rm, stat, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { countTtsWords } from "./tts-text-audit.mjs";
import { resolveTtsVoice } from "./tts-voice-catalog.mjs";
import { auditNarrationText, parseDuoNarration, turnsToSrt, wordCuesToSrt } from "./voice-duo-script.mjs";
import { ensureProjectMediaTree, getMediaRoot, getProjectMediaDir } from "./media-path-resolver.mjs";

const ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const PROJECT_ROOT = path.resolve(process.env.TRACK_CONTENT_PROJECT_ROOT || path.join(ROOT, "project"));
const SPEECH_SERVER = String(process.env.TRACK_TTS_SERVER_URL || localServiceOrigin("speech")).replace(/\/+$/u, "");
const TTS_MAX_CHARACTERS = 20_000;
const TURN_GAP_SECONDS = 0.28;
const OPENING_SILENCE_SECONDS = 0.35;
const CLOSING_SILENCE_SECONDS = 0.55;
const PROFILES = Object.freeze({
  natural: { rate: 2, pitch: 0, volume: 0, bass: 0, presence: 0, brilliance: 0 },
  dynamic: { rate: 8, pitch: 3, volume: 2, bass: 0, presence: 2, brilliance: 1 },
});

function parseArgs(argv) {
  const values = new Map();
  for (let index = 0; index < argv.length; index += 1) {
    const key = argv[index];
    const value = argv[index + 1];
    if (!key.startsWith("--") || !value || value.startsWith("--") || values.has(key)) {
      throw new Error(`Argument invalide près de ${key || "fin de commande"}.`);
    }
    values.set(key, value);
    index += 1;
  }
  return values;
}

function requiredId(value, label) {
  if (!/^[a-zA-Z0-9][a-zA-Z0-9._-]{0,149}$/u.test(value || "")) throw new Error(`${label} invalide.`);
  return value;
}

function sha256(value) {
  return createHash("sha256").update(value).digest("hex");
}

function resolveProjectManifest(input) {
  const inputPath = path.isAbsolute(input) ? path.resolve(input) : path.resolve(ROOT, input);
  let relative = path.relative(PROJECT_ROOT, inputPath);
  if (relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)) {
    const repositoryRelative = path.relative(ROOT, inputPath).replaceAll("\\", "/");
    const match = repositoryRelative.match(/^project\/(\d+)\/production\/([^/]+\.json)$/iu);
    if (match) relative = path.join(match[1], "production", match[2]);
  }
  const normalized = relative.replaceAll("\\", "/");
  const match = normalized.match(/^(?:project\/)?(\d+)\/production\/([^/]+\.json)$/iu);
  if (!match || normalized.startsWith("../") || path.isAbsolute(relative)) {
    throw new Error("Le manifeste doit être un JSON sous le dossier project/<id>/production/ canonique.");
  }
  const folderId = match[1];
  const projectFolder = path.join(PROJECT_ROOT, folderId);
  return { path: path.join(projectFolder, "production", match[2]), folderId, projectFolder };
}

async function requiredJson(response, label) {
  const payload = await response.json().catch(() => null);
  if (!response.ok || !payload || typeof payload !== "object") {
    throw new Error(payload?.error || `${label} indisponible (HTTP ${response.status}).`);
  }
  return payload;
}

async function readHealth() {
  const health = await requiredJson(
    await fetch(`${SPEECH_SERVER}/api/speech/tts/health`, { signal: AbortSignal.timeout(8_000) }),
    "Moteur vocal Edge TTS",
  );
  if (health.ready !== true || health.apiVersion !== "word-sync-v3"
    || health.supportsFullTextAudit !== true || health.supportsWordTiming !== true
    || health.engine !== "edge-tts" || health.supportsEngineIdentity !== true) {
    throw new Error("Le service local ne confirme pas Edge TTS, l’audit complet et les timecodes mot par mot.");
  }
  return health;
}

// Le service vocal local cloisonne ses travaux par propriétaire. Il n’y a qu’un
// utilisateur sur le poste depuis le retrait du site web : la clé est fixe.
const LOCAL_SPEECH_OWNER = "desktop-local";

async function main() {
  const args = parseArgs(process.argv.slice(2));
  const manifestInput = args.get("--manifest");
  const projectId = requiredId(String(process.env.TRACK_AGENT_SCRIPT_PROJECT_ID || "").trim(), "projectId actif");
  if (!manifestInput) throw new Error("Le chemin du manifeste de narration duo est obligatoire.");
  const runnerOwner = LOCAL_SPEECH_OWNER;

  const manifestSource = resolveProjectManifest(manifestInput);
  const manifest = JSON.parse(await readFile(manifestSource.path, "utf8"));
  if (manifest.schema_version !== 1 || manifest.project_folder_id !== manifestSource.folderId
    || !/^[a-z0-9-]{8,80}$/iu.test(manifest.project_id || "") || manifest.project_id !== projectId) {
    throw new Error("Le manifeste ne correspond pas au projet Studio actif.");
  }
  if (typeof manifest.source_script !== "string" || path.basename(manifest.source_script) !== manifest.source_script
    || !manifest.source_script.endsWith(".txt")) {
    throw new Error("Le script source doit être un fichier .txt du dossier production.");
  }
  const roles = new Map((Array.isArray(manifest.roles) ? manifest.roles : []).map((role) => [Number(role.speakerNumber), role]));
  if (roles.size !== 2 || !roles.has(1) || !roles.has(2)) throw new Error("Le manifeste doit déclarer exactement les deux rôles du script.");
  for (const role of roles.values()) {
    if (!role.speakerLabel || !role.sampleId || !role.voiceId || !role.voiceLabel
      || !new Set(["female", "male"]).has(role.voiceKey) || !PROFILES[role.profile]) {
      throw new Error("Le manifeste contient un rôle, une voix ou un profil non autorisé.");
    }
  }

  const sourcePath = path.join(manifestSource.projectFolder, "production", manifest.source_script);
  const infoPath = path.join(manifestSource.projectFolder, "Info.md");
  const [sourceText, infoText, health] = await Promise.all([
    readFile(sourcePath, "utf8"),
    readFile(infoPath, "utf8"),
    readHealth(),
  ]);
  if (!infoText.includes(`Identifiant Studio (\`projectId\`) : \`${projectId}\``)) {
    throw new Error("Info.md ne confirme pas l’identifiant Studio actif.");
  }
  for (const role of roles.values()) {
    if (!infoText.includes(role.voiceId)) throw new Error(`La voix ${role.speakerLabel} ne correspond pas à la voix déclarée dans Info.md.`);
  }
  const spoken = parseDuoNarration(sourceText);
  const speechSegments = splitNarrationTurns(spoken.turns);
  for (const [speaker, role] of roles) {
    if (!spoken.turns.some((turn) => turn.speakerNumber === speaker)) throw new Error(`Aucune réplique n’est assignée à ${role.speakerLabel}.`);
    const textAudit = auditNarrationText(spoken.roleTexts[speaker]);
    if (!textAudit.wordCount || textAudit.characterCount > TTS_MAX_CHARACTERS) {
      throw new Error(`Le texte de ${role.speakerLabel} doit contenir moins de ${TTS_MAX_CHARACTERS.toLocaleString("fr-FR")} caractères parlés.`);
    }
    const voice = resolveTtsVoice(role.voiceKey, "fr", spoken.roleTexts[speaker]);
    if (voice.id !== role.voiceId || voice.label !== role.voiceLabel) throw new Error(`Le catalogue Edge TTS ne confirme pas la voix ${role.speakerLabel}.`);
    const healthVoice = health.languages?.find((entry) => entry.key === "fr")?.voices?.find((entry) => entry.key === role.voiceKey);
    if (!healthVoice || healthVoice.label !== role.voiceLabel) throw new Error(`Le service Edge TTS ne confirme pas la voix ${role.speakerLabel}.`);
  }

  const requestId = randomUUID();
  const startedAt = new Date().toISOString();
  const sourceScriptHash = sha256(Buffer.from(sourceText, "utf8"));
  const cacheKey = sha256(JSON.stringify({ projectId, manifest, sourceScriptHash, segmentation: "french-sentence-75-balanced-final-v2" }));
  const cacheDirectory = path.join(os.tmpdir(), "track-content-voice-duo-cache", cacheKey);
  await mkdir(cacheDirectory, { recursive: true });
  const tempDir = await mkdtemp(path.join(os.tmpdir(), "track-content-voice-duo-"));
  let cachePreserved = true;
  try {
    const segmentResults = Array(speechSegments.length);
    const prepareSegment = async (index, segment, staggerMs) => {
      const role = roles.get(segment.speakerNumber);
      const segmentName = `segment-${String(index + 1).padStart(3, "0")}`;
      const inputPath = path.join(cacheDirectory, `${segmentName}.mp3`);
      const resultPath = path.join(cacheDirectory, `${segmentName}.json`);
      let generated;
      let validation;
      let cached = false;
      try {
        generated = JSON.parse(await readFile(resultPath, "utf8"));
        const cachedAudio = await stat(inputPath);
        validation = validateGenerated(generated, role, segment.text);
        if (!cachedAudio.isFile() || cachedAudio.size !== generated.audioAudit.byteCount) {
          throw new Error("La piste en cache n’a pas la taille attendue.");
        }
        cached = true;
      } catch {
        await Promise.all([rm(inputPath, { force: true }), rm(resultPath, { force: true })]);
      }
      if (cached) {
        console.log(`Segment ${index + 1}/${speechSegments.length} réutilisé · ${role.speakerLabel}.`);
      } else {
        console.log(`Génération Edge TTS · segment ${index + 1}/${speechSegments.length} · ${role.speakerLabel} · ${countTtsWords(segment.text)} mots.`);
        if (staggerMs) await delay(staggerMs);
        generated = await requestTts({ text: segment.text, role, owner: runnerOwner });
        validation = validateGenerated(generated, role, segment.text);
        const bytes = await downloadAudio(generated, runnerOwner);
        await writeFile(inputPath, bytes, { flag: "wx" });
        await writeFile(resultPath, `${JSON.stringify(generated)}\n`, { flag: "wx" });
      }
      return { segment, role, generated, voice: validation.voice, textAudit: validation.textAudit, audioPath: inputPath };
    };
    for (let batchStart = 0; batchStart < speechSegments.length;) {
      const batch = [speechSegments[batchStart]];
      if (speechSegments[batchStart + 1]
        && speechSegments[batchStart + 1].speakerNumber !== speechSegments[batchStart].speakerNumber) {
        batch.push(speechSegments[batchStart + 1]);
      }
      const completed = await Promise.allSettled(batch.map((segment, offset) => prepareSegment(batchStart + offset, segment, offset ? 900 : 0)));
      const failed = completed.find((result) => result.status === "rejected");
      if (failed) throw failed.reason;
      for (const [offset, result] of completed.entries()) segmentResults[batchStart + offset] = result.value;
      batchStart += batch.length;
    }

    const timeline = buildTimeline(spoken.turns, speechSegments, segmentResults);
    const master = await assembleMaster({ tempDir, segmentResults, timeline });
    const completedAt = new Date().toISOString();
    const projectDirectory = path.join(manifestSource.projectFolder, "production", "audio", "narration-v2-duo", requestId);
    await mkdir(projectDirectory, { recursive: true });

    const mediaRoot = getMediaRoot();
    await ensureProjectMediaTree(manifestSource.folderId);
    const voiceDirectory = getProjectMediaDir(manifestSource.folderId, "02_generations/voix");
    await mkdir(voiceDirectory, { recursive: true });
    const audioName = `GLOBAL_VOIX_narration-duo-${requestId}_v2.mp3`;
    const wordSubtitleName = "narration-v2-duo-words.srt";
    const turnSubtitleName = "narration-v2-duo-turns.srt";
    const reportName = "narration-v2-duo-report.json";
    const studioReceiptName = "studio-result.json";
    const wordTimingStatus = timeline.wordTimingStatus;
    const wordTimingWarning = wordTimingStatus === "complete"
      ? ""
      : `${timeline.wordCues.length} repères mot à mot conservés pour ${spoken.audit.wordCount} mots; le SRT disponible est synchronisé par réplique.`;
    const projectAudioPath = path.join(voiceDirectory, audioName);
    const projectWordSrtPath = path.join(projectDirectory, wordSubtitleName);
    const projectTurnSrtPath = path.join(projectDirectory, turnSubtitleName);
    const projectReportPath = path.join(projectDirectory, reportName);
    const projectStudioReceiptPath = path.join(projectDirectory, studioReceiptName);
    await copyFile(master.outputPath, projectAudioPath);
    if (wordTimingStatus === "complete") {
      await writeFile(projectWordSrtPath, wordCuesToSrt(timeline.wordCues), { flag: "wx" });
    }
    await writeFile(projectTurnSrtPath, turnsToSrt(timeline.turns), { flag: "wx" });

    const audioAudit = {
      byteCount: master.byteCount,
      durationSeconds: Number(master.durationSeconds.toFixed(3)),
      sha256: sha256(await readFile(projectAudioPath)),
    };
    const roleSummaries = new Map([1, 2].map((speaker) => {
      const matchingSegments = segmentResults.filter((item) => item.segment.speakerNumber === speaker);
      return [speaker, {
        role: roles.get(speaker),
        voice: matchingSegments[0].voice,
        textAudit: auditNarrationText(spoken.roleTexts[speaker]),
        wordCount: matchingSegments.reduce((total, item) => total + item.textAudit.wordCount, 0),
        sourceAudioDurationSeconds: matchingSegments.reduce((total, item) => total + item.generated.audioAudit.durationSeconds, 0),
        jobIds: matchingSegments.map((item) => item.generated.jobId),
      }];
    }));
    const wordTimingAudit = {
      cueCount: timeline.wordCues.length,
      expectedWordCount: spoken.audit.wordCount,
      firstStartSeconds: Number((timeline.wordCues[0]?.startUs || 0) / 1_000_000),
      lastEndSeconds: Number(((timeline.wordCues.at(-1)?.startUs || 0) + (timeline.wordCues.at(-1)?.durationUs || 0)) / 1_000_000),
      syncMode: wordTimingStatus === "complete" ? "word-boundary-exact-interleaved" : "turn-level-with-partial-word-cues",
      turnCount: timeline.turns.length,
    };
    const report = {
      schema_version: 1,
      request_id: requestId,
      project_id: projectId,
      project_folder_id: manifestSource.folderId,
      source_script_path: path.relative(manifestSource.projectFolder, sourcePath).replaceAll("\\", "/"),
      source_script_sha256: sourceScriptHash,
      spoken_text_audit: spoken.audit,
      engine: "edge-tts",
      assembly: "FFmpeg · segments de phrases alternés et calés sur WordBoundary",
      turn_count: timeline.turns.length,
      segment_count: timeline.segments.length,
      word_timing_status: wordTimingStatus,
      ...(wordTimingWarning ? { word_timing_warning: wordTimingWarning } : {}),
      word_timing_audit: wordTimingAudit,
      audio_audit: audioAudit,
      voices: [1, 2].map((speaker) => {
        const summary = roleSummaries.get(speaker);
        return {
          speaker_number: speaker,
          speaker_label: summary.role.speakerLabel,
          voice: { key: summary.role.voiceKey, id: summary.voice.id, label: summary.voice.label },
          profile: summary.role.profile,
          word_count: summary.wordCount,
          source_audio_duration_seconds: Number(summary.sourceAudioDurationSeconds.toFixed(3)),
          tts_job_ids: summary.jobIds,
          audition_sample_id: summary.role.sampleId,
        };
      }),
      word_cues: timeline.wordCues,
      turns: timeline.turns.map(({ speakerNumber, speakerLabel, text, startSeconds, endSeconds }) => ({
        speaker_number: speakerNumber, speaker_label: speakerLabel, text, start_seconds: startSeconds, end_seconds: endSeconds,
      })),
      files: { audio: audioName, ...(wordTimingStatus === "complete" ? { word_subtitles: wordSubtitleName } : {}), turn_subtitles: turnSubtitleName },
      started_at: startedAt,
      completed_at: completedAt,
    };
    await writeFile(projectReportPath, `${JSON.stringify(report, null, 2)}\n`, { flag: "wx" });
    const projectRelative = (absolutePath) => path.relative(manifestSource.projectFolder, absolutePath).replaceAll("\\", "/");
    const voices = [1, 2].map((speaker) => {
      const summary = roleSummaries.get(speaker);
      return {
        speakerNumber: speaker,
        speakerLabel: summary.role.speakerLabel,
        voiceKey: summary.role.voiceKey,
        voiceId: summary.voice.id,
        voiceLabel: summary.voice.label,
        profile: summary.role.profile,
      };
    });
    const studioReceipt = {
      format: "track-content-studio-audio-result-v1",
      schemaVersion: 1,
      status: "pending",
      purpose: "narration",
      projectId,
      requestId,
      title: "Narration duo v2",
      engine: "edge-tts",
      sourceScriptPath: projectRelative(sourcePath),
      sourceScriptSha256: sourceScriptHash,
      spokenText: spoken.spokenText,
      textSha256: spoken.audit.textHash,
      textAudit: spoken.audit,
      audio: {
        storage: "media-hub",
        path: audioName,
        mimeType: "audio/mpeg",
        byteCount: audioAudit.byteCount,
        durationSeconds: audioAudit.durationSeconds,
        sha256: audioAudit.sha256,
      },
      reportPath: projectRelative(projectReportPath),
      turnSubtitlesPath: projectRelative(projectTurnSrtPath),
      ...(wordTimingStatus === "complete" ? { wordSubtitlesPath: projectRelative(projectWordSrtPath) } : {}),
      wordTimingStatus,
      ...(wordTimingWarning ? { wordTimingWarning } : {}),
      wordTimingAudit,
      turnCount: timeline.turns.length,
      voices,
      createdAt: completedAt,
    };
    await writeFile(projectStudioReceiptPath, `${JSON.stringify(studioReceipt, null, 2)}\n`, { flag: "wx" });

    await rm(cacheDirectory, { recursive: true, force: true });
    cachePreserved = false;
    console.log(JSON.stringify({
      schema_version: 1,
      status: "awaiting_studio_review",
      review_status: "pending",
      project_id: projectId,
      request_id: requestId,
      engine: "edge-tts",
      voices: [1, 2].map((speaker) => ({
        speaker: roles.get(speaker).speakerLabel,
        voice: roleSummaries.get(speaker).voice.label,
        profile: roles.get(speaker).profile,
      })),
      duration_seconds: audioAudit.durationSeconds,
      word_count: spoken.audit.wordCount,
      turn_count: timeline.turns.length,
      word_timing_status: wordTimingStatus,
      ...(wordTimingWarning ? { word_timing_warning: wordTimingWarning } : {}),
      audio_path: projectAudioPath,
      media_root: mediaRoot,
      receipt_path: projectStudioReceiptPath,
      word_subtitle_path: wordTimingStatus === "complete" ? projectWordSrtPath : null,
      turn_subtitle_path: projectTurnSrtPath,
      report_path: projectReportPath,
      review_location: "Studio de montage → Audio → Sources → Rendus à écouter et valider",
    }, null, 2));
  } finally {
    await rm(tempDir, { recursive: true, force: true }).catch(() => undefined);
    if (cachePreserved) console.error(`Segments vocaux conservés pour reprise : ${cacheDirectory}`);
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  main().catch((error) => {
    console.error(error instanceof Error ? error.message : String(error));
    process.exitCode = 1;
  });
}
