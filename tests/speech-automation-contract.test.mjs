import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("speech remover exposes an automatic Kdenlive preparation workflow", async () => {
  const component = await readFile(new URL("../app/components/speech-remover.tsx", import.meta.url), "utf8");

  assert.match(component, /Contrôles automatiques/);
  assert.match(component, /Exporter le pack/);
  assert.match(component, /\.otio/);
  assert.doesNotMatch(component, /Créer la vidéo finale/);
  assert.doesNotMatch(component, /Contrôle renforcé/);
  assert.doesNotMatch(component, /speech-assistant-visual|speech-assistant-losslesscut/);
  assert.doesNotMatch(component, /OpenCV|Subtitle Edit|LosslessCut|RNNoise/);
});

test("speech analysis always runs the useful automatic assistants", async () => {
  const server = await readFile(new URL("../tools/speech-removal-server.mjs", import.meta.url), "utf8");

  assert.match(server, /mediaInfo: true, sceneDetection: true, visualHuman: true, subtitleSync: false/);
  assert.match(server, /mediaInfo: true,\s*sceneDetection: true,\s*visualHuman: true,\s*subtitleSync: subtitleProvided/);
  assert.match(server, /runAutomationAssistants/);
  assert.doesNotMatch(server, /visualCheck|losslessCut|runOpenCvCheck/);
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
  assert.match(component, /capcut\/discover/);
  assert.match(component, /capcut\/preflight/);
  assert.match(component, /capcut\/apply/);
  assert.match(component, /capcut\/restore/);
  assert.match(component, /Séparer en trois pistes/);
  assert.match(component, /PAROLE DÉTECTÉE/);
  assert.match(component, /HUMAIN VISIBLE/);
  assert.match(component, /NON HUMAIN VISIBLE/);
  assert.match(component, /RESTE/);
  assert.match(component, /PREUVE DE L.OPÉRATION/);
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
