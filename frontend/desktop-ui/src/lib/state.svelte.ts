import { bridge, type BridgeConnection } from './ipc';
import {
  applyShellPushEvent,
  type AgentMessageEntry,
} from './state/shellPushHandlers';
import {
  activateProjectAction,
  confirmCreateAction,
  driveOpenAction,
  driveProbeAction,
  driveSyncAction,
  loadDossierAction,
  loadDossierListAction,
  openMediaInWorkPanelAction,
  openProjectFolderAction,
  pickAndOpenMediaInWorkPanelAction,
  previewCreateAction,
  resetLayoutAction,
  resetStudioViewsAction,
  saveDriveConfigAction,
  setAppearanceAction,
  setBrowserRestoreTabsAction,
  setDensityAction,
  setProjectArchivedAction,
  toggleStudioViewAction,
} from './state/shellActions';
import {
  EDITING_EXPORT_VIEWS,
  STUDIO_VIEWS,
  isFixedRightDock,
  isScreenId,
  screenMeta,
} from './catalog';
import {
  ACTIVITY_DRAWER_ORDER,
  drawerForScreen,
  isActivityBarPosition,
  isActivityDrawerId,
} from './activityBar';
import type {
  ActivityBarPosition,
  ActivityBarState,
  ActivityDrawerId,
  Appearance,
  BootstrapData,
  Density,
  DockSide,
  DossierSummary,
  DossierView,
  HomeSummary,
  PopoverKind,
  PopoverState,
  ProjectRow,
  RenderStatus,
  ScreenId,
  StudioViewOverrides,
  SystemDiagnostics,
  ToastKind,
} from './types';

const RIGHT_ALIGNED_POPOVERS: PopoverKind[] = [
  'studio-views',
  'drive',
  'context',
  'work-panel-add',
];

const EMPTY_RENDER: RenderStatus = {
  projectId: '',
  runId: '',
  running: false,
  progress: 0,
  message: '',
  error: null,
  cancelRequested: false,
  completedFileName: null,
  completedVersionId: null,
};

/**
 * État réactif unique de la coque UI v2 (aligné sur `shell_ui.rs`).
 * Le moteur Rust reste l'autorité métier et de persistance.
 */
export class AppState {
  data = $state<BootstrapData | null>(null);
  connection = $state<BridgeConnection>('connecting');
  screen = $state<ScreenId>('editing_studio');
  lastNativeScreen = $state<ScreenId>('home');
  browserReturnScreen = $state<ScreenId>('editing_studio');
  studioView = $state<string>('montage_video');
  studioViewOverrides = $state<StudioViewOverrides>({});
  /** Document demandé par un agent dans le dossier du panneau ; consommé à l'affichage. */
  activeDossierDocument = $state<string | null>(null);
  openTabs = $state<ScreenId[]>(['editing_studio']);

  // Sidebar (épinglée + ouverture temporaire au survol 180 ms)
  sidebarOpen = $state(true);
  sidebarHoverOpen = $state(false);
  sidebarHoverSuppressed = $state(false);
  sidebarSearchOpen = $state(false);
  sidebarSearchQuery = $state('');
  windowMaximized = $state(false);
  windowFullscreen = $state(false);
  projectsExpanded = $state(true);
  archivedExpanded = $state(false);

  // Barre d'activité (style VS Code : bottom | side | top | hidden)
  activityBarPosition = $state<ActivityBarPosition>('bottom');
  activityDrawer = $state<ActivityDrawerId>('studio');
  activityBarHiddenDrawers = $state<ActivityDrawerId[]>([]);
  activityBarShowBadges = $state(true);
  drawerScrollPositions = $state<Record<ActivityDrawerId, number>>({
    studio: 0,
    projects: 0,
    agents: 0,
    workspaces: 0,
    activity: 0,
  });

  // Panneau de travail partagé (défaut 500px droite / 300px bas, aligné egui)
  workPanelVisible = $state(false);
  workPanelDock = $state<DockSide>('right');
  workPanelExpanded = $state(false);
  workPanelWidth = $state(500);
  workPanelHeight = $state(300);
  workPanelOpenTabs = $state<string[]>(['home', 'dossier']);
  workPanelActiveTab = $state<string>('home');
  panelViewUsage = $state<Record<string, number>>({});

