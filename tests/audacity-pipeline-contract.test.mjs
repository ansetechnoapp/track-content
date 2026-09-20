import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("la passerelle Audacity reste à commandes limitées avec deux adaptateurs de capacités", async () => {
  const [gateway, pipeClient, server] = await Promise.all([
    readFile(new URL("../tools/audacity-gateway.mjs", import.meta.url), "utf8"),
    readFile(new URL("../tools/audacity-pipe-client.mjs", import.meta.url), "utf8"),
    readFile(new URL("../tools/speech-removal-server.mjs", import.meta.url), "utf8"),
  ]);

  assert.match(gateway, /export const audacity37Adapter/);
  assert.match(gateway, /export const audacity4Adapter/);
  assert.match(gateway, /AUDACITY_EXPORT_FORMATS = new Set\(\["wav", "flac"\]\)/);
  assert.match(gateway, /async probe\(\)/);
  assert.match(gateway, /getProjectInfo/);
  assert.match(gateway, /exportSelection/);
  assert.match(gateway, /importTrack/);
  assert.match(gateway, /le titre Audacity .+ doit être exactement identique au titre Studio/);
  assert.match(gateway, /L'empreinte du projet Audacity a changé/);
  assert.match(gateway, /mod-script-pipe/);
  assert.match(gateway, /dossier contrôlé work\//, "les exports Audacity doivent écrire dans le dossier contrôlé work/");
  assert.match(gateway, /AUDACITY_FINGERPRINT_CHANGED/);
  assert.match(pipeClient, /EXCLUSIVEMENT générées par la passerelle locale/);
  assert.match(pipeClient, /serializeAudacityCommand/);
  assert.match(pipeClient, /caractère de contrôle interdit/);
  assert.match(pipeClient, /withCommandLock/);
  // le serveur n'expose que des routes limitées, jamais un passage libre de commandes
  assert.match(server, /\/api\/audacity\/projects/);
  assert.match(server, /\/api\/audacity\/link\/preflight/);
  assert.match(server, /\/api\/audacity\/watchers/);
  assert.match(server, /\/api\/audio-pipeline\/status/);
  assert.match(server, /\/api\/audio-pipeline\/events/);
  assert.ok(server.includes("audacityPipelineApproveMatch"));
  assert.ok(server.includes("audio-pipeline\\/runs"), "routes runs de l'audio-pipeline attendues");
  assert.ok(server.includes("audacityPipelineCapcutMatch"));
  assert.ok(server.includes("audacityPipelineFileMatch"));
  assert.doesNotMatch(server, /\/api\/audacity\/command/);
});

test("le pipeline audio détecte les prises, produit trois variantes et bloque les textes si la transcription est incomplète", async () => {
  const [pipeline, domain] = await Promise.all([
    readFile(new URL("../tools/audacity-pipeline-service.mjs", import.meta.url), "utf8"),
    readFile(new URL("../app/domain/audacity-pipeline.ts", import.meta.url), "utf8"),
  ]);
  assert.match(pipeline, /"change-detected"/);
  assert.match(pipeline, /"awaiting-validation"/);
  assert.match(pipeline, /"writing-capcut"/);
  assert.match(pipeline, /MAX_VARIANT_CONCURRENCY = 2/, "la machine limite le traitement à deux variantes simultanées");
  assert.match(pipeline, /STABILITY_CHECKS = 2/, "le fichier doit être stable avant traitement");
  assert.match(pipeline, /busyProjects\.add/, "une seule prise à la fois par projet");
  assert.match(pipeline, /RNNoise \/ DeepFilterNet indisponibles/, "le profil Secours signale le traitement FFmpeg renforcé");
  assert.match(pipeline, /Aucun silence supprimé, aucune vitesse modifiée/);
  assert.match(pipeline, /whisper\.cpp/);
  assert.match(pipeline, /La transcription est incomplète : les textes CapCut restent bloqués/);
  assert.match(pipeline, /work", "audacity-pipeline"/, "fichiers confinés sous work/");
  assert.match(pipeline, /manifeste\.json/);
  assert.match(pipeline, /L'audio doit être écouté puis validé avant toute écriture CapCut\./);
  assert.match(domain, /AUDIO_PIPELINE_STATE_LABELS/);
  assert.match(domain, /writing-capcut/);
});

test("l'écriture CapCut additive est sauvegardée, auditée, idempotente et restaurée en cas d'échec", async () => {
  const apply = await readFile(new URL("../tools/audacity-capcut-apply.mjs", import.meta.url), "utf8");
  assert.match(apply, /CapCut est ouvert\. Ferme-le avant toute écriture/);
  assert.match(apply, /doit être exactement identique au titre Studio/);
  assert.match(apply, /fullProjectBackup/);
  assert.match(apply, /root_meta_info\.json/);
  assert.match(apply, /restoreFromBackup/);
  assert.match(apply, /TRACK CONTENT · VOIX · /);
  assert.match(apply, /TRACK CONTENT · MOTS SYNCHRONISÉS · /);
  assert.match(apply, /auditAdditiveTimeline/);
  assert.match(apply, /existingTracksPreserved/);
  assert.match(apply, /La validation humaine est obligatoire avant toute écriture CapCut/);
  assert.match(apply, /takeId: run\.takeId/, "le plan d'écriture porte le takeId pour le nommage déterministe");
  assert.match(apply, /TIMELINE_NAMES = new Set\(\["draft_content\.json", "template-2\.tmp", "draft_info\.json"\]\)/, "les trois miroirs canoniques sont couverts");
  assert.match(apply, /type: "audio"/, "le matériau timeline suit le dialecte validé");
  assert.match(apply, /Le même payload déterministe est écrit dans chaque miroir/);
  assert.match(apply, /La vérification CapCut après écriture a échoué/);
  assert.match(apply, /run audio n'appartient pas au projet Studio demandé/);
  assert.match(apply, /const plan = await preflightAudacityCapcutApply\(options\);\s*await setRunCapcutState\(options\.runId, "writing-capcut"\)/s);
});

test("le modèle Studio porte la liaison Audacity avec unicité et titre exact", async () => {
  const [domain, service, request, storeApi] = await Promise.all([
    readFile(new URL("../app/domain/content-production.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/server/content-production-project-service.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/server/content-production-project-request.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/store/api.ts", import.meta.url), "utf8"),
  ]);
  assert.match(domain, /export type AudacityProjectLink = \{/);
  assert.match(domain, /watcherEnabled: boolean/);
  assert.match(domain, /audacityLink: AudacityProjectLink \| null/);
  assert.match(domain, /export function audacityLinkInvariantError/);
  assert.match(domain, /doit être exactement identique au titre du projet Audacity lié/);
  assert.match(domain, /audacityLink,\n {4}scenes,/);
  assert.match(service, /audacityLinkInvariantError/);
  assert.match(service, /idx_content_production_audacity_path_owner/);
  assert.match(service, /Ce projet Audacity est déjà lié au projet Studio/);
  assert.match(request, /audacityLinkInvariantError/);
  assert.match(storeApi, /useAudioPipelineStatusQuery/);
  assert.match(storeApi, /useApproveAudioPipelineRunMutation/);
  assert.match(storeApi, /useApplyAudioPipelineRunToCapcutMutation/);
  assert.match(storeApi, /useAudacityLinkPreflightMutation/);
});

test("les deux surfaces voix partagent le même état RTK Query et le cockpit audio est câblé dans /tools", async () => {
  const [shell, workspace, panel, session] = await Promise.all([
    readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/audio-pipeline-workspace.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/voice-polish-panel.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/features/studio/studio-session.ts", import.meta.url), "utf8"),
  ]);
  assert.match(session, /\| "audio"/);
  assert.match(shell, /key: "audio", label: "Pipeline audio Audacity"/);
  assert.match(shell, /case "audio":/);
  assert.match(shell, /<AudioPipelineWorkspace/);
  assert.match(shell, /saveProject\(\{\s*\.\.\.targetProject,\s*\n\s*audacityLink:/);
  assert.match(workspace, /cockpit audio|PIPELINE AUDIO · AUDACITY/);
  assert.match(workspace, /EventSource/);
  assert.match(workspace, /pollingInterval: sseConnected \? 0 : POLL_FALLBACK_MS/, "repli polling si SSE indisponible");
  assert.match(workspace, /Télécharger/);
  assert.match(workspace, /Valider cette variante/);
  assert.match(workspace, /Écrire dans CapCut/);
  assert.match(panel, /type VoiceFlow = "choose" \| "generate" \| "polish" \| "audacity"/);
  assert.match(panel, /Utiliser un projet Audacity/);
  assert.match(panel, /useAudioPipelineStatusQuery/);
  assert.match(panel, /Charger « \$\{readyVariant\.label\} » dans le nettoyage/);
  assert.match(panel, /La liaison, la validation humaine et l’écriture CapCut restent dans le cockpit audio/);
});
