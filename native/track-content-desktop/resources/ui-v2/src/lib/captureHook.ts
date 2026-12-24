import { app } from './state.svelte';
import { studio } from './studio.svelte';
import { timelineViewport } from './studio/timelineViewport.svelte';
import { settingsStore } from './settings.svelte';
import { activePlanner } from './activePlanner.svelte';
import { workspaceHub } from './workspaceHub.svelte';
import { workspaceLeases } from './workspaceLeases.svelte';
import type { ActivityBarPosition, ActivityDrawerId, DockSide, PopoverKind, SettingsDashboardTab } from './types';

export interface CaptureStateOptions {
  project?: string;
  screen?: string;
  studioView?: string;
  plannerMode?: 'channel' | 'forge' | 'plan';
  activityDrawer?: ActivityDrawerId;
  activityBarPosition?: ActivityBarPosition;
  projectsTab?: 'projects' | 'media' | 'import';
  sidebarOpen?: boolean;
  workPanelVisible?: boolean;
  workPanelTab?: string;
  workPanelDock?: DockSide;
  workPanelExpanded?: boolean;
  workPanelWidth?: number;
  workPanelHeight?: number;
  leftTab?: string;
  libraryDrawerOpen?: boolean;
  expandedPreviewOpen?: boolean;
  settingsTab?: SettingsDashboardTab;
  theme?: 'light' | 'dark' | 'auto';
  density?: 'standard' | 'compact';
  popover?: PopoverKind | null;
  createModalOpen?: boolean;
  commandPaletteOpen?: boolean;
  workspaceHubTab?: 'account' | 'channels' | 'projects' | null;
  jobsTrayOpen?: boolean;
  clickText?: string | string[];
  clickSelector?: string | string[];
  keepToasts?: boolean;
  settleMs?: number;
}

const POPOVER_ANCHOR_SELECTORS: Partial<Record<PopoverKind, string>> = {
  'app-menu': '.tb-menu-btn',
  'section-selector': '.sb-brand-btn',
  'create-menu': '.sb-primary-btn, .sb-header-actions button[title="Nouveau projet ou montage"]',
  messages: 'button[title="Messages du Studio"], .tb-context-btn, .tb-actions-group > button:nth-of-type(3)',
  'studio-views': '.sb-views-toggle',
  'new-tab': '.tb-add-tab, .tabstrip-add, .tabstrip:not(.hidden) button[title="Ouvrir une vue ou un espace de travail"], .tb-menu-btn',
  drive: '.tb-drive-btn, .tb-actions-group > button:first-of-type',
  context: '.tb-context-btn, .tb-actions-group > button:nth-of-type(3)',
  'work-panel-add': '.tb-wp-add, .tb-panel-cluster > button:first-child, .wp-title-only button',
};

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => window.setTimeout(resolve, ms));
}

function nextFrames(count = 2): Promise<void> {
  return new Promise((resolve) => {
    let remaining = Math.max(1, count);
    const step = () => {
      remaining -= 1;
      if (remaining <= 0) resolve();
      else window.requestAnimationFrame(step);
    };
    window.requestAnimationFrame(step);
  });
}

async function waitLoadingGone(timeoutMs = 4500): Promise<void> {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    const loadingEl = document.querySelector('.visuals-root .empty-state, .ca-empty');
    const text = (loadingEl?.textContent ?? '').trim();
    if (!text.includes('Chargement des visuels') && !text.includes('Analyse du stockage')) {
      break;
    }
    await sleep(80);
  }
  await nextFrames(3);
}

function clickByText(label: string): boolean {
  const needle = label.trim().toLowerCase();
  if (!needle) return false;
  const candidates = Array.from(
    document.querySelectorAll<HTMLElement>('button, [role="tab"], [role="menuitem"], summary'),
  );
  const visible = candidates.filter((el) => {
    const rect = el.getBoundingClientRect();
    return rect.width > 0 && rect.height > 0 && !el.hasAttribute('disabled');
  });
  const exact = visible.find((el) => (el.textContent ?? '').trim().toLowerCase() === needle);
  const partial =
    exact ??
    visible.find((el) => (el.textContent ?? '').trim().toLowerCase().startsWith(needle)) ??
    visible.find((el) => (el.textContent ?? '').trim().toLowerCase().includes(needle));
  if (!partial) return false;
  partial.click();
  return true;
}

function clickBySelector(selector: string): boolean {
  const el = document.querySelector<HTMLElement>(selector);
  if (!el) return false;
  el.click();
  return true;
}