  // Données live partagées (Copilote, Dossier, Diagnostics, Rendu)
  homeSummary = $state<HomeSummary | null>(null);
  dossierList = $state<DossierSummary[]>([]);
  dossierView = $state<DossierView | null>(null);
  dossierLoading = $state(false);
  dossierError = $state<string | null>(null);
  diagnostics = $state<SystemDiagnostics | null>(null);
  renderStatus = $state<RenderStatus>({ ...EMPTY_RENDER });

  // Popovers, modales, toasts
  popover = $state<PopoverState | null>(null);
  createModalOpen = $state(false);
  commandPaletteOpen = $state(false);
  createTitle = $state('');
  createPreview = $state<Record<string, unknown> | null>(null);
  createBusy = $state(false);
  syncingDrive = $state(false);
  driveProbeResult = $state<string | null>(null);
  toast = $state<{ kind: ToastKind; text: string } | null>(null);
  workPanelMedia = $state<{ path: string; name: string; kind: 'video' | 'image' | 'audio' | 'file' } | null>(null);
  agentMessages = $state<AgentMessageEntry[]>([]);
  projectsScreenTab = $state<'projects' | 'media' | 'import'>('projects');

  private toastTimer: number | null = null;
  private layoutTimer: number | null = null;
  private sidebarHoverTimer: number | null = null;
  private contextHoverOpenTimer: number | null = null;
  private contextHoverCloseTimer: number | null = null;
  private started = false;
  private projectChangeListeners = new Set<(projectId: string) => void>();

  get isStudio(): boolean {
    return this.screen === 'editing_studio';
  }

  get isBrowser(): boolean {
    return this.screen === 'browser';
  }

  get editingViewActive(): boolean {
    return this.isStudio && EDITING_EXPORT_VIEWS.has(this.studioView);
  }

  get effectiveDock(): DockSide {
    return isFixedRightDock(this.screen) ? 'right' : this.workPanelDock;
  }

  get activeProject() {
    return this.data?.activeProject ?? { projectId: '', folderId: '', title: '', draftId: '' };
  }

  get activeProjectRow(): ProjectRow | null {
    const pid = this.activeProject.projectId;
    if (!pid) return null;
    return (
      this.activeProjects.find((p) => p.project_id === pid) ??
      this.archivedProjects.find((p) => p.project_id === pid) ??
      null
    );
  }

  get activeProjects(): ProjectRow[] {
    return this.data?.projects.active ?? [];
  }

  get archivedProjects(): ProjectRow[] {
    return this.data?.projects.archived ?? [];
  }

  get currentProjectOverrides(): Record<string, boolean> {
    const key = this.activeProject.projectId || '_global';
    return this.studioViewOverrides[key] ?? {};
  }

  get hasStudioViewOverrides(): boolean {
    return Object.keys(this.currentProjectOverrides).length > 0;
  }

  isStudioViewVisible(viewId: string): boolean {
    const overrides = this.currentProjectOverrides;
    if (Object.hasOwn(overrides, viewId)) return overrides[viewId];
    return true;
  }

  studioViewStatusLabel(viewId: string): string {
    const overrides = this.currentProjectOverrides;
    if (Object.hasOwn(overrides, viewId)) {
      return overrides[viewId] ? 'Affichée manuellement' : 'Masquée manuellement';
    }
    const avail = (this.data as { studioViewAvailability?: Record<string, { available?: boolean; reason?: string }> } | null)
      ?.studioViewAvailability?.[viewId];
    if (avail) {
      return avail.reason || (avail.available ? 'Disponible' : 'Indisponible');
    }
    return 'Règle automatique · visible';
  }

  get visibleStudioViews() {
    return STUDIO_VIEWS.filter((view) => this.isStudioViewVisible(view.id));
  }

  isActivityDrawerVisible(drawerId: ActivityDrawerId): boolean {
    return !this.activityBarHiddenDrawers.includes(drawerId);
  }

  get visibleActivityDrawers(): ActivityDrawerId[] {
    return ACTIVITY_DRAWER_ORDER.filter((id) => this.isActivityDrawerVisible(id));
  }

