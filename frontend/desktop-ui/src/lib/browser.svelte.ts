import { bridge } from './ipc';
import { app } from './state.svelte';
import type { BrowserPage, BrowserSnapshot, BrowserViewportRect } from './types';

/** Une icône indisponible ne doit pas être redemandée à chaque état. */
const MAX_FAVICON_ATTEMPTS = 3;

export type BrowserRailTab = 'tabs' | 'bookmarks' | 'sessions';

function safeHostname(url: string): string | null {
  try {
    return new URL(url).hostname.toLowerCase();
  } catch {
    return null;
  }
}

interface ViewportPayload {
  mode: 'screen' | 'dock' | 'hidden';
  rect: BrowserViewportRect | null;
  visible: boolean;
  overlayOccluding: boolean;
  occlusionRects: BrowserViewportRect[];
}

export class BrowserStore {
  snapshot = $state<BrowserSnapshot | null>(null);
  railTab = $state<BrowserRailTab>('tabs');
  sessionsPanelOpen = $state(false);
  pendingSessionId = $state<string | null>(null);
  openPageMenuId = $state<number | null>(null);
  dockOverlayOpen = $state(false);
  faviconCache = $state<Record<string, string>>({});
  wakingPageIds = $state<number[]>([]);

  private started = false;
  private snapshotVersion = 0;
  private followUpTimer: number | null = null;
  private pendingSessionTimer: number | null = null;
  private wakingTimers = new Map<number, number>();
  private lastViewportSig = '';
  private pendingViewportFrame: number | null = null;
  private viewportOwner: 'screen' | 'dock' | null = null;
  private viewportInFlight = false;
  private pendingViewportPayload: ViewportPayload | null = null;
  private faviconInFlight = new Set<string>();
  private faviconAttempts = new Map<string, number>();
  private lastSignals: BrowserSnapshot['signals'] | null = null;

  init(): void {
    if (this.started) return;
    this.started = true;
    void this.refresh();
    bridge.onEvent((event, payload) => {
      if (event === 'browser.state.updated' && payload && typeof payload === 'object') {
        this.applySnapshot(payload as BrowserSnapshot);
      }
    });
  }

  private applySnapshot(next: BrowserSnapshot): void {
    this.snapshotVersion += 1;
    this.snapshot = next;
    this.dockOverlayOpen = next.dockOverlayOpen;
    if (this.pendingSessionId !== null) {
      const confirmed =
        this.pendingSessionId === '__principal__'
          ? next.principalView
          : !next.principalView && next.activeSessionId === this.pendingSessionId;
      if (confirmed) {
        this.clearPendingSession();
      }
    }
    if (this.wakingPageIds.length > 0) {
      for (const pageId of [...this.wakingPageIds]) {
        const page = next.pages.find((entry) => entry.id === pageId);
        if (!page || !page.discarded || next.activePageId === pageId) {
          this.clearPageWaking(pageId);
        }
      }
    }
    this.applySignals(next.signals);
    this.syncFavicons(next.pages);
  }

  /** Le premier état reçu sert de référence; un compteur qui recule vient d’un hôte relancé. */
  private applySignals(next: BrowserSnapshot['signals']): void {
    const previous = this.lastSignals;
    this.lastSignals = next;
    if (!previous) return;
    if (next.projectSelector > previous.projectSelector) app.openProjectsSidebar();
    if (next.mediaImported > previous.mediaImported) {
      void import('./studio.svelte')
        .then(({ studio }) =>
          studio.data?.projectId === next.importedProjectId ? studio.refreshHubMedia() : undefined,
        )
        .catch((error: unknown) => console.error('Actualisation des médias impossible.', error));
    }
  }

  private syncFavicons(pages: BrowserPage[]): void {
    const wanted = new Set(pages.map((page) => page.faviconKey).filter((key) => key !== null));
    if (Object.keys(this.faviconCache).some((key) => !wanted.has(key))) {
      this.faviconCache = Object.fromEntries(
        Object.entries(this.faviconCache).filter(([key]) => wanted.has(key)),
      );
    }
    for (const key of this.faviconAttempts.keys()) {
      if (!wanted.has(key)) this.faviconAttempts.delete(key);
    }
    for (const key of wanted) void this.loadFavicon(key);
  }

