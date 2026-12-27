// Les listes d'écrans, vues, panneaux et popovers sont lues dans les sources UI v2 :
// les recopier ici les avait laissées prendre du retard sur l'application.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { uiRoot } from "../desktop-root.mjs";

const UI_LIB = pathToFileURL(path.join(uiRoot(fileURLToPath(new URL('../../', import.meta.url))), 'src', 'lib', path.sep));
const CATALOG_TS = fs.readFileSync(new URL('catalog.ts', UI_LIB), 'utf8').replace(/\r\n/g, '\n');
const TYPES_TS = fs.readFileSync(new URL('types.ts', UI_LIB), 'utf8').replace(/\r\n/g, '\n');

/** Toutes les captures de `pattern` dans le bloc `block`; échoue bruyamment si la source a changé de forme. */
function readList(source, block, pattern, name) {
  const found = [...(source.match(block)?.[1] ?? '').matchAll(pattern)];
  if (found.length === 0) throw new Error(`Catalogue UI v2 : ${name} introuvable dans les sources.`);
  return found;
}

const SCREENS = readList(CATALOG_TS, /export const SCREEN_META[^=]*=\s*\{([\s\S]*?)\n\};/, /^ {2}(\w+):\s*\{\s*label:\s*'([^']*)'/gm, 'SCREEN_META')
  .map(([, id, label]) => ({ id, folder: label, label }));

export const SCREEN_IDS = SCREENS.map((screen) => screen.id);
/** `editing_studio` est couvert par ses vues (`STUDIO_VIEWS`). */
export const WORKSPACE_SCREENS = SCREENS.filter((screen) => screen.id !== 'editing_studio')
  .map((screen) => ({ ...screen, noDock: screen.id === 'browser' }));
export const STUDIO_VIEWS = readList(CATALOG_TS, /export const STUDIO_VIEWS[^=]*=\s*\[([\s\S]*?)\n\];/, /\bid:\s*'(\w+)',\s*label:\s*'([^']*)'/g, 'STUDIO_VIEWS')
  .map(([, id, label]) => ({ id, folder: label, label }));
export const COMPOSITION_PANELS = readList(CATALOG_TS, /export const COMPOSITION_PANELS\s*=\s*\[([\s\S]*?)\]/, /'([^']+)'/g, 'COMPOSITION_PANELS')
  .map((match) => match[1]);
/** `artifact_preview` est un onglet ouvert à la demande, absent de la liste du menu. */
export const WORK_PANEL_TABS = [
  ...readList(CATALOG_TS, /export const WORK_PANEL_TABS[^=]*=\s*\[([\s\S]*?)\n\];/, /\bid:\s*'(\w+)'/g, 'WORK_PANEL_TABS').map((match) => match[1]),
  'artifact_preview',
];
export const SETTINGS_TABS = readList(TYPES_TS, /export type SettingsDashboardTab\s*=([^;]*);/, /'([^']+)'/g, 'SettingsDashboardTab')
  .map((match) => match[1]);
export const POPOVERS = readList(TYPES_TS, /export type PopoverKind\s*=([^;]*);/, /'([^']+)'/g, 'PopoverKind')
  .map((match) => match[1]);

export const VIEWPORT_MEDIUM = { width: 1360, height: 860 };
export const VIEWPORT_MAX = { width: 1920, height: 1028 };