  applyActivityBarLayout(ab?: Partial<ActivityBarState> | null): void {
    if (!ab || typeof ab !== 'object') return;
    if (typeof ab.position === 'string' && isActivityBarPosition(ab.position)) {
      this.activityBarPosition = ab.position;
    }
    if (Array.isArray(ab.hiddenDrawers)) {
      const validHidden = ab.hiddenDrawers.filter(
        (id): id is ActivityDrawerId => typeof id === 'string' && isActivityDrawerId(id),
      );
      this.activityBarHiddenDrawers =
        validHidden.length >= ACTIVITY_DRAWER_ORDER.length
          ? validHidden.filter((id) => id !== 'studio')
          : validHidden;
    }
    if (typeof ab.showBadges === 'boolean') {
      this.activityBarShowBadges = ab.showBadges;
    }
    if (
      typeof ab.activeDrawer === 'string' &&
      isActivityDrawerId(ab.activeDrawer) &&
      !this.activityBarHiddenDrawers.includes(ab.activeDrawer)
    ) {
      this.activityDrawer = ab.activeDrawer;
    } else if (!this.isActivityDrawerVisible(this.activityDrawer)) {
      this.activityDrawer = this.visibleActivityDrawers[0] ?? 'studio';
    }
  }

  setActivityBarPosition(position: ActivityBarPosition): void {
    this.activityBarPosition = position;
    this.closePopover();
    this.persistLayout();
  }

  selectActivityDrawer(drawer: ActivityDrawerId, fromActivityBar = false): void {
    if (!this.isActivityDrawerVisible(drawer)) {
      this.activityBarHiddenDrawers = this.activityBarHiddenDrawers.filter((id) => id !== drawer);
    }
    if (
      fromActivityBar &&
      this.activityBarPosition === 'side' &&
      this.sidebarOpen &&
      this.activityDrawer === drawer
    ) {
      this.toggleSidebar();
      return;
    }
    this.activityDrawer = drawer;
    this.sidebarOpen = true;
    this.sidebarHoverOpen = false;
    this.sidebarHoverSuppressed = false;
    this.persistLayout();
  }

  toggleActivityDrawerVisibility(drawer: ActivityDrawerId): void {
    const currentlyVisible = this.isActivityDrawerVisible(drawer);
    if (currentlyVisible) {
      if (this.visibleActivityDrawers.length <= 1) {
        this.notify('info', 'Au moins un tiroir doit rester visible.');
        return;
      }
      this.activityBarHiddenDrawers = [...this.activityBarHiddenDrawers, drawer];
      if (this.activityDrawer === drawer) {
        this.activityDrawer = this.visibleActivityDrawers[0] ?? 'studio';
      }
    } else {
      this.activityBarHiddenDrawers = this.activityBarHiddenDrawers.filter((id) => id !== drawer);
    }
    this.persistLayout();
  }

  setActivityBarShowBadges(show: boolean): void {
    this.activityBarShowBadges = show;
    this.persistLayout();
  }

  resetActivityBar(): void {
    this.activityBarPosition = 'bottom';
    this.activityDrawer = 'studio';
    this.activityBarHiddenDrawers = [];
    this.activityBarShowBadges = true;
    this.persistLayout();
    this.notify('success', 'Barre d’activité réinitialisée.');
  }

  get unresolvedIssueCount(): number {
    return this.homeSummary?.counts.unresolvedIssues ?? 0;
  }

  get renderBadgeKind(): 'none' | 'active' | 'error' {
    if (this.renderStatus.error) return 'error';
    if (this.renderStatus.running || this.renderStatus.completedFileName) return 'active';
    return 'none';
  }

  get driveReady(): boolean {
    const detection = this.data?.drive.detection;
    return Boolean(detection?.api_v3_token_present || detection?.configured_root_accessible);
  }

  get driveStatusTone(): 'syncing' | 'error' | 'warning' | 'ready' | 'idle' {
    if (this.syncingDrive) return 'syncing';
    if (!this.driveReady) return 'idle';
    const ps = this.data?.drive.projectState as
      | { conflict_count?: number; pending_proposals?: number; last_error?: string; auto_sync?: boolean }
      | null
      | undefined;
    const det = this.data?.drive.detection as
      | { fallback_active?: boolean; error?: string }
      | null
      | undefined;
    if ((ps?.conflict_count ?? 0) > 0 || det?.error || ps?.last_error) return 'error';
    if ((ps?.pending_proposals ?? 0) > 0 || det?.fallback_active) return 'warning';
    return 'ready';
  }

