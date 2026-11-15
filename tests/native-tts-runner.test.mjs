import test from "node:test";
import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { mkdir, mkdtemp, rm } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { createTtsBatchReceipt, createVoiceTtsReport, createVoiceTtsResult, generateTtsBatch, isCompatibleEdgeTtsVersion, normalizeTtsBatchRequest, normalizeTtsPayload, normalizeTtsRequest } from "../tools/native-tts-runner.mjs";
import { getAgentScript, resolveAgentCommand, validateAgentScriptInputs } from "../tools/agent-script-registry.mjs";
import { startAgentScript } from "../tools/agent-script-runner.mjs";

const validRequest = (overrides = {}) => ({
  schema_version: 1,
  request_id: "9f4f5048-57b1-4de5-9ce4-8a060f08af54",
  project_id: "desktop-project-1",
  purpose: "narration",
  approved_audition_request_id: "bf940d47-19c0-438c-979f-2b76a906d1e3",
  text: "Bonjour et bienvenue dans cette démonstration.",
  language: "fr",
  voice: "female",
  profile: "natural",
  settings: { rate: 2, pitch: 0, volume: 0, bass: 0, presence: 0, brilliance: 0 },
  ...overrides,
});

const batchProfiles = [
  ["natural", { rate: 0, pitch: 0, volume: 0, bass: 0, presence: 0, brilliance: 0 }],
  ["warm", { rate: 0, pitch: -4, volume: 0, bass: 3, presence: -1, brilliance: -2 }],
  ["clear", { rate: 2, pitch: 2, volume: 0, bass: -1, presence: 3, brilliance: 2 }],
  ["dynamic", { rate: 8, pitch: 3, volume: 2, bass: 0, presence: 2, brilliance: 1 }],
];

const validBatch = (overrides = {}) => ({
  schema_version: 2,
  batch_id: "a0f6dff8-8a5a-4d52-a42e-779852303423",
  project_id: "desktop-project-1",
  purpose: "audition",
  text: "Bonjour et bienvenue dans cette démonstration.",
  language: "fr",
  voice: "female",
  profiles: batchProfiles.map(([profile, settings], index) => ({
    profile,
    request_id: [
      "bf940d47-19c0-438c-979f-2b76a906d1e3",
      "1f8b2739-7e36-44c6-b7e6-8d8e13e8c221",
      "61f71d20-c331-4b6c-a487-c177614cbd13",
      "488f05bc-d1a8-48ae-9ac0-b3399f18ed2e",
    ][index],
    settings,
  })),
  ...overrides,
});

test("Edge TTS preflight requires the version that supports the current Microsoft handshake", () => {
  assert.equal(isCompatibleEdgeTtsVersion("edge-tts 7.3.0"), true);
  assert.equal(isCompatibleEdgeTtsVersion("edge-tts 7.3.1"), true);
  assert.equal(isCompatibleEdgeTtsVersion("edge-tts 7.2.8"), false);
  assert.equal(isCompatibleEdgeTtsVersion("edge-tts unavailable"), false);
});

test("native Edge TTS requests resolve a declared voice and preserve bounded settings", () => {
  const request = normalizeTtsRequest(validRequest(), "desktop-project-1");
  assert.equal(request.selectedVoice.id, "fr-FR-VivienneMultilingualNeural");
  assert.equal(request.selectedVoice.language, "fr");
  assert.deepEqual(request.settings, validRequest().settings);
  assert.match(request.text, /Bonjour/);
});

test("native Edge TTS language auto uses the shared language detector", () => {
  const request = normalizeTtsRequest(validRequest({ language: "auto", text: "Hello and welcome to this home today." }));
  assert.equal(request.selectedVoice.language, "en");
  assert.equal(request.selectedVoice.languageSource, "auto");
});

test("auditions accept free text and stay short", () => {
  const freeText = "Utilisez les technologies révolutionnaires de Google pour générer une parole à l'intonation quasi humaine. Basée sur l'expertise de DeepMind en synthèse vocale, l'API offre des voix d'une qualité proche de celle de l'humain.";
  const request = normalizeTtsRequest(validRequest({ purpose: "audition", approved_audition_request_id: undefined, text: freeText }));
  assert.equal(request.purpose, "audition");
  assert.equal(request.text, freeText);
  assert.throws(() => normalizeTtsRequest(validRequest({ purpose: "audition", approved_audition_request_id: undefined, text: `En 42 ${"x".repeat(1_500)}` })), /1.{0,1}500 caractères/);
});

