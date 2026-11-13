#!/usr/bin/env node

import { createHash, randomUUID } from "node:crypto";
import { localServiceUrl, localServiceOrigin } from "./local-service-urls.mjs";
import { mkdir, readFile, rm, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { resolveTtsVoice } from "./tts-voice-catalog.mjs";
import { countTtsWords } from "./tts-text-audit.mjs";
import { loadToolsProjectArtifacts, resolveReviewGroup } from "./voice-review-client.mjs";

const ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const SPEECH_SERVER = String(process.env.TRACK_TTS_SERVER_URL || localServiceOrigin("speech")).replace(/\/+$/u, "");
const MAX_NARRATION_CHARACTERS = 20_000;
const PROFILES = Object.freeze({
  natural: { rate: 2, pitch: 0, volume: 0, bass: 0, presence: 0, brilliance: 0 },
  warm: { rate: 0, pitch: -4, volume: 0, bass: 3, presence: -1, brilliance: -2 },
  clear: { rate: 2, pitch: 2, volume: 0, bass: -1, presence: 3, brilliance: 2 },
  dynamic: { rate: 8, pitch: 3, volume: 2, bass: 0, presence: 2, brilliance: 1 },
});

function argsFrom(argv) {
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
  if (!/^[a-zA-Z0-9][a-zA-Z0-9._-]{0,149}$/.test(value || "")) throw new Error(`${label} invalide.`);
  return value;
}

async function requiredJson(response, label) {
  const payload = await response.json().catch(() => null);
  if (!response.ok || !payload || typeof payload !== "object") {
    throw new Error(payload?.error || `${label} indisponible (HTTP ${response.status}).`);
  }
  return payload;
}

function sha256(value) {
  return createHash("sha256").update(value).digest("hex");
}

function textAudit(text) {
  return {
    characterCount: [...text].length,
    wordCount: countTtsWords(text),
    paragraphCount: text.split(/\n+/u).filter((paragraph) => paragraph.trim()).length,
    textHash: sha256(Buffer.from(text, "utf8")),
  };
}

function resolveSourcePath(input) {
  const resolved = path.resolve(ROOT, input);
  const relative = path.relative(ROOT, resolved);
  if (!relative || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)) {
    throw new Error("Le texte doit rester dans le dossier canonique du projet.");
  }
  const normalized = relative.replaceAll("\\", "/");
  const match = normalized.match(/^project\/(\d+)\/production\/(.+\.txt)$/i);
  if (!match) throw new Error("Le texte doit être un fichier .txt sous project/<id>/production/.");
  if (match[2].split("/").some((part) => !part || part === "." || part === "..")) {
    throw new Error("Le chemin du texte contient un segment invalide.");
  }
  return { path: resolved, folderId: match[1], projectFolder: path.join(ROOT, "project", match[1]) };
}

