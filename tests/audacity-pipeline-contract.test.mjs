import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import test from "node:test";
import os from "node:os";
import path from "node:path";
import { audacityCapcutBackupRoot, audacityCapcutRunDirectory } from "../tools/audacity-capcut-apply.mjs";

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
  assert.match(pipeline, /TRACK_CONTENT_DESKTOP_DATA_DIR/);
  assert.match(pipeline, /"artifacts", "audacity-pipeline"/);
  assert.match(pipeline, /"work", "audacity-pipeline"/, "le stockage web garde son emplacement historique");
  assert.match(pipeline, /manifeste\.json/);
  assert.match(pipeline, /L'audio doit être écouté puis validé avant toute écriture CapCut\./);
  assert.match(domain, /AUDIO_PIPELINE_STATE_LABELS/);
  assert.match(domain, /writing-capcut/);
});

test("les runs Audacity natifs et web utilisent des racines de stockage distinctes", async () => {
  const dataDir = await mkdtemp(path.join(os.tmpdir(), "track-audacity-root-"));
  const previousDataDir = process.env.TRACK_CONTENT_DESKTOP_DATA_DIR;
  try {
    process.env.TRACK_CONTENT_DESKTOP_DATA_DIR = dataDir;
    const nativePipeline = await import(`../tools/audacity-pipeline-service.mjs?desktop-root=${Date.now()}`);
    assert.equal(nativePipeline.audacityPipelineRoot(), path.join(dataDir, "artifacts", "audacity-pipeline"));

    delete process.env.TRACK_CONTENT_DESKTOP_DATA_DIR;
    const webPipeline = await import(`../tools/audacity-pipeline-service.mjs?web-root=${Date.now()}`);
    assert.equal(webPipeline.audacityPipelineRoot(), path.join(process.cwd(), "work", "audacity-pipeline"));
  } finally {
    if (previousDataDir === undefined) delete process.env.TRACK_CONTENT_DESKTOP_DATA_DIR;
    else process.env.TRACK_CONTENT_DESKTOP_DATA_DIR = previousDataDir;
    await rm(dataDir, { recursive: true, force: true });
  }
});

test("les sorties et sauvegardes CapCut Audacity Desktop restent dans le stockage utilisateur", () => {
  const pipelineRoot = path.join(os.tmpdir(), "TrackContent", "Desktop", "artifacts", "audacity-pipeline");
  const run = { projectId: "projet-a", takeId: "prise-1", runId: "run-1" };
  assert.equal(audacityCapcutRunDirectory(run, { pipelineRoot }), path.join(pipelineRoot, "projet-a", "prise-1", "run-1"));
  assert.equal(audacityCapcutBackupRoot({ pipelineRoot }), path.join(path.dirname(pipelineRoot), "audacity-capcut-backups"));
  assert.ok(!audacityCapcutBackupRoot({ pipelineRoot }).startsWith(process.cwd()), "les sauvegardes ne doivent pas s'écrire dans le dépôt ou le dossier d'installation");
});

