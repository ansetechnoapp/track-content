<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from '../../lib/state.svelte';
  import { settingsStore } from '../../lib/settings.svelte';
  import { connectionsHub } from '../../lib/connectionsHub.svelte';
  import {
    formatVaultBytes,
    studioVault,
    type VaultProviderId,
  } from '../../lib/studio/studioVault.svelte';

  const hints: Record<VaultProviderId, string> = {
    hf: '100 Go privés',
    github: 'optionnel',
    b2: '10 Go de sauvegardes',
    edge: 'optionnel',
  };

  let open = $state(false);
  let hfToken = $state('');
  let ghToken = $state('');
  let b2KeyId = $state('');
  let b2AppKey = $state('');
  let b2BucketId = $state('');
  let edgeToken = $state('');
  let edgeUrl = $state('');
  let manifestUrl = $state('');
  let maxCacheMb = $state<number | null>(null);

  const status = $derived(studioVault.status);
  const busy = $derived(studioVault.busy !== null);
  const fillPercent = $derived(
    status ? Math.min(100, (status.cache.totalBytes / Math.max(1, status.cache.maxBytes)) * 100) : 0,
  );

  const plural = (count: number, word: string) => `${count} ${word}${count > 1 ? 's' : ''}`;

  onMount(() => {
    void studioVault.refresh();
  });

  async function saveToken(provider: 'hf' | 'github'): Promise<void> {
    const token = (provider === 'hf' ? hfToken : ghToken).trim();
    if (await studioVault.saveConfig({ provider, token })) {
      if (provider === 'hf') hfToken = '';
      else ghToken = '';
    }
  }

  async function saveB2(): Promise<void> {
    const saved = await studioVault.saveConfig({
      provider: 'b2',
      keyId: b2KeyId.trim() || undefined,
      appKey: b2AppKey.trim() || undefined,
      bucketId: b2BucketId.trim() || undefined,
    });
    if (saved) {
      b2KeyId = '';
      b2AppKey = '';
      b2BucketId = '';
    }
  }

  async function saveEdge(): Promise<void> {
    const token = edgeToken.trim() || undefined;
    const saved = await studioVault.saveConfig({
      provider: token ? 'edge' : undefined,
      token,
      edgeUrl: edgeUrl.trim() || undefined,
    });
    if (saved) {
      edgeToken = '';
      edgeUrl = '';
    }
  }

  async function saveSettings(): Promise<void> {
    const saved = await studioVault.saveConfig({
      manifestUrl: manifestUrl.trim() || undefined,
      maxCacheMb: maxCacheMb ?? undefined,
    });
    if (saved) {
      manifestUrl = '';
      maxCacheMb = null;
    }
  }

  function clearKey(provider: VaultProviderId): void {
    void studioVault.saveConfig({ provider, delete: true });
  }
</script>

