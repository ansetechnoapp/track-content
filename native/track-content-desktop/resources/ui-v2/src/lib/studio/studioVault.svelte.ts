import { bridge } from '../ipc';
import { app } from '../state.svelte';
import { studioCatalog } from './studioCatalog.svelte';

export type VaultProviderId = 'hf' | 'github' | 'b2' | 'edge';

export interface VaultProviderProbe {
  id: VaultProviderId;
  label: string;
  configured: boolean;
  source: 'keyring' | 'env_process' | 'env_user' | 'none';
  maskedHint?: string | null;
}

export interface VaultStatus {
  cache: { totalBytes: number; maxBytes: number; assetCount: number; pinnedCount: number };
  manifest: {
    present: boolean;
    url?: string | null;
    updatedAt?: string | null;
    assetCount: number;
    error?: string | null;
  };
  edge: { url?: string | null };
  providers: VaultProviderProbe[];
}

export interface VaultConfigInput {
  provider?: VaultProviderId;
  token?: string;
  keyId?: string;
  appKey?: string;
  bucketId?: string;
  manifestUrl?: string;
  maxCacheMb?: number;
  edgeUrl?: string;
  delete?: boolean;
}

export type VaultAction = 'sync' | 'prune' | 'backup' | 'push' | 'config';

export function formatVaultBytes(bytes: number): string {
  const mib = bytes / (1024 * 1024);
  if (mib >= 1024) return `${(mib / 1024).toFixed(1).replace('.', ',')} Go`;
  return `${mib < 10 && mib > 0 ? mib.toFixed(1).replace('.', ',') : Math.round(mib)} Mo`;
}

class StudioVaultStore {
  status = $state<VaultStatus | null>(null);
  busy = $state<VaultAction | null>(null);
  error = $state<string | null>(null);
  notice = $state<string | null>(null);

  readonly b2Ready = $derived(
    this.status?.providers.some((p) => p.id === 'b2' && p.configured) ?? false,
  );

  async refresh(): Promise<void> {
    try {
      this.status = await bridge.call<VaultStatus>('studio.vault.status', {
        projectId: app.activeProject?.projectId || undefined,
      });
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
    }
  }

  private async run(action: VaultAction, work: () => Promise<string>): Promise<boolean> {
    if (this.busy) return false;
    this.busy = action;
    this.error = null;
    this.notice = null;
    try {
      this.notice = await work();
      return true;
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
      return false;
    } finally {
      this.busy = null;
    }
  }

  sync(): Promise<boolean> {
    return this.run('sync', async () => {
      const res = await bridge.call<{ assetCount: number; notModified?: boolean }>(
        'studio.vault.sync',
        {},
      );
      await Promise.all([this.refresh(), studioCatalog.search()]);
      return res.notModified
        ? `Manifeste déjà à jour (${res.assetCount} actifs).`
        : `${res.assetCount} actifs dans le manifeste.`;
    });
  }

  prune(): Promise<boolean> {
    return this.run('prune', async () => {
      const res = await bridge.call<{ evictedCount: number; freedBytes: number }>(
        'studio.vault.prune',
        {},
      );
      await Promise.all([this.refresh(), studioCatalog.search()]);
      return res.evictedCount > 0
        ? `${res.evictedCount} actifs purgés, ${formatVaultBytes(res.freedBytes)} libérés.`
        : 'Rien à purger : le cache respecte sa limite.';
    });
  }

  pushManifest(): Promise<boolean> {
    return this.run('push', async () => {
      const res = await bridge.call<{ assetCount: number }>('studio.vault.push_manifest', {});
      await this.refresh();
      return `Manifeste publié sur l'Index Edge (${res.assetCount} actifs).`;
    });
  }

  /** Sans clé B2, contrôle seulement la copie locale : rien ne quitte la machine. */
  backup(): Promise<boolean> {
    const dryRun = !this.b2Ready;
    return this.run('backup', async () => {
      const res = await bridge.call<{ fileName: string; sizeBytes: number }>(
        'studio.vault.backup',
        { dryRun },
      );
      const size = formatVaultBytes(res.sizeBytes);
      return dryRun
        ? `Copie contrôlée (${size}), non envoyée : ajoutez vos clés Backblaze B2.`
        : `Sauvegarde envoyée : ${res.fileName} (${size}).`;
    });
  }

  saveConfig(input: VaultConfigInput): Promise<boolean> {
    return this.run('config', async () => {
      this.status = await bridge.call<VaultStatus>('studio.vault.config', { ...input });
      return input.delete ? 'Clé effacée.' : 'Réglages enregistrés.';
    });
  }
}

export const studioVault = new StudioVaultStore();
