import { bridge } from './ipc';
import type { HyperframesStateSnapshot, HyperframesViewportRect } from './types';

export class HyperframesStore {
  snapshot = $state<HyperframesStateSnapshot | null>(null);
  private started = false;
  private followUpTimer: number | null = null;

  init(): void {
    void this.refresh();
    if (this.started) return;
    this.started = true;
    bridge.onEvent((event, payload) => {
      if (event === 'hyperframes.state.updated' && payload && typeof payload === 'object') {
        this.snapshot = payload as HyperframesStateSnapshot;
      }
    });
  }

  async refresh(): Promise<void> {
    try {
      this.snapshot = await bridge.call<HyperframesStateSnapshot>('hyperframes.state');
    } catch {
      // The Rust workspace remains authoritative.
    }
  }

  private scheduleFollowUpRefresh(): void {
    if (this.followUpTimer !== null) window.clearTimeout(this.followUpTimer);
    this.followUpTimer = window.setTimeout(() => {
      this.followUpTimer = null;
      void this.refresh();
    }, 100);
  }

  syncViewport(
    visible: boolean,
    rect: HyperframesViewportRect | null,
    overlayOccluding: boolean,
    useSharedErrorFeedback: boolean,
  ): void {
    void bridge.call('hyperframes.viewport.sync', {
      visible,
      rect,
      overlayOccluding,
      useSharedErrorFeedback,
    }).catch(() => undefined);
  }

  startOrRetry(projectId: string): void {
    void bridge
      .call('hyperframes.start', { projectId })
      .then(() => this.scheduleFollowUpRefresh())
      .catch(() => undefined);
  }

  reload(): void {
    void bridge
      .call('hyperframes.reload')
      .then(() => this.scheduleFollowUpRefresh())
      .catch(() => undefined);
  }

  back(): void {
    void bridge
      .call('hyperframes.back')
      .then(() => this.scheduleFollowUpRefresh())
      .catch(() => undefined);
  }

  forward(): void {
    void bridge
      .call('hyperframes.forward')
      .then(() => this.scheduleFollowUpRefresh())
      .catch(() => undefined);
  }
}

export const hyperframes = new HyperframesStore();