function standardAnglesForStudioView(view, { project, theme }) {
  const base = {
    screen: 'editing_studio',
    studioView: view.id,
    project,
    theme,
    activityDrawer: 'studio',
    activityBarPosition: 'bottom',
    libraryDrawerOpen: false,
    createModalOpen: false,
    popover: null,
  };
  const items = [
    {
      label: `${view.label} — Fenêtre standard (1360×860), sidebar ouverte, panneau fermé`,
      viewport: VIEWPORT_MEDIUM,
      state: { ...base, sidebarOpen: true, workPanelVisible: false },
    },
    {
      label: `${view.label} — Fenêtre standard (1360×860), sidebar fermée, panneau fermé`,
      viewport: VIEWPORT_MEDIUM,
      state: { ...base, sidebarOpen: false, workPanelVisible: false },
    },
    {
      label: `${view.label} — Plein écran (1920×1028), sidebar ouverte, panneau fermé`,
      viewport: VIEWPORT_MAX,
      state: { ...base, sidebarOpen: true, workPanelVisible: false },
    },
    {
      label: `${view.label} — Plein écran (1920×1028), sidebar fermée, panneau fermé`,
      viewport: VIEWPORT_MAX,
      state: { ...base, sidebarOpen: false, workPanelVisible: false },
    },
    {
      label: `${view.label} — Plein écran (1920×1028), sidebar ouverte, panneau Accueil`,
      viewport: VIEWPORT_MAX,
      state: { ...base, sidebarOpen: true, workPanelVisible: true, workPanelTab: 'home', workPanelDock: 'right' },
    },
    {
      label: `${view.label} — Fenêtre standard (1360×860), sidebar ouverte, panneau Dossier & Prompts`,
      viewport: VIEWPORT_MEDIUM,
      state: { ...base, sidebarOpen: true, workPanelVisible: true, workPanelTab: 'dossier', workPanelDock: 'right' },
    },
  ];

  if (view.id === 'timeline') {
    items.push(
      {
        label: `${view.label} — Onglet Dope Sheet (1920×1028)`,
        viewport: VIEWPORT_MAX,
        state: { ...base, sidebarOpen: true, workPanelVisible: false, clickText: 'Dope Sheet' },
      },
      {
        label: `${view.label} — Onglet Courbes (1920×1028)`,
        viewport: VIEWPORT_MAX,
        state: { ...base, sidebarOpen: true, workPanelVisible: false, clickText: 'Courbes' },
      },
    );
  }

  if (view.id === 'audio_workshop') {
    items.push(
      {
        label: `${view.label} — Onglet Audacity (1920×1028)`,
        viewport: VIEWPORT_MAX,
        state: { ...base, sidebarOpen: true, workPanelVisible: false, clickText: 'Audacity' },
      },
      {
        label: `${view.label} — Onglet Voix (1920×1028)`,
        viewport: VIEWPORT_MAX,
        state: { ...base, sidebarOpen: true, workPanelVisible: false, clickText: 'Voix' },
      },
    );
  }

  if (view.id === 'script_visuals') {
    items.push(
      {
        label: `${view.label} — Onglet Script & Passages (1920×1028)`,
        viewport: VIEWPORT_MAX,
        state: { ...base, sidebarOpen: true, workPanelVisible: false, clickText: 'Script & Passages' },
      },
      {
        label: `${view.label} — Onglet Skills (1920×1028)`,
        viewport: VIEWPORT_MAX,
        state: { ...base, sidebarOpen: true, workPanelVisible: false, clickText: 'Skills' },
      },
    );
  }

  if (view.id === 'rhythm') {
    items.push(
      {
        label: `${view.label} — Onglet Teaser / Récapitulatif (1920×1028)`,
        viewport: VIEWPORT_MAX,
        state: { ...base, sidebarOpen: true, workPanelVisible: false, clickText: 'Teaser / Récapitulatif' },
      },
      {
        label: `${view.label} — Onglet Séquenceur d’images (1920×1028)`,
        viewport: VIEWPORT_MAX,
        state: { ...base, sidebarOpen: true, workPanelVisible: false, clickText: 'Séquenceur' },
      },
    );
  }

  return items;
}