  private async loadFavicon(key: string): Promise<void> {
    const attempts = this.faviconAttempts.get(key) ?? 0;
    if (this.faviconCache[key] || this.faviconInFlight.has(key) || attempts >= MAX_FAVICON_ATTEMPTS) return;
    this.faviconInFlight.add(key);
    this.faviconAttempts.set(key, attempts + 1);
    try {
      const { dataUrl } = await bridge.call<{ dataUrl: string }>('browser.favicon.get', {
        faviconKey: key,
      });
      if (this.snapshot?.pages.some((page) => page.faviconKey === key)) {
        this.faviconCache = { ...this.faviconCache, [key]: dataUrl };
      }
    } catch {
      // L’initiale du site reste affichée; le prochain état relance la demande.
    } finally {
      this.faviconInFlight.delete(key);
    }
  }

  faviconForPage(page: BrowserPage): string | null {
    return page.faviconKey ? this.faviconCache[page.faviconKey] ?? null : null;
  }

  private markPendingSession(sessionKey: string | null): void {
    this.clearPendingSession();
    if (!sessionKey) return;
    this.pendingSessionId = sessionKey;
    this.pendingSessionTimer = window.setTimeout(() => {
      this.pendingSessionId = null;
      this.pendingSessionTimer = null;
    }, 4_000);
  }

  private clearPendingSession(): void {
    if (this.pendingSessionTimer !== null) {
      window.clearTimeout(this.pendingSessionTimer);
      this.pendingSessionTimer = null;
    }
    this.pendingSessionId = null;
  }

  markPageWaking(pageId: number): void {
    if (pageId < 0) return;
    const prev = this.wakingTimers.get(pageId);
    if (prev !== undefined) window.clearTimeout(prev);
    if (!this.wakingPageIds.includes(pageId)) {
      this.wakingPageIds = [...this.wakingPageIds, pageId];
    }
    const timer = window.setTimeout(() => {
      this.clearPageWaking(pageId);
    }, 8_000);
    this.wakingTimers.set(pageId, timer);
  }

  private clearPageWaking(pageId: number): void {
    const timer = this.wakingTimers.get(pageId);
    if (timer !== undefined) {
      window.clearTimeout(timer);
      this.wakingTimers.delete(pageId);
    }
    if (this.wakingPageIds.includes(pageId)) {
      this.wakingPageIds = this.wakingPageIds.filter((id) => id !== pageId);
    }
  }

  isPageWaking(pageId: number): boolean {
    return this.wakingPageIds.includes(pageId);
  }

  activatePage(pageId: number): void {
    if (pageId < 0) return;
    const page = this.snapshot?.pages.find((entry) => entry.id === pageId);
    if (page?.discarded) {
      this.markPageWaking(pageId);
    }
    this.call('browser.page.activate', { pageId });
  }

  async refresh(): Promise<void> {
    try {
      const next = await bridge.call<BrowserSnapshot>('browser.state');
      this.applySnapshot(next);
    } catch {
      // The Rust host remains the authority; the next bridge refresh retries.
    }
  }

  get overlayOccluding(): boolean {
    return this.dockOverlayOpen;
  }

  /** Place la page Chromium dans l’emplacement affiché; `mode` en devient propriétaire. */
  syncViewport(
    mode: 'screen' | 'dock',
    rect: BrowserViewportRect | null,
    externalOverlayOccluding = false,
    occlusionRects: BrowserViewportRect[] = [],
  ): void {
    this.viewportOwner = mode;
    this.pendingViewportPayload = {
      mode,
      rect,
      visible: rect !== null,
      overlayOccluding: this.overlayOccluding || externalOverlayOccluding,
      occlusionRects,
    };
    this.pendingViewportFrame ??= window.requestAnimationFrame(() => {
      this.pendingViewportFrame = null;
      void this.flushViewport();
    });
  }

  /**
   * Masque aussitôt la page quand son emplacement disparaît. Sans effet si l’autre
   * emplacement l’a déjà reprise : l’ordre de montage et de démontage n’est pas garanti.
   */
  releaseViewport(mode: 'screen' | 'dock'): void {
    if (this.viewportOwner !== mode) return;
    this.viewportOwner = null;
    if (this.pendingViewportFrame !== null) {
      window.cancelAnimationFrame(this.pendingViewportFrame);
      this.pendingViewportFrame = null;
    }
    this.pendingViewportPayload = {
      mode: 'hidden',
      rect: null,
      visible: false,
      overlayOccluding: false,
      occlusionRects: [],
    };
    void this.flushViewport();
  }

