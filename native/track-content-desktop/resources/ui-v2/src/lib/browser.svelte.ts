import { bridge } from './ipc';
import type { BrowserSnapshot, BrowserViewportRect } from './types';

function safeHostname(url: string): string | null {
  try {
    return new URL(url).hostname.toLowerCase();
  } catch {
    return null;
  }
}

export class BrowserStore {
  snapshot = $state<BrowserSnapshot | null>(null);
  railTab = $state<'tabs' | 'bookmarks'>('tabs');
  pendingSessionId = $state<string | null>(null);
  sessionMenuOpen = $state(false);
  openPageMenuId = $state<number | null>(null);
  nameEditorOpen = $state(false);
  nameEditorValue = $state('');
  dockOverlayOpen = $state(false);
  showReportDetails = $state(false);
  mediaGalleryModal = $state<{ projectId: string; operationId: string | null } | null>(null);
  private started = false;
  private followUpTimer: number | null = null;
  private pendingSessionTimer: number | null = null;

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
    if (next.pendingSignals.openProjectSelector) {
      window.dispatchEvent(new CustomEvent('track-content-open-project-selector'));
    }
    if (next.pendingSignals.openProjectMedia) {
      this.mediaGalleryModal = next.pendingSignals.openProjectMedia;
    }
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

  async refresh(): Promise<void> {
    try {
      const next = await bridge.call<BrowserSnapshot>('browser.state');
      this.applySnapshot(next);
    } catch {
      // The Rust host remains the authority; the next bridge refresh retries.
    }
  }

  get overlayOccluding(): boolean {
    return this.dockOverlayOpen || this.mediaGalleryModal !== null;
  }

  syncViewport(
    mode: 'screen' | 'dock' | 'hidden',
    rect: BrowserViewportRect | null,
    visible: boolean,
    externalOverlayOccluding = false,
  ): void {
    void bridge
      .call('browser.viewport.sync', {
        mode,
        visible,
        rect,
        overlayOccluding: this.overlayOccluding || externalOverlayOccluding,
      })
      .catch(() => undefined);
  }

  call(method: string, params: Record<string, unknown> = {}): void {
    void bridge
      .call(method, params)
      .then(() => {
        if (this.followUpTimer !== null) window.clearTimeout(this.followUpTimer);
        this.followUpTimer = window.setTimeout(() => {
          this.followUpTimer = null;
          void this.refresh();
        }, 80);
      })
      .catch(() => undefined);
  }

  selectSession(view: 'principal' | 'session', sessionId?: string): void {
    this.markPendingSession(view === 'principal' ? '__principal__' : sessionId ?? null);
    this.call('browser.session.select', sessionId ? { view, sessionId } : { view });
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
      this.markPendingSession('__principal__');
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
          this.call('browser.page.activate', { pageId: existing.id });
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

  startNameEditor(name = ''): void {
    this.nameEditorOpen = true;
    this.nameEditorValue = name;
  }

  closeTransientMenus(): void {
    this.sessionMenuOpen = false;
    this.openPageMenuId = null;
    this.nameEditorOpen = false;
  }
}

export const browser = new BrowserStore();
