import { bridge } from './ipc';
import type { BrowserSnapshot, BrowserViewportRect } from './types';

export class BrowserStore {
  snapshot = $state<BrowserSnapshot | null>(null);
  sessionMenuOpen = $state(false);
  openPageMenuId = $state<number | null>(null);
  nameEditorOpen = $state(false);
  nameEditorValue = $state('');
  dockOverlayOpen = $state(false);
  showReportDetails = $state(false);
  mediaGalleryModal = $state<{ projectId: string; operationId: string | null } | null>(null);
  private started = false;
  private followUpTimer: number | null = null;

  init(): void {
    if (this.started) return;
    this.started = true;
    void this.refresh();
    bridge.onEvent((event, payload) => {
      if (event === 'browser.state.updated' && payload && typeof payload === 'object') {
        this.snapshot = payload as BrowserSnapshot;
        this.dockOverlayOpen = this.snapshot.dockOverlayOpen;
        if (this.snapshot.pendingSignals.openProjectSelector) {
          window.dispatchEvent(new CustomEvent('track-content-open-project-selector'));
        }
        if (this.snapshot.pendingSignals.openProjectMedia) {
          this.mediaGalleryModal = this.snapshot.pendingSignals.openProjectMedia;
        }
      }
    });
  }

  async refresh(): Promise<void> {
    try {
      this.snapshot = await bridge.call<BrowserSnapshot>('browser.state');
    } catch {
      // The Rust host remains the authority; the next bridge refresh retries.
    }
  }

  get overlayOccluding(): boolean {
    return (
      this.sessionMenuOpen ||
      this.openPageMenuId !== null ||
      this.nameEditorOpen ||
      this.dockOverlayOpen ||
      this.mediaGalleryModal !== null
    );
  }

  syncViewport(
    mode: 'screen' | 'dock' | 'hidden',
    rect: BrowserViewportRect | null,
    visible: boolean,
    externalOverlayOccluding = false,
  ): void {
    void bridge.call('browser.viewport.sync', {
      mode,
      visible,
      rect,
      overlayOccluding: this.overlayOccluding || externalOverlayOccluding,
    }).catch(() => undefined);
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