test("le catalogue de run Desktop rend chaque variante et son rapport consultables", async () => {
  const dataDir = await mkdtemp(path.join(os.tmpdir(), "track-audacity-run-files-"));
  const previousDataDir = process.env.TRACK_CONTENT_DESKTOP_DATA_DIR;
  const projectId = "project-a";
  const takeId = "take-1";
  const runId = "run-1";
  const runDirectory = path.join(dataDir, "artifacts", "audacity-pipeline", projectId, takeId, runId);
  try {
    process.env.TRACK_CONTENT_DESKTOP_DATA_DIR = dataDir;
    await mkdir(runDirectory, { recursive: true });
    await writeFile(path.join(runDirectory, "run.json"), JSON.stringify({
      projectId, takeId, runId, state: "awaiting-validation", variants: [
        { profile: "naturelle", fileName: "voix-naturelle.wav", reportFile: "rapport-naturelle.json" },
        { profile: "claire", fileName: "voix-claire.wav", reportFile: "rapport-claire.json" },
        { profile: "secours", fileName: "voix-secours.wav", reportFile: "rapport-secours.json" },
      ], transcription: { state: "ready" },
    }));
    for (const name of ["prise-source.wav", "manifeste.json", "voix-naturelle.wav", "voix-claire.wav", "voix-secours.wav", "rapport-naturelle.json", "rapport-claire.json", "rapport-secours.json", "transcription.srt", "word-cues.json"]) {
      await writeFile(path.join(runDirectory, name), name);
    }
    const pipeline = await import(`../tools/audacity-pipeline-service.mjs?run-files=${Date.now()}`);
    await pipeline.hydrateAudacityPipeline({ startWatcher: false });
    const files = await pipeline.listAudacityRunFiles(runId);
    for (const kind of ["source", "manifest", "audio-naturelle", "audio-claire", "audio-secours", "report", "report-claire", "report-secours", "srt", "cues"]) {
      assert.ok(files.some((file) => file.kind === kind), `sortie manquante : ${kind}`);
      assert.ok(pipeline.readAudacityRunFile(runId, kind), `fichier non résolu : ${kind}`);
    }
    const report = pipeline.readAudacityRunFile(runId, "report");
    assert.equal(report.name, path.basename(report.file));
  } finally {
    if (previousDataDir === undefined) delete process.env.TRACK_CONTENT_DESKTOP_DATA_DIR;
    else process.env.TRACK_CONTENT_DESKTOP_DATA_DIR = previousDataDir;
    await rm(dataDir, { recursive: true, force: true });
  }
});

