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
    ["../app/v2/motion/page.tsx", 'redirectLegacy("tools"'],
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
  const [page, shell, configuration, dashboard, navigation, legacy, lifecycle] = await Promise.all([
    readFile(new URL("../app/tools/page.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/studio-shell-configuration.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/studio-tools-dashboard.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/studio-shell-navigation.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/studio/legacy-redirect.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/features/studio/use-studio-route-lifecycle.ts", import.meta.url), "utf8"),
  ]);
  assert.match(page, /requireChatGPTUser\(toolsReturnPath\(resolvedSearchParams\)\)/);
  assert.match(page, /UnifiedStudioShell workspace="tools" authenticatedOwnerKey=\{user\.userId\}/);
  assert.match(shell, /renderToolsDashboard/);
  assert.match(shell, /<StudioToolsDashboard/);
  assert.match(dashboard, /ESPACE OUTILS/);
  for (const label of ["Paroles et transcription", "Capture vidéo source", "Nettoyage voix off", "Transitions CapCut", "Convertir les légendes CapCut", "Motion"]) {
    assert.match(configuration, new RegExp(label.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")));
  }
  assert.match(shell, /routeReady/);
  assert.match(shell, /aria-busy="true"/);
  assert.match(shell, /mobileMenuToggleRef/);
  assert.match(lifecycle, /toolsHref\(initialRoute, true\)/);
  assert.match(lifecycle, /requestedTool === "analyse-cto"/);
  assert.match(dashboard, /aria-label=\{\(usable \? "Ouvrir " : "Configurer "\) \+ item\.label\}/);
  assert.match(navigation, /StudioMobileNavigation/);
  assert.match(configuration, /Local · sans projet/);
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
  const [source, modules, workspace] = await Promise.all([
    readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/studio-shell-modules.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/studio-tool-workspace.tsx", import.meta.url), "utf8"),
  ]);
  for (const marker of ["IdeaDraftsInbox", "ContentThoughtTreeV3", "ContentProductionStudio", "DolaOperationsDeck", "MotionStudio", "ContentAtlasV4", "CapCutSpeechStudio", "VideoCapture", "VoicePolishPanel", "CapCutControlRoom"]) {
    assert.match(`${source}\n${modules}\n${workspace}`, new RegExp(marker));
  }
  assert.match(source, /history\[replace \? "replaceState" : "pushState"\]/);
  assert.match(source, /features\/studio\/studio-session/);
  assert.match(source, /mountedEnvironments/);
  assert.match(source, /studio-tool-environments/);
  assert.match(source, /<StudioToolWorkspace/);
});

test("studio navigation fallback is scoped to the current browser tab", async () => {
  const session = await readFile(new URL("../app/features/studio/studio-session.ts", import.meta.url), "utf8");
  const shell = await readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8");
  const lifecycle = await readFile(new URL("../app/features/studio/use-studio-route-lifecycle.ts", import.meta.url), "utf8");
  assert.match(session, /window\.sessionStorage\.getItem/);
  assert.match(session, /window\.sessionStorage\.setItem/);
  assert.doesNotMatch(session, /window\.localStorage\.(?:getItem|setItem|removeItem)/);
  assert.match(shell, /sessionBootstrapReadyRef/);
  assert.match(lifecycle, /!workspaceHydrated \|\|\s*!sessionBootstrapReadyRef\.current/);
});

test("legacy redirects preserve CapCut identity and project-scoped tool isolation", async () => {
  const [legacy, shell, workspace, lifecycle] = await Promise.all([
    readFile(new URL("../app/studio/legacy-redirect.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/studio-tool-workspace.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/features/studio/use-studio-route-lifecycle.ts", import.meta.url), "utf8"),
  ]);
  assert.match(legacy, /source\.capcutDraftId/);
  assert.match(legacy, /source\.capcutMediaId/);
  for (const scope of ["captures", "voice", "motion", "atlas"]) {
    assert.match(`${workspace}\n${shell}`, new RegExp(`${scope}[^\\n]*activeProjectId`));
  }
  assert.match(shell, /requestedProjectMissing/);
  assert.match(shell, /Aucun autre projet ne sera ouvert automatiquement/);
  assert.match(shell, /workspace !== "tools" && Boolean\(route\.projectId\) && !activeProject/);
  assert.match(shell, /staleToolsProject = workspace === "tools" && Boolean\(route\.projectId\) && !toolsProject/);
  assert.match(lifecycle, /canonicalToolsDraftId/);
  assert.match(lifecycle, /(?:=|:)\s*staleToolsProject\s*\? ""\s*: workspace === "tools"/);
  assert.match(lifecycle, /workspace === "tools"\s*\? canonicalToolsDraftId/);
  assert.match(lifecycle, /(?:=|:)\s*staleToolsProject \? "" : route\.capcutMediaId/);
});