  get driveLabel(): string {
    if (this.syncingDrive) return 'Drive · Sync…';
    if (!this.driveReady) return 'Drive · Configurer';
    const ps = this.data?.drive.projectState as
      | { conflict_count?: number; pending_proposals?: number; last_error?: string; auto_sync?: boolean }
      | null
      | undefined;
    const det = this.data?.drive.detection as
      | { fallback_active?: boolean; error?: string }
      | null
      | undefined;
    const conflicts = ps?.conflict_count ?? 0;
    if (conflicts > 0) return `Drive · ${conflicts} conflit`;
    const proposals = ps?.pending_proposals ?? 0;
    if (proposals > 0) return `Drive · ${proposals} prop.`;
    if (det?.error || ps?.last_error) return 'Drive · Attention';
    if (det?.fallback_active) return 'Drive · Secours';
    if (ps?.auto_sync === false) return 'Drive · Manuel';
    return 'Drive · À jour';
  }

  get currentScreenMeta(): { label: string; icon: string } {
    return screenMeta(this.screen);
  }

  onProjectChanged(listener: (projectId: string) => void): () => void {
    this.projectChangeListeners.add(listener);
    return () => this.projectChangeListeners.delete(listener);
  }

  init(): void {
    if (this.started) return;
    this.started = true;
    void import('./browser.svelte')
      .then(({ browser }) => browser.init())
      .catch((error: unknown) => console.error('Initialisation du navigateur impossible.', error));
    bridge.onStatus((status) => {
      this.connection = status;
    });
    bridge.onEvent((event, payload) => this.handlePushEvent(event, payload));
    // En mode automatique, Windows peut changer de thème pendant que le logiciel est ouvert.
    window
      .matchMedia('(prefers-color-scheme: dark)')
      .addEventListener('change', () => this.applyTheme());
    bridge.connect();
    void this.bootstrap();
  }

  async bootstrap(): Promise<void> {
    try {
      const snapshot = await bridge.call<BootstrapData>('app.bootstrap');
      const prevPid = this.data?.activeProject.projectId ?? '';
      this.data = snapshot;
      const initialScreen = snapshot.navigation?.activeScreen ?? 'editing_studio';
      this.screen = isScreenId(initialScreen) ? initialScreen : 'editing_studio';
      if (this.screen === 'browser') {
        this.cancelSidebarHoverClose();
        this.sidebarOpen = false;
        this.sidebarHoverOpen = false;
        this.sidebarHoverSuppressed = true;
      }
      this.studioView = snapshot.navigation?.activeStudioView || 'montage_video';
      if (!this.openTabs.includes(this.screen)) {
        this.openTabs = [...this.openTabs, this.screen];
      }
      if (snapshot.layout) {
        this.workPanelVisible = Boolean(snapshot.layout.panelVisible);
        this.workPanelDock = snapshot.layout.panelDock === 'bottom' ? 'bottom' : 'right';
        this.workPanelExpanded = Boolean(snapshot.layout.panelExpanded);
        this.workPanelWidth = Math.min(840, Math.max(330, snapshot.layout.panelWidth || 500));
        this.workPanelHeight = Math.min(660, Math.max(170, snapshot.layout.panelHeight || 300));
        this.applyActivityBarLayout(snapshot.layout.activityBar);
      }
      if (snapshot.studioViewOverrides && typeof snapshot.studioViewOverrides === 'object') {
        this.studioViewOverrides = snapshot.studioViewOverrides;
      }
      if (snapshot.renderStatus) {
        this.renderStatus = snapshot.renderStatus;
      }
      this.applyTheme();
      this.syncActivityDrawerToScreen();
      const nextPid = snapshot.activeProject.projectId;
      void this.refreshHomeSummary();
      void this.refreshDiagnostics();
      if (nextPid && nextPid !== prevPid) {
        for (const fn of this.projectChangeListeners) fn(nextPid);
      }
    } catch (error) {
      this.notify('error', error instanceof Error ? error.message : 'Connexion au pont Rust impossible.');
    }
  }

  async refreshHomeSummary(): Promise<void> {
    try {
      this.homeSummary = await bridge.call<HomeSummary>('home.summary', {
        projectId: this.activeProject.projectId,
      });
    } catch {
      // Non bloquant
    }
  }

  async refreshDiagnostics(): Promise<void> {
    try {
      this.diagnostics = await bridge.call<SystemDiagnostics>('system.diagnostics');
    } catch {
      // Non bloquant
    }
  }

  async loadDossierList(): Promise<void> {
    return loadDossierListAction(this);
  }

  async loadDossier(folderId?: string): Promise<void> {
    return loadDossierAction(this, folderId);
  }

