import { createHash, randomUUID } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { localServiceUrl, localServiceOrigin, localAppUrl } from "./local-service-urls.mjs";
import { countTtsWords } from "./tts-text-audit.mjs";
import { TTS_DEFAULT_VOICE_KEY, TTS_FORBIDDEN_VOICE_KEYS, TTS_VOICE_KEYS } from "./tts-voice-catalog.mjs";

const ROOT = path.resolve(fileURLToPath(new URL("..", import.meta.url)));
const SPEECH_SERVER = localServiceOrigin("speech");
const SPEECH_PORT = new URL(SPEECH_SERVER).port;
const ARTIFACT_SERVER = localServiceUrl("video", "/api/tools/artifacts");
const DESKTOP_SESSION_URL = localAppUrl("/api/desktop/session");
const MAX_SAMPLE_CHARACTERS = 20_000;
const VOICES = [...TTS_VOICE_KEYS].filter((v) => !TTS_FORBIDDEN_VOICE_KEYS?.has(v));
const PROFILES = {
  natural: { rate: 2, pitch: 0, volume: 0, bass: 0, presence: 0, brilliance: 0 },
  warm: { rate: 0, pitch: -4, volume: 0, bass: 3, presence: -1, brilliance: -2 },
  clear: { rate: 2, pitch: 2, volume: 0, bass: -1, presence: 3, brilliance: 2 },
  dynamic: { rate: 8, pitch: 3, volume: 2, bass: 0, presence: 2, brilliance: 1 },
};

function argumentsFrom(argv) {
  const values = new Map();
  for (let index = 0; index < argv.length; index += 1) {
    const key = argv[index];
    if (!key.startsWith("--")) throw new Error(`Argument inattendu : ${key}`);
    const value = argv[index + 1];
    if (!value || value.startsWith("--")) throw new Error(`Valeur absente pour ${key}`);
    if (values.has(key)) throw new Error(`Argument répété : ${key}`);
    values.set(key, value);
    index += 1;
  }
  return values;
}

function safeSegment(value, label) {
  const segment = String(value || "").trim();
  if (!/^[a-z0-9][a-z0-9-]{0,79}$/i.test(segment)) throw new Error(`${label} invalide.`);
  return segment;
}

function textCount(text) {
  return Array.from(text.replace(/\r\n/g, "\n")).length;
}

async function requiredJson(response, message) {
  const payload = await response.json().catch(() => null);
  if (!response.ok || !payload || typeof payload !== "object") {
    throw new Error(payload?.error || `${message} (HTTP ${response.status}).`);
  }
  return payload;
}

async function registerArtifact(owner, projectId, artifact) {
  const response = await fetch(`${ARTIFACT_SERVER}?projectId=${encodeURIComponent(projectId)}`, {
    method: "POST",
    headers: {
      "Content-Type": "application/json",
      "X-Track-Internal": "tools-v1",
      "X-Track-Owner": owner,
    },
    body: JSON.stringify(artifact),
  });
  const payload = await requiredJson(response, "Enregistrement de l’audition dans `/tools` impossible");
  return payload.artifact;
}

async function resolveArtifactOwner(expectedProjectId) {
  const response = await fetch(DESKTOP_SESSION_URL, { signal: AbortSignal.timeout(5000) });
  const session = await requiredJson(response, "Session locale Track Content Desktop indisponible");
  if (session.service_id !== "track-content-web-dev"
    || session.environment !== "development"
    || session.persistence?.ready !== true
    || typeof session.owner_key !== "string"
    || !session.owner_key.trim()) {
    throw new Error("La session Desktop n’a pas confirmé le propriétaire et la persistance attendus; aucun audio ne sera généré.");
  }
  if (session.persistence?.kind !== "cloudflare-d1" || session.persistence?.mode !== "local-development") {
    throw new Error("La persistance Desktop n’est pas celle du profil local attendu; aucun audio ne sera généré.");
  }
  if (!expectedProjectId) throw new Error("Le projet Studio actif est absent de la demande d’audition.");
  return session.owner_key;
}

