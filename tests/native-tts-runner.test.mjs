import test from "node:test";
import assert from "node:assert/strict";
import { createVoiceTtsReport, normalizeTtsRequest } from "../tools/native-tts-runner.mjs";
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

test("auditions stay short and include separate opening and numeric passage", () => {
  const request = normalizeTtsRequest(validRequest({ purpose: "audition", approved_audition_request_id: undefined, text: "Bienvenue dans cette démonstration.\n\nEn 2026, voici le passage chiffré." }));
  assert.equal(request.purpose, "audition");
  assert.throws(() => normalizeTtsRequest(validRequest({ purpose: "audition", approved_audition_request_id: undefined, text: "Bienvenue dans cette démonstration." })), /ouverture.*second paragraphe/);
  assert.throws(() => normalizeTtsRequest(validRequest({ purpose: "audition", approved_audition_request_id: undefined, text: `Ouverture\n\nEn 42 ${"x".repeat(1_500)}` })), /1.{0,1}500 caractères/);
});

test("full narration requests must carry a Desktop audition reference", () => {
  assert.throws(() => normalizeTtsRequest(validRequest({ approved_audition_request_id: undefined })), /référencer une audition validée/);
  assert.throws(() => normalizeTtsRequest(validRequest({ approved_audition_request_id: "bad-id" })), /référencer une audition validée/);
});

test("native Edge TTS requests reject unknown fields, unsupported Henri language, and project mismatch", () => {
  assert.throws(() => normalizeTtsRequest(validRequest({ unexpected: true })), /champ inconnu/);
  assert.throws(() => normalizeTtsRequest(validRequest({ voice: "henri", language: "en" })), /Henri.*français/);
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
});

test("CLI callers cannot launch Edge TTS generation without Desktop approval", async () => {
  await assert.rejects(startAgentScript({
    owner: "terminal",
    projectId: "desktop-project-1",
    scriptId: "audio.tts-generate",
    inputs: { requestPath: "C:\\LocalAppData\\TrackContent\\Desktop\\agent-inputs\\voice.json", requestSha256: "a".repeat(64) },
  }), /confirmation récente dans Track Content Desktop/);
});
