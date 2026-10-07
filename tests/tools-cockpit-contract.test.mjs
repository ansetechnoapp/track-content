import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

async function source(path) {
  return readFile(new URL(`../${path}`, import.meta.url), "utf8");
}

test("the tools cockpit exposes explicit independent context and durable surfaces", async () => {
  const [domain, slice, shell, capture, operations, results, health] = await Promise.all([
    source("app/domain/tools-workspace.ts"),
    source("app/store/tools-slice.ts"),
    source("app/components/unified-studio-shell.tsx"),
    source("app/components/video-capture.tsx"),
    source("app/components/tools-operations-panel.tsx"),
    source("app/components/tools-result-center.tsx"),
    source("app/components/tools-health-panel.tsx"),
  ]);
  assert.match(domain, /export type ToolContext/);
  assert.match(domain, /projectId: string/);
  assert.match(domain, /draftId: string/);
  assert.doesNotMatch(domain, /ToolContextMode/);
  assert.match(slice, /toolRunUpserted/);
  assert.match(slice, /mediaAssetUpserted/);
  assert.match(shell, /ToolsHealthPanel/);
  assert.match(shell, /ToolsOperationsPanel/);
  assert.match(shell, /ToolsResultCenter/);
  assert.doesNotMatch(shell, /data-mode=\{toolContext\.mode\}/);
  assert.doesNotMatch(shell, /visitedTools|setVisitedTools/);
  assert.match(capture, /useToolsArtifactsQuery/);
  assert.match(capture, /cachedArtifact/);
  assert.match(capture, /sourceFingerprint/);
  assert.match(operations, /toolRunRemoved/);
  assert.match(results, /Télécharger/);
  assert.match(results, /Copier le prompt/);
  assert.match(health, /pollingInterval: 30_000/);
});

test("the tools home groups every module card exactly once, including audio and media", async () => {
  const shell = await source("app/components/unified-studio-shell.tsx");
  const optionsBlock = shell.match(/const TOOL_OPTIONS:[\s\S]*?\n\];/)?.[0] || "";
  const groupsBlock = shell.match(/const groups:[\s\S]*?\n {4}\];/)?.[0] || "";
  const declared = [...optionsBlock.matchAll(/\{ key: "([^"]+)"/g)].map((match) => match[1]);
  const grouped = [...groupsBlock.matchAll(/keys:\s*\[([^\]]*)\]/g)]
    .flatMap((group) => [...group[1].matchAll(/"([^"]+)"/g)].map((match) => match[1]));

  assert.equal(declared.length, 18);
  assert.equal(new Set(declared).size, declared.length, "tool identifiers are unique");
  assert.equal(grouped.length, declared.length);
  assert.deepEqual([...grouped].sort(), [...declared].sort());
  assert.ok(grouped.includes("audio"));
  assert.ok(grouped.includes("media"));
});

