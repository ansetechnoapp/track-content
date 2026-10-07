import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import { requestSpeechAnalysis } from "../app/lib/speech-analysis-request.ts";

test("une vidéo de session temporaire peut être analysée sans brouillon CapCut", async () => {
  let request;
  const response = new Response(JSON.stringify({ analysis: { segments: [] } }), { status: 200 });
  const fetcher = async (url, init) => {
    request = { url, init };
    return response;
  };

  const result = await requestSpeechAnalysis({
    sessionId: "analysis session/1",
    sensitivity: "normal",
    keepAmbiguous: false,
    mergeShortGaps: true,
    assistants: { mediaInfo: true, sceneDetection: true, visualHuman: true, subtitleSync: false },
  }, fetcher);

  assert.equal(result, response);
  assert.equal(request.url, "/api/capcut/control/analysis-sessions/analysis%20session%2F1/analyze");
  assert.equal(request.init.method, "POST");
  assert.equal(request.init.headers["Content-Type"], "application/json");
  assert.deepEqual(JSON.parse(request.init.body), { sensitivity: "normal", keepAmbiguous: false, mergeShortGaps: true });
});

test("le composant autorise la session temporaire sans exiger un draftId", async () => {
  const component = await readFile(new URL("../app/components/capcut-speech-studio.tsx", import.meta.url), "utf8");
  const start = component.indexOf("async function analyzeSpeech() {");
  const end = component.indexOf("async function copyCapCutCommand()", start);
  assert.notEqual(start, -1);
  assert.notEqual(end, -1);
  const handler = component.slice(start, end);

  assert.match(handler, /if \(!studioProjectId\)/);
  assert.match(handler, /if \(!projectId && !analysisSession\)/);
  assert.doesNotMatch(handler, /if \(!studioProjectId \|\| !projectId\)/);
  assert.match(handler, /requestSpeechAnalysis\(/);
});

test("une analyse CapCut exige le média source et conserve les assistants", async () => {
  let request;
  const fetcher = async (url, init) => {
    request = { url, init };
    return new Response(null, { status: 200 });
  };
  const options = {
    draftId: "draft-1",
    sensitivity: "normal",
    keepAmbiguous: false,
    mergeShortGaps: true,
    assistants: { mediaInfo: true, sceneDetection: true, visualHuman: true, subtitleSync: false },
  };

  await assert.rejects(requestSpeechAnalysis(options, fetcher), /Sélectionne explicitement la vidéo/);
  assert.equal(request, undefined);

  await requestSpeechAnalysis({ ...options, sourceMediaId: "media-1" }, fetcher);
  assert.equal(request.url, "/api/speech/analyze");
  assert.equal(request.init.method, "POST");
  assert.equal(request.init.body.get("draftId"), "draft-1");
  assert.equal(request.init.body.get("sourceMediaId"), "media-1");
  assert.deepEqual(JSON.parse(request.init.body.get("assistants")), options.assistants);
});

test("le parcours V1 monte le même studio CapCut", async () => {
  const workspace = await readFile(new URL("../app/components/insight-workspace.tsx", import.meta.url), "utf8");
  assert.match(workspace, /import CapCutSpeechStudio from "\.\/capcut-speech-studio"/);
  assert.match(workspace, /if \(view === "speech"\) return <CapCutSpeechStudio \/>/);
  assert.doesNotMatch(workspace, /SpeechRemover/);
});

test("speech analysis always runs the useful automatic assistants", async () => {
  const server = await readFile(new URL("../tools/speech-removal-server.mjs", import.meta.url), "utf8");

  assert.match(server, /mediaInfo: true, sceneDetection: true, visualHuman: true, subtitleSync: false/);
  assert.match(server, /mediaInfo: true,\s*sceneDetection: true,\s*visualHuman: true,\s*subtitleSync: subtitleProvided/);
  assert.match(server, /runAutomationAssistants/);
  assert.doesNotMatch(server, /visualCheck|losslessCut|runOpenCvCheck/);
});

test("la migration radicale conserve la preuve et ne supprime que les espaces speech", async () => {
  const migration = await readFile(new URL("../tools/migrate-capcut-speech-spaces.mjs", import.meta.url), "utf8");
  assert.match(migration, /speech-human/);
  assert.match(migration, /0826\.capcut-backup-20260826-204650/);
  assert.match(migration, /--apply/);
  assert.match(migration, /rm\(directory\.path, \{ recursive: true, force: true \}\)/);
  assert.match(migration, /rm\(activePointer, \{ force: true \}\)/);
  assert.doesNotMatch(migration, /rm\(BACKUP_PATH/);
});

test("v2 exposes local CapCut discovery, preflight and separated modules", async () => {
  const [page, speechPage, component, capturesPage, voicePage, sidebar, studioShell, toolWorkspace, captureComponent, voicePanel, server, service, comparisonService, decisions, adapter] = await Promise.all([
    readFile(new URL("../app/v2/page.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/v2/speech/page.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/capcut-speech-studio.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/v2/captures/page.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/v2/voice/page.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/v2-sidebar.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/studio-tool-workspace.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/video-capture.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/voice-polish-panel.tsx", import.meta.url), "utf8"),
    readFile(new URL("../tools/speech-removal-server.mjs", import.meta.url), "utf8"),
    readFile(new URL("../tools/capcut-project-service.mjs", import.meta.url), "utf8"),
    readFile(new URL("../tools/capcut-comparison-service.mjs", import.meta.url), "utf8"),
    readFile(new URL("../docs/archive/legacy-materials/DECISIONS_V2_CAPCUT.md", import.meta.url), "utf8"),
    readFile(new URL("../tools/capcut_split.py", import.meta.url), "utf8"),
  ]);
  assert.match(page, /redirectLegacy\("production"/);
  assert.match(speechPage, /redirectLegacy\("tools"/);
  assert.match(capturesPage, /redirectLegacy\("tools"/);
  assert.match(voicePage, /redirectLegacy\("tools"/);
  assert.match(toolWorkspace, /CapCutSpeechStudio/);
  assert.match(toolWorkspace, /linkedCapcutDraftId|explicitStudioTitle/);
  assert.match(studioShell, /capcutProject\.name !== targetTitle/);
  assert.match(studioShell, /linkCapcutDraftAtomically/);
  assert.match(toolWorkspace, /VideoCapture/);
  assert.match(toolWorkspace, /VoicePolishPanel/);
  assert.match(component, /CAPCUT_API_ROOT = "\/api\/capcut"/);
  assert.match(component, /\$\{CAPCUT_API_ROOT\}\/control\/projects/);
  assert.match(component, /Source et résultat CapCut/);
  assert.match(component, /RÉSULTAT DU PROJET ACTIF/);
  assert.match(component, /TRAITÉ PAR PAROLES/);
  assert.match(component, /speechFilter/);
  assert.doesNotMatch(component, /Espaces créés depuis cette page/);
  assert.doesNotMatch(component, /Modifications réalisées depuis cette page/);
  assert.doesNotMatch(component, /Nouvel espace/);
  assert.doesNotMatch(component, /api\/speech\/projects/);
  assert.match(component, /Sélectionner ce projet/);
  assert.match(component, /Sélectionner la vidéo à traiter/);
  assert.match(component, /Fichier importé = le fichier physique/);
  assert.match(component, /Piste = une ligne de la timeline/);
  assert.match(component, /Segment ou occurrence = un placement/);
  assert.match(component, /Nom CapCut/);
  assert.match(component, /fileName/);
  assert.match(component, /selectedMedia\.fileName \|\| selectedMedia\.name/);
  assert.match(component, /Voir les segments/);
  assert.match(component, /materialIds/);
  assert.match(component, /occurrences/);
  assert.match(component, /piste non identifiée/);
  assert.match(component, /sourceMediaId/);
  assert.match(component, /requestId !== projectRequestRef\.current/);
  assert.match(component, /analysis-sessions/);
  assert.match(component, /speech\/preflight/);
  assert.match(component, /speech\/apply/);
  assert.match(component, /speech\/restore/);
  assert.match(component, /speech\/prepare-copy/);
  assert.match(component, /automateOnWorkingCopy/);
  assert.match(component, /studioProjectTitle.trim()/);
  assert.doesNotMatch(component, /mustRenameStudio|sera renommé/);
  assert.match(component, /Créer la copie CapCut finale/);
  assert.match(component, /Créer le projet CapCut final/);
  assert.match(component, /studioComparisonDraftId/);
  assert.match(component, /linkedDrafts\.length \|\| studioComparisonDraftId/);
  assert.match(component, /const sourceTitle =/);
  assert.match(component, /automationInFlightRef/);
  assert.match(component, /mode: requestedMode/);
  assert.match(component, /Séparer en trois pistes/);
  assert.match(component, /PAROLE DÉTECTÉE/);
  assert.match(component, /HUMAIN VISIBLE/);
  assert.match(component, /NON HUMAIN VISIBLE/);
  assert.match(component, /RESTE/);
  assert.match(component, /PREUVE DE L.OPÉRATION/);
  assert.match(component, /HISTORIQUE DU PROJET CAPCUT/);
  assert.match(component, /capcutLastRun/);
  assert.match(component, /capcutHistory/);
  assert.doesNotMatch(component, /VoicePolishPanel|VideoCapture/);
  assert.match(sidebar, /\/v2\/captures/);
  assert.match(sidebar, /\/v2\/voice/);
  assert.match(captureComponent, /capturesPerSheet|recommandé pour la clarté/);
  assert.match(captureComponent, /timelineText/);
  assert.match(voicePanel, /voice-polish/);
  assert.match(voicePanel, /Voix générée/);
  assert.match(voicePanel, /Ma voix/);
  assert.match(voicePanel, /SPEECH_API_ROOT = "\/api\/speech"/);
  assert.match(voicePanel, /\$\{SPEECH_API_ROOT\}\/tts/);
  assert.match(voicePanel, /voix féminine/);
  assert.match(voicePanel, /Texte de la narration/);
  assert.match(voicePanel, /Détection automatique/);
  assert.match(voicePanel, /ccs-tts-language/);
  assert.match(voicePanel, /language: ttsLanguage/);
  assert.match(voicePanel, /languageLabel/);
  assert.match(voicePanel, /profileLabel: preset\.label/);
  assert.match(voicePanel, /profileNote: preset\.note/);
  assert.match(voicePanel, /settings: \{ \.\.\.preset\.settings \}/);
  assert.match(voicePanel, /settings: JSON\.stringify\(entry\.settings\)/);
  assert.match(voicePanel, /Générer et lire tout le texte/);
  assert.match(voicePanel, /Tout le texte inséré sera lu/);
  assert.match(voicePanel, /PROFIL · /);
  assert.doesNotMatch(voicePanel, /buildTtsPreviewText/);
  assert.doesNotMatch(voicePanel, /TEST COURT/);
  assert.match(voicePanel, /Écoute obligatoire/);
  assert.match(server, /discoverCapcutProjects/);
  assert.match(server, /remove-ripple/);
  assert.match(server, /capcutOperationMode/);
  assert.match(server, /projectCapcutActionMatch.*restore/);
  assert.match(server, /capcutLastRestore/);
  assert.match(server, /return value === "remove" \? "remove" : "separate"/);
  assert.match(server, /mode/);
  assert.match(server, /removedRangesUs/);
  assert.match(server, /appendCapcutHistory/);
  assert.match(server, /CAPCUT_SPEECH_STATE_ROOT/);
  assert.match(server, /CAPCUT_MIGRATION_REQUIRED/);
  assert.match(server, /legacySpeechMigrationResponse/);
  assert.match(server, /legacySpeechProjectRoute/);
  assert.match(server, /speech-create/);
  assert.match(server, /analysis-sessions/);
  assert.match(server, /prepareCapcutSpeechWorkingCopy/);
  assert.match(server, /cloneSpeechCapcutProject/);
  assert.match(server, /originDraftId/);
  assert.match(server, /analysisSessionCreationLocks/);
  assert.match(server, /selectedMedia/);
  assert.match(server, /lastOperation/);
  assert.match(server, /sourceMediaId/);
  assert.match(server, /Le média demandé ne correspond plus au média enregistré/);
  assert.match(server, /idempotent/);
  assert.match(server, /assertCurrentSpeechAnalysis/);
  assert.match(server, /Le chemin demandé ne correspond pas au draftId CapCut sélectionné/);
  assert.match(server, /cross-draft state/);
  assert.match(server, /writeFileAtomic\(CAPCUT_CONTROL_HISTORY_FILE/);
  assert.match(server, /timelineFingerprint/);
  assert.match(server, /capcutCategoryRanges/);
  assert.match(server, /mapSourceRangesToTimelines/);
  assert.match(server, /contradictoires au même moment/);
  assert.match(server, /sourceMediaId: String\(material\.mediaId\)/);
  assert.match(server, /speech-human/);
  assert.match(server, /speech-non-human/);
  assert.match(server, /voicePolishHealth/);
  assert.match(server, /polishVoice\(webRequest\)/);
  assert.match(server, /voice-propre\.wav/);
  assert.match(server, /generateTts\(webRequest\)/);
  const ttsCatalog = await readFile(new URL("../tools/tts-voice-catalog.mjs", import.meta.url), "utf8");
  assert.match(server, /from "\.\/tts-voice-catalog\.mjs"/);
  assert.match(ttsCatalog, /fr-FR-RemyMultilingualNeural/);
  assert.match(ttsCatalog, /fr-FR-VivienneMultilingualNeural/);
  assert.match(server, /TTS_LANGUAGE_PROFILES/);
  assert.match(server, /detectTtsLanguage/);
  assert.match(ttsCatalog, /en-US-AndrewMultilingualNeural/);
  assert.match(ttsCatalog, /en-US-AvaMultilingualNeural/);
  assert.match(ttsCatalog, /es-ES-AlvaroNeural/);
  assert.match(ttsCatalog, /es-ES-ElviraNeural/);
  assert.match(server, /languageConfidence/);
  assert.match(server, /edgeTtsProsodyArgs/);
  assert.match(server, /buildTtsToneFilter/);
  assert.match(server, /settings,/);
  assert.match(adapter, /not_already_separated/);
  assert.match(adapter, /THREE_TRACK_DISPLAY_LABELS/);
  assert.match(adapter, /video_tracks_available/);
  assert.match(adapter, /non_video_tracks_safe/);
  assert.match(service, /LOCALAPPDATA/);
  assert.match(service, /findCapcutMedia/);
  assert.match(service, /media-group-/);
  assert.match(comparisonService, /cloneSpeechCapcutProject/);
  assert.match(decisions, /CapCut Desktop comme seul éditeur cible/);
  assert.match(decisions, /plan d’analyse/);
  assert.doesNotMatch(component, /C:\\\\Users\\\\kevin\\\\Videos\\\\CapCut/);
});