test("native batch auditions resolve four ordered profiles against the same text, voice, and language", () => {
  const batch = normalizeTtsBatchRequest(validBatch(), "desktop-project-1");
  assert.deepEqual(batch.requests.map((request) => request.profile), ["natural", "warm", "clear", "dynamic"]);
  assert.ok(batch.requests.every((request) => request.text === batch.requests[0].text));
  assert.ok(batch.requests.every((request) => request.voice === batch.requests[0].voice));
  assert.ok(batch.requests.every((request) => request.selectedVoice.id === "fr-FR-VivienneMultilingualNeural"));
  assert.equal(batch.requests[0].settings.rate, 0);
  assert.equal(normalizeTtsPayload(validBatch()).schema_version, 2);
});

test("native batch auditions reject wrong purpose, incomplete, reordered, or duplicate requests", () => {
  assert.throws(() => normalizeTtsBatchRequest(validBatch({ purpose: "narration" })), /réservée aux auditions/);
  assert.throws(() => normalizeTtsBatchRequest(validBatch({ profiles: batchProfiles.slice(0, 3) })), /exactement les quatre/);
  const reordered = validBatch();
  [reordered.profiles[0], reordered.profiles[1]] = [reordered.profiles[1], reordered.profiles[0]];
  assert.throws(() => normalizeTtsBatchRequest(reordered), /ordre/);
  const duplicate = validBatch();
  duplicate.profiles[1].request_id = duplicate.profiles[0].request_id;
  assert.throws(() => normalizeTtsBatchRequest(duplicate), /identifiant unique/);
  assert.throws(() => normalizeTtsBatchRequest(validBatch(), "another-project"), /project_id/);
});

test("batch receipts require all four verified individual audition results in profile order", () => {
  const batch = normalizeTtsBatchRequest(validBatch());
  const results = batch.requests.map((request) => ({
    format: "track-content-voice-tts-result-v1",
    projectId: batch.project_id,
    requestId: request.request_id,
    profile: request.profile,
    purpose: "audition",
    artifacts: [{ kind: "audio", profile: request.profile }],
  }));
  const receipt = createTtsBatchReceipt({
    batch,
    requestHash: "a".repeat(64),
    results,
    startedAt: "2026-11-11T10:00:00.000Z",
    completedAt: "2026-11-11T10:00:04.000Z",
  });
  assert.equal(receipt.format, "track-content-voice-tts-batch-result-v1");
  assert.deepEqual(receipt.results.map((result) => result.profile), ["natural", "warm", "clear", "dynamic"]);
  assert.equal(receipt.artifacts.length, 4);
  assert.throws(() => createTtsBatchReceipt({ batch, requestHash: "a".repeat(64), results: results.slice(0, 3), startedAt: "start", completedAt: "end" }), /quatre auditions/);
});

test("batch generation removes earlier output folders if a later profile fails", async () => {
  const batch = normalizeTtsBatchRequest(validBatch());
  const tempRoot = await mkdtemp(path.join(os.tmpdir(), "track-content-tts-batch-test-"));
  const preflight = {
    format: "track-content-voice-tts-batch-preflight-v1",
    ready: true,
    batchId: batch.batch_id,
    requestSha256: "b".repeat(64),
    profiles: batch.requests.map((request, index) => ({
      profile: request.profile,
      requestId: request.request_id,
      preflight: {
        format: "track-content-voice-tts-preflight-v1",
        ready: true,
        projectId: batch.project_id,
        requestId: request.request_id,
        requestSha256: "b".repeat(64),
        profile: request.profile,
        purpose: "audition",
        outputDir: path.join(tempRoot, `output-${index}`),
      },
    })),
  };
  let calls = 0;
  await assert.rejects(generateTtsBatch(batch, preflight, tempRoot, "b".repeat(64), async (_request, profilePreflight) => {
    calls += 1;
    if (calls === 3) throw new Error("synthetic provider failure");
    await mkdir(profilePreflight.outputDir);
    return { outputDir: profilePreflight.outputDir };
  }), /sorties déjà créées ont été retirées/);
  assert.equal(calls, 3);
  assert.equal(existsSync(preflight.profiles[0].preflight.outputDir), false);
  assert.equal(existsSync(preflight.profiles[1].preflight.outputDir), false);
  await rm(tempRoot, { recursive: true, force: true });
});

test("full narration requests must carry a Desktop audition reference", () => {
  assert.throws(() => normalizeTtsRequest(validRequest({ approved_audition_request_id: undefined })), /référencer une audition validée/);
  assert.throws(() => normalizeTtsRequest(validRequest({ approved_audition_request_id: "bad-id" })), /référencer une audition validée/);
});