test("voice auditions have a shared approval workspace and CLI-visible decisions", async () => {
  const [review, shell, operations, api, status] = await Promise.all([
    source("app/components/tools-review-center.tsx"),
    source("app/components/unified-studio-shell.tsx"),
    source("app/components/tools-operations-panel.tsx"),
    source("app/store/api.ts"),
    source("tools/voice-review-status.mjs"),
  ]);

  const reviewPosition = shell.indexOf("<ToolsReviewCenter projectId={activeProjectId} />");
  const servicesPosition = shell.indexOf("<ToolsHealthPanel />", reviewPosition);
  const operationsPosition = shell.indexOf("<ToolsOperationsPanel projectId={activeProjectId} />", reviewPosition);
  assert.ok(reviewPosition >= 0 && servicesPosition > reviewPosition && operationsPosition > servicesPosition);
  assert.match(review, /useToolsArtifactsQuery\(\{ projectId \}, \{ pollingInterval: 2500/);
  assert.match(review, /ESPACE DE VALIDATION/);
  assert.match(review, /L’agent attend votre choix/);
  assert.match(review, /Je valide cette voix/);
  assert.match(review, /action: "voice-review-decision"/);
  assert.match(review, /<audio controls/);
  assert.match(api, /createToolsArtifact: builder\.mutation/);
  assert.match(api, /invalidatesTags: \(_result, _error, arg\) => \[\{ type: "ToolsArtifacts", id: "LIST:" \+ arg\.projectId \}\]/);
  assert.match(operations, /useAgentScriptsQuery\([\s\S]*?pollingInterval: 2500/);
  assert.match(operations, /SUIVI PARTAGÉ · OUTILS ET CLI/);
  assert.match(status, /continue_allowed: state === "approved"/);
});

test("CapCut tools require the active Studio project and linked draft while HyperFrames only requires Studio", async () => {
  const [shell, comparison, reuse, control] = await Promise.all([
    source("app/components/unified-studio-shell.tsx"),
    source("app/components/video-comparison-builder.tsx"),
    source("app/components/capcut-reuse-studio.tsx"),
    source("app/components/capcut-control-room.tsx"),
  ]);
  assert.match(shell, /workspace === "tools" \? "" : route\.projectId/);
  assert.match(shell, /activeCapCutLinkRequirementError/);
  assert.match(comparison, /onCreateStudioProject/);
  assert.match(comparison, /onCreateStudioProject\?\.\(title\)/);
  assert.doesNotMatch(comparison, /Mode rapide/);
  assert.doesNotMatch(comparison, /!projectId\? workspace\.projects\.find/);
  assert.match(reuse, /const activeDraftId = lockedDraftId \|\| draftId \|\| linkedDraftId;/);
  assert.match(reuse, /lockedDraftId\?: string/);
  assert.match(reuse, /Projet CapCut lié au Studio actif/);
  assert.doesNotMatch(reuse, /inventory\?\.projects\[0\]\?\.draftId/);
  assert.match(control, /linkedProject\?\.projectPath \|\| ""/);
  assert.doesNotMatch(control, /result\.defaultProject \|\| nextProjects\[0\]/);
  assert.match(control, /cch-linked-project-target/);
  assert.match(control, /Choisir un brouillon CapCut/);
  assert.match(shell, /linkedDraftId=\{currentLinkedDraftId\}/);
  assert.match(shell, /draftId: linkedDraftId/);
  assert.match(shell, /route\.tool === "hyperframes"/);
  assert.match(shell, /liaison CapCut facultative/);
  assert.match(shell, /lockToLinkedDraft/);
  assert.match(shell, /lockedDraftId=\{currentLinkedDraftId\}/);
  assert.doesNotMatch(shell, /linkedDraftId=\{route\.capcutDraftId \|\| currentLinkedDraftId\}/);
});

test("HyperFrames rendering is owner-scoped, asynchronous, and local-only", async () => {
  const [service, createRoute, statusRoute, fileRoute, component] = await Promise.all([
    source("tools/hyperframes-render-service.mjs"),
    source("app/api/hyperframes/render/route.ts"),
    source("app/api/hyperframes/render/[renderId]/route.ts"),
    source("app/api/hyperframes/render/[renderId]/file/route.ts"),
    source("app/components/hyperframes-workspace.tsx"),
  ]);
  assert.match(service, /HYPERFRAMES_VERSION = "0\.8\.41"/);
  assert.match(service, /ownerId/);
  assert.match(service, /activeJobId/);
  assert.match(service, /libopenh264/);
  assert.match(service, /shell: process\.platform === "win32"/);
  // 3de99609 起 route 统一改用 content project 查找，契约同步更新。
  assert.match(createRoute, /getStudioContentProject/);
  assert.match(createRoute, /ownerId: user\.userId/);
  assert.match(statusRoute, /getHyperFramesRender\(decodeURIComponent\(renderId\), user\.userId\)/);
  assert.match(fileRoute, /Readable\.toWeb/);
  assert.match(component, /useCreateHyperFramesRenderMutation/);
  assert.match(component, /pollingInterval: renderId \? 2000 : 0/);
  assert.match(component, /Lancer le rendu local/);
});

test("captures tool imports only from the linked CapCut project", async () => {
  const [component, server, mediaSource] = await Promise.all([
    source("app/components/video-capture.tsx"),
    source("tools/speech-removal-server.mjs"),
    source("tools/capcut-media-source.mjs"),
  ]);
  assert.match(component, /Import externe d\u00e9sactiv\u00e9 dans cet outil/);
  assert.match(component, /Choisir la vid\u00e9o du projet CapCut/);
  assert.match(component, /captures\/media/);
  assert.match(component, /captures\/source/);
  assert.match(component, /S\u00e9lectionner cette vid\u00e9o/);
  assert.match(component, /Voir les segments/);
  assert.match(component, /Nom CapCut : /);
  assert.match(component, /occurrence/);
  assert.match(component, /capcut:\$\{linkedDraftId\}:\$\{selectedMediaId\}/);
  assert.match(component, /source: "capcut-project"/);
  assert.match(component, /Stock CapCut \u00b7 d\u00e9codage automatique/);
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
  const [service, route, detailRoute, store, toolsSlice] = await Promise.all([
    source("tools/tool-artifact-service.mjs"),
    source("app/api/tools/artifacts/route.ts"),
    source("app/api/tools/artifacts/[artifactId]/route.ts"),
    source("app/store/store.ts"),
    source("app/store/tools-slice.ts"),
  ]);
  assert.match(service, /x-track-internal/);
  assert.match(service, /x-track-owner/);
  assert.match(service, /ownerFolder\(owner\)/);
  assert.match(service, /scopeFolder\(owner, projectId\)/);
  assert.match(service, /writeFile\(temporary/);
  assert.match(route, /requireRequestUser/);
  assert.match(detailRoute, /requireRequestUser/);
  assert.match(toolsSlice, /track-content:tools-state:v1/);
  assert.match(store, /TOOLS_STATE_STORAGE_KEY/);
  assert.match(store, /toolsReset/);
});

test("frame animation keeps CapCut identity and applies template controls", async () => {
  const [component, domain, service] = await Promise.all([
    source("app/components/capcut-frame-animation-studio.tsx"),
    source("app/domain/frame-animation.ts"),
    source("tools/capcut-frame-animation-service.mjs"),
  ]);
  assert.match(component, /function changeMode\(nextMode: Mode\)/);
  assert.match(component, /const linkedDraftId = linkedDrafts\[0\]\?\.draftId \|\| studioComparisonDraftId/);
  assert.match(component, /useState\(lockedDraftId \|\| initialCapcutDraftId \|\| linkedDraftId \|\| ""\)/);
  assert.match(component, /const activeDraftId = lockedDraftId \|\| draftId \|\| linkedDraftId/);
  assert.match(component, /lockedDraftId\?: string/);
  assert.match(component, /Cet outil est verrouillé sur le projet CapCut lié au Studio actif/);
  assert.match(component, /Projet CapCut lié au Studio actif/);
  assert.doesNotMatch(component, /outputTitle\.trim\(\)/);
  assert.match(domain, /FRAME_ANIMATION_LAYOUTS/);
  assert.match(domain, /COLOR_PATTERN/);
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
  assert.match(component, /session\?\.status !== "ready"/);
  assert.match(component, /template \}\)\.unwrap\(\)/);
  assert.match(service, /Le nom de sortie doit être explicite/);
});