test("le snapshot public expose une approbation minimale et distingue les anciens runs", async () => {
  const dataDir = await mkdtemp(path.join(os.tmpdir(), "track-audacity-approval-snapshot-"));
  const previousDataDir = process.env.TRACK_CONTENT_DESKTOP_DATA_DIR;
  const projectId = "project-approval";
  const approvedRunId = "run-approved";
  const legacyRunId = "run-legacy";
  const approvedDirectory = path.join(dataDir, "artifacts", "audacity-pipeline", projectId, "take-1", approvedRunId);
  const legacyDirectory = path.join(dataDir, "artifacts", "audacity-pipeline", projectId, "take-2", legacyRunId);
  try {
    process.env.TRACK_CONTENT_DESKTOP_DATA_DIR = dataDir;
    await mkdir(approvedDirectory, { recursive: true });
    await mkdir(legacyDirectory, { recursive: true });
    await writeFile(path.join(approvedDirectory, "run.json"), JSON.stringify({
      projectId, takeId: "take-1", runId: approvedRunId, state: "approved", variants: [],
      approval: { variantProfile: "claire", audioApproved: true, transcriptionApproved: false, approvedAt: "2026-10-03T12:00:00.000Z" },
    }));
    await writeFile(path.join(legacyDirectory, "run.json"), JSON.stringify({
      projectId, takeId: "take-2", runId: legacyRunId, state: "approved", variants: [],
    }));
    const pipeline = await import(`../tools/audacity-pipeline-service.mjs?approval-snapshot=${Date.now()}`);
    await pipeline.hydrateAudacityPipeline({ startWatcher: false });

    const approved = JSON.parse(JSON.stringify(await pipeline.getAudacityRun(approvedRunId)));
    assert.deepEqual(approved.approval, {
      variantProfile: "claire",
      audioApproved: true,
      transcriptionApproved: false,
    });
    const legacy = await pipeline.getAudacityRun(legacyRunId);
    assert.ok(Object.hasOwn(legacy, "approval"), "le champ nullable distingue l'absence historique d'une réponse moderne explicite");
    assert.equal(legacy.approval, null);
  } finally {
    if (previousDataDir === undefined) delete process.env.TRACK_CONTENT_DESKTOP_DATA_DIR;
    else process.env.TRACK_CONTENT_DESKTOP_DATA_DIR = previousDataDir;
    await rm(dataDir, { recursive: true, force: true });
  }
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
  const [shell, workspace, panel, session, api, toolCatalog, configuration, toolWorkspace] = await Promise.all([
    readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/audio-pipeline-workspace.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/voice-polish-panel.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/features/studio/studio-session.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/store/api.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/domain/tool-catalog.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/components/studio-shell-configuration.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/studio-tool-workspace.tsx", import.meta.url), "utf8"),
  ]);
  assert.match(session, /StudioTool = ToolId/);
  assert.match(toolCatalog, /"audio"/);
  assert.match(configuration, /audio: \{ label: "Pipeline audio Audacity"/);
  assert.match(toolWorkspace, /case "audio":/);
  assert.match(toolWorkspace, /<AudioPipelineWorkspace/);
  assert.match(shell, /patchProject\(\{\s*projectId: targetProject\.projectId,\s*patch: \{\s*audacityLink:/);
  assert.match(workspace, /onAudacityLinkChanged: \(link: AudioPipelineWorkspaceProps\["audacityLink"\]\) => Promise<string \| null>/);
  assert.match(workspace, /await onAudacityLinkChanged\(configuredLink\)/, "la liaison n'est confirmée qu'après la persistance locale");
  assert.match(workspace, /if \(syncMessage\) setLinkError\(syncMessage\)/, "une synchronisation distante différée n'est pas affichée comme un succès vert");
  assert.match(workspace, /const watcherIsLinked = Boolean\([\s\S]*?audacityLink\?\.watcherEnabled[\s\S]*?watcher\.projectPath === audacityLink\.projectPath[\s\S]*?watcher\.selectedTrackId === audacityLink\.selectedTrackId/);
  assert.match(workspace, /if \(configuredLink\) \{[\s\S]*?await configureWatcher\(\{ projectId, \.\.\.rollback \}\)\.unwrap\(\)/, "un échec d'enregistrement restaure l'ancien watcher ou désactive le nouveau");
  assert.match(shell, /onAudacityLinkChanged=\{handleAudacityLinkChanged\}/);
  assert.match(shell, /async function handleAudacityLinkChanged\([\s\S]*?await dispatch\(patchProject\([\s\S]*?\)\.unwrap\(\);[\s\S]*?return `Liaison enregistrée localement; synchronisation D1 en attente/);
  assert.doesNotMatch(shell, /enregistrement de la liaison Audacity impossible/);
  assert.match(workspace, /cockpit audio|PIPELINE AUDIO · AUDACITY/);
  assert.match(workspace, /EventSource/);
  assert.match(workspace, /pollingInterval: sseConnected \? 0 : POLL_FALLBACK_MS/, "repli polling si SSE indisponible");
  assert.match(workspace, /Télécharger/);
  assert.match(workspace, /Valider cette variante/);
  assert.match(workspace, /Écrire dans CapCut/);
  assert.match(workspace, /currentData: health, error: healthError/);
  assert.match(workspace, /currentData: status, error: statusError/);
  assert.match(workspace, /currentData: linkedProjectInfo, error: projectInfoError/);
  assert.match(workspace, /healthErrorMessage/);
  assert.match(workspace, /statusErrorMessage/);
  assert.match(workspace, /selectedTrackId: selectedTrack\.trackId/);
  assert.doesNotMatch(workspace, /selectedTrackId:\s*tracks\[0\]/);
  assert.match(workspace, /if \(approvalInFlightRef\.current\) return/);
  assert.match(workspace, /disabled=\{approvalBusy\}/);
  assert.match(api, /invalidatesTags: \(_result, _error, arg\) => \[\{ type: "ToolsHealth" as const, id: `audio-pipeline-\$\{arg\.projectId\}` \}\]/);
  assert.match(panel, /type VoiceFlow = "choose" \| "generate" \| "polish" \| "audacity"/);
  assert.match(panel, /Utiliser un projet Audacity/);
  assert.match(panel, /useAudioPipelineStatusQuery/);
  assert.match(panel, /Charger « \$\{readyVariant\.label\} » dans le nettoyage/);
  assert.match(panel, /La liaison, la validation humaine et l’écriture CapCut restent dans le cockpit audio/);
});
