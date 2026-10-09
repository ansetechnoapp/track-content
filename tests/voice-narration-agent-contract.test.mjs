import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import test from "node:test";
import { approvedVoiceSelection, validateGeneratedResult } from "../tools/generate-voice-narration.mjs";
import { agentScriptNeedsHumanApproval } from "../tools/agent-script-runner.mjs";
import { getAgentScript } from "../tools/agent-script-registry.mjs";

function approvedAuditionFixture({ decisionIds = ["a1", "a2"], decision = "approved" } = {}) {
  const audition = (artifactId, sampleLabel) => ({
    artifactId,
    createdAt: "2026-10-06T18:00:00.000Z",
    metadata: {
      action: "voice-audition",
      reviewGroupId: "audition-batch-1",
      reviewChoiceId: "female",
      voice: "Voix féminine · Vivienne",
      profile: "natural",
      language: "Français (France)",
      sampleLabel,
    },
    review: { status: "pending", groupId: "audition-batch-1", choiceId: "female" },
  });
  return [
    audition("a1", "Accroche"),
    audition("a2", "Premier pas"),
    {
      artifactId: "decision-1",
      createdAt: "2026-10-06T18:01:00.000Z",
      data: { artifactIds: decisionIds },
      metadata: {
        action: "voice-review-decision",
        reviewGroupId: "audition-batch-1",
        reviewChoiceId: "female",
        decision,
      },
    },
  ];
}

test("la narration réutilise seulement une voix approuvée et les mêmes réglages d’audition", () => {
  const approved = approvedVoiceSelection(approvedAuditionFixture(), "audition-batch-1");
  assert.equal(approved.voiceKey, "female");
  assert.equal(approved.voiceLabel, "Voix féminine · Vivienne");
  assert.equal(approved.profile, "natural");
  assert.equal(approved.language, "fr");
  assert.deepEqual(approved.settings, { rate: 2, pitch: 0, volume: 0, bass: 0, presence: 0, brilliance: 0 });
  assert.throws(() => approvedVoiceSelection(approvedAuditionFixture({ decision: "rejected" }), "audition-batch-1"), /n’est pas confirmée/u);
  assert.throws(() => approvedVoiceSelection(approvedAuditionFixture({ decisionIds: ["a1"] }), "audition-batch-1"), /ne correspond plus exactement/u);
});

test("le reçu Edge TTS doit couvrir exactement le texte et les timecodes de la narration", () => {
  const text = "Un premier pas.\nReviens demain.";
  const voice = { id: "fr-FR-VivienneMultilingualNeural", label: "Voix féminine · Vivienne", languageLabel: "Français (France)" };
  const generated = {
    jobId: "tts-8f123456-1234-4234-8234-123456789abc",
    engine: "edge-tts",
    voice: "female",
    voiceLabel: voice.label,
    language: "fr",
    languageLabel: voice.languageLabel,
    wordTimingPolicy: "audition-only-partial-allowed",
    settings: { rate: 2, pitch: 0, volume: 0, bass: 0, presence: 0, brilliance: 0 },
    textAudit: {
      characterCount: [...text].length,
      wordCount: 5,
      paragraphCount: 2,
      textHash: createHash("sha256").update(text).digest("hex"),
    },
    audioAudit: { byteCount: 42, durationSeconds: 2 },
    wordTimingAudit: { cueCount: 5 },
    wordCues: [0, 1, 2, 3, 4].map((index) => ({ startUs: index * 250_000, durationUs: 100_000 })),
    audioUrl: "/api/speech/tts/tts-8f123456-1234-4234-8234-123456789abc/audio",
    subtitleUrl: "/api/speech/tts/tts-8f123456-1234-4234-8234-123456789abc/subtitles",
  };
  assert.doesNotThrow(() => validateGeneratedResult(generated, {
    text,
    voiceKey: "female",
    language: "fr",
    settings: generated.settings,
  }, voice));
  assert.equal(validateGeneratedResult(generated, { text, voiceKey: "female", language: "fr", settings: generated.settings }, voice).wordTimingStatus, "complete");
  const partial = { ...generated, wordCues: generated.wordCues.slice(1), wordTimingAudit: { cueCount: 4 } };
  assert.equal(validateGeneratedResult(partial, {
    text,
    voiceKey: "female",
    language: "fr",
    settings: generated.settings,
  }, voice).wordTimingStatus, "partial");
  assert.throws(() => validateGeneratedResult({ ...partial, wordTimingPolicy: "strict" }, {
    text,
    voiceKey: "female",
    language: "fr",
    settings: generated.settings,
  }, voice), /ne correspond pas/u);
});

test("la narration complète publiée est en attente dans le centre de revue et téléchargeable", async () => {
  const [generator, review, registry, packageJson, runner] = await Promise.all([
    readFile(new URL("../tools/generate-voice-narration.mjs", import.meta.url), "utf8"),
    readFile(new URL("../app/components/tools-review-center.tsx", import.meta.url), "utf8"),
    readFile(new URL("../tools/agent-script-registry.mjs", import.meta.url), "utf8"),
    readFile(new URL("../package.json", import.meta.url), "utf8"),
    readFile(new URL("../tools/agent-script-runner.mjs", import.meta.url), "utf8"),
  ]);
  assert.match(generator, /reviewStatus: "pending"/);
  assert.match(generator, /action: "voice-narration"/);
  assert.match(generator, /continue_allowed|awaiting_user_review/);
  assert.match(generator, /purpose: "voice-audition"/);
  assert.match(generator, /wordTimingStatus/);
  assert.match(review, /Je valide cette narration/);
  assert.match(review, /Télécharger l’audio/);
  assert.match(review, /wordTimingWarning/);
  assert.match(review, /subtitleDownloadUrl/);
  assert.match(registry, /id: "audio\.voice-narration"/);
  assert.match(registry, /id: "audio\.voice-narration-review-status"/);
  assert.match(packageJson, /"voice:narration"/);
  assert.match(packageJson, /"voice:narration-status"/);
  assert.match(runner, /résultat audio restera en attente de votre revue/);
});

test("l’exception d’exécution CLI couvre la narration liée à une approbation de voix et la génération d’auditions", () => {
  assert.equal(agentScriptNeedsHumanApproval("audio.voice-narration"), false);
  assert.equal(agentScriptNeedsHumanApproval("audio.voice-audition"), false);
  assert.equal(agentScriptNeedsHumanApproval("audio.tts-generate"), true);

  const audition = getAgentScript("audio.voice-audition");
  assert.equal(audition.risk, "write");
  assert.equal(audition.registerProjectArtifacts, true);
  assert.equal(audition.reviewApprovalRequired, undefined);
  assert.equal(audition.desktopApprovalOnly, undefined);
  assert.ok(audition.resources.locks.includes("voice-tts"));
});