  private handlePushEvent(event: string, payload: unknown): void {
    applyShellPushEvent(this, event, payload);
  }

  syncActivityDrawerToScreen(): void {
    const targetDrawer = drawerForScreen(this.screen);
    if (targetDrawer && this.isActivityDrawerVisible(targetDrawer)) {
      this.activityDrawer = targetDrawer;
    }
  }

  applyTheme(): void {
    if (!this.data) return;
    const preference = this.data.settings.appearance;
    const effective =
      preference === 'auto'
        ? window.matchMedia('(prefers-color-scheme: dark)').matches
          ? 'dark'
          : 'light'
        : preference;
    document.documentElement.setAttribute('data-theme', effective);
    document.documentElement.setAttribute('data-density', this.data.settings.density || 'standard');
  }

  notify(kind: ToastKind, text: string): void {
    this.toast = { kind, text };
    if (this.toastTimer !== null) window.clearTimeout(this.toastTimer);
    this.toastTimer = window.setTimeout(() => {
      this.toast = null;
    }, 3400);
  }

  // ── Navigation ─────────────────────────────────────────────────────────────
  openScreen(screen: string): void {
    if (!isScreenId(screen)) return;
    if (screen === 'import') {
      this.openProjectsTab('import');
      return;
    }
    if (screen === 'browser') {
      if (this.screen !== 'browser') this.browserReturnScreen = this.screen;
      this.cancelSidebarHoverClose();
      this.sidebarOpen = false;
      this.sidebarHoverOpen = false;
      this.sidebarHoverSuppressed = true;
    }
    if (screen !== 'browser' && screen !== 'editing_studio') {
      this.lastNativeScreen = screen;
    }
    this.screen = screen;
    if (!this.openTabs.includes(screen)) this.openTabs = [...this.openTabs, screen];
    this.syncActivityDrawerToScreen();
    this.closePopover();
    this.bumpPanelUsage(screen);
    void bridge.call('navigation.set_screen', { screen }).catch(() => undefined);
  }

  openProjectsTab(tab: 'projects' | 'media' | 'import'): void {
    this.projectsScreenTab = tab;
    this.openScreen('projects');
  }

  openStudioView(viewId: string): void {
    this.studioView = viewId;
    this.screen = 'editing_studio';
    if (!this.openTabs.includes('editing_studio')) {
      this.openTabs = [...this.openTabs, 'editing_studio'];
    }
    this.syncActivityDrawerToScreen();
    this.closePopover();
    void bridge.call('navigation.set_studio_view', { view: viewId }).catch(() => undefined);
  }

  closeTab(screen: ScreenId): void {
    const index = this.openTabs.indexOf(screen);
    if (index < 0) return;
    const next = this.openTabs.filter((tab) => tab !== screen);
    this.openTabs = next.length > 0 ? next : ['home'];
    if (this.screen === screen) {
      this.screen = this.openTabs[Math.min(index, this.openTabs.length - 1)];
      this.syncActivityDrawerToScreen();
      void bridge.call('navigation.set_screen', { screen: this.screen }).catch(() => undefined);
    }
  }

  toggleBrowser(): void {
    this.openScreen(this.isBrowser ? this.browserReturnScreen || 'editing_studio' : 'browser');
  }

  switchNative(): void {
    this.openScreen(this.lastNativeScreen || 'home');
  }

  // ── Sidebar (clic épingle + survol temporaire 180 ms) ──────────────────────
  toggleSidebar(): void {
    this.cancelSidebarHoverClose();
    if (this.sidebarOpen) {
      this.sidebarOpen = false;
      this.sidebarHoverOpen = false;
      this.sidebarHoverSuppressed = true;
    } else {
      this.sidebarOpen = true;
      this.sidebarHoverOpen = false;
      this.sidebarHoverSuppressed = false;
    }
  }

  onSidebarToggleEnter(): void {
    this.cancelSidebarHoverClose();
    if (!this.sidebarOpen && !this.sidebarHoverSuppressed) {
      this.sidebarHoverOpen = true;
    }
  }

  onSidebarToggleLeave(): void {
    this.sidebarHoverSuppressed = false;
    this.scheduleSidebarHoverClose();
  }

  onSidebarOverlayEnter(): void {
    this.cancelSidebarHoverClose();
  }

  onSidebarOverlayLeave(): void {
    this.scheduleSidebarHoverClose();
  }

