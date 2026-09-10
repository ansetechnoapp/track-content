import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("legacy environment URLs redirect into the unified studio", async () => {
  const paths = [
    ["../app/v2/page.tsx", 'redirectLegacy("production"'],
    ["../app/v3/page.tsx", 'redirectLegacy("idea"'],
    ["../app/v4/page.tsx", 'redirectLegacy("atlas"'],
    ["../app/v2/dola/page.tsx", 'redirectLegacy("operations"'],
    ["../app/v2/dola/matrice/page.tsx", 'view: "matrix"'],
    ["../app/v2/dola/validation/page.tsx", 'view: "validation"'],
    ["../app/v2/motion/page.tsx", 'redirectLegacy("motion"'],
    ["../app/v2/speech/page.tsx", 'tool: "speech"'],
    ["../app/v2/captures/page.tsx", 'tool: "captures"'],
    ["../app/v2/voice/page.tsx", 'tool: "voice"'],
    ["../app/v2/capcut/page.tsx", 'tool: "capcut"'],
  ];
  for (const [path, marker] of paths) {
    const source = await readFile(new URL(path, import.meta.url), "utf8");
    assert.match(source, /redirectLegacy/);
    assert.match(source, new RegExp(marker.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")));
  }
});

test("tools have a dedicated authenticated dashboard and shell", async () => {
  const [page, shell, legacy] = await Promise.all([
    readFile(new URL("../app/tools/page.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/studio/legacy-redirect.ts", import.meta.url), "utf8"),
  ]);
  assert.match(page, /requireChatGPTUser\(toolsReturnPath\(resolvedSearchParams\)\)/);
  assert.match(page, /UnifiedStudioShell workspace="tools"/);
  assert.match(shell, /renderToolsDashboard/);
  assert.match(shell, /ESPACE OUTILS/);
  for (const label of ["Paroles et transcription", "Capture vidéo source", "Nettoyage voix off", "Transitions CapCut", "Assembler Vidéo A + Vidéo B"]) {
    assert.match(shell, new RegExp(label.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")));
  }
  assert.match(shell, /routeReady/);
  assert.match(shell, /aria-busy="true"/);
  assert.match(shell, /mobileMenuToggleRef/);
  assert.match(shell, /toolsHref\(initialRoute, true\)/);
  assert.match(shell, /requestedTool !== "analyse-cto"/);
  assert.match(shell, /aria-label=\{`Ouvrir \$\{item\.label\}`\}/);
  assert.match(shell, /Local · sans projet/);
  assert.match(legacy, /environment === "tools" \? toolsHref\(route\)/);
});

test("the tools auth redirect keeps the requested query string", async () => {
  const page = await readFile(new URL("../app/tools/page.tsx", import.meta.url), "utf8");
  assert.match(page, /searchParams/);
  assert.match(page, /toolsReturnPath/);
  assert.match(page, /requireChatGPTUser\(toolsReturnPath\(resolvedSearchParams\)\)/);
});

test("tools dashboard keeps a readable responsive card layout", async () => {
  const styles = await readFile(new URL("../app/globals.css", import.meta.url), "utf8");
  assert.match(styles, /\.tools-dashboard-grid \{[^}]*grid-template-columns:repeat\(3/);
  assert.match(styles, /@media \(max-width: 1100px\) \{[\s\S]*\.tools-dashboard-grid \{ grid-template-columns: repeat\(2/);
  assert.match(styles, /@media \(max-width: 760px\) \{[\s\S]*\.tools-dashboard-grid \{ grid-template-columns:1fr/);
  assert.match(styles, /\.studio-shell-tools \.studio-nav-item\.active/);
});

test("the production guide page is retired from the studio", async () => {
  const paths = [
    "../app/components/unified-studio-shell.tsx",
    "../app/components/production-sync-status.tsx",
    "../app/studio/legacy-redirect.ts",
    "../app/features/studio/studio-session.ts",
  ];
  for (const path of paths) {
    const source = await readFile(new URL(path, import.meta.url), "utf8");
    assert.doesNotMatch(source, /Guide du parcours|Guide et sauvegardes|tool: "guide"|\/v2\/guide/);
  }
  await assert.rejects(readFile(new URL("../app/v2/guide/page.tsx", import.meta.url)));
  await assert.rejects(readFile(new URL("../app/components/production-guide-content.tsx", import.meta.url)));
});

test("the unified shell owns every environment and keeps the existing tools mounted", async () => {
  const source = await readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8");
  for (const marker of ["IdeaDraftsInbox", "ContentThoughtTreeV3", "ContentProductionStudio", "DolaOperationsDeck", "MotionStudio", "ContentAtlasV4", "CapCutSpeechStudio", "VideoCapture", "VoicePolishPanel", "CapCutControlRoom"]) {
    assert.match(source, new RegExp(marker));
  }
  assert.match(source, /history\[replace \? "replaceState" : "pushState"\]/);
  assert.match(source, /features\/studio\/studio-session/);
  assert.match(source, /visitedTools/);
  assert.match(source, /studio-tool-environments/);
  assert.match(source, /key=\{activeProjectId\}/);
});

test("studio navigation fallback is scoped to the current browser tab", async () => {
  const session = await readFile(new URL("../app/features/studio/studio-session.ts", import.meta.url), "utf8");
  const shell = await readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8");
  assert.match(session, /window\.sessionStorage\.getItem/);
  assert.match(session, /window\.sessionStorage\.setItem/);
  assert.doesNotMatch(session, /window\.localStorage\.(?:getItem|setItem|removeItem)/);
  assert.match(shell, /sessionBootstrapReadyRef/);
  assert.match(shell, /!hydrated \|\| !sessionBootstrapReadyRef\.current/);
});

test("legacy redirects preserve CapCut identity and project-scoped tool isolation", async () => {
  const legacy = await readFile(new URL("../app/studio/legacy-redirect.ts", import.meta.url), "utf8");
  const shell = await readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8");
  assert.match(legacy, /source\.capcutDraftId/);
  assert.match(legacy, /source\.capcutMediaId/);
  for (const scope of ["captures", "voice", "comparison", "motion", "atlas"]) {
    assert.match(shell, new RegExp(`${scope}:\\$\\{activeProjectId`));
  }
  assert.match(shell, /requestedProjectMissing/);
  assert.match(shell, /Aucun autre projet ne sera ouvert automatiquement/);
});

test("the draft inbox is registered before the angle environment", async () => {
  const shell = await readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8");
  const session = await readFile(new URL("../app/features/studio/studio-session.ts", import.meta.url), "utf8");
  const inboxIndex = shell.indexOf('key: "inbox"');
  const ideaIndex = shell.indexOf('key: "idea"');
  assert.ok(inboxIndex >= 0 && inboxIndex < ideaIndex);
  assert.match(session, /draftId/);
  assert.match(shell, /surface="inbox"/);
});

test("the unified shell keeps one compact project context and no duplicate journey header", async () => {
  const shell = await readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8");
  const sync = await readFile(new URL("../app/components/production-sync-status.tsx", import.meta.url), "utf8");
  assert.doesNotMatch(shell, /studio-journey/);
  assert.doesNotMatch(shell, /studio-project-card/);
  assert.doesNotMatch(shell, /Les outils du studio/);
  assert.match(shell, /ProductionSyncStatus compact inline/);
  assert.match(shell, /PROGRESSION DU PROJET/);
  assert.match(shell, /activeProject\?\.stages\.filter/);
  assert.match(shell, /Médias locaux · projet actif/);
  assert.match(shell, /Médias traités localement/);
  assert.match(sync, /inline\?: boolean/);
  assert.match(sync, /Données D1 synchronisées/);
});

test("the sync notification stays quiet while automatic cache repair runs", async () => {
  const sync = await readFile(new URL("../app/components/production-sync-status.tsx", import.meta.url), "utf8");
  const styles = await readFile(new URL("../app/globals.css", import.meta.url), "utf8");

  assert.match(sync, /panelOpen = expanded \|\| conflictCount > 0/);
  assert.match(sync, /open=\{panelOpen\}/);
  assert.doesNotMatch(sync, /open=\{Boolean\(state\.error \|\| state\.cacheError/);
  assert.match(sync, /Copie locale en réparation/);
  assert.match(sync, /D1 déjà synchronisée/);
  assert.match(sync, /Réessayer maintenant/);
  assert.match(sync, /Télécharger une copie de secours/);
  assert.match(sync, /<summary>Détail technique<\/summary>/);
  assert.match(styles, /\.studio-sync-dot\.studio-sync-warning/);
});

test("the project manager fills the viewport and lays projects out responsively", async () => {
  const manager = await readFile(new URL("../app/components/studio-project-manager.tsx", import.meta.url), "utf8");
  const styles = await readFile(new URL("../app/globals.css", import.meta.url), "utf8");
  assert.match(styles, /\.studio-project-manager \{[^}]*width:100%;[^}]*height:100dvh;[^}]*flex-direction:column/);
  assert.match(styles, /\.studio-project-manager-body \{[^}]*flex:1 1 auto;[^}]*overflow-y:auto;[^}]*overscroll-behavior:contain/);
  assert.match(styles, /\.studio-project-manager-list \{[^}]*grid-template-columns:repeat\(6,minmax\(0,1fr\)\)/);
  assert.match(styles, /@media \(max-width: 1600px\) \{ \.studio-project-manager-list \{ grid-template-columns:repeat\(5,minmax\(0,1fr\)\); \} \}/);
  assert.match(styles, /@media \(max-width: 760px\) \{[^\n]*\.studio-project-manager-list \{ grid-template-columns:1fr/);
  assert.match(manager, /documentRoot\.style\.overflow = "hidden"/);
  assert.match(manager, /document\.body\.style\.overflow = "hidden"/);
  assert.match(manager, /documentRoot\.style\.overflow = previousRootOverflow/);
  assert.match(manager, /document\.body\.style\.overflow = previousBodyOverflow/);
  assert.match(manager, /aria-label="Affichage des projets"/);
  assert.match(manager, /aria-pressed=\{viewMode === "grid"\}/);
  assert.match(manager, /aria-pressed=\{viewMode === "list"\}/);
  assert.match(manager, /studio-project-manager-list is-\$\{viewMode\}/);
  assert.match(styles, /\.studio-project-manager-list\.is-list \{ display:flex; flex-direction:column/);
  assert.match(styles, /\.studio-project-manager-list\.is-list \.studio-project-manager-item-main \{ display:grid;[^}]*grid-template-areas:"heading meta" "progress updated"/);
  assert.match(styles, /\.studio-project-manager-list\.is-list \.studio-project-manager-item-actions > button \{ flex:0 0 auto; min-height:34px/);
});

test("mobile studio navigation uses a compact grid without a horizontal scroller", async () => {
  const styles = await readFile(new URL("../app/globals.css", import.meta.url), "utf8");
  assert.match(styles, /\.studio-mobile-nav nav \{ display: grid; grid-template-columns: repeat\(2, minmax\(0, 1fr\)\)/);
  assert.match(styles, /\.studio-mobile-nav-item \{ display: flex; min-width: 0;/);
  assert.doesNotMatch(styles, /\.studio-mobile-nav[^}]*overflow-x\s*:/);
});

test("mobile studio shell exposes a compact accessible menu", async () => {
  const shell = await readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8");
  const styles = await readFile(new URL("../app/globals.css", import.meta.url), "utf8");
  assert.match(shell, /mobileNavigationOpen/);
  assert.match(shell, /id="studio-mobile-nav"/);
  assert.match(shell, /aria-expanded=\{mobileNavigationOpen\}/);
  assert.match(shell, /setMobileNavigationOpen\(false\)/);
  assert.match(styles, /\.studio-mobilebar/);
  assert.match(styles, /\.studio-mobile-nav/);
  assert.match(styles, /\.studio-sidebar \{ display: none; \}/);
  assert.doesNotMatch(styles, /\.studio-mobile-nav[^}]*overflow-x\s*:/);
});

test("comparison workflow keeps six single-panel mobile accordions", async () => {
  const component = await readFile(new URL("../app/components/video-comparison-builder.tsx", import.meta.url), "utf8");
  const styles = await readFile(new URL("../app/globals.css", import.meta.url), "utf8");
  assert.match(component, /comparison-workflow-accordion/);
  assert.equal([...component.matchAll(/comparison-step-panel-[1-6]/g)].length >= 6, true);
  assert.match(component, /hidden=\{workflowStep !== 1\}/);
  assert.match(component, /hidden=\{workflowStep !== 6\}/);
  assert.match(component, /Modèle de montage/);
  assert.match(component, /comparison-template-options/);
  assert.match(component, /comparison-template-timeline/);
  assert.doesNotMatch(component, /role="region" aria-label="Prévisualisation"/);
  const step5Start = component.indexOf('id="comparison-step-panel-5"');
  const step6Start = component.indexOf('id="comparison-step-panel-6"');
  assert.ok(step5Start > -1 && step6Start > step5Start);
  assert.doesNotMatch(component.slice(step5Start, step6Start), /<video/);
  assert.match(component, /function updateSegment[\s\S]*?comparisonTemplateId: "custom"/);
  assert.match(component, /function removeSegment[\s\S]*?comparisonTemplateId: "custom"/);
  assert.match(component, /function addSegment[\s\S]*?comparisonTemplateId: "custom"/);
  assert.match(component, /function applyComparisonTemplate[\s\S]*?setDraftDirty\(false\)[\s\S]*?upsertProject/);
  assert.match(styles, /\.comparison-workflow-accordion\s*\{\s*display:\s*grid/);
  assert.match(styles, /\.comparison-step-card\.is-active \.comparison-workflow-step/);
  assert.match(styles, /\.studio-environments \{ min-width: 0; overflow-x: clip; \}/);
});

test("comparison overview lives inside the montage status panel", async () => {
  const component = await readFile(new URL("../app/components/video-comparison-builder.tsx", import.meta.url), "utf8");
  const statusPanelStart = component.indexOf('<aside className="comparison-status-panel"');
  const overviewStart = component.indexOf('<section className="comparison-overview-card"');
  const statusPanelEnd = component.indexOf("</aside>", statusPanelStart);

  assert.notEqual(statusPanelStart, -1);
  assert.notEqual(overviewStart, -1);
  assert.equal([...component.matchAll(/comparison-overview-card/g)].length, 1);
  assert.ok(overviewStart > statusPanelStart && overviewStart < statusPanelEnd);
});

test("comparison status panel does not duplicate the workflow guidance", async () => {
  const component = await readFile(new URL("../app/components/video-comparison-builder.tsx", import.meta.url), "utf8");
  const styles = await readFile(new URL("../app/globals.css", import.meta.url), "utf8");

  assert.doesNotMatch(component, /comparison-status-items|comparison-status-item|comparison-next-action/);
  assert.doesNotMatch(styles, /comparison-status-items|comparison-status-item|comparison-next-action/);
  assert.doesNotMatch(component, /nextReadinessAction|nextReadinessTarget|readinessTargets|goToNextReadinessAction/);
  assert.match(component, /readinessCompleted/);
  assert.match(component, /comparison-status-trust/);
});

test("a new comparison asks for its Studio project title before creation", async () => {
  const component = await readFile(new URL("../app/components/video-comparison-builder.tsx", import.meta.url), "utf8");
  assert.match(component, /newComparisonDialogOpen/);
  assert.match(component, /newComparisonTitle/);
  assert.match(component, /Un nouveau montage crée un nouveau projet Studio/);
  assert.match(component, /makeBlankProductionProject\(`montage-a-b-\$\{Date\.now\(\)\}`, title\)/);
  assert.match(component, /onClick=\{openNewComparisonDialog\}/);
  assert.match(component, /Créer le projet actif/);
});

test("comparison sources are copied and reconnected automatically without a rights gate", async () => {
  const [component, domain] = await Promise.all([
    readFile(new URL("../app/components/video-comparison-builder.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/domain/video-comparison.ts", import.meta.url), "utf8"),
  ]);
  assert.match(component, /Chemin local géré automatiquement/);
  assert.match(component, /sourceUploadState/);
  assert.match(component, /api\/capcut\/comparison\/source\?role=/);
  assert.doesNotMatch(component, /Droits d’usage|Droits documentés|Droits audio|Droits non confirmés/);
  assert.doesNotMatch(domain, /ComparisonRightsStatus|rightsStatus|Droits|licence/i);
});

test("comparison repairs a stale aligned timeline once and avoids a save loop", async () => {
  const component = await readFile(new URL("../app/components/video-comparison-builder.tsx", import.meta.url), "utf8");
  assert.match(component, /const alignedTimelineChanged = Boolean\(initialAlignedTimeline &&/);
  assert.match(component, /!comparisonTimelinesEqual\(initialDraft\.timeline, initialAlignedTimeline\)/);
  assert.match(component, /if \(alignedTimelineChanged && initialAlignedTimeline\)/);
  assert.doesNotMatch(component, /if \(initialAlignedTimeline\) \{\s*void dispatch\(upsertProject/);
});

test("comparison exposes CapCut failures, allows retry and times out a stuck local service", async () => {
  const component = await readFile(new URL("../app/components/video-comparison-builder.tsx", import.meta.url), "utf8");
  assert.match(component, /const CAPCUT_CREATE_TIMEOUT_MS = 120_000/);
  assert.match(component, /new AbortController\(\)/);
  assert.match(component, /capcutFailureMessage/);
  assert.match(component, /role="alert"/);
  assert.match(component, /Réessayer dans CapCut/);
  assert.match(component, /Les 7 contrôles indiquent que le plan est prêt/);
  assert.match(component, /await persistCapcutLink\(/);
  assert.match(component, /flushWorkspaceDocument\(\{ kind: "project", id: nextProject\.projectId \}\)/);
  assert.match(component, /async function retryCapcutLink\(\)/);
  assert.match(component, /Réessayer la liaison Studio/);
  assert.match(component, /capcutPersistencePending && capcutResult\?\.draftId && capcutAutomation !== "saving"/);
  assert.match(component, /const capcutActionDisabled = !canAutomateCapcut && !canRetryCapcutLink/);
  assert.doesNotMatch(component, /void dispatch\(upsertProject\(\{ \.\.\.project, comparison: updated/);
  assert.match(component, /const operationError = capcutError \|\| persistenceError/);
  assert.match(component, /const CAPCUT_REQUEST_TIMEOUT_MS = 120_000/);
  assert.match(component, /async function fetchCapcut\(/);
  assert.match(component, /const projectRef = useRef\(project\)/);
  assert.match(component, /\}, \[dispatch, persistProjectDocument, project\?\.projectId\]\)/);
  assert.match(component, /const requestId = capcutCreationRequestId\.current \|\| newCapcutRequestId\(\)/);
  assert.match(component, /requestId \}/);
  assert.match(component, /const persistProjectDocument = useCallback/);
  assert.match(component, /await dispatch\(flushWorkspaceDocument\(\{ kind: "project", id: nextProject\.projectId \}\)\)\.unwrap\(\)/);
  assert.doesNotMatch(component, /workspace\.projects\.find\(\(item\) => item\.projectId === projectId\) \|\| workspace\.projects\.find/);
});

test("the retired CTO analysis is no longer exposed by navigation", async () => {
  const paths = [
    "../app/components/unified-studio-shell.tsx",
    "../app/components/v2-sidebar.tsx",
    "../app/components/dola-operations-deck.tsx",
    "../app/components/content-thought-tree-v3.tsx",
  ];
  for (const path of paths) {
    const source = await readFile(new URL(path, import.meta.url), "utf8");
    assert.doesNotMatch(source, /href="\/v2\/analyse-cto"|label: "Analyse CTO"|tool: "analyse-cto"/);
  }
});

test("the CapCut tool is explicitly scoped to transitions", async () => {
  const shell = await readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8");
  const controlRoom = await readFile(new URL("../app/components/capcut-control-room.tsx", import.meta.url), "utf8");
  assert.match(shell, /label: "Transitions CapCut"/);
  assert.match(shell, /detail: "Auditer et appliquer les transitions"/);
  assert.match(controlRoom, /TRANSITIONS CAPCUT \/ LOCAL/);
  assert.match(controlRoom, /Analyser les transitions/);
  assert.doesNotMatch(controlRoom, /Piloter le montage/);
  assert.match(controlRoom, /BROUILLON CAPCUT AUDITÉ/);
});

test("the shell exposes contextual actions and a persistent theme toggle", async () => {
  const paths = [
    "../app/components/unified-studio-shell.tsx",
    "../app/components/studio-context-bar.tsx",
    "../app/components/content-thought-tree-v3.tsx",
    "../app/components/content-production-studio.tsx",
    "../app/components/dola-operations-deck.tsx",
    "../app/components/motion-studio.tsx",
    "../app/v4/content-atlas-v4.tsx",
    "../app/components/capcut-speech-studio.tsx",
    "../app/components/video-capture.tsx",
    "../app/components/voice-polish-panel.tsx",
    "../app/components/capcut-control-room.tsx",
    "../app/components/video-comparison-builder.tsx",
    "../app/store/store.ts",
  ];
  const sources = await Promise.all(paths.map((path) => readFile(new URL(path, import.meta.url), "utf8")));
  const shell = sources[0];
  assert.match(shell, /id="studio-context-nav"/);
  assert.match(shell, /studio-main-atlas/);
  assert.match(shell, /data-studio-theme=\{theme\}/);
  assert.match(sources.join("\n"), /track-content:studio-theme:v1/);
  for (const marker of ["surface=\"idea\"", "surface=\"production\"", "surface=\"operations\"", "surface=\"motion\"", "surface=\"atlas\"", "surface=\"tool:speech\"", "surface=\"tool:captures\"", "surface=\"tool:voice\"", "surface=\"tool:capcut\"", "surface=\"tool:comparison\""]) {
    assert.match(sources.join("\n"), new RegExp(marker.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")));
  }
  assert.match(sources[2], /Archiver cette idée/);
  assert.match(sources[3], /Comparer 2 vidéos/);
  assert.match(sources[3], /Sauvegarder/);
  assert.match(sources[4], /Sauvegarde ZIP/);
  assert.match(sources[7], /Créer (?:le projet|un brouillon) CapCut/);
  assert.match(sources[8], /Créer les planches IA/);
  assert.match(sources[9], /Nettoyer la voix/);
  assert.match(sources[10], /Appliquer et vérifier/);
  assert.match(sources[11], /Créer dans CapCut/);
});

test("Atlas starts empty and never falls back to another project's assets", async () => {
  const atlas = await readFile(new URL("../app/v4/content-atlas-v4.tsx", import.meta.url), "utf8");
  assert.match(atlas, /return project\.assets\[index\];/);
  assert.match(atlas, /const nodes = useMemo\(\(\) => atlasProject\?\.nodes \|\| \[\]/);
  assert.match(atlas, /const connections = useMemo\(\(\) => atlasProject\?\.connections \|\| \[\]/);
  assert.match(atlas, /const history = useMemo\(\(\) => atlasProject\?\.history \|\| \[\]/);
  assert.doesNotMatch(atlas, /atlasCanvasInitialized/);
  assert.doesNotMatch(atlas, /\?\? fallbackProject/);
  assert.match(atlas, /isLegacySeededAtlas/);
  assert.match(atlas, /atlasReset\(\{ projectId: project\.projectId \}\)/);
});

test("Motion starts empty and scopes persistence to the active project", async () => {
  const motion = await readFile(new URL("../app/components/motion-studio.tsx", import.meta.url), "utf8");
  assert.match(motion, /const \[selectedKey, setSelectedKey\] = useState\(""\)/);
  assert.match(motion, /const \[montage, setMontage\] = useState<string\[\]>\(\[\]\)/);
  assert.match(motion, /setSelectedKey\(""\)/);
  assert.match(motion, /if \(projectId\) dispatch\(motionSnapshotHydrateRequested/);
  assert.match(motion, /if \(!storageReadyRef\.current \|\| !projectId \|\| !selectedKey\) return;/);
  assert.doesNotMatch(motion, /montage\.length \? montage : \["hook", "chapter", "bar-chart"\]/);
  assert.match(motion, /Aucune séquence active/);
});

test("the embedded operations workspace follows the shell theme", async () => {
  const styles = await readFile(new URL("../app/globals.css", import.meta.url), "utf8");
  assert.match(styles, /\.live-deck\s*\{[\s\S]*--live-bg: #0b1318/);
  assert.match(styles, /\.live-card\s*\{[\s\S]*background:var\(--live-surface\)/);
  assert.match(styles, /\.studio-shell\[data-studio-theme="light"\] \.live-deck-embedded\s*\{[\s\S]*--live-bg: #f6f7fb/);
  assert.match(styles, /\.studio-shell\[data-studio-theme="light"\] \.live-deck-embedded\s*\{[\s\S]*--live-surface: #ffffff/);
});
