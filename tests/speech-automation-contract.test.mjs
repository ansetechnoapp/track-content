import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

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
  const [server, service, comparisonService, decisions, adapter] = await Promise.all([
    readFile(new URL("../tools/speech-removal-server.mjs", import.meta.url), "utf8"),
    readFile(new URL("../tools/capcut-project-service.mjs", import.meta.url), "utf8"),
    readFile(new URL("../tools/capcut-comparison-service.mjs", import.meta.url), "utf8"),
    readFile(new URL("../docs/archive/legacy-materials/DECISIONS_V2_CAPCUT.md", import.meta.url), "utf8"),
    readFile(new URL("../tools/capcut_split.py", import.meta.url), "utf8"),
  ]);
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
  const ttsCatalog = await readFile(new URL("../tools/tts-voice-catalog.json", import.meta.url), "utf8");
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
});