test("direct candidate narration is explicit and can skip the audition approval gate", () => {
  const candidate = normalizeTtsRequest(validRequest({
    approved_audition_request_id: undefined,
    candidate_mode: true,
  }));
  assert.equal(candidate.candidate_mode, true);
  assert.equal(candidate.approved_audition_request_id, null);
  assert.throws(() => normalizeTtsRequest(validRequest({
    purpose: "audition",
    approved_audition_request_id: undefined,
    candidate_mode: true,
  })), /réservé aux narrations candidates/);
  assert.throws(() => normalizeTtsRequest(validRequest({ candidate_mode: "true" })), /booléen/);
});

test("native Edge TTS requests reject unknown fields, forbidden voices, and project mismatch", () => {
  assert.throws(() => normalizeTtsRequest(validRequest({ unexpected: true })), /champ inconnu/);
  assert.throws(() => normalizeTtsRequest(validRequest({ voice: "henri" })), /Voix invalide/);
  assert.throws(() => normalizeTtsRequest(validRequest({ voice: "denise", language: "en" })), /uniquement pour le français/);
  assert.throws(() => normalizeTtsRequest(validRequest(), "another-project"), /project_id/);
});

test("native Edge TTS requests enforce text and prosody bounds before launching a runner", () => {
  assert.throws(() => normalizeTtsRequest(validRequest({ text: "  " })), /texte doit contenir/);
  assert.throws(() => normalizeTtsRequest(validRequest({ text: "a".repeat(20_001) })), /20.{0,1}000 caractères/);
  assert.throws(() => normalizeTtsRequest(validRequest({ settings: { rate: 31 } })), /rate invalide/);
});

test("Edge TTS report preserves validated word cues beside the audio fingerprint", () => {
  const request = normalizeTtsRequest(validRequest({ text: "Bonjour" }), "desktop-project-1");
  const cues = [{ index: 0, text: "Bonjour", startUs: 120_000, durationUs: 430_000 }];
  const report = createVoiceTtsReport({
    request,
    requestHash: "a".repeat(64),
    audioBytes: Buffer.from("verified-mp3"),
    cues,
    durationSeconds: 1,
    startedAt: "2026-10-01T10:00:00.000Z",
    completedAt: "2026-10-01T10:00:01.000Z",
  });
  assert.deepEqual(report.wordCues, cues);
  assert.equal(report.projectId, "desktop-project-1");
  assert.equal(report.audioAudit.sha256.length, 64);
  assert.equal(report.wordTimingAudit.cueCount, 1);
  const result = createVoiceTtsResult({
    request,
    requestHash: "a".repeat(64),
    outputDir: "C:\\Desktop\\artifacts\\voice\\test",
    durationSeconds: 1,
    report,
    artifacts: [],
  });
  assert.deepEqual(result.wordTimingAudit, report.wordTimingAudit);
  assert.deepEqual(result.textAudit, report.textAudit);
  assert.throws(() => createVoiceTtsReport({
    request, requestHash: "a".repeat(64), audioBytes: Buffer.from("verified-mp3"), cues: [],
    durationSeconds: 1, startedAt: "start", completedAt: "end",
  }), /repères mot par mot/);
});

test("Edge TTS preflight and generation are closed scripts with the shared speech lease", () => {
  const preflight = getAgentScript("audio.tts-preflight");
  const generation = getAgentScript("audio.tts-generate");
  assert.ok(preflight);
  assert.ok(generation);
  for (const script of [preflight, generation]) {
    assert.deepEqual(script.resources.locks, ["voice-tts"]);
    assert.equal(script.resources.profile, "speech-inference");
    const inputs = validateAgentScriptInputs(script, { requestPath: "C:\\LocalAppData\\TrackContent\\Desktop\\agent-inputs\\request.json", requestSha256: "a".repeat(64) });
    const command = resolveAgentCommand(script, inputs);
    assert.equal(command.executable, process.execPath);
    assert.ok(command.args.includes("tools/native-tts-runner.mjs"));
    assert.ok(command.args.includes("--sha256"));
  }
  assert.equal(preflight.risk, "read");
  assert.equal(generation.risk, "render");
  assert.equal(generation.desktopApprovalOnly, true);
  assert.match(preflight.description, /comparaison de quatre auditions v2/);
  assert.match(generation.description, /quatre auditions Edge TTS v2/);
  assert.ok(generation.estimatedDurationSeconds >= 1_200);
});

test("CLI callers cannot launch Edge TTS generation without Desktop approval", async () => {
  await assert.rejects(startAgentScript({
    owner: "terminal",
    projectId: "desktop-project-1",
    scriptId: "audio.tts-generate",
    inputs: { requestPath: "C:\\LocalAppData\\TrackContent\\Desktop\\agent-inputs\\voice.json", requestSha256: "a".repeat(64) },
  }), /confirmation récente liée au script, au projet et aux paramètres/);
});