test("the draft inbox is registered before the angle environment", async () => {
  const [shell, configuration] = await Promise.all([
    readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/studio-shell-configuration.tsx", import.meta.url), "utf8"),
  ]);
  const session = await readFile(new URL("../app/features/studio/studio-session.ts", import.meta.url), "utf8");
  const inboxIndex = configuration.indexOf('key: "inbox"');
  const ideaIndex = configuration.indexOf('key: "idea"');
  assert.ok(inboxIndex >= 0 && inboxIndex < ideaIndex);
  assert.match(session, /draftId/);
  assert.match(shell, /surface="inbox"/);
});

test("the unified shell keeps one compact project context and no duplicate journey header", async () => {
  const [shell, configuration, header] = await Promise.all([
    readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/studio-shell-configuration.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/studio-shell-header.tsx", import.meta.url), "utf8"),
  ]);
  const sync = await readFile(new URL("../app/components/production-sync-status.tsx", import.meta.url), "utf8");
  assert.doesNotMatch(shell, /studio-journey/);
  assert.doesNotMatch(shell, /studio-project-card/);
  assert.doesNotMatch(shell, /Les outils du studio/);
  assert.match(header, /ProductionSyncStatus compact inline/);
  assert.match(configuration, /PROGRESSION DU PROJET/);
  assert.match(shell, /activeProject\?\.stages\.filter/);
  assert.match(configuration, /Médias locaux · projet actif/);
  assert.match(configuration, /Médias traités localement/);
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
  assert.match(styles, /\.studio-project-manager-list \{[^}]*grid-template-columns:repeat\(auto-fit,minmax\(280px,1fr\)\)/);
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
  assert.match(styles, /\.studio-project-manager-list\.is-list \.studio-project-manager-item-main \{ display:grid;[^}]*grid-template-columns:minmax\(180px,.8fr\) minmax\(180px,1.2fr\)/);
  assert.match(styles, /\.studio-project-manager-list\.is-list \.studio-project-manager-item-actions > button \{ flex:0 0 auto; min-height:34px/);
  assert.match(styles, /\.studio-project-info-button \{/);
  assert.match(styles, /\.studio-project-details-dialog \{/);
  assert.match(styles, /\.studio-project-details-grid \{/);
  assert.match(manager, /studio-project-capcut-summary/);
  assert.match(manager, /`CapCut lié · \$\{capcutLink\.label\} · \$\{capcutLink\.draftId\.slice\(0, 8\)\}`/);
  assert.match(manager, /<span className="studio-project-item-format">\{project\.format \|\| "Format à définir"\}<\/span>/);
  assert.match(manager, /aria-haspopup="dialog"/);
  assert.match(manager, /aria-controls="studio-project-details-dialog"/);
  assert.match(manager, /INFORMATIONS DU PROJET/);
  assert.match(manager, /Identifiant CapCut/);
  assert.match(manager, /Dernière mise à jour/);
  assert.doesNotMatch(manager, /studio-project-item-meta/);
  assert.doesNotMatch(manager, /studio-project-item-progress-row/);
  assert.doesNotMatch(manager, />Actif<\/span>/);
});

test("the global project selector exposes enriched accessible project switching", async () => {
  const [shell, unifiedShell] = await Promise.all([
    readFile(new URL("../app/components/studio-shell-header.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8"),
  ]);
  const selector = await readFile(new URL("../app/components/studio-project-selector.tsx", import.meta.url), "utf8");
  const styles = await readFile(new URL("../app/globals.css", import.meta.url), "utf8");
  assert.match(shell, /<StudioProjectSelector/);
  assert.match(shell, /capcutInventory=\{capcutInventory\}/);
  assert.match(shell, /onManage=\{onManageProjects\}/);
  assert.match(unifiedShell, /onManageProjects=\{\(\) => \{/);
  assert.doesNotMatch(shell, /studio-project-launcher/);
  assert.match(selector, /role="combobox"/);
  assert.match(selector, /aria-haspopup="listbox"/);
  assert.match(selector, /aria-expanded=\{open\}/);
  assert.match(selector, /aria-controls=\{listboxId\}/);
  assert.match(selector, /aria-describedby=\{capcutStatusId\}/);
  assert.match(selector, /aria-activedescendant=\{open && (?:highlightedProjectId|resolvedHighlightedProjectId)/);
  assert.match(selector, /role="listbox"/);
  assert.match(selector, /role="option"/);
  assert.match(selector, /aria-selected=\{selected\}/);
  assert.match(selector, /onKeyDown=\{handleTriggerKeyDown\}/);
  assert.match(selector, /event\.key === "ArrowDown"/);
  assert.match(selector, /event\.key === "ArrowUp"/);
  assert.match(selector, /event\.key (?:===|!==) "Escape"/);
  assert.match(selector, /onManage\(\)/);
  assert.match(selector, /project\.archivedAt/);
  assert.match(selector, /progress\.percent/);
  assert.match(selector, /capcutDrafts\[0\]/);
  assert.match(selector, /capcutInventory\.projects\.find\(\(project\) => project\.draftId === linkedCapCut\.draftId\)/);
  assert.match(selector, /observedCapCut\?\.name\.trim\(\)/);
  assert.match(selector, /Nom lu dans l’inventaire local CapCut/);
  assert.match(selector, /NOM À VÉRIFIER/);
  assert.match(selector, /CapCut lié/);
  assert.match(selector, /Aucun projet CapCut lié/);
  assert.match(selector, /studio-project-capcut-status/);
  assert.match(selector, /role="status"/);
  assert.match(styles, /\.studio-project-selector-menu \{/);
  assert.match(styles, /\.studio-project-selector-link-chip/);
  assert.match(styles, /\.studio-project-capcut-status/);
  assert.match(styles, /\.studio-project-capcut-status\.is-unlinked/);
  assert.match(styles, /\.studio-project-selector-options\s*\{[\s\S]*?max-height:\s*min\(420px,\s*60dvh\)/);
  assert.match(styles, /\.studio-project-selector-trigger\s*\{[\s\S]*?min-height:\s*48px/);
  assert.match(styles, /@media \(max-width:\s*760px\)[\s\S]*?\.studio-project-selector-trigger\s*\{[\s\S]*?min-height:\s*70px/);
  assert.match(styles, /@media \(max-width:\s*760px\)[\s\S]*?\.studio-project-capcut-status\s*\{[\s\S]*?grid-column:\s*1 \/ -1/);
  assert.match(styles, /\.studio-shell\[data-studio-theme="dark"\] \.studio-project-selector-menu/);
});

test("mobile studio navigation uses a compact grid without a horizontal scroller", async () => {
  const styles = await readFile(new URL("../app/globals.css", import.meta.url), "utf8");
  assert.match(styles, /\.studio-mobile-nav nav \{ display: grid; grid-template-columns: repeat\(2, minmax\(0, 1fr\)\)/);
  assert.match(styles, /\.studio-mobile-nav-item \{ display: flex; min-width: 0;/);
  assert.doesNotMatch(styles, /\.studio-mobile-nav[^}]*overflow-x\s*:/);
});

test("the tools global bar owns the new project action", async () => {
  const [shell, unifiedShell, manager, styles] = await Promise.all([
    readFile(new URL("../app/components/studio-shell-header.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/components/studio-project-manager.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/globals.css", import.meta.url), "utf8"),
  ]);
  assert.match(shell, /workspace === "tools" && projectActionsEnabled \? <button/);
  assert.match(shell, /className="studio-new-project-button"/);
  assert.match(shell, /onClick=\{onCreateProject\}/);
  assert.match(unifiedShell, /onCreateProject=\{\(\) => openNewProjectManager\(\)\}/);
  assert.match(unifiedShell, /startInCreateMode=\{projectManagerCreateMode\}/);
  assert.match(unifiedShell, /initialTitle=\{projectManagerInitialTitle\}/);
  assert.match(manager, /startInCreateMode\?: boolean/);
  assert.match(manager, /useState\(startInCreateMode\)/);
  assert.doesNotMatch(manager, /className="studio-project-create-button"/);
  assert.match(styles, /\.studio-new-project-button/);
});

test("mobile studio shell exposes a compact accessible menu", async () => {
  const shell = await readFile(new URL("../app/components/unified-studio-shell.tsx", import.meta.url), "utf8");
  const navigation = await readFile(new URL("../app/components/studio-shell-navigation.tsx", import.meta.url), "utf8");
  const styles = await readFile(new URL("../app/globals.css", import.meta.url), "utf8");
  assert.match(shell, /mobileNavigationOpen/);
  assert.match(navigation, /id="studio-mobile-nav"/);
  assert.match(navigation, /aria-expanded=\{open\}/);
  assert.match(shell, /setMobileNavigationOpen\(false\)/);
  assert.match(styles, /\.studio-mobilebar/);
  assert.match(styles, /\.studio-mobile-nav/);
  assert.match(styles, /\.studio-sidebar \{ display: none; \}/);
  assert.doesNotMatch(styles, /\.studio-mobile-nav[^}]*overflow-x\s*:/);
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
  const configuration = await readFile(new URL("../app/components/studio-shell-configuration.tsx", import.meta.url), "utf8");
  const controlRoom = await readFile(new URL("../app/components/capcut-control-room.tsx", import.meta.url), "utf8");
  assert.match(configuration, /label: "Transitions CapCut"/);
  assert.match(configuration, /detail: "Auditer et appliquer les transitions"/);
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
    "../app/store/store.ts",
  ];
  const sources = await Promise.all(paths.map((path) => readFile(new URL(path, import.meta.url), "utf8")));
  const shell = sources[0];
  assert.match(shell, /id="studio-context-nav"/);
  assert.match(shell, /studio-main-atlas/);
  assert.match(shell, /data-studio-theme=\{theme\}/);
  assert.match(sources.join("\n"), /track-content:studio-theme:v1/);
  for (const marker of ["surface=\"idea\"", "surface=\"production\"", "surface=\"operations\"", "surface=\"atlas\"", "surface=\"tool:speech\"", "surface=\"tool:captures\"", "surface=\"tool:voice\"", "surface=\"tool:capcut\"", "surface=\"tool:motion\""]) {
    assert.match(sources.join("\n"), new RegExp(marker.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")));
  }
  assert.match(sources[2], /Archiver cette idée/);
  assert.match(sources[3], /Produire et valider les clips/);
  assert.match(sources[3], /Sauvegarder/);
  assert.match(sources[4], /Sauvegarde ZIP/);
  assert.match(sources[7], /Créer (?:le projet|un brouillon) CapCut/);
  assert.match(sources[8], /Créer les planches IA/);
  assert.match(sources[9], /Nettoyer la voix/);
  assert.match(sources[10], /Appliquer et vérifier/);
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

test("Motion collapses its fixed columns before the editor can be squeezed", async () => {
  const styles = await readFile(new URL("../app/globals.css", import.meta.url), "utf8");
  assert.match(styles, /@container studio-environment \(max-width: 1100px\) \{[\s\S]*?\.motion-studio-embedded \.motion-workspace \{ height: auto; grid-template-columns: 165px minmax\(0, 1fr\); \}/);
  assert.match(styles, /\.motion-studio-embedded \.motion-inspector \{ grid-column: 1 \/ -1; max-height: none; border-top: 1px solid var\(--motion-line\); border-left: 0; \}/);
  assert.match(styles, /@container studio-environment \(max-width: 700px\) \{[\s\S]*?\.motion-studio-embedded \.motion-workspace \{ grid-template-columns: 1fr; \}/);
  assert.match(styles, /\.motion-studio-embedded \.motion-library \{ max-height: 360px; border-right: 0; border-bottom: 1px solid var\(--motion-line\); \}/);
  assert.match(styles, /\.motion-studio-embedded \.motion-empty-state p \{ max-width: 420px; font-size: 14px; line-height: 1\.5; \}/);
});

test("the embedded operations workspace follows the shell theme", async () => {
  const styles = await readFile(new URL("../app/globals.css", import.meta.url), "utf8");
  assert.match(styles, /\.live-deck\s*\{[\s\S]*--live-bg: #0b1318/);
  assert.match(styles, /\.live-card\s*\{[\s\S]*background:var\(--live-surface\)/);
  assert.match(styles, /\.studio-shell\[data-studio-theme="light"\] \.live-deck-embedded\s*\{[\s\S]*--live-bg: #f6f7fb/);
  assert.match(styles, /\.studio-shell\[data-studio-theme="light"\] \.live-deck-embedded\s*\{[\s\S]*--live-surface: #ffffff/);
});