function standardAnglesForWorkspaceScreen(screen, { project, theme }) {
  const base = {
    screen: screen.id,
    project,
    theme,
    activityBarPosition: 'bottom',
    libraryDrawerOpen: false,
    createModalOpen: false,
    popover: null,
  };
  const items = [
    {
      label: `${screen.label} — Fenêtre standard (1360×860), sidebar ouverte, panneau fermé`,
      viewport: VIEWPORT_MEDIUM,
      state: { ...base, sidebarOpen: true, workPanelVisible: false },
    },
    {
      label: `${screen.label} — Fenêtre standard (1360×860), sidebar fermée, panneau fermé`,
      viewport: VIEWPORT_MEDIUM,
      state: { ...base, sidebarOpen: false, workPanelVisible: false },
    },
    {
      label: `${screen.label} — Plein écran (1920×1028), sidebar ouverte, panneau fermé`,
      viewport: VIEWPORT_MAX,
      state: { ...base, sidebarOpen: true, workPanelVisible: false },
    },
    {
      label: `${screen.label} — Plein écran (1920×1028), sidebar fermée, panneau fermé`,
      viewport: VIEWPORT_MAX,
      state: { ...base, sidebarOpen: false, workPanelVisible: false },
    },
  ];

  if (!screen.noDock) {
    items.push({
      label: `${screen.label} — Plein écran (1920×1028), sidebar ouverte, panneau droit Accueil`,
      viewport: VIEWPORT_MAX,
      state: { ...base, sidebarOpen: true, workPanelVisible: true, workPanelTab: 'home', workPanelDock: 'right' },
    });
    items.push({
      label: `${screen.label} — Fenêtre standard (1360×860), sidebar ouverte, panneau bas Terminal`,
      viewport: VIEWPORT_MEDIUM,
      state: { ...base, sidebarOpen: true, workPanelVisible: true, workPanelTab: 'terminal', workPanelDock: 'bottom' },
    });
  }

  if (screen.id === 'planner_canvas') {
    items.push(
      {
        label: `${screen.label} — Mode Plan Chaîne (1920×1028)`,
        viewport: VIEWPORT_MAX,
        state: { ...base, sidebarOpen: true, workPanelVisible: false, plannerMode: 'channel' },
      },
      {
        label: `${screen.label} — Mode Forge & Skills (1920×1028)`,
        viewport: VIEWPORT_MAX,
        state: { ...base, sidebarOpen: true, workPanelVisible: false, plannerMode: 'forge' },
      },
      {
        label: `${screen.label} — Mode Plan Projet (1920×1028)`,
        viewport: VIEWPORT_MAX,
        state: { ...base, sidebarOpen: true, workPanelVisible: false, plannerMode: 'plan' },
      },
    );
  }

  if (screen.id === 'production') {
    items.push(
      {
        label: `${screen.label} — Recettes rapides (1920×1028)`,
        viewport: VIEWPORT_MAX,
        state: { ...base, sidebarOpen: true, workPanelVisible: false, clickText: 'Recettes rapides' },
      },
      {
        // Suit la capture précédente : la section reste ouverte, son bouton n'est plus affiché.
        label: `${screen.label} — Recettes rapides (1360×860)`,
        viewport: VIEWPORT_MEDIUM,
        state: { ...base, sidebarOpen: true, workPanelVisible: false },
      },
    );
  }

  if (screen.id === 'motion') {
    items.push(
      {
        label: `${screen.label} — Templates vidéo (1920×1028)`,
        viewport: VIEWPORT_MAX,
        state: { ...base, sidebarOpen: true, workPanelVisible: false, clickText: 'Templates vidéo' },
      },
      {
        label: `${screen.label} — Ambiances / Worlds (1920×1028)`,
        viewport: VIEWPORT_MAX,
        state: { ...base, sidebarOpen: true, workPanelVisible: false, clickText: 'Ambiances' },
      },
    );
  }

  if (screen.id === 'projects') {
    items.push(
      {
        label: `${screen.label} — Onglet Médias du projet (1920×1028)`,
        viewport: VIEWPORT_MAX,
        state: { ...base, sidebarOpen: true, workPanelVisible: false, projectsTab: 'media' },
      },
      {
        label: `${screen.label} — Onglet Importer (1920×1028)`,
        viewport: VIEWPORT_MAX,
        state: { ...base, sidebarOpen: true, workPanelVisible: false, projectsTab: 'import' },
      },
    );
  }

  if (screen.id === 'settings') {
    items.push(
      {
        label: `${screen.label} — Onglet Google Drive (1920×1028)`,
        viewport: VIEWPORT_MAX,
        state: { ...base, sidebarOpen: true, workPanelVisible: false, settingsTab: 'google_drive' },
      },
      {
        label: `${screen.label} — Onglet Apparence (1920×1028)`,
        viewport: VIEWPORT_MAX,
        state: { ...base, sidebarOpen: true, workPanelVisible: false, settingsTab: 'appearance' },
      },
      {
        label: `${screen.label} — Onglet Système (1920×1028)`,
        viewport: VIEWPORT_MAX,
        state: { ...base, sidebarOpen: true, workPanelVisible: false, settingsTab: 'system' },
      },
      {
        label: `${screen.label} — Thème sombre Aperçu (1920×1028)`,
        viewport: VIEWPORT_MAX,
        state: { ...base, sidebarOpen: true, workPanelVisible: false, settingsTab: 'overview', theme: 'dark' },
      },
    );
  }

  return items;
}