  /** Un seul envoi à la fois : deux requêtes simultanées peuvent arriver inversées. */
  private async flushViewport(): Promise<void> {
    if (this.viewportInFlight) return;
    this.viewportInFlight = true;
    while (this.pendingViewportPayload) {
      const payload = this.pendingViewportPayload;
      this.pendingViewportPayload = null;
      const signature = JSON.stringify(payload);
      if (signature === this.lastViewportSig) continue;
      this.lastViewportSig = signature;
      try {
        await bridge.call('browser.viewport.sync', { ...payload });
      } catch {
        // Géométrie non reçue : la prochaine synchronisation doit la renvoyer.
        this.lastViewportSig = '';
      }
    }
    this.viewportInFlight = false;
  }

  call(method: string, params: Record<string, unknown> = {}): void {
    const versionAtCall = this.snapshotVersion;
    void bridge
      .call(method, params)
      .then(() => {
        if (this.snapshotVersion !== versionAtCall) return;
        if (this.followUpTimer !== null) window.clearTimeout(this.followUpTimer);
        this.followUpTimer = window.setTimeout(() => {
          this.followUpTimer = null;
          if (this.snapshotVersion === versionAtCall) {
            void this.refresh();
          }
        }, 200);
      })
      .catch((error: unknown) =>
        app.notify(
          'error',
          error instanceof Error ? error.message : 'Le navigateur n’a pas reçu cette action.',
        ),
      );
  }

  toggleRail(): void {
    this.call('browser.rail.toggle');
  }

  openRailTab(tab: BrowserRailTab): void {
    if (tab === 'sessions') {
      this.openSessionsPanel();
      return;
    }
    this.sessionsPanelOpen = false;
    this.railTab = tab;
    if (this.snapshot?.railCollapsed) {
      this.call('browser.rail.toggle');
    }
  }

  openSessionsPanel(): void {
    this.railTab = 'tabs';
    this.sessionsPanelOpen = true;
    if (this.snapshot?.railCollapsed) {
      this.call('browser.rail.toggle');
    }
  }

  closeSessionsPanel(): void {
    this.sessionsPanelOpen = false;
  }

  toggleSessionsPanel(): void {
    if (this.snapshot?.railCollapsed) {
      this.openSessionsPanel();
      return;
    }
    if (this.railTab !== 'tabs') {
      this.railTab = 'tabs';
      this.sessionsPanelOpen = true;
      return;
    }
    this.sessionsPanelOpen = !this.sessionsPanelOpen;
  }

  selectSession(view: 'principal' | 'session', sessionId?: string): void {
    this.markPendingSession(view === 'principal' ? '__principal__' : sessionId ?? null);
    this.call('browser.session.select', sessionId ? { view, sessionId } : { view });
    this.railTab = 'tabs';
    this.closeTransientMenus();
  }

  detachSession(sessionId: string): void {
    if (!sessionId) return;
    this.markPendingSession(sessionId);
    this.call('browser.session.detach', { sessionId });
    this.railTab = 'tabs';
    this.closeTransientMenus();
  }

  createSession(name: string): boolean {
    const trimmed = name.trim();
    if (!trimmed) return false;
    this.call('browser.session.create', { name: trimmed });
    this.closeTransientMenus();
    return true;
  }

  renameSession(sessionId: string, name: string): boolean {
    const trimmed = name.trim();
    if (!sessionId || !trimmed) return false;
    this.call('browser.session.rename', { sessionId, name: trimmed });
    return true;
  }

  deleteSession(sessionId: string): void {
    if (!sessionId || sessionId === 'default') return;
    if (this.snapshot?.activeSessionId === sessionId || this.pendingSessionId === sessionId) {
      this.markPendingSession('default');
    }
    this.call('browser.session.delete', { sessionId });
  }

  openUrl(url: string, matchHost = false): void {
    const trimmed = url.trim();
    if (!trimmed) return;
    if (matchHost && this.snapshot) {
      const targetHost = safeHostname(trimmed);
      if (targetHost) {
        const sid = this.snapshot.principalView ? null : this.snapshot.activeSessionId;
        const existing = this.snapshot.pages.find((page) => {
          if (sid && page.sessionId !== sid) return false;
          return safeHostname(page.url) === targetHost;
        });
        if (existing) {
          this.activatePage(existing.id);
          this.closeTransientMenus();
          return;
        }
      }
    }
    this.call('browser.nav', { action: 'navigate', url: trimmed });
    this.closeTransientMenus();
  }

  discardPage(pageId: number): void {
    this.call('browser.page.discard', { pageId });
  }

  detachPage(pageId: number): void {
    this.call('browser.page.detach', { pageId });
  }

  reattachPage(pageId: number): void {
    this.call('browser.page.reattach', { pageId });
  }

  closeTransientMenus(): void {
    this.openPageMenuId = null;
  }
}

export const browser = new BrowserStore();
