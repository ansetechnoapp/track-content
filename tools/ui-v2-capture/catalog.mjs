export const STUDIO_VIEWS = [
  { id: 'montage_video', folder: 'Montage vidéo', label: 'Montage vidéo' },
  { id: 'reference_comparison', folder: 'Comparaison', label: 'Comparaison' },
  { id: 'timeline', folder: 'Timeline', label: 'Timeline' },
  { id: 'text_audio_workshop', folder: 'Texte', label: 'Texte' },
  { id: 'audio_workshop', folder: 'Audio', label: 'Audio' },
  { id: 'script_visuals', folder: 'Visuels', label: 'Visuels' },
  { id: 'rhythm', folder: 'Rythme', label: 'Rythme' },
  { id: 'code_artefacts', folder: 'Code & Artefacts', label: 'Code & Artefacts' },
  { id: 'frame_review', folder: 'Frame sélectionnée', label: 'Frame sélectionnée' },
  { id: 'video_review', folder: 'Lecteur vidéo', label: 'Lecteur vidéo' },
];

export const WORKSPACE_SCREENS = [
  { id: 'home', folder: 'Accueil agents', label: 'Accueil agents', fixedRightDock: false },
  { id: 'agent_scripts', folder: 'Scripts agents', label: 'Scripts agents', fixedRightDock: false },
  { id: 'production', folder: 'Nouvelle production', label: 'Nouvelle production', fixedRightDock: false },
  { id: 'settings', folder: 'Paramètres', label: 'Paramètres', fixedRightDock: false },
  { id: 'browser', folder: 'Navigateur', label: 'Navigateur', fixedRightDock: false, noDock: true },
  { id: 'motion', folder: 'Motion natif', label: 'Motion natif', fixedRightDock: false },
  { id: 'hyperframes_studio', folder: 'HyperFrames Studio', label: 'HyperFrames Studio', fixedRightDock: true },
  { id: 'projects', folder: 'Projets & Médias', label: 'Projets & Médias', fixedRightDock: false },
  { id: 'import', folder: 'Importer les projets', label: 'Importer les projets', fixedRightDock: false },
];

export const COMPOSITION_PANELS = ['Médias', 'Texte', 'Effects', 'Template', 'Skills', 'Séquences'];
export const WORK_PANEL_TABS = ['home', 'dossier', 'terminal', 'ports', 'journal', 'media_viewer', 'artifact_preview', 'browser'];
export const SETTINGS_TABS = ['overview', 'google_drive', 'appearance', 'system'];
export const POPOVERS = [
  'app-menu',
  'section-selector',
  'create-menu',
  'messages',
  'studio-views',
  'new-tab',
  'drive',
  'context',
  'work-panel-add',
];

export const VIEWPORT_MEDIUM = { width: 1360, height: 860 };
export const VIEWPORT_MAX = { width: 1920, height: 1028 };

function standardAnglesForStudioView(view, { project, theme }) {
  const base = { screen: 'editing_studio', studioView: view.id, project, theme, libraryDrawerOpen: false, createModalOpen: false, popover: null };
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
  const base = { screen: screen.id, project, theme, libraryDrawerOpen: false, createModalOpen: false, popover: null };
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
    if (!screen.fixedRightDock) {
      items.push({
        label: `${screen.label} — Fenêtre standard (1360×860), sidebar ouverte, panneau bas Terminal`,
        viewport: VIEWPORT_MEDIUM,
        state: { ...base, sidebarOpen: true, workPanelVisible: true, workPanelTab: 'terminal', workPanelDock: 'bottom' },
      });
    } else {
      items.push({
        label: `${screen.label} — Fenêtre standard (1360×860), sidebar ouverte, panneau droit Dossier & Prompts`,
        viewport: VIEWPORT_MEDIUM,
        state: { ...base, sidebarOpen: true, workPanelVisible: true, workPanelTab: 'dossier', workPanelDock: 'right' },
      });
    }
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
    const base = { screen: 'editing_studio', studioView: 'montage_video', project, theme, sidebarOpen: true, workPanelVisible: false, libraryDrawerOpen: false, createModalOpen: false, popover: null };
    groups.push({
      folder: 'Montage vidéo - Panneaux',
      items: [
        { label: 'Montage vidéo — Panneau Texte (1920×1028)', viewport: VIEWPORT_MAX, state: { ...base, leftTab: 'Texte' } },
        { label: 'Montage vidéo — Panneau Effects (1920×1028)', viewport: VIEWPORT_MAX, state: { ...base, leftTab: 'Effects' } },
        { label: 'Montage vidéo — Panneau Template (1920×1028)', viewport: VIEWPORT_MAX, state: { ...base, leftTab: 'Template' } },
        { label: 'Montage vidéo — Panneau Skills (1920×1028)', viewport: VIEWPORT_MAX, state: { ...base, leftTab: 'Skills' } },
        { label: 'Montage vidéo — Panneau Séquences (1920×1028)', viewport: VIEWPORT_MAX, state: { ...base, leftTab: 'Séquences' } },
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

  // Popovers & Modales
  const modalBase = { screen: 'editing_studio', studioView: 'montage_video', project, theme, sidebarOpen: true, workPanelVisible: false, leftTab: 'Médias', libraryDrawerOpen: false, createModalOpen: false, popover: null };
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
