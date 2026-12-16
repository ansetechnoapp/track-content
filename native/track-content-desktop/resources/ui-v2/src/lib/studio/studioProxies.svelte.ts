import { bridge } from '../ipc';
import { app } from '../state.svelte';
import type { PreviewQuality } from './studioPlayback';

export type ProxyAssetStatus = 'ready' | 'generating' | 'pending' | 'failed' | 'skipped';

export interface ProxyAssetEntry {
  assetId: string;
  sourcePath: string;
  proxyPath: string | null;
  status: ProxyAssetStatus;
  width: number;
  height: number;
  sourceBytes: number;
  proxyBytes: number;
  error: string | null;
}

export interface ProjectProxyStatus {
  projectId: string;
  compositionId: string | null;
  enabled: boolean;
  generating: boolean;
  totalVideoCount: number;
  readyCount: number;
  pendingCount: number;
  failedCount: number;
  skippedCount: number;
  totalProxyBytes: number;
  cacheDir: string;
  items: ProxyAssetEntry[];
}

function normalizeMediaPath(path: string): string {
  return path.replace(/\\/g, '/').trim().toLowerCase();
}

class StudioProxiesStore {
  status = $state<ProjectProxyStatus | null>(null);
  busy = $state(false);
  error = $state<string | null>(null);
  failedProxyPaths = $state<Record<string, true>>({});
  private activeCompositionId: string | undefined = undefined;
  private initialized = false;

  init(): void {
    if (this.initialized) return;
    this.initialized = true;
    bridge.onEvent((eventName, payload) => {
      if (eventName !== 'studio.proxies.updated') return;
      if (!payload || typeof payload !== 'object') return;
      const next = payload as Partial<ProjectProxyStatus>;
      if (typeof next.projectId !== 'string') return;
      if (next.projectId !== app.activeProject.projectId) return;
      this.status = next as ProjectProxyStatus;
    });
  }

  markProxyFailed(proxyPath: string): void {
    if (!proxyPath) return;
    const key = normalizeMediaPath(proxyPath);
    if (this.failedProxyPaths[key]) return;
    this.failedProxyPaths = { ...this.failedProxyPaths, [key]: true };
  }

  async refresh(projectId?: string, compositionId?: string): Promise<void> {
    const pid = projectId ?? app.activeProject.projectId;
    if (compositionId !== undefined) {
      this.activeCompositionId = compositionId;
    }
    if (!pid) {
      this.status = null;
      this.failedProxyPaths = {};
      return;
    }
    if (this.status && this.status.projectId !== pid) {
      this.status = null;
      this.failedProxyPaths = {};
    }
    this.busy = true;
    this.error = null;
    try {
      this.status = await bridge.call<ProjectProxyStatus>('studio.media.proxies.status', {
        projectId: pid,
        compositionId: this.activeCompositionId,
      });
    } catch (err) {
      this.error = err instanceof Error ? err.message : 'Impossible de lire le statut proxy.';
    } finally {
      this.busy = false;
    }
  }

  async setEnabled(enabled: boolean): Promise<void> {
    const pid = app.activeProject.projectId;
    if (!pid) return;
    this.busy = true;
    this.error = null;
    try {
      this.status = await bridge.call<ProjectProxyStatus>('studio.media.proxies.toggle', {
        projectId: pid,
        compositionId: this.activeCompositionId,
        enabled,
      });
    } catch (err) {
      this.error = err instanceof Error ? err.message : 'Impossible de basculer les proxies.';
    } finally {
      this.busy = false;
    }
  }

  async buildAll(): Promise<void> {
    const pid = app.activeProject.projectId;
    if (!pid) return;
    this.busy = true;
    this.error = null;
    try {
      this.status = await bridge.call<ProjectProxyStatus>('studio.media.proxies.build', {
        projectId: pid,
        compositionId: this.activeCompositionId,
      });
    } catch (err) {
      this.error = err instanceof Error ? err.message : 'Impossible de générer les proxies.';
    } finally {
      this.busy = false;
    }
  }

  async cancel(): Promise<void> {
    const pid = app.activeProject.projectId;
    if (!pid) return;
    try {
      this.status = await bridge.call<ProjectProxyStatus>('studio.media.proxies.cancel', {
        projectId: pid,
        compositionId: this.activeCompositionId,
      });
    } catch (err) {
      this.error = err instanceof Error ? err.message : 'Annulation impossible.';
    }
  }

  async clear(): Promise<void> {
    const pid = app.activeProject.projectId;
    if (!pid) return;
    this.busy = true;
    this.error = null;
    try {
      this.status = await bridge.call<ProjectProxyStatus>('studio.media.proxies.clear', {
        projectId: pid,
        compositionId: this.activeCompositionId,
      });
      this.failedProxyPaths = {};
    } catch (err) {
      this.error = err instanceof Error ? err.message : 'Purge proxy impossible.';
    } finally {
      this.busy = false;
    }
  }

  resolvePlaybackPath(sourcePath: string, previewQuality: PreviewQuality): string {
    const st = this.status;
    if (!st || !sourcePath) return sourcePath;
    if (!st.enabled && previewQuality === 'full') return sourcePath;
    const target = normalizeMediaPath(sourcePath);
    const match = st.items.find(
      (item) => item.status === 'ready' && item.proxyPath && normalizeMediaPath(item.sourcePath) === target,
    );
    if (!match?.proxyPath) return sourcePath;
    if (this.failedProxyPaths[normalizeMediaPath(match.proxyPath)]) return sourcePath;
    return match.proxyPath;
  }
}

export const studioProxies = new StudioProxiesStore();
