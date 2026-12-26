import { app } from './state.svelte';

export type ViewportTier = 'xl' | 'l' | 'm' | 's';

export type StudioPillarId = 'prepare' | 'edit' | 'motion' | 'audio' | 'review';

export interface StudioPillarSpec {
  id: StudioPillarId;
  label: string;
  shortLabel: string;
  icon: string;
  defaultView: string;
  viewIds: readonly string[];
  tooltip: string;
}

export const STUDIO_PILLARS: readonly StudioPillarSpec[] = [
  {
    id: 'prepare',
    label: 'Préparer',
    shortLabel: 'Prép.',
    icon: 'text',
    defaultView: 'text_audio_workshop',
    viewIds: ['text_audio_workshop', 'script_visuals', 'rhythm'],
    tooltip: 'Script, Visuels et Rythme',
  },
  {
    id: 'edit',
    label: 'Monter',
    shortLabel: 'Mont.',
    icon: 'production',
    defaultView: 'montage_video',
    viewIds: ['montage_video'],
    tooltip: 'Montage vidéo multi-pistes',
  },
  {
    id: 'motion',
    label: 'Motion',
    shortLabel: 'Motion',
    icon: 'timeline',
    defaultView: 'timeline',
    viewIds: ['timeline'],
    tooltip: 'Motion & Vector · Calques 2D/3D · LiveScene',
  },
  {
    id: 'audio',
    label: 'Audio',
    shortLabel: 'Audio',
    icon: 'mic',
    defaultView: 'audio_workshop',
    viewIds: ['audio_workshop'],
    tooltip: 'Console Audio, Voix IA et Autocut',
  },
  {
    id: 'review',
    label: 'Revue',
    shortLabel: 'Revue',
    icon: 'play',
    defaultView: 'video_review',
    viewIds: ['video_review', 'frame_review', 'reference_comparison', 'code_artefacts'],
    tooltip: 'Lecteur vidéo, Frame & Design, Comparaison et Stockage',
  },
];

export interface AppCtxMenuItem {
  id: string;
  label: string;
  shortcut?: string;
  icon?: string;
  danger?: boolean;
  disabled?: boolean;
  separatorBefore?: boolean;
  action: () => void;
}

export interface AppCtxMenuState {
  x: number;
  y: number;
  title?: string;
  items: AppCtxMenuItem[];
}

class WorkspaceLayoutStore {
  viewportWidth = $state(typeof window !== 'undefined' ? window.innerWidth : 1440);
  viewportHeight = $state(typeof window !== 'undefined' ? window.innerHeight : 900);
  contextMenu = $state<AppCtxMenuState | null>(null);
  /** Le panneau latéral change de taille : la page du Navigateur attend la taille finale. */
  panelResizing = $state(false);
  private lastPillarView = $state<Record<StudioPillarId, string>>({
    prepare: 'text_audio_workshop',
    edit: 'montage_video',
    motion: 'timeline',
    audio: 'audio_workshop',
    review: 'video_review',
  });
  private initialized = false;
  private autoCollapsedSidebar = false;
  private cleanupResize: (() => void) | null = null;

  get tier(): ViewportTier {
    const w = this.viewportWidth;
    if (w >= 1600) return 'xl';
    if (w >= 1280) return 'l';
    if (w >= 1024) return 'm';
    return 's';
  }

  get isCompactTier(): boolean {
    return this.tier === 'm' || this.tier === 's';
  }

  get isNarrowTier(): boolean {
    return this.tier === 's';
  }

  /**
   * Prevents the 4th column (WorkPanel / Gouvernance) from crushing the Program Viewer (S6, M21).
   * In Studio below 1500px CSS (or anywhere on M/S tiers), WorkPanel floats cleanly as a dismissible drawer.
   */
  get workPanelAsOverlay(): boolean {
    if (app.workPanelExpanded) return false;
    if (app.effectiveDock === 'bottom') return false;
    if (app.isStudio) return this.viewportWidth < 1500;
    return this.viewportWidth < 1200;
  }

  get activeStudioPillar(): StudioPillarId {
    const v = app.studioView;
    const found = STUDIO_PILLARS.find((p) => p.viewIds.includes(v));
    return found?.id ?? 'edit';
  }

  recordStudioView(viewId: string): void {
    const pillar = STUDIO_PILLARS.find((p) => p.viewIds.includes(viewId));
    if (pillar) {
      this.lastPillarView = { ...this.lastPillarView, [pillar.id]: viewId };
    }
  }

  activatePillar(pillarId: StudioPillarId): void {
    const spec = STUDIO_PILLARS.find((p) => p.id === pillarId);
    if (!spec) return;
    if (app.isStudio && this.activeStudioPillar === pillarId && spec.viewIds.length > 1) {
      const idx = spec.viewIds.indexOf(app.studioView);
      const next = spec.viewIds[(idx + 1) % spec.viewIds.length] ?? spec.defaultView;
      this.recordStudioView(next);
      app.openStudioView(next);
      return;
    }
    const target = this.lastPillarView[pillarId] || spec.defaultView;
    app.openStudioView(target);
  }

  openContextMenu(menu: AppCtxMenuState): void {
    this.contextMenu = menu;
  }

  closeContextMenu(): void {
    this.contextMenu = null;
  }

  init(): () => void {
    if (this.initialized) return () => {};
    this.initialized = true;
    const sync = () => {
      this.viewportWidth = window.innerWidth;
      this.viewportHeight = window.innerHeight;
      // Protect Viewer on narrow/split-screen resize (M21) and restore smoothly when widened back
      if (this.viewportWidth < 1080 && app.isStudio && app.sidebarOpen) {
        this.autoCollapsedSidebar = true;
        app.sidebarOpen = false;
      } else if (this.viewportWidth >= 1200 && this.autoCollapsedSidebar) {
        this.autoCollapsedSidebar = false;
        if (app.isStudio && !app.sidebarOpen) {
          app.sidebarOpen = true;
        }
      }
    };
    sync();
    window.addEventListener('resize', sync);
    this.cleanupResize = () => {
      window.removeEventListener('resize', sync);
      this.initialized = false;
    };
    return () => {
      this.cleanupResize?.();
      this.cleanupResize = null;
    };
  }
}

export const workspaceLayout = new WorkspaceLayoutStore();
