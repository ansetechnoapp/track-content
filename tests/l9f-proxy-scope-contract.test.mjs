import assert from "node:assert/strict";
import { mkdtemp, mkdir, rm } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { bindSpeechJobOwner, speechJobBelongsTo } from "../tools/speech-job-ownership.mjs";

const read = (file) => import("node:fs/promises").then(({ readFile }) => readFile(new URL(`../${file}`, import.meta.url), "utf8"));

test("les erreurs des services scripts et artefacts distinguent entrée et panne interne", async () => {
  const [scripts, artifacts] = await Promise.all([
    read("tools/agent-script-runner.mjs"),
    read("tools/tool-artifact-service.mjs"),
  ]);
  assert.match(scripts, /size > 512 \* 1024\) throw httpError\([^;]+, 413\)/);
  assert.match(scripts, /error instanceof SyntaxError\) throw httpError\([^;]+, 400\)/);
  assert.match(scripts, /: 500/);
  assert.match(scripts, /Le gestionnaire local de scripts est indisponible/);
  assert.match(artifacts, /size > MAX_BODY_BYTES\) throw httpError\([^;]+, 413\)/);
  assert.match(artifacts, /error instanceof SyntaxError\) throw httpError\([^;]+, 400\)/);
  assert.match(artifacts, /: 500/);
  assert.match(artifacts, /Le registre local des résultats est indisponible/);
});

test("les jobs TTS et Voice ne sont accessibles qu’à leur propriétaire", async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), "track-speech-owner-"));
  const job = path.join(root, "tts-job");
  const legacy = path.join(root, "legacy-job");
  try {
    await Promise.all([mkdir(job), mkdir(legacy)]);
    await bindSpeechJobOwner(job, "user-a");
    assert.equal(await speechJobBelongsTo(job, "user-a"), true);
    assert.equal(await speechJobBelongsTo(job, "user-b"), false);
    assert.equal(await speechJobBelongsTo(job, ""), false);
    assert.equal(await speechJobBelongsTo(legacy, "user-a"), false);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test("le service Speech vérifie les jobs servis, les sources TTS et la réutilisation voice-sync", async () => {
  const [server, narration, auditions,] = await Promise.all([
    read("tools/speech-removal-server.mjs"),
    read("tools/generate-voice-narration.mjs"),
    read("tools/generate-voice-auditions.mjs"),
  ]);
  assert.match(server, /await requireOwnedSpeechJob\(directory, requireSpeechOwner\(request\)\)/);
  assert.match(server, /speechJobBelongsTo\(sourceDirectory, owner\)/);
  assert.match(server, /await requireOwnedSpeechJob\(voiceDirectory, owner\)/);
  assert.match(server, /bindSpeechJobOwner\(jobDirectory, owner\)/);
  assert.match(narration, /"X-Track-Owner": owner/);
  assert.match(narration, /downloadBytes\(new URL\(generated\.audioUrl, SPEECH_SERVER\), "MP3 Edge TTS", runnerOwner\)/);
  assert.match(narration, /artifactState\.session\?\.owner_key/);
  assert.match(auditions, /"X-Track-Owner": owner/);
  assert.match(auditions, /owner\.trim\(\) !== runnerOwner/);
});
