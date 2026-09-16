import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("une seule action génère les quatre profils de voix en parallèle", async () => {
  const panel = await readFile(new URL("../app/components/voice-polish-panel.tsx", import.meta.url), "utf8");

  assert.match(panel, /async function generateAllVoiceProfiles/);
  assert.match(panel, /await Promise\.all\(entries\.map/);
  assert.match(panel, /const batchId = `batch-\$\{crypto\.randomUUID\(\)\}`/);
  assert.match(panel, /TTS_PRESETS\.map\(\(preset\) => \(\{/);
  assert.match(panel, /value: "natural", label: "Naturelle"/);
  assert.match(panel, /value: "warm", label: "Chaleureuse"/);
  assert.match(panel, /value: "clear", label: "Claire"/);
  assert.match(panel, /value: "dynamic", label: "Dynamique"/);
  assert.match(panel, /inputVersion: ttsInputVersion/);
  assert.match(panel, /requestTts\(text, TTS_GENERATION_TIMEOUT_MS, entry\.settings\)/);
  // Même normalisation CRLF que le serveur avant hachage, sinon l’audit rejette tout le lot.
  assert.match(panel, /const text = ttsText\.replace\(\/\\r\\n\/g, "\\n"\)\.trim\(\)/);
  assert.match(panel, /ttsCharacterCount = \[\.\.\.ttsText\.replace\(\/\\r\\n\/g, "\\n"\)\]\.length/);
  assert.match(panel, /Génération des quatre profils en cours/);
  assert.match(panel, /même texte, la même langue et la même voix/);
  assert.match(panel, /profile: entry\.profileValue/);
});

test("chaque version garde son lecteur identifié et l'historique reste côte à côte", async () => {
  const panel = await readFile(new URL("../app/components/voice-polish-panel.tsx", import.meta.url), "utf8");

  assert.match(panel, /function ProfileResultCard/);
  assert.match(panel, /PROFIL · \{entry\.profileLabel\}/);
  assert.match(panel, /setTtsBatches\(\(previous\) => \[\.\.\.entries, \.\.\.previous\]\)/);
  assert.match(panel, /function isStaleEntry/);
  assert.match(panel, /inputVersion !== ttsInputVersion/);
  assert.match(panel, /ccs-profile-card-stale/);
  assert.match(panel, /générée avec un texte ou une voix antérieurs/);
  assert.doesNotMatch(panel, /setTtsResult\(null\)/);
  assert.match(panel, /ccs-tts-profile-grid/);
  assert.match(panel, /Tout écouter en même temps/);
  assert.match(panel, /Arrêt groupé/);
  assert.match(panel, /function startGroupPlayback/);
  assert.match(panel, /function stopGroupPlayback/);
  assert.match(panel, /function handleGroupElementEnded/);
  assert.match(panel, /groupAudioRefs/);
  // La lecture groupée doit résister aux événements « play » qu’elle déclenche elle-même.
  assert.match(panel, /groupPlaybackActiveRef/);
  assert.match(panel, /function handleCardPlayAudio/);
  assert.match(panel, /if \(groupPlaybackActiveRef\.current\) return;/);
  // Le bouton groupé ne s’active que si le lot affiché est prêt (pas seulement l’historique).
  assert.match(panel, /disabled=\{!latestBatchReadyCount \|\| ttsBusy\}/);
  // Les refs audio détachées sont retirées de la carte au lieu d’y rester comme null.
  assert.match(panel, /groupAudioRefs\.current\.delete\(ttsEntryKey\(entry\)\)/);
  assert.match(panel, /Les versions générées restent disponibles/);
  assert.match(panel, /latestBatchReadyCount/);
  assert.match(panel, /entry\.batchId === latestBatchId && entry\.status === "ready"/);
});

test("chaque version reste exportable avec son profil dans le nom de fichier", async () => {
  const panel = await readFile(new URL("../app/components/voice-polish-panel.tsx", import.meta.url), "utf8");

  assert.match(panel, /function profiledDownloadName/);
  assert.match(panel, /-\$\{entry\.profileValue\}\$1/);
  assert.match(panel, /function profiledSubtitleName/);
  assert.match(panel, /async function downloadBatchAudio/);
  assert.match(panel, /async function downloadBatchSubtitles/);
  assert.match(panel, /Télécharger « \$\{entry\.profileLabel\} »/);
});

test("la génération parallèle reste isolée par lot et ne casse pas l'étape de nettoyage", async () => {
  const [panel, server] = await Promise.all([
    readFile(new URL("../app/components/voice-polish-panel.tsx", import.meta.url), "utf8"),
    readFile(new URL("../tools/speech-removal-server.mjs", import.meta.url), "utf8"),
  ]);

  assert.match(panel, /async function prepareEntryForPolish/);
  assert.match(panel, /Version « \$\{entry\.profileLabel\} » chargée/);
  assert.match(panel, /setFlow\("polish"\)/);
  assert.match(panel, /Aucune version n’a été générée/);
  assert.match(panel, /Versions en échec : /);
  assert.match(panel, /ttsEntryKey\(entry\)/);
  assert.match(panel, /polishedSource\?\.jobId/);
  assert.match(panel, /setPolishedSource\(\{ entryKey: ttsEntryKey\(entry\), jobId: entry\.result\.jobId/);
  assert.match(server, /syncSkipped = \{ reason: /);
  assert.match(server, /audio d’une autre narration/);
  assert.match(server, /source introuvable/);
  assert.match(server, /cadence modifiée/);
  assert.match(server, /narration d’origine inconnue/);
  assert.match(server, /\.\.\.\(sync \? \{ subtitleUrl[\s\S]{0,200}: \{ syncSkipped \}\)/);
  // Rétention disque : les narrations générées sont purgées après un TTL.
  assert.match(server, /TTS_JOB_TTL_MS/);
  assert.match(server, /async function cleanupTtsJobs/);
  assert.match(server, /setInterval\(\(\) => \{ void cleanupTtsJobs\(\)/);
});

test("les styles limitent la grille de profils aux quatre colonnes attendues", async () => {
  const styles = await readFile(new URL("../app/globals.css", import.meta.url), "utf8");

  assert.match(styles, /\.ccs-tts-profile-grid \{ display: grid; grid-template-columns: repeat\(4, minmax\(0, 1fr\)\)/);
  assert.match(styles, /\.ccs-profile-card \{/);
  assert.match(styles, /\.ccs-tts-batch-bar \{/);
  assert.match(styles, /@media \(max-width: 1300px\) \{ \.ccs-tts-profile-grid \{ grid-template-columns: repeat\(2, minmax\(0, 1fr\)\); \} \}/);
  assert.match(styles, /\.ccs-profile-card-stale \{/);
});