export interface CaptureBridgeApi {
  version: number;
  ready: (timeoutMs?: number) => Promise<boolean>;
  applyState: (opts?: CaptureStateOptions) => Promise<{ ok: boolean; clicked: string[]; warnings: string[] }>;
  getElementRect: (selector: string) => { x: number; y: number; width: number; height: number } | null;
  inspect: () => Record<string, unknown>;
}

declare global {
  interface Window {
    __TC_CAPTURE__?: CaptureBridgeApi;
  }
}

export function installCaptureHook(): void {
  const host = window.location.hostname;
  if (host !== '127.0.0.1' && host !== 'localhost' && host !== '::1') {
    return;
  }

  window.__TC_CAPTURE__ = {
    version: 2,

    async ready(timeoutMs = 15_000): Promise<boolean> {
      const deadline = Date.now() + timeoutMs;
      while (Date.now() < deadline) {
        if (app.data !== null) {
          if (app.screen !== 'editing_studio' || studio.data !== null) {
            break;
          }
        }
        await sleep(80);
      }
      if (document.fonts && typeof document.fonts.ready?.then === 'function') {
        await Promise.race([document.fonts.ready, sleep(1500)]);
      }
      await nextFrames(4);
      return app.data !== null;
    },

    async applyState(opts: CaptureStateOptions = {}) {
      const clicked: string[] = [];
      const warnings: string[] = [];

      // Reset transient overlays unless explicitly requested
      if (opts.commandPaletteOpen !== true) app.commandPaletteOpen = false;
      if (opts.workspaceHubTab === undefined || opts.workspaceHubTab === null) workspaceHub.closeModal();
      if (opts.jobsTrayOpen !== true) workspaceLeases.closeJobsTray();
      if (opts.expandedPreviewOpen !== true) studio.expandedPreviewOpen = false;

      if (opts.theme) {
        const effective =
          opts.theme === 'auto'
            ? window.matchMedia('(prefers-color-scheme: dark)').matches
              ? 'dark'
              : 'light'
            : opts.theme;
        document.documentElement.setAttribute('data-theme', effective);
      }
      if (opts.density) {
        document.documentElement.setAttribute('data-density', opts.density);
      }

      if (opts.project) {
        const needle = opts.project.trim();
        const match =
          app.activeProjects.find((p) => p.project_id === needle || p.folder_id === needle) ??
          app.archivedProjects.find((p) => p.project_id === needle || p.folder_id === needle);
        if (match && match.project_id !== app.activeProject.projectId) {
          await app.activateProject(match.project_id);
          await sleep(200);
        } else if (!match) {
          warnings.push(`project_not_found:${needle}`);
        }
      }

      if (opts.studioView) {
        app.openStudioView(opts.studioView);
      } else if (opts.screen) {
        app.openScreen(opts.screen);
      }

      if (opts.plannerMode) {
        activePlanner.setWorkspaceMode(opts.plannerMode);
      }
      if (opts.activityBarPosition) {
        app.activityBarPosition = opts.activityBarPosition;
      }
      if (opts.activityDrawer) {
        app.selectActivityDrawer(opts.activityDrawer, false);
      }
      if (opts.projectsTab) {
        app.projectsScreenTab = opts.projectsTab;
      }

      if (typeof opts.sidebarOpen === 'boolean') {
        app.sidebarOpen = opts.sidebarOpen;
        app.sidebarHoverOpen = false;
        app.sidebarHoverSuppressed = false;
      }

      if (opts.workPanelVisible === false) {
        app.workPanelVisible = false;
        app.workPanelExpanded = false;
      } else if (opts.workPanelVisible === true || opts.workPanelTab) {
        if (opts.workPanelDock) app.workPanelDock = opts.workPanelDock;
        if (typeof opts.workPanelWidth === 'number') app.workPanelWidth = opts.workPanelWidth;
        if (typeof opts.workPanelHeight === 'number') app.workPanelHeight = opts.workPanelHeight;
        app.openWorkPanelTab(opts.workPanelTab || app.workPanelActiveTab || 'home');
        if (typeof opts.workPanelExpanded === 'boolean') {
          app.workPanelExpanded = opts.workPanelExpanded;
        }
      }

      if (opts.leftTab) {
        studio.leftTab = opts.leftTab;
      }
      if (typeof opts.libraryDrawerOpen === 'boolean') {
        studio.libraryDrawerOpen = opts.libraryDrawerOpen;
      }
      if (typeof opts.expandedPreviewOpen === 'boolean') {
        studio.expandedPreviewOpen = opts.expandedPreviewOpen;
      }
      if (opts.settingsTab) {
        settingsStore.activeTab = opts.settingsTab;
      }
      if (typeof opts.createModalOpen === 'boolean') {
        app.createModalOpen = opts.createModalOpen;
      }
      if (typeof opts.commandPaletteOpen === 'boolean') {
        app.commandPaletteOpen = opts.commandPaletteOpen;
      }
      if (opts.workspaceHubTab) {
        workspaceHub.openModal(opts.workspaceHubTab);
      }
      if (typeof opts.jobsTrayOpen === 'boolean') {
        workspaceLeases.jobsTrayOpen = opts.jobsTrayOpen;
      }

      // Allow AsyncView chunks and async studio stores to load and render
      await sleep(140);
      await nextFrames(4);
      if (opts.studioView === 'script_visuals' || opts.studioView === 'code_artefacts') {
        await waitLoadingGone(4500);
      }

      if (opts.popover === null) {
        app.closePopover();
      } else if (opts.popover) {
        const selector = POPOVER_ANCHOR_SELECTORS[opts.popover];
        const anchor = selector ? document.querySelector<HTMLElement>(selector) : null;
        if (anchor) {
          app.openPopover(opts.popover, anchor);
        } else {
          app.openPopover(opts.popover, document.body);
          warnings.push(`popover_fallback_anchor:${opts.popover}`);
        }
      }

      const selectors = Array.isArray(opts.clickSelector)
        ? opts.clickSelector
        : opts.clickSelector
          ? [opts.clickSelector]
          : [];
      for (const sel of selectors) {
        if (clickBySelector(sel)) {
          clicked.push(`selector:${sel}`);
          await sleep(100);
          await nextFrames(3);
        } else {
          warnings.push(`click_selector_not_found:${sel}`);
        }
      }

      const texts = Array.isArray(opts.clickText)
        ? opts.clickText
        : opts.clickText
          ? [opts.clickText]
          : [];
      for (const label of texts) {
        if (clickByText(label)) {
          clicked.push(`text:${label}`);
          await sleep(100);
          await nextFrames(3);
        } else {
          warnings.push(`click_text_not_found:${label}`);
        }
      }

      if (!opts.keepToasts) {
        app.toast = null;
      }

      await sleep(opts.settleMs ?? 200);
      await nextFrames(3);
      if (!opts.keepToasts) {
        app.toast = null;
        await nextFrames(1);
      }

      return { ok: true, clicked, warnings };
    },

    getElementRect(selector: string) {
      const el = document.querySelector<HTMLElement>(selector);
      if (!el) return null;
      const rect = el.getBoundingClientRect();
      if (rect.width <= 0 || rect.height <= 0) return null;
      return {
        x: Math.max(0, Math.round(rect.x)),
        y: Math.max(0, Math.round(rect.y)),
        width: Math.round(rect.width),
        height: Math.round(rect.height),
      };
    },

    inspect() {
      const landmarkSelectors = [
        '.titlebar',
        '.sidebar',
        '.central-stage',
        '.work-panel',
        '.popover',
        '.studio-timeline',
        '.montage-left',
        '.montage-center',
        '.montage-right',
        '.pc-screen',
      ];
      const landmarks: Record<string, { x: number; y: number; width: number; height: number }> = {};
      for (const sel of landmarkSelectors) {
        const el = document.querySelector<HTMLElement>(sel);
        if (!el) continue;
        const r = el.getBoundingClientRect();
        if (r.width > 0 && r.height > 0) {
          landmarks[sel] = {
            x: Math.round(r.x),
            y: Math.round(r.y),
            width: Math.round(r.width),
            height: Math.round(r.height),
          };
        }
      }
      return {
        screen: app.screen,
        studioView: app.studioView,
        plannerMode: activePlanner.workspaceMode,
        activityDrawer: app.activityDrawer,
        activityBarPosition: app.activityBarPosition,
        activeProject: app.activeProject,
        sidebarOpen: app.sidebarOpen,
        workPanelVisible: app.workPanelVisible,
        workPanelActiveTab: app.workPanelActiveTab,
        workPanelDock: app.effectiveDock,
        workPanelExpanded: app.workPanelExpanded,
        leftTab: studio.leftTab,
        compositionId: studio.activeCompId,
        revision: studio.activeComp?.revision ?? null,
        selectedClipId: studio.selectedClipId,
        selectedClipIds: [...studio.selectedClipIds],
        playheadSec: studio.playheadUs / 1_000_000,
        timelinePxPerSec: timelineViewport.pxPerSec,
        libraryDrawerOpen: studio.libraryDrawerOpen,
        settingsTab: settingsStore.activeTab,
        theme: document.documentElement.getAttribute('data-theme'),
        density: document.documentElement.getAttribute('data-density'),
        viewport: { width: window.innerWidth, height: window.innerHeight },
        landmarks,
      };
    },
  };
}
