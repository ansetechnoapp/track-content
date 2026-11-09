import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createTtsBatchReceipt, createVoiceTtsReport, createVoiceTtsResult, generateTtsBatch, normalizeTtsBatchRequest, normalizeTtsPayload, normalizeTtsRequest } from "../tools/native-tts-runner.mjs";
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
  { request_id: "8bdc2781-7964-41f0-927c-94a9c78f8bc2", profile: "natural", settings: { rate: 2, pitch: 0, volume: 0, bass: 0, presence: 0, brilliance: 0 } },
  { request_id: "bf940d47-19c0-438c-979f-2b76a906d1e3", profile: "warm", settings: { rate: 0, pitch: -4, volume: 0, bass: 3, presence: -1, brilliance: -2 } },
  { request_id: "70847b48-bdb0-42d3-87f5-e2ef4e78e693", profile: "clear", settings: { rate: 2, pitch: 2, volume: 0, bass: -1, presence: 3, brilliance: 2 } },
  { request_id: "6b71f6a1-7c89-4b16-bf7a-e9a9e9ea11f2", profile: "dynamic", settings: { rate: 8, pitch: 3, volume: 2, bass: 0, presence: 2, brilliance: 1 } },
];
const validBatch = (overrides = {}) => ({
  schema_version: 2,
  batch_id: "90e6f5a0-3393-4bea-875d-080f9c18be3c",
  project_id: "desktop-project-1",
  purpose: "audition",
  text: "Bienvenue dans cette démonstration.\n\nEn 2026, voici le passage chiffré.",
  language: "fr",
  voice: "female",
  profiles: batchProfiles.map((profile) => ({ ...profile, settings: { ...profile.settings } })),
  ...overrides,
});
const batchPreflight = (batch, requestSha256 = "d".repeat(64)) => ({
  format: "track-content-voice-tts-batch-preflight-v1",
  schemaVersion: 1,
  ready: true,
  projectId: batch.project_id,
  batchId: batch.batch_id,
  requestSha256,
  profiles: batch.requests.map((request) => ({
    profile: request.profile,
    requestId: request.request_id,
    preflight: {
      format: "track-content-voice-tts-preflight-v1",
      schemaVersion: 1,
      ready: true,
      projectId: batch.project_id,
      requestId: request.request_id,
      requestSha256,
      profile: request.profile,
      purpose: "audition",
    },
  })),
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

test("native Edge TTS batch normalizes four independent auditions in canonical profile order", () => {
  const batch = normalizeTtsBatchRequest(validBatch(), "desktop-project-1");
  assert.equal(batch.schema_version, 2);
  assert.equal(batch.requests.length, 4);
  assert.deepEqual(batch.requests.map(({ profile }) => profile), ["natural", "warm", "clear", "dynamic"]);
  assert.equal(new Set(batch.requests.map(({ request_id }) => request_id)).size, 4);
  assert.ok(batch.requests.every((request) => request.purpose === "audition" && request.selectedVoice.id === "fr-FR-VivienneMultilingualNeural"));
  assert.equal(batch.requests[1].settings.bass, 3);
});

test("native Edge TTS payload dispatch preserves v1 and routes v2 to the batch contract", () => {
  assert.equal(normalizeTtsPayload(validRequest(), "desktop-project-1").schema_version, 1);
  assert.equal(normalizeTtsPayload(validBatch(), "desktop-project-1").schema_version, 2);
  assert.throws(() => normalizeTtsPayload({ ...validBatch(), schema_version: 3 }), /schema_version doit être égal à 1 ou 2/);
});

test("native Edge TTS schemas preserve v1 requests and constrain v2 to one closed four-profile audition", async () => {
  const v1 = JSON.parse(await readFile(new URL("../native/track-content-desktop/schemas/voice-tts-request.v1.schema.json", import.meta.url), "utf8"));
  const v2 = JSON.parse(await readFile(new URL("../native/track-content-desktop/schemas/voice-tts-batch-request.v2.schema.json", import.meta.url), "utf8"));
  assert.equal(v1.properties.schema_version.const, 1);
  assert.equal(v2.properties.schema_version.const, 2);
  assert.equal(v2.additionalProperties, false);
  assert.equal(v2.properties.purpose.const, "audition");
  assert.equal(v2.properties.text.maxLength, 1_500);
  assert.equal(v2.properties.profiles.minItems, 4);
  assert.equal(v2.properties.profiles.maxItems, 4);
  assert.equal(v2.properties.profiles.items.additionalProperties, false);
  assert.deepEqual(v2.properties.profiles.allOf.map((condition) => condition.contains.properties.profile.const), ["natural", "warm", "clear", "dynamic"]);
});

test("native Edge TTS batch rejects noncanonical, duplicate, incomplete, unbound, or open requests", () => {
  const duplicateId = validBatch();
  duplicateId.profiles[1].request_id = duplicateId.profiles[0].request_id;
  assert.throws(() => normalizeTtsBatchRequest(duplicateId), /request_id UUID v4 unique/);

  const missingProfile = validBatch();
  missingProfile.profiles.pop();
  assert.throws(() => normalizeTtsBatchRequest(missingProfile), /exactement les quatre profils/);

  const reordered = validBatch();
  [reordered.profiles[0], reordered.profiles[1]] = [reordered.profiles[1], reordered.profiles[0]];
  assert.throws(() => normalizeTtsBatchRequest(reordered), /ordre fixe/);

  assert.throws(() => normalizeTtsBatchRequest(validBatch(), "another-project"), /project_id/);
  assert.throws(() => normalizeTtsBatchRequest(validBatch({ extra: true })), /champ inconnu/);
  assert.throws(() => normalizeTtsBatchRequest(validBatch({ purpose: "narration" })), /réservée aux auditions courtes/);

  const extraProfileField = validBatch();
  extraProfileField.profiles[0].unexpected = true;
  assert.throws(() => normalizeTtsBatchRequest(extraProfileField), /champ inconnu/);

  const missingSetting = validBatch();
  delete missingSetting.profiles[0].settings.pitch;
  assert.throws(() => normalizeTtsBatchRequest(missingSetting), /six réglages/);
});

test("native Edge TTS batch enforces the short-audition text contract", () => {
  const noNumber = validBatch({ text: "Bienvenue dans cette démonstration.\n\nVoici un passage sans chiffres." });
  assert.throws(() => normalizeTtsBatchRequest(noNumber), /second paragraphe avec un nombre/);
  assert.throws(() => normalizeTtsBatchRequest(validBatch({ text: `Ouverture\n\nEn 2026, ${"mot ".repeat(400)}` })), /1.{0,1}500 caractères/);
});

test("native Edge TTS batch receipts retain completed work without transcript or raw failure text", () => {
  const batch = normalizeTtsBatchRequest(validBatch());
  const requestHash = "c".repeat(64);
  const results = batch.requests.map((request) => ({
    profile: request.profile,
    requestId: request.request_id,
    durationSeconds: 2,
    artifacts: [{ name: `${request.profile}.mp3`, kind: "audio" }],
  }));
  const complete = createTtsBatchReceipt({
    batch, requestHash, results, failures: [],
    startedAt: "2026-10-03T10:00:00.000Z", completedAt: "2026-10-03T10:00:08.000Z",
  });
  assert.equal(complete.status, "completed");
  assert.deepEqual(complete.profiles.map(({ status }) => status), ["completed", "completed", "completed", "completed"]);
  assert.equal(complete.artifacts.length, 4);
  assert.equal(JSON.stringify(complete).includes(batch.text), false);

  const partial = createTtsBatchReceipt({
    batch,
    requestHash,
    results: results.slice(0, 1),
    failures: [{ profile: "warm", requestId: batch.requests[1].request_id, error: `Remote error echoed: ${batch.text}` }],
    startedAt: "2026-10-03T10:00:00.000Z", completedAt: "2026-10-03T10:00:02.000Z",
  });
  assert.equal(partial.status, "partial");
  assert.equal(partial.completedProfileCount, 1);
  assert.equal(partial.failedProfileCount, 1);
  assert.equal(partial.notRunProfileCount, 2);
  assert.deepEqual(partial.profiles.map(({ status }) => status), ["completed", "failed", "not_run", "not_run"]);
  assert.match(partial.failures[0].error, /détail brut est omis pour protéger le texte/);
  assert.equal(JSON.stringify(partial).includes(batch.text), false);
  assert.throws(() => createTtsBatchReceipt({
    batch, requestHash, results: [{ ...results[0], requestId: "bad-id" }], failures: [],
    startedAt: "start", completedAt: "end",
  }), /ne correspond pas/);
});

test("native Edge TTS batch executes profiles sequentially and records a complete receipt", async () => {
  const batch = normalizeTtsBatchRequest(validBatch());
  const requestHash = "e".repeat(64);
  const order = [];
  let active = 0;
  let maxActive = 0;
  const receipt = await generateTtsBatch(batch, batchPreflight(batch, requestHash), "unused-by-fake", requestHash, async (request) => {
    active += 1;
    maxActive = Math.max(maxActive, active);
    order.push(request.profile);
    await new Promise((resolve) => setTimeout(resolve, 1));
    active -= 1;
    return { profile: request.profile, requestId: request.request_id, durationSeconds: 1, artifacts: [] };
  });
  assert.deepEqual(order, ["natural", "warm", "clear", "dynamic"]);
  assert.equal(maxActive, 1);
  assert.equal(receipt.status, "completed");
  assert.deepEqual(receipt.profiles.map(({ status }) => status), ["completed", "completed", "completed", "completed"]);
});

test("native Edge TTS batch preserves completed profiles after a later failure", async () => {
  const batch = normalizeTtsBatchRequest(validBatch());
  const requestHash = "f".repeat(64);
  const attempted = [];
  const receipt = await generateTtsBatch(batch, batchPreflight(batch, requestHash), "unused-by-fake", requestHash, async (request) => {
    attempted.push(request.profile);
    if (request.profile === "warm") throw new Error(`Service echoed sensitive text: ${batch.text}`);
    return { profile: request.profile, requestId: request.request_id, durationSeconds: 1, artifacts: [{ name: `${request.profile}.mp3` }] };
  });
  assert.deepEqual(attempted, ["natural", "warm"]);
  assert.equal(receipt.status, "partial");
  assert.equal(receipt.completedProfileCount, 1);
  assert.equal(receipt.failedProfileCount, 1);
  assert.equal(receipt.notRunProfileCount, 2);
  assert.deepEqual(receipt.results.map(({ profile }) => profile), ["natural"]);
  assert.equal(JSON.stringify(receipt).includes(batch.text), false);
});

test("native Edge TTS batch rejects every mismatched profile preflight before synthesis", async () => {
  const batch = normalizeTtsBatchRequest(validBatch());
  const requestHash = "1".repeat(64);
  const preflight = batchPreflight(batch, requestHash);
  [preflight.profiles[0], preflight.profiles[1]] = [preflight.profiles[1], preflight.profiles[0]];
  let synthesisStarted = false;
  await assert.rejects(generateTtsBatch(batch, preflight, "unused-by-fake", requestHash, async () => {
    synthesisStarted = true;
    return { artifacts: [] };
  }), /profil ou un reçu individuel/);
  assert.equal(synthesisStarted, false);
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
  assert.match(preflight.description, /batch v2/);
  assert.match(generation.description, /batch v2/);
  assert.ok(generation.estimatedDurationSeconds >= 240);
});

test("CLI callers cannot launch Edge TTS generation without Desktop approval", async () => {
  await assert.rejects(startAgentScript({
    owner: "terminal",
    projectId: "desktop-project-1",
    scriptId: "audio.tts-generate",
    inputs: { requestPath: "C:\\LocalAppData\\TrackContent\\Desktop\\agent-inputs\\voice.json", requestSha256: "a".repeat(64) },
  }), /confirmation récente liée au script, au projet et aux paramètres/);
});