  private cancelSidebarHoverClose(): void {
    if (this.sidebarHoverTimer !== null) {
      window.clearTimeout(this.sidebarHoverTimer);
      this.sidebarHoverTimer = null;
    }
  }

  private scheduleSidebarHoverClose(): void {
    if (this.sidebarOpen || !this.sidebarHoverOpen) return;
    this.cancelSidebarHoverClose();
    this.sidebarHoverTimer = window.setTimeout(() => {
      this.sidebarHoverOpen = false;
      this.sidebarHoverTimer = null;
    }, 180);
  }

  openProjectsSidebar(): void {
    if (!this.isActivityDrawerVisible('projects')) {
      this.activityBarHiddenDrawers = this.activityBarHiddenDrawers.filter((id) => id !== 'projects');
    }
    this.activityDrawer = 'projects';
    this.sidebarOpen = true;
    this.sidebarHoverOpen = false;
    this.projectsExpanded = true;
    this.closePopover();
    this.persistLayout();
  }

  toggleSearch(): void {
    if (this.activityDrawer !== 'projects') {
      this.openProjectsSidebar();
      this.sidebarSearchOpen = true;
      return;
    }
    this.sidebarSearchOpen = !this.sidebarSearchOpen;
    if (!this.sidebarSearchOpen) this.sidebarSearchQuery = '';
  }

  clearAllSearches(): void {
    this.sidebarSearchQuery = '';
    this.sidebarSearchOpen = false;
    this.closePopover();
    void bridge.call('search.clear_all', {}).catch(() => undefined);
    this.notify('info', 'Toutes les recherches ont été effacées.');
  }

  // ── Visibilité des vues du Studio (persistée SQLite) ───────────────────────
  async toggleStudioView(viewId: string): Promise<void> {
    return toggleStudioViewAction(this, viewId);
  }

  async resetStudioViews(): Promise<void> {
    return resetStudioViewsAction(this);
  }

  // ── Panneau de travail partagé ─────────────────────────────────────────────
  private bumpPanelUsage(id: string): void {
    this.panelViewUsage = {
      ...this.panelViewUsage,
      [id]: (this.panelViewUsage[id] ?? 0) + 1,
    };
  }

  persistLayout(): void {
    if (this.layoutTimer !== null) window.clearTimeout(this.layoutTimer);
    this.layoutTimer = window.setTimeout(() => {
      this.layoutTimer = null;
      void bridge
        .call('layout.update', {
          panelVisible: this.workPanelVisible,
          panelDock: this.workPanelDock,
          panelExpanded: this.workPanelExpanded,
          panelWidth: Math.round(this.workPanelWidth),
          panelHeight: Math.round(this.workPanelHeight),
          activityBar: {
            position: this.activityBarPosition,
            activeDrawer: this.activityDrawer,
            hiddenDrawers: [...this.activityBarHiddenDrawers],
            showBadges: this.activityBarShowBadges,
          },
        })
        .catch(() => undefined);
    }, 160);
  }

  toggleWorkPanelDock(dock: DockSide): void {
    if (this.isBrowser) return;
    if (isFixedRightDock(this.screen)) {
      if (dock !== 'right') return;
      this.workPanelVisible = !this.workPanelVisible;
      if (!this.workPanelVisible) this.workPanelExpanded = false;
    } else if (this.workPanelDock === dock) {
      this.workPanelVisible = !this.workPanelVisible;
      if (!this.workPanelVisible) this.workPanelExpanded = false;
    } else {
      this.workPanelDock = dock;
      this.workPanelVisible = true;
      this.workPanelExpanded = false;
    }
    if (this.workPanelVisible) {
      if (this.workPanelActiveTab === 'dossier') void this.loadDossier();
      if (this.workPanelActiveTab === 'home') void this.refreshHomeSummary();
      if (this.workPanelActiveTab === 'ports') void this.refreshDiagnostics();
    }
    this.persistLayout();
  }

  openWorkPanelTab(tabId: string): void {
    if (this.isBrowser) this.openScreen(this.browserReturnScreen || 'editing_studio');
    if (!this.workPanelOpenTabs.includes(tabId)) {
      this.workPanelOpenTabs = [...this.workPanelOpenTabs, tabId];
    }
    this.workPanelActiveTab = tabId;
    this.workPanelVisible = true;
    this.closePopover();
    this.bumpPanelUsage(tabId);
    if (tabId === 'dossier') {
      void this.loadDossierList();
      void this.loadDossier();
    } else if (tabId === 'home') {
      void this.refreshHomeSummary();
    } else if (tabId === 'ports') {
      void this.refreshDiagnostics();
    }
    this.persistLayout();
  }