export function approvedVoiceSelection(artifacts, batchId) {
  const group = resolveReviewGroup(artifacts, { groupId: batchId, action: "voice-audition" });
  if (!group.items.length) throw new Error(`Aucune audition du batch ${batchId} n’existe dans ce projet.`);
  if (group.status !== "approved" || !group.latestGroupDecision) {
    throw new Error(`La voix de ce batch n’est pas confirmée dans « À écouter et valider » (état : ${group.status}).`);
  }
  const selected = group.choices.filter((choice) => choice.status === "approved");
  if (selected.length !== 1) throw new Error("Le batch ne contient pas un choix vocal unique et confirmé.");
  const choice = selected[0];
  const decisionIds = group.latestGroupDecision.data?.artifactIds;
  const selectedIds = choice.artifacts.map((artifact) => artifact.artifactId).sort();
  if (!Array.isArray(decisionIds)
    || decisionIds.length !== selectedIds.length
    || [...decisionIds].sort().some((id, index) => id !== selectedIds[index])) {
    throw new Error("La décision validée ne correspond plus exactement aux fichiers de cette audition.");
  }
  const voiceKey = choice.choiceId;
  if (!new Set(["male", "female", "denise", "ariane", "charline"]).has(voiceKey)) throw new Error("La voix validée n’appartient pas au catalogue Edge TTS du projet.");
  const profiles = new Set(choice.artifacts.map((artifact) => artifact.metadata?.profile));
  const languages = new Set(choice.artifacts.map((artifact) => artifact.metadata?.language));
  const labels = new Set(choice.artifacts.map((artifact) => artifact.metadata?.voice));
  if (profiles.size !== 1 || !PROFILES[profiles.values().next().value]) throw new Error("Les auditions validées ne partagent pas un profil vocal reconnu.");
  if (languages.size !== 1) throw new Error("Les auditions validées ne partagent pas la même langue.");
  const languageLabel = String(languages.values().next().value || "").toLowerCase();
  if (!languageLabel.includes("français") && languageLabel !== "fr") throw new Error("La narration du projet exige une audition validée en français.");
  if (labels.size !== 1) throw new Error("Les auditions validées ne partagent pas le même nom de voix.");
  const profile = profiles.values().next().value;
  return {
    batchId,
    voiceKey,
    voiceLabel: labels.values().next().value,
    profile,
    language: "fr",
    settings: PROFILES[profile],
    auditionArtifactIds: selectedIds,
    decisionArtifactId: group.latestGroupDecision.artifactId,
  };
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

async function requestNarration({ text, voiceKey, language, settings, owner }) {
  // This full text is being auditioned for user review. The service's audition
  // mode permits partial WordBoundary coverage; it does not make the SRT final.
  const body = JSON.stringify({ text, voice: voiceKey, language, settings, purpose: "voice-audition" });
  const send = async () => requiredJson(await fetch(`${SPEECH_SERVER}/api/speech/tts`, {
    method: "POST",
    headers: { "Content-Type": "application/json", "X-Track-Owner": owner },
    body,
    signal: AbortSignal.timeout(6 * 60 * 1_000),
  }), "Génération Edge TTS");
  try {
    return await send();
  } catch (error) {
    if (!(error instanceof TypeError)) throw error;
    await readHealth();
    try {
      return await send();
    } catch (retryError) {
      throw new Error(`Edge TTS reste indisponible après une unique nouvelle tentative : ${retryError instanceof Error ? retryError.message : String(retryError)}`);
    }
  }
}

export function validateGeneratedResult(generated, expected, voice) {
  const expectedAudit = textAudit(expected.text);
  if (generated.engine !== "edge-tts" || generated.voice !== expected.voiceKey
    || generated.voiceLabel !== voice.label || generated.language !== expected.language
    || generated.languageLabel !== voice.languageLabel || generated.wordTimingPolicy !== "audition-only-partial-allowed"
    || JSON.stringify(generated.settings) !== JSON.stringify(expected.settings)) {
    throw new Error("Le reçu du moteur ne correspond pas à la voix, à la langue, au profil ou aux réglages approuvés.");
  }
  for (const key of ["characterCount", "paragraphCount", "textHash"]) {
    if (generated.textAudit?.[key] !== expectedAudit[key]) throw new Error(`L’audit du texte Edge TTS diffère (${key}); aucun résultat ne sera publié.`);
  }
  const serviceWordCount = generated.textAudit?.wordCount;
  if (!Number.isSafeInteger(serviceWordCount) || serviceWordCount < 0) {
    throw new Error("L’audit Edge TTS ne contient pas un compteur de mots valide.");
  }
  if (!generated.jobId || !/^tts-[a-f0-9-]+$/i.test(generated.jobId)
    || !Array.isArray(generated.wordCues) || generated.wordCues.length < 1 || generated.wordCues.length > expectedAudit.wordCount
    || generated.wordTimingAudit?.cueCount !== generated.wordCues.length
    || !Number.isFinite(generated.audioAudit?.durationSeconds) || generated.audioAudit.durationSeconds <= 0
    || !Number.isSafeInteger(generated.audioAudit?.byteCount) || generated.audioAudit.byteCount <= 0) {
    throw new Error("Le reçu Edge TTS ne contient pas un audio complet audité et minuté mot par mot.");
  }
  let previousEndUs = 0;
  for (const cue of generated.wordCues) {
    const startUs = Number(cue?.startUs);
    const durationUs = Number(cue?.durationUs);
    const endUs = startUs + durationUs;
    if (!Number.isSafeInteger(startUs) || !Number.isSafeInteger(durationUs) || !Number.isSafeInteger(endUs)
      || startUs < previousEndUs || durationUs <= 0 || endUs > generated.audioAudit.durationSeconds * 1_000_000 + 100_000) {
      throw new Error("Les repères temporels Edge TTS sont incomplets ou incohérents.");
    }
    previousEndUs = endUs;
  }
  for (const key of ["audioUrl", "subtitleUrl"]) {
    const url = new URL(generated[key], SPEECH_SERVER);
    const suffix = key === "audioUrl" ? "audio" : "subtitles";
    if (url.origin !== SPEECH_SERVER || url.pathname !== `/api/speech/tts/${generated.jobId}/${suffix}`) {
      throw new Error("Le serveur a retourné un chemin de média hors de la tâche Edge TTS attendue.");
    }
  }
  return {
    textAudit: expectedAudit,
    serviceWordCount,
    textAuditWarning: serviceWordCount === expectedAudit.wordCount
      ? ""
      : `Le compteur de mots du service Edge TTS (${serviceWordCount}) diffère de l’audit canonique (${expectedAudit.wordCount}); l’empreinte, le nombre de caractères et les paragraphes correspondent exactement au texte source.`,
    wordTimingStatus: generated.wordCues.length === expectedAudit.wordCount ? "complete" : "partial",
  };
}

async function downloadBytes(url, label, owner) {
  const response = await fetch(url, { headers: { "X-Track-Owner": owner }, signal: AbortSignal.timeout(30_000) });
  if (!response.ok) throw new Error(`${label} introuvable (HTTP ${response.status}).`);
  return Buffer.from(await response.arrayBuffer());
}

async function postArtifact(owner, projectId, artifact) {
  const query = new URLSearchParams({ projectId });
  const response = await fetch(`${localServiceUrl("video", "/api/tools/artifacts")}?${query}`, {
    method: "POST",
    headers: { "Content-Type": "application/json", "X-Track-Internal": "tools-v1", "X-Track-Owner": owner },
    body: JSON.stringify(artifact),
    signal: AbortSignal.timeout(10_000),
  });
  return requiredJson(response, "Publication de la narration dans l’espace de validation");
}

async function main() {
  throw new Error("Contrat retiré : génère et valide la narration depuis Studio de montage → Audio.");
  const args = argsFrom(process.argv.slice(2));
  const narrationInput = args.get("--narration-path");
  const auditionBatchId = requiredId(args.get("--audition-batch-id"), "Identifiant du batch d’audition");
  const runnerOwner = String(process.env.TRACK_AGENT_ARTIFACT_OWNER || "").trim();
  const projectId = requiredId(String(process.env.TRACK_AGENT_ARTIFACT_PROJECT_ID || "").trim(), "projectId actif");
  if (!runnerOwner) throw new Error("Contexte utilisateur absent; lance la narration depuis le gestionnaire de scripts du projet.");
  if (!narrationInput) throw new Error("Le chemin du texte de narration est obligatoire.");

  const source = resolveSourcePath(narrationInput);
  const [textRaw, infoText, health, artifactState] = await Promise.all([
    readFile(source.path, "utf8"),
    readFile(path.join(source.projectFolder, "Info.md"), "utf8"),
    readHealth(),
    loadToolsProjectArtifacts(projectId),
  ]);
  const studioProjectId = infoText.match(/^- Identifiant Studio \(`projectId`\) : `([^`]+)`/m)?.[1] || "";
  if (studioProjectId !== projectId) throw new Error("Le texte et le projet Studio actif ne partagent pas le même projectId.");
  if (String(artifactState.session?.owner_key || "").trim() !== runnerOwner) throw new Error("Le propriétaire du gestionnaire de scripts ne correspond pas à la session Desktop; aucune voix ne sera générée.");
  const text = textRaw.replace(/\r\n/g, "\n").trim();
  const expected = textAudit(text);
  if (!text || expected.characterCount > MAX_NARRATION_CHARACTERS) {
    throw new Error(`Le texte doit contenir entre 1 et ${MAX_NARRATION_CHARACTERS.toLocaleString("fr-FR")} caractères.`);
  }

  const approval = approvedVoiceSelection(artifactState.artifacts, auditionBatchId);
  const voice = resolveTtsVoice(approval.voiceKey, approval.language, text);
  if (approval.voiceLabel !== voice.label) throw new Error("Le nom de la voix approuvée ne correspond pas au catalogue Edge TTS local.");
  if (health.languages?.find((entry) => entry.key === approval.language)?.voices?.find((entry) => entry.key === approval.voiceKey)?.label !== voice.label) {
    throw new Error("Le service vocal et le catalogue du projet ne confirment pas exactement la voix approuvée.");
  }

  const requestId = randomUUID();
  const startedAt = new Date().toISOString();
  const generated = await requestNarration({ text, voiceKey: approval.voiceKey, language: approval.language, settings: approval.settings, owner: runnerOwner });
  const generatedAudit = validateGeneratedResult(generated, { ...approval, text }, voice);
  const wordTimingWarning = generatedAudit.wordTimingStatus === "partial"
    ? `${generated.wordCues.length} repères mot par mot pour ${generatedAudit.textAudit.wordCount} mots selon l’audit canonique. ${generatedAudit.textAuditWarning ? `${generatedAudit.textAuditWarning} ` : ""}Ne pas utiliser le SRT provisoire dans le montage.`
    : "";
  const [audioBytes, subtitleBytes] = await Promise.all([
    downloadBytes(new URL(generated.audioUrl, SPEECH_SERVER), "MP3 Edge TTS", runnerOwner),
    downloadBytes(new URL(generated.subtitleUrl, SPEECH_SERVER), "SRT Edge TTS", runnerOwner),
  ]);
  if (audioBytes.byteLength !== generated.audioAudit.byteCount) throw new Error("La taille du MP3 téléchargé ne correspond pas à l’audit du serveur.");
  if (!subtitleBytes.length || !subtitleBytes.toString("utf8").includes("-->")) throw new Error("Le SRT Edge TTS est vide ou mal formé.");

  const outputRelative = path.posix.join("production", `${source.folderId}-voice-narration`, requestId);
  const outputDirectory = path.join(ROOT, "public", ...outputRelative.split("/"));
  await mkdir(outputDirectory, { recursive: true });
  const audioName = "narration-v1.mp3";
  const subtitleName = "narration-v1.srt";
  const reportName = "narration-report.json";
  const audioPath = path.join(outputDirectory, audioName);
  const subtitlePath = path.join(outputDirectory, subtitleName);
  const reportPath = path.join(outputDirectory, reportName);
  let publicationAttempted = false;
  try {
    await Promise.all([
      writeFile(audioPath, audioBytes, { flag: "wx" }),
      writeFile(subtitlePath, subtitleBytes, { flag: "wx" }),
    ]);
    const completedAt = new Date().toISOString();
    const audioAudit = {
      ...generated.audioAudit,
      sha256: sha256(audioBytes),
    };
    const report = {
      schema_version: 1,
      request_id: requestId,
      project_id: projectId,
      source_text_path: path.relative(ROOT, source.path).replaceAll("\\", "/"),
      source_text_sha256: expected.textHash,
      engine: "edge-tts",
      voice: { key: approval.voiceKey, id: voice.id, label: voice.label },
      language: approval.language,
      profile: approval.profile,
      settings: approval.settings,
      approved_audition: {
        batch_id: approval.batchId,
        decision_artifact_id: approval.decisionArtifactId,
        artifact_ids: approval.auditionArtifactIds,
      },
      text_audit: generatedAudit.textAudit,
      ...(generatedAudit.textAuditWarning ? {
        service_text_audit_warning: generatedAudit.textAuditWarning,
        service_word_count: generatedAudit.serviceWordCount,
      } : {}),
      audio_audit: audioAudit,
      word_timing_audit: generated.wordTimingAudit,
      word_timing_status: generatedAudit.wordTimingStatus,
      ...(wordTimingWarning ? { word_timing_warning: wordTimingWarning } : {}),
      word_cues: generated.wordCues,
      files: { audio: audioName, subtitles: subtitleName },
      started_at: startedAt,
      completed_at: completedAt,
    };
    await writeFile(reportPath, `${JSON.stringify(report, null, 2)}\n`, { flag: "wx" });

    const audioUrl = `/${path.posix.join(outputRelative, audioName)}`;
    const subtitleUrl = `/${path.posix.join(outputRelative, subtitleName)}`;
    const reportUrl = `/${path.posix.join(outputRelative, reportName)}`;
    publicationAttempted = true;
    const artifact = await postArtifact(artifactState.session.owner_key, projectId, {
      artifactId: `voice-narration-${requestId}`,
      toolId: "voice",
      kind: "audio",
      name: `Narration complète · ${voice.label} · v1.mp3`,
      mimeType: "audio/mpeg",
      prompt: text,
      review: { status: "pending", groupId: requestId, choiceId: "full-narration", requestedAt: completedAt },
      data: {
        audioUrl,
        downloadUrl: audioUrl,
        subtitleUrl,
        ...(generatedAudit.wordTimingStatus === "complete" ? { subtitleDownloadUrl: subtitleUrl } : {}),
        reportUrl,
        downloadName: audioName,
        subtitleDownloadName: subtitleName,
        audioAudit,
        textAudit: generatedAudit.textAudit,
        wordTimingAudit: generated.wordTimingAudit,
        wordTimingStatus: generatedAudit.wordTimingStatus,
        ...(generatedAudit.textAuditWarning ? {
          textAuditWarning: generatedAudit.textAuditWarning,
          serviceWordCount: generatedAudit.serviceWordCount,
        } : {}),
        ...(wordTimingWarning ? { wordTimingWarning } : {}),
      },
      metadata: {
        action: "voice-narration",
        reviewStatus: "pending",
        reviewGroupId: requestId,
        reviewChoiceId: "full-narration",
        sampleLabel: `Narration complète · ${voice.label}`,
        voice: voice.label,
        voiceId: voice.id,
        voiceKey: approval.voiceKey,
        language: voice.languageLabel,
        profile: approval.profile,
        durationSeconds: audioAudit.durationSeconds,
        audioBytes: audioBytes.byteLength,
        audioSha256: audioAudit.sha256,
        textHash: expected.textHash,
        sourceBatchId: auditionBatchId,
        wordTimingStatus: generatedAudit.wordTimingStatus,
        ...(wordTimingWarning ? { wordTimingWarning } : {}),
      },
    });
    console.log(JSON.stringify({
      schema_version: 1,
      status: "awaiting_user_review",
      project_id: projectId,
      request_id: requestId,
      approved_voice: voice.label,
      profile: approval.profile,
      engine: "edge-tts",
      duration_seconds: audioAudit.durationSeconds,
      word_count: generatedAudit.textAudit.wordCount,
      word_timing_status: generatedAudit.wordTimingStatus,
      artifact_id: artifact.artifact?.artifactId || `voice-narration-${requestId}`,
      review_group_id: requestId,
      audio_path: audioPath,
      subtitle_path: subtitlePath,
      report_path: reportPath,
      review_location: "Outils web → Vue d’ensemble → À écouter et valider",
      message: "La narration est prête; l’agent attend sa validation dans l’espace de revue.",
    }, null, 2));
  } catch (error) {
    if (!publicationAttempted) await rm(outputDirectory, { recursive: true, force: true }).catch(() => undefined);
    throw error;
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  main().catch((error) => {
    console.error(error instanceof Error ? error.message : String(error));
    process.exitCode = 1;
  });
}
