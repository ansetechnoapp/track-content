import assert from "node:assert/strict";
import { mkdtemp, mkdir, rm } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { ProductionError } from "../backend/domain/production-workflow.ts";
import { bindAgentScriptInputsToProject } from "../app/server/agent-script-request.ts";
import { requireOwnedContentProductionProject } from "../app/server/owned-content-production-project.ts";
import { bindSpeechJobOwner, speechJobBelongsTo } from "../tools/speech-job-ownership.mjs";

const read = (file) => import("node:fs/promises").then(({ readFile }) => readFile(new URL(`../${file}`, import.meta.url), "utf8"));

test("les paramètres de script restent liés au projectId canonique de la route", () => {
  const body = { scriptId: "video.dynamic-text-preflight", inputs: { projectId: "project-a", quality: "preview" } };
  assert.equal(bindAgentScriptInputsToProject(body, "project-a"), body);
  assert.throws(
    () => bindAgentScriptInputsToProject({ ...body, inputs: { ...body.inputs, projectId: "project-b" } }, "project-a"),
    (error) => error instanceof ProductionError && error.status === 409,
  );
  assert.throws(
    () => bindAgentScriptInputsToProject({ ...body, inputs: [] }, "project-a"),
    (error) => error instanceof ProductionError && error.status === 400,
  );
});

test("l’accès projet refuse les absents et projets étrangers, et applique la politique d’archive", async () => {
  const active = { projectId: "project-a", archivedAt: null };
  const archived = { projectId: "project-archived", archivedAt: "2026-10-01T00:00:00.000Z" };
  const lookup = async (owner, projectId) => owner === "owner-a"
    ? projectId === active.projectId ? active : projectId === archived.projectId ? archived : null
    : null;

  assert.equal(await requireOwnedContentProductionProject("owner-a", "project-a", {}, lookup), active);
  await assert.rejects(requireOwnedContentProductionProject("owner-b", "project-a", {}, lookup), (error) => error.status === 404);
  await assert.rejects(requireOwnedContentProductionProject("owner-a", "missing", {}, lookup), (error) => error.status === 404);
  await assert.rejects(requireOwnedContentProductionProject("owner-a", "project-archived", { allowArchived: false }, lookup), (error) => error.status === 409);
  assert.equal(await requireOwnedContentProductionProject("owner-a", "project-archived", { allowArchived: true }, lookup), archived);
});

test("les routes script et artefacts vérifient le propriétaire canonique et bornent les mutations", async () => {
  const [scripts, runs, artifacts, artifact, purge, projectService] = await Promise.all([
    read("app/api/agent-scripts/route.ts"),
    read("app/api/agent-scripts/runs/[runId]/route.ts"),
    read("app/api/tools/artifacts/route.ts"),
    read("app/api/tools/artifacts/[artifactId]/route.ts"),
    read("app/api/tools/artifacts/purge-motion-prompts/route.ts"),
    read("app/server/content-production-project-service.ts"),
  ]);

  assert.match(scripts, /requireOwnedContentProductionProject\(user\.userId, projectId, \{ allowArchived: true \}\)/);
  assert.match(scripts, /requireOwnedContentProductionProject\(user\.userId, projectId, \{ allowArchived: false \}\)/);
  assert.match(scripts, /assertSameOriginProductionRequest\(request\)/);
  assert.match(scripts, /maxBytes: 512 \* 1024/);
  assert.match(scripts, /bindAgentScriptInputsToProject\(body, projectId\)/);
  assert.match(runs, /requireOwnedContentProductionProject\(user\.userId, projectId, \{ allowArchived: true \}\)/);
  assert.match(runs, /assertSameOriginProductionRequest\(request\)/);
  assert.match(projectService, /WHERE owner_user_id=\? AND project_id=\?/);
  assert.match(projectService, /\.bind\(owner, id\)/);

  for (const route of [artifacts, artifact, purge]) {
    assert.match(route, /requireOwnedContentProductionProject\(user\.userId, projectId, \{ allowArchived: true \}\)/);
    assert.match(route, /assertSameOriginProductionRequest\(request\)/);
    assert.match(route, /statusText: response\.statusText/);
  }
  assert.match(artifacts, /readProductionRequestText\(request,\s*\{\s*maxBytes: 48 \* 1024 \* 1024/);
  assert.doesNotMatch(artifacts, /request\.text\(\)/);
});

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
  const [server, narration, auditions, proxy] = await Promise.all([
    read("tools/speech-removal-server.mjs"),
    read("tools/generate-voice-narration.mjs"),
    read("tools/generate-voice-auditions.mjs"),
    read("app/api/speech/[...segments]/route.ts"),
  ]);
  assert.match(server, /await requireOwnedSpeechJob\(directory, requireSpeechOwner\(request\)\)/);
  assert.match(server, /speechJobBelongsTo\(sourceDirectory, owner\)/);
  assert.match(server, /await requireOwnedSpeechJob\(voiceDirectory, owner\)/);
  assert.match(server, /bindSpeechJobOwner\(jobDirectory, owner\)/);
  assert.match(proxy, /X-Track-Owner/);
  assert.match(narration, /"X-Track-Owner": owner/);
  assert.match(narration, /downloadBytes\(new URL\(generated\.audioUrl, SPEECH_SERVER\), "MP3 Edge TTS", runnerOwner\)/);
  assert.match(narration, /artifactState\.session\?\.owner_key/);
  assert.match(auditions, /"X-Track-Owner": owner/);
  assert.match(auditions, /owner\.trim\(\) !== runnerOwner/);
});
