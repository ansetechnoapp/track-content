import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("le parcours voix web ne propose que l’import et la source Audacity", async () => {
  const panel = await readFile(new URL("../app/components/voice-polish-panel.tsx", import.meta.url), "utf8");

  assert.match(panel, /type VoiceFlow = "choose" \| "polish" \| "audacity"/);
  assert.match(panel, /useState<VoiceFlow>\("choose"\)/);
  assert.match(panel, /flow === "choose"/);
  assert.match(panel, /flow === "audacity"/);
  assert.match(panel, /flow === "polish"/);
  assert.match(panel, /2 parcours/);
  assert.match(panel, /Importer ma voix/);
  assert.match(panel, /Utiliser un projet Audacity/);
});

test("les scripts vocaux suivent le port configuré de l’application Desktop", async () => {
  const [manager, auditions, reviewStatus, services, localUrls] = await Promise.all([
    readFile(new URL("../tools/agent-script-manager.mjs", import.meta.url), "utf8"),
    readFile(new URL("../tools/generate-voice-auditions.mjs", import.meta.url), "utf8"),
    readFile(new URL("../tools/voice-review-status.mjs", import.meta.url), "utf8"),
    readFile(new URL("../tools/project-services.mjs", import.meta.url), "utf8"),
    readFile(new URL("../tools/local-service-urls.mjs", import.meta.url), "utf8"),
  ]);

  assert.match(localUrls, /process\.env\.TRACK_APP_PORT \|\| "3100"/);
  for (const source of [manager, auditions, reviewStatus, services]) {
    assert.match(source, /process\.env\.TRACK_APP_PORT \|\| "3100"|localAppUrl/);
    assert.doesNotMatch(source, /http:\/\/127\.0\.0\.1:3100\/api\/desktop\/session/);
  }
});

test("Henri reste interdit mais conserve son mapping Edge TTS brut", async () => {
  const [server, voiceCatalog] = await Promise.all([
    readFile(new URL("../tools/speech-removal-server.mjs", import.meta.url), "utf8"),
    readFile(new URL("../tools/tts-voice-catalog.mjs", import.meta.url), "utf8"),
  ]);

  assert.match(server, /from "\.\/tts-voice-catalog\.mjs"/);
  assert.match(voiceCatalog, /TTS_FORBIDDEN_VOICE_KEYS = new Set\(\["henri"\]\)/);
  assert.match(voiceCatalog, /"fr-FR-HenriNeural"/);
  assert.match(voiceCatalog, /TTS_FORBIDDEN_VOICE_IDS/);

  const { resolveTtsVoice, TTS_ALLOWED_VOICES } = await import("../tools/tts-voice-catalog.mjs");
  assert.equal(TTS_ALLOWED_VOICES.length, 15);
  assert.throws(() => resolveTtsVoice("henri", "fr", "Bonjour"), /Voix invalide/);
  assert.equal(resolveTtsVoice("denise", "fr", "Bonjour").id, "fr-FR-DeniseNeural");
  assert.throws(() => resolveTtsVoice("denise", "en", "Hello"), /uniquement pour le français/u);

  // Vérification des 15 résolutions voix/langue
  const test15 = [
    ["male", "fr", "fr-FR-RemyMultilingualNeural"],
    ["female", "fr", "fr-FR-VivienneMultilingualNeural"],
    ["denise", "fr", "fr-FR-DeniseNeural"],
    ["ariane", "fr", "fr-CH-ArianeNeural"],
    ["charline", "fr", "fr-BE-CharlineNeural"],
    ["male", "en", "en-US-AndrewMultilingualNeural"],
    ["female", "en", "en-US-AvaMultilingualNeural"],
    ["male", "es", "es-ES-AlvaroNeural"],
    ["female", "es", "es-ES-ElviraNeural"],
    ["male", "it", "it-IT-GiuseppeMultilingualNeural"],
    ["female", "it", "it-IT-IsabellaNeural"],
    ["male", "de", "de-DE-FlorianMultilingualNeural"],
    ["female", "de", "de-DE-SeraphinaMultilingualNeural"],
    ["male", "pt", "pt-BR-AntonioNeural"],
    ["female", "pt", "pt-BR-FranciscaNeural"],
  ];
  for (const [voice, lang, expectedId] of test15) {
    assert.equal(resolveTtsVoice(voice, lang, "Texte").id, expectedId);
  }
});

