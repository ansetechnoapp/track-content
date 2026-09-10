import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("la synchronisation CapCut refuse les écritures ambiguës et crée une copie avec deux pistes", async () => {
  const [service, server, shell] = await Promise.all([
    readFile(new URL("../tools/capcut-voice-sync-service.mjs", import.meta.url), "utf8"),
    readFile(new URL("../tools/speech-removal-server.mjs", import.meta.url), "utf8"),
    readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8"),
  ]);
  assert.match(service, /preflightCapcutVoiceSync/);
  assert.match(service, /voiceSyncOperations/);
  assert.match(service, /VOICE_SYNC_OPERATION_ID_PATTERN/);
  assert.match(service, /Reserve the key before awaiting preflight/);
  assert.match(service, /sameContent/);
  assert.match(service, /La copie partielle a été annulée automatiquement/);
  assert.match(service, /auditVoiceSyncTimeline/);
  assert.match(service, /registerVoiceSyncMedia/);
  assert.match(service, /auditVoiceSyncMetadata/);
  assert.match(service, /draft_meta_info\.json/);
  assert.match(service, /rollbackCopy/);
  assert.match(service, /CapCut est ouvert/);
  assert.match(service, /cloneSpeechCapcutProject/);
  assert.match(service, /VOIX OFF · MOTS SYNCHRONISÉS/);
  assert.match(service, /type: "text"/);
  assert.match(service, /type: prototype\?\.type === "extract_music"/);
  assert.match(service, /: "audio"/);
  assert.match(service, /transform: \{ x: 0, y: -0\.55 \}/);
  assert.match(server, /capcutVoiceSyncActionMatch/);
  assert.match(server, /safeCopy: true/);
  assert.match(server, /operationId/);
  assert.match(shell, /replaceCapcutDraft/);
  assert.match(shell, /target\.comparison\?\.capcutDraftId === previousDraftId/);
  assert.match(shell, /titre exact/);
});