export function buildAllScreensPlan({ project = null, theme = 'light', includeMontagePanels = true } = {}) {
  const groups = [];

  if (includeMontagePanels) {
    const base = {
      screen: 'editing_studio',
      studioView: 'montage_video',
      project,
      theme,
      sidebarOpen: true,
      workPanelVisible: false,
      libraryDrawerOpen: false,
      createModalOpen: false,
      popover: null,
    };
    groups.push({
      folder: 'Montage vidéo - Panneaux',
      items: [
        ...COMPOSITION_PANELS.filter((panel) => panel !== 'Médias').map((panel) => ({
          label: `Montage vidéo — Panneau ${panel} (1920×1028)`,
          viewport: VIEWPORT_MAX,
          state: { ...base, leftTab: panel },
        })),
        { label: 'Montage vidéo — Tiroir Bibliothèque ouvert (1920×1028)', viewport: VIEWPORT_MAX, state: { ...base, leftTab: 'Médias', libraryDrawerOpen: true } },
        { label: 'Montage vidéo — Thème sombre (1920×1028)', viewport: VIEWPORT_MAX, state: { ...base, leftTab: 'Médias', theme: 'dark' } },
        { label: 'Montage vidéo — Panneau droit agrandi (1360×860)', viewport: VIEWPORT_MEDIUM, state: { ...base, leftTab: 'Médias', workPanelVisible: true, workPanelTab: 'home', workPanelExpanded: true } },
      ],
    });
  }

  for (const view of STUDIO_VIEWS) {
    if (view.id === 'montage_video') continue; // Preserves user's manual Ecran/Montage vidéo/1..12.png
    groups.push({
      folder: view.folder,
      items: standardAnglesForStudioView(view, { project, theme }),
    });
  }

  for (const screen of WORKSPACE_SCREENS) {
    groups.push({
      folder: screen.folder,
      items: standardAnglesForWorkspaceScreen(screen, { project, theme }),
    });
  }

  // Barre d'activité & Tiroirs latéraux
  const railBase = {
    screen: 'editing_studio',
    studioView: 'montage_video',
    project,
    theme,
    sidebarOpen: true,
    workPanelVisible: false,
    leftTab: 'Médias',
    popover: null,
  };
  groups.push({
    folder: 'Barre d’activité & Tiroirs',
    items: [
      { label: 'Tiroir Projets (1360×860)', viewport: VIEWPORT_MEDIUM, state: { ...railBase, activityDrawer: 'projects' } },
      { label: 'Tiroir Agents & Production (1360×860)', viewport: VIEWPORT_MEDIUM, state: { ...railBase, activityDrawer: 'agents' } },
      { label: 'Tiroir Espaces & Moteurs (1360×860)', viewport: VIEWPORT_MEDIUM, state: { ...railBase, activityDrawer: 'workspaces' } },
      { label: 'Tiroir Activité & Sync (1360×860)', viewport: VIEWPORT_MEDIUM, state: { ...railBase, activityDrawer: 'activity' } },
      { label: 'Rail vertical gauche (side, 1920×1028)', viewport: VIEWPORT_MAX, state: { ...railBase, activityBarPosition: 'side', activityDrawer: 'studio' } },
    ],
  });

  // Popovers & Modales
  const modalBase = {
    screen: 'editing_studio',
    studioView: 'montage_video',
    project,
    theme,
    sidebarOpen: true,
    workPanelVisible: false,
    leftTab: 'Médias',
    libraryDrawerOpen: false,
    createModalOpen: false,
    popover: null,
  };
  groups.push({
    folder: 'Menus & Modales',
    items: [
      { label: 'Menu principal (app-menu)', viewport: VIEWPORT_MEDIUM, state: { ...modalBase, popover: 'app-menu' } },
      { label: 'Sélecteur de section (section-selector)', viewport: VIEWPORT_MEDIUM, state: { ...modalBase, popover: 'section-selector' } },
      { label: 'Menu Nouveau projet / montage (create-menu)', viewport: VIEWPORT_MEDIUM, state: { ...modalBase, popover: 'create-menu' } },
      { label: 'Visibilité des vues Studio (studio-views)', viewport: VIEWPORT_MEDIUM, state: { ...modalBase, popover: 'studio-views' } },
      { label: 'Nouvel onglet (new-tab)', viewport: VIEWPORT_MEDIUM, state: { ...modalBase, popover: 'new-tab' } },
      { label: 'Messages du Studio (messages)', viewport: VIEWPORT_MEDIUM, state: { ...modalBase, popover: 'messages' } },
      { label: 'Popover Google Drive (drive)', viewport: VIEWPORT_MEDIUM, state: { ...modalBase, popover: 'drive' } },
      { label: 'Popover Contexte actif (context)', viewport: VIEWPORT_MEDIUM, state: { ...modalBase, popover: 'context' } },
      { label: 'Menu Outils locaux (work-panel-add)', viewport: VIEWPORT_MEDIUM, state: { ...modalBase, popover: 'work-panel-add' } },
      { label: 'Modale Nouveau projet (ProjectCreateModal)', viewport: VIEWPORT_MEDIUM, state: { ...modalBase, createModalOpen: true } },
      { label: 'Palette de commandes Ctrl+K (CommandPaletteModal)', viewport: VIEWPORT_MEDIUM, state: { ...modalBase, commandPaletteOpen: true } },
      { label: 'Espace de travail & Chaînes (WorkspaceHubModal)', viewport: VIEWPORT_MEDIUM, state: { ...modalBase, workspaceHubTab: 'channels' } },
      { label: 'Centre de tâches & Baux (JobsTrayPopover)', viewport: VIEWPORT_MEDIUM, state: { ...modalBase, jobsTrayOpen: true } },
      { label: 'Aperçu agrandi (ExpandedPreviewModal)', viewport: VIEWPORT_MAX, state: { ...modalBase, expandedPreviewOpen: true } },
    ],
  });

  return groups;
}

export function getCatalogSummary() {
  return {
    studioViews: STUDIO_VIEWS,
    workspaceScreens: WORKSPACE_SCREENS.map(({ id, folder, label }) => ({ id, folder, label })),
    compositionPanels: COMPOSITION_PANELS,
    workPanelTabs: WORK_PANEL_TABS,
    settingsTabs: SETTINGS_TABS,
    popovers: POPOVERS,
    presets: ['all-screens'],
  };
}