  closeWorkPanelTab(tabId: string): void {
    const next = this.workPanelOpenTabs.filter((id) => id !== tabId);
    if (next.length === 0) {
      this.closeWorkPanel();
      return;
    }
    this.workPanelOpenTabs = next;
    if (this.workPanelActiveTab === tabId) {
      this.workPanelActiveTab = next[0];
    }
  }

  toggleWorkPanel(): void {
    this.closePopover();
    this.workPanelVisible = !this.workPanelVisible;
    if (!this.workPanelVisible) this.workPanelExpanded = false;
    if (this.workPanelVisible && this.workPanelActiveTab === 'dossier') {
      void this.loadDossier();
    }
    this.persistLayout();
  }

  toggleWorkPanelExpanded(): void {
    if (!this.workPanelVisible) this.workPanelVisible = true;
    this.workPanelExpanded = !this.workPanelExpanded;
    this.persistLayout();
  }

  closeWorkPanel(): void {
    this.workPanelVisible = false;
    this.workPanelExpanded = false;
    this.persistLayout();
  }

  resizeWorkPanel(size: number): void {
    if (this.effectiveDock === 'right') {
      this.workPanelWidth = Math.min(840, Math.max(330, Math.round(size)));
    } else {
      this.workPanelHeight = Math.min(660, Math.max(170, Math.round(size)));
    }
    this.persistLayout();
  }

  // ── Popovers & hover-peek Contexte actif (220 ms) ──────────────────────────
  onContextTriggerEnter(anchor: HTMLElement): void {
    this.cancelContextHoverClose();
    if (this.contextHoverOpenTimer !== null) window.clearTimeout(this.contextHoverOpenTimer);
    this.contextHoverOpenTimer = window.setTimeout(() => {
      this.contextHoverOpenTimer = null;
      if (this.popover?.kind !== 'context') {
        this.openPopover('context', anchor, null, true);
      }
    }, 220);
  }

  onContextTriggerLeave(): void {
    this.cancelContextHoverOpen();
    this.scheduleContextHoverClose();
  }

  onContextPopoverEnter(): void {
    this.cancelContextHoverClose();
  }

  onContextPopoverLeave(): void {
    this.scheduleContextHoverClose();
  }

  cancelContextHoverOpen(): void {
    if (this.contextHoverOpenTimer !== null) {
      window.clearTimeout(this.contextHoverOpenTimer);
      this.contextHoverOpenTimer = null;
    }
  }

  cancelContextHoverClose(): void {
    if (this.contextHoverCloseTimer !== null) {
      window.clearTimeout(this.contextHoverCloseTimer);
      this.contextHoverCloseTimer = null;
    }
  }

  private scheduleContextHoverClose(): void {
    if (this.popover?.kind !== 'context' || !this.popover?.transient) return;
    this.cancelContextHoverClose();
    this.contextHoverCloseTimer = window.setTimeout(() => {
      this.contextHoverCloseTimer = null;
      if (this.popover?.kind === 'context' && this.popover?.transient) {
        this.popover = null;
      }
    }, 220);
  }

  openPopover(
    kind: PopoverKind,
    anchor: HTMLElement,
    extra: PopoverState['extra'] = null,
    forceOpen = false,
    align?: 'start' | 'end',
  ): void {
    const current = this.popover;
    if (
      !forceOpen &&
      current &&
      current.kind === kind &&
      !current.transient &&
      (!extra || current.extra?.id === extra.id)
    ) {
      this.closePopover();
      return;
    }
    const rect = anchor.getBoundingClientRect();
    const resolvedAlign = align ?? (this.isRightAligned(kind) ? 'end' : 'start');
    this.popover = {
      kind,
      left: Math.max(8, Math.min(rect.left, window.innerWidth - 280)),
      right: Math.max(8, window.innerWidth - rect.right),
      top: Math.min(rect.bottom + 6, window.innerHeight - 140),
      align: resolvedAlign,
      anchorTop: rect.top,
      anchorBottom: rect.bottom,
      anchorLeft: rect.left,
      anchorRight: rect.right,
      extra,
      transient: forceOpen,
    };
  }

