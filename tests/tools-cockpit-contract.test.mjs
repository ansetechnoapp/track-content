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

test("every tool requires the active Studio project and its linked CapCut draft", async () => {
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
  assert.match(shell, /lockToLinkedDraft/);
  assert.match(shell, /lockedDraftId=\{currentLinkedDraftId\}/);
  assert.doesNotMatch(shell, /linkedDraftId=\{route\.capcutDraftId \|\| currentLinkedDraftId\}/);
});

test("tool results are scoped to the signed-in owner and dossier", async () => {
  const [service, route, detailRoute, store] = await Promise.all([
    source("tools/tool-artifact-service.mjs"),
    source("app/api/tools/artifacts/route.ts"),
    source("app/api/tools/artifacts/[artifactId]/route.ts"),
    source("app/store/store.ts"),
  ]);
  assert.match(service, /x-track-internal/);
  assert.match(service, /x-track-owner/);
  assert.match(service, /ownerFolder\(owner\)/);
  assert.match(service, /scopeFolder\(owner, projectId\)/);
  assert.match(service, /writeFile\(temporary/);
  assert.match(route, /requireRequestUser/);
  assert.match(detailRoute, /requireRequestUser/);
  assert.match(store, /track-content:tools-state:v1/);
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
  assert.match(service, /Le titre de la copie doit être explicite/);
});