test("le service TTS expose un audit du texte et de l’audio", async () => {
  const server = await readFile(new URL("../tools/speech-removal-server.mjs", import.meta.url), "utf8");

  assert.match(server, /buildTtsTextAudit/);
  assert.match(server, /buildTtsAudioAudit/);
  assert.match(server, /supportsFullTextAudit: true/);
  assert.match(server, /durationSeconds: Number\(media\.duration\.toFixed\(3\)\)/);
  assert.match(server, /textHash: createHash\("sha256"\)/);
  assert.match(server, /textAudit,/);
  assert.match(server, /audioAudit,/);
  assert.match(server, /JSON\.stringify\(\{ cues: wordTiming\.cues, textAudit \}/);
  assert.match(server, /readStoredTtsWordCount/);
});

test("la vérification du moteur de nettoyage vocal ne peut pas rester bloquée indéfiniment", async () => {
  const panel = await readFile(new URL("../app/components/voice-polish-panel.tsx", import.meta.url), "utf8");

  assert.match(panel, /LOCAL_HEALTH_TIMEOUT_MS = 8000/);
  assert.match(panel, /controller\.abort\(\)/);
});

test("la génération expose un timecode exact pour chaque mot et une sortie SRT", async () => {
  const [panel, server, runner, subtitles] = await Promise.all([
    readFile(new URL("../app/components/voice-polish-panel.tsx", import.meta.url), "utf8"),
    readFile(new URL("../tools/speech-removal-server.mjs", import.meta.url), "utf8"),
    readFile(new URL("../tools/edge-tts-word-sync.py", import.meta.url), "utf8"),
    readFile(new URL("../tools/word-subtitles.mjs", import.meta.url), "utf8"),
  ]);
  assert.match(runner, /boundary="WordBoundary"/);
  assert.match(runner, /startUs/);
  assert.match(server, /supportsWordTiming: true/);
  assert.match(server, /subtitleUrl/);
  assert.match(server, /voicePolishJobMatch.*subtitles/);
  assert.match(panel, /voice-sync\/preflight/);
  assert.match(panel, /Ajouter voix \+ mots dans une copie CapCut/);
  assert.match(subtitles, /buildWordSrt/);
  assert.match(subtitles, /word-boundary-exact/);
});

test("la voix par défaut du projet est Vivienne et vient d’un propriétaire unique", async () => {
  const [server, catalog, auditions, registry] = await Promise.all([
    readFile(new URL("../tools/speech-removal-server.mjs", import.meta.url), "utf8"),
    readFile(new URL("../tools/tts-voice-catalog.mjs", import.meta.url), "utf8"),
    readFile(new URL("../tools/generate-voice-auditions.mjs", import.meta.url), "utf8"),
    (async () => {
      const { readdir } = await import("node:fs/promises");
      const dir = new URL("../tools/registry/", import.meta.url);
      const parts = [
        await readFile(new URL("../tools/agent-script-registry.mjs", import.meta.url), "utf8"),
        ...(await Promise.all((await readdir(dir)).filter((f) => f.endsWith(".mjs") || f.endsWith(".json")).map((f) => readFile(new URL(f, dir), "utf8")))),
      ];
      return parts.join("\n");
    })(),
  ]);

  assert.match(catalog, /export const TTS_DEFAULT_VOICE_KEY = "female";/);
  assert.match(catalog, /String\(value \|\| TTS_DEFAULT_VOICE_KEY\)/);
  assert.match(server, /String\(value \|\| TTS_DEFAULT_VOICE_KEY\)/);
  assert.match(auditions, /args\.get\("--voices"\) \|\| TTS_DEFAULT_VOICE_KEY/);
  assert.match(registry, /--manifest <manifest\.json> \[--voices <all\|male\|female\|denise\|ariane\|charline>\]/);

  const { resolveTtsVoice } = await import("../tools/tts-voice-catalog.mjs");
  assert.equal(resolveTtsVoice("", "fr", "Bonjour tout le monde").id, "fr-FR-VivienneMultilingualNeural");
  assert.equal(resolveTtsVoice(undefined, "auto", "Bonjour tout le monde").id, "fr-FR-VivienneMultilingualNeural");
  assert.equal(resolveTtsVoice("", "en", "Hello everyone").id, "en-US-AvaMultilingualNeural");
});
