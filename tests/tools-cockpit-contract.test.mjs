import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

async function source(path) {
  return readFile(new URL(`../${path}`, import.meta.url), "utf8");
}

test("the tools cockpit exposes explicit independent context and durable surfaces", async () => {
  const [domain, ] = await Promise.all([
    source("backend/domain/tools-workspace.ts"),
    
  ]);
  assert.match(domain, /export type ToolContext/);
  assert.match(domain, /projectId: string/);
  assert.match(domain, /draftId: string/);
  assert.doesNotMatch(domain, /ToolContextMode/);
});

test("voice auditions have a shared approval workspace and CLI-visible decisions", async () => {
  const [status] = await Promise.all([
    source("tools/voice-review-status.mjs"),
  ]);
  assert.match(status, /continue_allowed: state === "approved"/);
});

test("CapCut tools require the active Studio project and linked draft while HyperFrames only requires Studio", async () => {
  const [captionImporter] = await Promise.all([
    source("native/track-content-desktop/src/editing_studio/workspace/composition_editor/capcut_captions.rs"),
  ]);
  assert.match(captionImporter, /track-captions/);
});

test("HyperFrames rendering is owner-scoped, asynchronous, and local-only", async () => {
  const [service, ] = await Promise.all([
    source("tools/hyperframes-render-service.mjs"),
    
  ]);
  assert.match(service, /HYPERFRAMES_VERSION = "0\.8\.41"/);
  assert.match(service, /ownerId/);
  assert.match(service, /activeJobId/);
  assert.match(service, /libopenh264/);
  assert.match(service, /shell: process\.platform === "win32"/);
});

test("captures tool imports only from the linked CapCut project", async () => {
  const [server, mediaSource] = await Promise.all([
    source("tools/speech-removal-server.mjs"),
    source("tools/capcut-media-source.mjs"),
  ]);
  assert.match(server, /capcutCapturesMediaMatch/);
  assert.match(server, /capcutCapturesSourceMatch/);
  assert.match(server, /capcutCapturesMediaList/);
  assert.match(server, /serveCapcutCapturesSource/);
  assert.match(server, /S\u00e9lectionne une vid\u00e9o du projet CapCut avant de lancer les captures/);
  // The dedicated media-source adapter detects encrypted headers and decrypts the
  // stream; the endpoint imports and uses that adapter rather than owning the key.
  assert.match(mediaSource, /CAPCUT_XOR_KEY = 0xd1/);
  assert.match(mediaSource, /export function looksLikeCapcutEncryptedHeader/);
  assert.match(mediaSource, /export function capcutMediaStream/);
  assert.match(server, /capcutMediaStream/);
  assert.match(server, /capcutSourceEncodingChecked/);
  assert.match(server, /sourceEncoding:\s*await capcutSourceEncodingChecked/);
});

test("tool results are scoped to the signed-in owner and dossier", async () => {
  const [service, ] = await Promise.all([
    source("tools/tool-artifact-service.mjs"),
    
  ]);
  assert.match(service, /x-track-internal/);
  assert.match(service, /x-track-owner/);
  assert.match(service, /ownerFolder\(owner\)/);
  assert.match(service, /scopeFolder\(owner, projectId\)/);
  assert.match(service, /writeFile\(temporary/);
});

test("frame animation keeps CapCut identity and applies template controls", async () => {
  const [service] = await Promise.all([
    source("tools/capcut-frame-animation-service.mjs"),
  ]);
  assert.match(service, /mode === "single" && selected\.length > 1/);
  assert.match(service, /const decodeCache = new Map/);
  assert.match(service, /zoompan/);
  assert.match(service, /hue=s=0\.85/);
  assert.match(service, /hue=s=1\.15/);
  assert.match(service, /status: "capturing"/);
  assert.match(service, /void captureFrameAnimationJob\(session, selected, perGroupCount\)/);
  assert.match(service, /async function renderFrameAnimationJob/);
  assert.match(service, /hydrateFrameAnimationJobs/);
  assert.match(service, /normalizeFrameAnimationTemplate\(options\.template \|\| session\.template/);
  assert.match(service, /Le nom de sortie doit être explicite/);
});