<section class="vp" class:open aria-label="Coffre Cloud 0 €">
  <button type="button" class="vp-toggle" aria-expanded={open} onclick={() => (open = !open)}>
    <span class="vp-title">{open ? '▾' : '▸'} Coffre Cloud 0 €</span>
    {#if studioVault.error || status?.manifest.error}
      <span class="vp-usage vp-error">à vérifier</span>
    {:else if status}
      <span class="vp-usage">
        {formatVaultBytes(status.cache.totalBytes)} / {formatVaultBytes(status.cache.maxBytes)}
      </span>
    {/if}
  </button>
  <div
    class="vp-gauge"
    role="progressbar"
    aria-label="Occupation du cache"
    aria-valuemin="0"
    aria-valuemax="100"
    aria-valuenow={Math.round(fillPercent)}
  >
    <div class="vp-gauge-fill" class:full={fillPercent >= 95} style:width="{fillPercent}%"></div>
  </div>

  {#if open}
    {#if status}
      <span class="vp-usage">
        {plural(status.cache.assetCount, 'actif')} · {plural(status.cache.pinnedCount, 'épinglé')}
      </span>
    {/if}
    <div class="vp-actions">
      <button
        type="button"
        class="vp-btn"
        disabled={busy || !(status?.manifest.url || status?.edge.url)}
        title={status?.manifest.url || status?.edge.url
          ? 'Relire le manifeste distant'
          : 'Enregistrez d’abord l’URL du manifeste'}
        onclick={() => void studioVault.sync()}
      >
        {studioVault.busy === 'sync' ? 'Sync…' : 'Sync'}
      </button>
      <button
        type="button"
        class="vp-btn"
        disabled={busy}
        title="Retirer les actifs les moins utilisés au-delà de la limite"
        onclick={() => void studioVault.prune()}
      >
        {studioVault.busy === 'prune' ? 'Purge…' : 'Purger'}
      </button>
      <button
        type="button"
        class="vp-btn"
        disabled={busy}
        title={studioVault.b2Ready
          ? 'Envoyer une copie de la base sur Backblaze B2'
          : 'Contrôler une copie locale (clés B2 absentes)'}
        onclick={() => void studioVault.backup()}
      >
        {studioVault.busy === 'backup' ? 'Copie…' : 'Backup B2'}
      </button>
      <button
        type="button"
        class="vp-btn"
        disabled={busy || !status?.edge.url}
        title={status?.edge.url
          ? 'Publier le manifeste local sur l’Index Edge'
          : 'Enregistrez d’abord l’URL de l’Index Edge'}
        onclick={() => void studioVault.pushManifest()}
      >
        {studioVault.busy === 'push' ? 'Envoi…' : 'Pousser'}
      </button>
    </div>

    {#if studioVault.error}
      <p class="vp-msg vp-error" role="alert">{studioVault.error}</p>
    {:else if status?.manifest.error}
      <p class="vp-msg vp-error" role="alert">{status.manifest.error}</p>
    {:else if studioVault.notice}
      <p class="vp-msg" role="status">{studioVault.notice}</p>
    {/if}

    <details class="vp-keys">
      <summary>Clés & Paramètres Coffre 0 € (Keyring Windows)</summary>
      <div class="vp-keys-body">
        <button
          type="button"
          class="vp-link"
          onclick={() => {
            connectionsHub.setFocusService('hf');
            settingsStore.setTab('connections');
            app.openScreen('settings');
          }}
        >
          Tout gérer dans Paramètres →
        </button>
        {#each status?.providers ?? [] as provider (provider.id)}
          <div class="vp-provider">
            <span class={provider.configured ? 'vp-ok' : 'vp-label'}>
              {provider.label} ({hints[provider.id]}) :
              {provider.configured ? (provider.maskedHint ?? 'configuré') : 'non configuré'}
            </span>
            {#if provider.source === 'keyring'}
              <button
                type="button"
                class="vp-link"
                disabled={busy}
                aria-label="Effacer {provider.label}"
                onclick={() => clearKey(provider.id)}
              >
                Effacer
              </button>
            {/if}
          </div>
        {/each}

        <div class="vp-field">
          <input
            type="password"
            class="vp-input"
            autocomplete="off"
            aria-label="Jeton Hugging Face"
            placeholder="Jeton Hugging Face"
            bind:value={hfToken}
          />
          <button
            type="button"
            class="vp-btn"
            disabled={busy || !hfToken.trim()}
            onclick={() => void saveToken('hf')}
          >
            Enregistrer
          </button>
        </div>
        <div class="vp-field">
          <input
            type="password"
            class="vp-input"
            autocomplete="off"
            aria-label="Jeton GitHub"
            placeholder="Jeton GitHub (dépôts privés)"
            bind:value={ghToken}
          />
          <button
            type="button"
            class="vp-btn"
            disabled={busy || !ghToken.trim()}
            onclick={() => void saveToken('github')}
          >
            Enregistrer
          </button>
        </div>

        <input
          type="password"
          class="vp-input"
          autocomplete="off"
          aria-label="Backblaze keyID"
          placeholder="Backblaze keyID"
          bind:value={b2KeyId}
        />
        <input
          type="password"
          class="vp-input"
          autocomplete="off"
          aria-label="Backblaze applicationKey"
          placeholder="Backblaze applicationKey"
          bind:value={b2AppKey}
        />
        <div class="vp-field">
          <input
            type="password"
            class="vp-input"
            autocomplete="off"
            aria-label="Backblaze bucketId"
            placeholder="Backblaze bucketId"
            bind:value={b2BucketId}
          />
          <button
            type="button"
            class="vp-btn"
            disabled={busy || !(b2KeyId.trim() || b2AppKey.trim() || b2BucketId.trim())}
            onclick={() => void saveB2()}
          >
            Enregistrer
          </button>
        </div>
        <p class="vp-msg">
          La sauvegarde contient toute la base locale, non chiffrée : utilisez un bucket privé.
        </p>

        <input
          type="password"
          class="vp-input"
          autocomplete="off"
          aria-label="Jeton de l'Index Edge"
          placeholder="Jeton Edge (EDGE_ADMIN_TOKEN)"
          bind:value={edgeToken}
        />
        <div class="vp-field">
          <input
            type="url"
            class="vp-input"
            autocomplete="off"
            aria-label="URL de l'Index Edge"
            placeholder={status?.edge.url ?? 'URL Index Edge (*.workers.dev)'}
            bind:value={edgeUrl}
          />
          <button
            type="button"
            class="vp-btn"
            disabled={busy || !(edgeToken.trim() || edgeUrl.trim())}
            onclick={() => void saveEdge()}
          >
            Enregistrer
          </button>
        </div>

        <input
          type="url"
          class="vp-input"
          autocomplete="off"
          aria-label="URL du manifeste catalog-index.v1.json"
          placeholder={status?.manifest.url ?? 'URL du manifeste catalog-index.v1.json'}
          bind:value={manifestUrl}
        />
        <div class="vp-field">
          <input
            type="number"
            class="vp-input"
            min="64"
            max="51200"
            step="64"
            aria-label="Limite du cache en Mo"
            placeholder={status
              ? `Limite du cache : ${Math.round(status.cache.maxBytes / 1048576)} Mo`
              : 'Limite du cache (Mo)'}
            bind:value={maxCacheMb}
          />
          <button
            type="button"
            class="vp-btn"
            disabled={busy || !(manifestUrl.trim() || maxCacheMb)}
            onclick={() => void saveSettings()}
          >
            Enregistrer
          </button>
        </div>
      </div>
    </details>
  {/if}
</section>

<style>
  .vp {
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 6px 12px 8px;
    border-top: 1px solid var(--separator);
    background: var(--bg-panel);
    color: var(--text-primary);
    font-size: 11px;
  }
  /* Ouvert, le Coffre recouvre le catalogue au lieu d'écraser sa grille. */
  .vp.open {
    position: absolute;
    inset: auto 0 0;
    z-index: 2;
    max-height: 100%;
    overflow-y: auto;
  }
  .vp-toggle {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 8px;
    padding: 0;
    border: 0;
    background: transparent;
    color: inherit;
    text-align: left;
    cursor: pointer;
  }
  .vp-keys-body {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .vp-provider {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: space-between;
    gap: 2px 8px;
  }
  .vp-title {
    font-size: 11px;
    font-weight: 600;
  }
  .vp-usage,
  .vp-label,
  .vp-msg {
    color: var(--text-secondary);
  }
  .vp-usage {
    font-size: 10px;
    font-variant-numeric: tabular-nums;
  }
  .vp-gauge {
    flex-shrink: 0;
    height: 4px;
    overflow: hidden;
    border-radius: var(--radius-pill);
    background: var(--bg-surface-hover);
  }
  .vp-gauge-fill {
    height: 100%;
    border-radius: inherit;
    background: var(--accent);
  }
  .vp-gauge-fill.full {
    background: var(--warning);
  }
  .vp-actions {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: 6px;
  }
  .vp-field {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 6px;
  }
  .vp-btn {
    padding: 4px 8px;
    border: 1px solid var(--separator);
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    color: var(--text-primary);
    font-size: 11px;
    white-space: nowrap;
    cursor: pointer;
  }
  .vp-btn:hover:not(:disabled) {
    background: var(--bg-surface-hover);
  }
  .vp-btn:disabled,
  .vp-link:disabled {
    opacity: 0.55;
    cursor: default;
  }
  .vp-link {
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--error);
    font-size: 10.5px;
    cursor: pointer;
  }
  .vp-input {
    width: 100%;
    min-width: 0;
    padding: 4px 6px;
    border: 1px solid var(--separator);
    border-radius: var(--radius-sm);
    background: var(--bg-canvas);
    color: var(--text-primary);
    font-size: 11px;
  }
  .vp-keys summary {
    color: var(--text-secondary);
    cursor: pointer;
  }
  .vp-keys-body {
    padding-top: 6px;
  }
  .vp-msg {
    margin: 0;
    line-height: 1.35;
    overflow-wrap: anywhere;
  }
  .vp-ok {
    color: var(--success);
  }
  .vp-error {
    color: var(--error);
  }
</style>
