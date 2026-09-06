import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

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
  const [page, speechPage, component, capturesPage, voicePage, sidebar, studioShell, captureComponent, voicePanel, server, service, decisions, adapter] = await Promise.all([
    readFile(new URL("../app/v2/page.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/v2/speech/page.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/capcut-speech-studio.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/v2/captures/page.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/v2/voice/page.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/v2-sidebar.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/video-capture.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/voice-polish-panel.tsx", import.meta.url), "utf8"),
    readFile(new URL("../tools/speech-removal-server.mjs", import.meta.url), "utf8"),
    readFile(new URL("../tools/capcut-project-service.mjs", import.meta.url), "utf8"),
    readFile(new URL("../DECISIONS_V2_CAPCUT.md", import.meta.url), "utf8"),
    readFile(new URL("../tools/capcut_split.py", import.meta.url), "utf8"),
  ]);
  assert.match(page, /redirectLegacy\("production"/);
  assert.match(speechPage, /redirectLegacy\("tools"/);
  assert.match(capturesPage, /redirectLegacy\("tools"/);
  assert.match(voicePage, /redirectLegacy\("tools"/);
  assert.match(studioShell, /CapCutSpeechStudio/);
  assert.match(studioShell, /VideoCapture/);
  assert.match(studioShell, /VoicePolishPanel/);
  assert.match(component, /api\/capcut\/control\/projects/);
  assert.match(component, /Brouillons CapCut locaux/);
  assert.match(component, /TRAITÉ PAR PAROLES/);
  assert.match(component, /speechFilter/);
  assert.doesNotMatch(component, /Espaces créés depuis cette page/);
  assert.doesNotMatch(component, /Modifications réalisées depuis cette page/);
  assert.doesNotMatch(component, /Nouvel espace/);
  assert.doesNotMatch(component, /api\/speech\/projects/);
  assert.match(component, /Sélectionner ce projet/);
  assert.match(component, /speech\/preflight/);
  assert.match(component, /speech\/apply/);
  assert.match(component, /speech\/restore/);
  assert.match(component, /Séparer en trois pistes/);
  assert.match(component, /PAROLE DÉTECTÉE/);
  assert.match(component, /HUMAIN VISIBLE/);
  assert.match(component, /NON HUMAIN VISIBLE/);
  assert.match(component, /RESTE/);
  assert.match(component, /PREUVE DE L.OPÉRATION/);
  assert.match(component, /HISTORIQUE DU BROUILLON/);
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
  assert.match(server, /assertCurrentSpeechAnalysis/);
  assert.match(server, /Le chemin demandé ne correspond pas au draftId CapCut sélectionné/);
  assert.match(server, /cross-draft state/);
  assert.match(server, /writeFileAtomic\(CAPCUT_CONTROL_HISTORY_FILE/);
  assert.match(server, /timelineFingerprint/);
  assert.match(server, /capcutCategoryRanges/);
  assert.match(server, /speech-human/);
  assert.match(server, /speech-non-human/);
  assert.match(server, /voicePolishHealth/);
  assert.match(server, /polishVoice\(webRequest\)/);
  assert.match(server, /voice-propre\.wav/);
  assert.match(adapter, /not_already_separated/);
  assert.match(service, /LOCALAPPDATA/);
  assert.match(decisions, /CapCut Desktop comme seul éditeur cible/);
  assert.match(decisions, /plan d’analyse/);
  assert.doesNotMatch(component, /C:\\\\Users\\\\kevin\\\\Videos\\\\CapCut/);
});
