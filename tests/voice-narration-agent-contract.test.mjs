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

test("le duo crée un reçu local pour le Studio et les anciens contrats web sont retirés", async () => {
  const [duo, audition, auditionReview, narration, narrationReview, registry, runner] = await Promise.all([
    readFile(new URL("../tools/generate-voice-narration-duo.mjs", import.meta.url), "utf8"),
    readFile(new URL("../tools/generate-voice-auditions.mjs", import.meta.url), "utf8"),
    readFile(new URL("../tools/voice-review-status.mjs", import.meta.url), "utf8"),
    readFile(new URL("../tools/generate-voice-narration.mjs", import.meta.url), "utf8"),
    readFile(new URL("../tools/voice-narration-review-status.mjs", import.meta.url), "utf8"),
    (async () => {
      const { readdir } = await import("node:fs/promises");
      const dir = new URL("../tools/registry/", import.meta.url);
      const parts = [
        await readFile(new URL("../tools/agent-script-registry.mjs", import.meta.url), "utf8"),
        ...(await Promise.all((await readdir(dir)).filter((f) => f.endsWith(".mjs") || f.endsWith(".json")).map((f) => readFile(new URL(f, dir), "utf8")))),
      ];
      return parts.join("\n");
    })(),
    readFile(new URL("../tools/agent-script-runner.mjs", import.meta.url), "utf8"),
  ]);
  assert.match(duo, /production", "audio"/);
  assert.match(duo, /studio-result\.json/);
  assert.match(duo, /format: "track-content-studio-audio-result-v1"/);
  assert.match(duo, /status: "pending"/);
  assert.match(duo, /Studio de montage → Audio → Sources/);
  assert.doesNotMatch(duo, /registerProjectArtifacts|public[\\/]production|\/api\/tools\/artifacts/);
  for (const source of [audition, auditionReview, narration, narrationReview]) {
    assert.match(source, /Contrat retiré/);
    assert.match(source, /Studio de montage/);
  }
  for (const id of [
    "audio.voice-audition",
    "audio.voice-review-status",
    "audio.voice-narration",
    "audio.voice-narration-review-status",
  ]) {
    assert.ok(getAgentScript(id)?.executionDisabledReason, `${id} must redirect to Studio`);
  }
  const duoContract = getAgentScript("audio.voice-narration-duo");
  assert.ok(duoContract);
  assert.equal(duoContract.executionDisabledReason, undefined);
  assert.equal(duoContract.desktopApprovalOnly, true);
  assert.ok(duoContract.resources.locks.includes("voice-tts"));
  assert.match(registry, /"?id"?:\s*"audio\.voice-narration-duo"/);
  assert.match(runner, /"audio\.voice-narration-duo"/);
});

test("les générations vocales sont protégées et les contrats historiques désactivés", () => {
  assert.equal(agentScriptNeedsHumanApproval("audio.voice-narration"), true);
  assert.equal(agentScriptNeedsHumanApproval("audio.voice-audition"), true);
  assert.equal(agentScriptNeedsHumanApproval("audio.voice-narration-duo"), true);
  assert.equal(agentScriptNeedsHumanApproval("audio.tts-generate"), true);

  const audition = getAgentScript("audio.voice-audition");
  assert.equal(audition.risk, "write");
  assert.ok(audition.executionDisabledReason);
  assert.ok(getAgentScript("audio.voice-narration").executionDisabledReason);
  assert.ok(getAgentScript("audio.voice-narration-review-status").executionDisabledReason);
  assert.equal(getAgentScript("audio.voice-narration-duo").desktopApprovalOnly, true);
  assert.ok(audition.resources.locks.includes("voice-tts"));
});