  openPopoverAtPoint(
    kind: PopoverKind,
    x: number,
    y: number,
    extra: PopoverState['extra'] = null,
    align: 'start' | 'end' = 'start',
  ): void {
    this.popover = {
      kind,
      left: Math.max(8, Math.min(x, window.innerWidth - 260)),
      right: Math.max(8, window.innerWidth - x),
      top: Math.min(y + 4, window.innerHeight - 140),
      align,
      anchorTop: y,
      anchorBottom: y,
      anchorLeft: x,
      anchorRight: x,
      extra,
      transient: false,
    };
  }

  isRightAligned(kind: PopoverKind): boolean {
    return RIGHT_ALIGNED_POPOVERS.includes(kind);
  }

  closePopover(): void {
    this.cancelContextHoverOpen();
    this.cancelContextHoverClose();
    this.popover = null;
  }

  // ── Projets ────────────────────────────────────────────────────────────────
  async activateProject(projectId: string): Promise<void> {
    return activateProjectAction(this, projectId);
  }

  async setProjectArchived(projectId: string, archived: boolean): Promise<void> {
    return setProjectArchivedAction(this, projectId, archived);
  }

  async pickAndOpenMediaInWorkPanel(): Promise<void> {
    return pickAndOpenMediaInWorkPanelAction(this);
  }

  async openMediaInWorkPanel(
    path: string,
    name?: string,
    kind?: 'video' | 'image' | 'audio' | 'file',
  ): Promise<void> {
    return openMediaInWorkPanelAction(this, path, name, kind);
  }

  openProjectFolder(folderId: string): void {
    openProjectFolderAction(this, folderId);
  }

  copyText(text: string, message: string): void {
    void navigator.clipboard?.writeText(text).catch(() => undefined);
    this.closePopover();
    this.notify('info', text ? message : 'Aucune valeur à copier.');
  }

  // ── Réglages ───────────────────────────────────────────────────────────────
  async setAppearance(appearance: Appearance): Promise<void> {
    return setAppearanceAction(this, appearance);
  }

  async setDensity(density: Density): Promise<void> {
    return setDensityAction(this, density);
  }

  async setBrowserRestoreTabs(value: boolean): Promise<void> {
    return setBrowserRestoreTabsAction(this, value);
  }

  async resetLayout(): Promise<void> {
    return resetLayoutAction(this);
  }

  // ── Google Drive ───────────────────────────────────────────────────────────
  async driveProbe(): Promise<void> {
    return driveProbeAction(this);
  }

  async driveSync(): Promise<void> {
    return driveSyncAction(this);
  }

  driveOpen(): void {
    driveOpenAction(this);
  }

  async saveDriveConfig(config: {
    autoSyncEnabled: boolean;
    autoSyncIntervalSecs: number;
    fallbackToDesktop: boolean;
    desktopRootPath: string;
  }): Promise<void> {
    return saveDriveConfigAction(this, config);
  }

  openDataDir(): void {
    void bridge
      .call('system.open_data_dir')
      .catch((error: unknown) =>
        this.notify('error', error instanceof Error ? error.message : 'Ouverture impossible.'),
      );
  }

  async setWindowFullscreen(fullscreen: boolean): Promise<void> {
    try {
      await bridge.call('window.command', {
        action: fullscreen ? 'enter_fullscreen' : 'exit_fullscreen',
      });
      this.windowFullscreen = fullscreen;
    } catch (error) {
      this.notify(
        'error',
        error instanceof Error ? error.message : 'Impossible de modifier le plein écran.',
      );
    }
  }

  quitApp(): void {
    this.closePopover();
    void bridge.call('window.command', { action: 'close' }).catch(() => undefined);
  }

  // ── Création de projet ─────────────────────────────────────────────────────
  openCreateModal(): void {
    this.closePopover();
    this.createModalOpen = true;
    this.createPreview = null;
  }

  closeCreateModal(): void {
    this.createModalOpen = false;
  }

  openCommandPalette(): void {
    this.closePopover();
    this.commandPaletteOpen = true;
  }

  closeCommandPalette(): void {
    this.commandPaletteOpen = false;
  }

  toggleCommandPalette(): void {
    if (this.commandPaletteOpen) this.closeCommandPalette();
    else this.openCommandPalette();
  }

  async previewCreate(): Promise<void> {
    return previewCreateAction(this);
  }

  async confirmCreate(): Promise<void> {
    return confirmCreateAction(this);
  }
}

export const app = new AppState();