async function main() {
  throw new Error("Contrat retiré : les auditions se préparent dans Studio de montage → Audio → Générer une voix.");
  const args = argumentsFrom(process.argv.slice(2));
  const manifestInput = args.get("--manifest");
  const voiceSet = args.get("--voices") || TTS_DEFAULT_VOICE_KEY;
  const profile = args.get("--profile");
  if (!manifestInput || !["all", ...VOICES].includes(voiceSet) || !Object.hasOwn(PROFILES, profile)) {
    throw new Error(`Usage: --manifest <manifest.json> [--voices <all|${VOICES.join("|")}>] --profile <natural|warm|clear|dynamic> — sans --voices, la voix par défaut du projet (${TTS_DEFAULT_VOICE_KEY}) est utilisée.`);
  }

  const runnerOwner = String(process.env.TRACK_AGENT_ARTIFACT_OWNER || "").trim();
  const activeProjectId = String(process.env.TRACK_AGENT_ARTIFACT_PROJECT_ID || "").trim();
  if (!runnerOwner || !activeProjectId) throw new Error("Contexte utilisateur/projet absent; lancez l’audition depuis le gestionnaire de scripts du projet.");
  const owner = await resolveArtifactOwner(activeProjectId);
  if (owner.trim() !== runnerOwner) throw new Error("Le propriétaire du gestionnaire de scripts ne correspond pas à la session Desktop; aucune audition ne sera générée.");

  const manifestPath = path.resolve(ROOT, manifestInput);
  const relativeManifest = path.relative(ROOT, manifestPath);
  const manifestMatch = relativeManifest.match(/^project[\\/]([0-9]+)[\\/]production[\\/][^\\/]+\.json$/i);
  if (!manifestMatch || relativeManifest.startsWith(`..${path.sep}`) || path.isAbsolute(relativeManifest)) {
    throw new Error("Le manifeste doit être un JSON dans `project/<id>/production/`.");
  }
  const folderId = safeSegment(manifestMatch[1], "Identifiant de dossier");
  const projectFolder = path.join(ROOT, "project", folderId);
  const infoText = await readFile(path.join(projectFolder, "Info.md"), "utf8");
  const studioProjectId = infoText.match(/^- Identifiant Studio \(`projectId`\) : `([^`]+)`/m)?.[1] || "";
  if (studioProjectId !== activeProjectId) throw new Error("Le manifeste ne correspond pas au projet Studio actif fourni au gestionnaire.");

  const manifest = JSON.parse(await readFile(manifestPath, "utf8"));
  if (!Array.isArray(manifest.samples) || manifest.samples.length === 0) throw new Error("Le manifeste ne contient aucun extrait d’audition.");
  const manifestDirectory = path.dirname(manifestPath);
  const samples = [];
  const sampleIds = new Set();
  for (const item of manifest.samples) {
    const sampleId = safeSegment(item?.id, "Identifiant d’extrait");
    if (sampleIds.has(sampleId)) throw new Error(`Identifiant d’extrait en double : ${sampleId}.`);
    sampleIds.add(sampleId);
    const textPath = path.resolve(manifestDirectory, String(item?.textFile || ""));
    const relativeText = path.relative(manifestDirectory, textPath);
    if (!relativeText || relativeText.startsWith(`..${path.sep}`) || path.isAbsolute(relativeText)) throw new Error(`Le texte ${sampleId} doit rester dans le dossier du manifeste.`);
    const text = (await readFile(textPath, "utf8")).replace(/\r\n/g, "\n").trim();
    const characters = textCount(text);
    if (!text || characters > MAX_SAMPLE_CHARACTERS) throw new Error(`L’extrait ${sampleId} doit contenir de 1 à ${MAX_SAMPLE_CHARACTERS.toLocaleString("fr-FR")} caractères (reçu : ${characters.toLocaleString("fr-FR")}).`);
    samples.push({ id: sampleId, label: String(item?.label || sampleId).trim(), text, textPath });
  }

  const [healthResponse, artifactResponse] = await Promise.all([
    fetch(`${SPEECH_SERVER}/api/speech/tts/health`),
    fetch(`${ARTIFACT_SERVER}?projectId=${encodeURIComponent(activeProjectId)}`, {
      headers: { "X-Track-Internal": "tools-v1", "X-Track-Owner": owner },
    }),
  ]);
  const [health, artifactIndex] = await Promise.all([
    requiredJson(healthResponse, "Moteur vocal indisponible"),
    requiredJson(artifactResponse, "Centre d’artefacts `/tools` indisponible"),
  ]);
  if (health.ready !== true
    || health.apiVersion !== "word-sync-v3"
    || health.supportsAuditionPartialTiming !== true
    || health.engine !== "edge-tts"
    || health.supportsEngineIdentity !== true) {
    throw new Error(`Le service vocal est ancien, ne confirme pas Edge TTS ou ne prend pas en charge les auditions. Redémarrez le service TTS sur le port ${SPEECH_PORT} avant de relancer.`);
  }
  if (!Array.isArray(artifactIndex.artifacts)) throw new Error("Le centre d’artefacts `/tools` n’a pas renvoyé son inventaire attendu.");

  const selectedVoices = voiceSet === "all" ? VOICES : [voiceSet];
  const batchId = new Date().toISOString().replace(/[-:.TZ]/g, "") + "-" + randomUUID().slice(0, 8);
  const publicRelativeDirectory = path.posix.join("production", `${folderId}-voice-auditions`, batchId);
  const publicDirectory = path.join(ROOT, "public", ...publicRelativeDirectory.split("/"));
  await mkdir(publicDirectory, { recursive: true });

  const results = [];
  for (const sample of samples) {
    for (const voice of selectedVoices) {
      const ttsResponse = await fetch(`${SPEECH_SERVER}/api/speech/tts`, {
        method: "POST",
        headers: { "Content-Type": "application/json", "X-Track-Owner": owner },
        body: JSON.stringify({ text: sample.text, voice, language: "fr", settings: PROFILES[profile], purpose: "voice-audition" }),
      });
      const generated = await requiredJson(ttsResponse, `Synthèse ${sample.id}/${voice} impossible`);
      const expectedWordCount = countTtsWords(sample.text);
      if (generated.textAudit?.characterCount !== textCount(sample.text)
        || generated.textAudit?.wordCount !== expectedWordCount
        || generated.engine !== "edge-tts"
        || generated.wordTimingPolicy !== "audition-only-partial-allowed"
        || !Array.isArray(generated.wordCues)
        || generated.wordTimingAudit?.cueCount !== generated.wordCues.length
        || generated.wordCues.length === 0
        || !Number.isFinite(generated.audioAudit?.durationSeconds)
        || generated.audioAudit.durationSeconds <= 0) {
        throw new Error(`L’audit d’audition ${sample.id}/${voice} ne correspond pas au texte envoyé.`);
      }

      const audioResponse = await fetch(new URL(generated.audioUrl, SPEECH_SERVER), {
        headers: { "X-Track-Owner": owner },
      });
      if (!audioResponse.ok) throw new Error(`Fichier audio introuvable pour ${sample.id}/${voice} (HTTP ${audioResponse.status}).`);
      const audioBytes = Buffer.from(await audioResponse.arrayBuffer());
      if (audioBytes.byteLength !== generated.audioAudit.byteCount) throw new Error(`Taille audio incohérente pour ${sample.id}/${voice}.`);

      const voiceLabel = String(generated.voiceLabel || voice);
      const filename = `${sample.id}-${voice}-${profile}.mp3`;
      const audioPath = path.join(publicDirectory, filename);
      await writeFile(audioPath, audioBytes, { flag: "wx" });
      const audioUrl = `/${path.posix.join(publicRelativeDirectory, filename)}`;
      const hash = createHash("sha256").update(sample.text).digest("hex");
      const artifact = await registerArtifact(owner, activeProjectId, {
        artifactId: `voice-audition-${randomUUID()}`,
        toolId: "voice",
        kind: "audio",
        name: `${sample.label} · ${voiceLabel} · ${profile} · audition.mp3`,
        mimeType: "audio/mpeg",
        data: {
          audioUrl,
          downloadUrl: audioUrl,
          audioAudit: generated.audioAudit,
          textAudit: generated.textAudit,
          wordTimingAudit: generated.wordTimingAudit,
        },
        prompt: sample.text,
        review: { status: "pending", groupId: batchId, choiceId: voice },
        metadata: {
          action: "voice-audition",
          batchId,
          reviewStatus: "pending",
          reviewGroupId: batchId,
          reviewChoiceId: voice,
          sampleId: sample.id,
          sampleLabel: sample.label,
          voice: voiceLabel,
          profile,
          wordTimingStatus: generated.wordTimingAudit.cueCount === expectedWordCount ? "count-matched" : "partial-audition-only",
          language: generated.languageLabel || "Français",
          durationSeconds: generated.audioAudit.durationSeconds,
          audioBytes: audioBytes.byteLength,
          textHash: hash,
        },
      });
      results.push({ artifactId: artifact.artifactId, sample: sample.label, voice: voiceLabel, profile, durationSeconds: generated.audioAudit.durationSeconds, audioUrl });
      console.log(`Prête · ${sample.label} · ${voiceLabel} · ${profile} · ${generated.audioAudit.durationSeconds.toFixed(2)} s`);
    }
  }

  const reportPath = path.join(publicDirectory, "audition-report.json");
  await writeFile(reportPath, `${JSON.stringify({ batchId, projectFolderId: folderId, projectId: activeProjectId, profile, voices: selectedVoices, results }, null, 2)}\n`, { flag: "wx" });
  console.log(JSON.stringify({ batchId, projectFolderId: folderId, projectId: activeProjectId, registeredArtifacts: results.length, reportPath, results }, null, 2));
}

main().catch((error) => {
  console.error(error instanceof Error ? error.message : String(error));
  process.exitCode = 1;
});
