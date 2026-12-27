<script lang="ts">
  import { browser } from '../../lib/browser.svelte';
  import { navigatorActions } from '../../lib/navigatorActions.svelte';
  import type { BrowserExtensionItem } from '../../lib/types';
  import Icon from '../Icon.svelte';

  let {
    onResetPhaseTimer,
  }: {
    onResetPhaseTimer: () => void;
  } = $props();

  let confirmRemoveId = $state<string | null>(null);

  const extensionsState = $derived(
    browser.snapshot?.extensions ?? {
      items: [],
      pendingRestart: false,
      busy: false,
      lastError: null,
    },
  );
  const items = $derived(extensionsState.items);
  const tabsLocked = $derived(navigatorActions.tabsLocked);
  const busy = $derived(extensionsState.busy);

  function sourceBadge(item: BrowserExtensionItem): string {
    return item.source === 'webstore' ? 'Web Store' : 'Local';
  }

  function openWebStore(): void {
    onResetPhaseTimer();
    browser.openUrl('https://chromewebstore.google.com/', false);
  }

  function syncExtensions(): void {
    browser.call('browser.extensions.sync');
  }

  function pickLocal(kind: 'folder' | 'crx'): void {
    browser.call('browser.extensions.pick_local', { kind });
  }

  function toggleEnabled(item: BrowserExtensionItem): void {
    browser.call('browser.extensions.set_enabled', { id: item.id, enabled: !item.enabled });
  }

  function handleRemoveClick(id: string): void {
    if (confirmRemoveId === id) {
      confirmRemoveId = null;
      browser.call('browser.extensions.remove', { id });
    } else {
      confirmRemoveId = id;
    }
  }

  function applyRestart(): void {
    if (tabsLocked) return;
    onResetPhaseTimer();
    browser.call('browser.extensions.apply_restart');
  }
</script>

<div class="zen-drawer-panel" role="region" aria-label="Extensions partagées du profil">
  <div class="zen-section-head">
    <span>EXTENSIONS DU PROFIL</span>
    <div class="zen-head-actions">
      <button
        type="button"
        class="zen-icon-btn"
        title="Synchroniser les extensions Chrome Web Store"
        aria-label="Synchroniser les extensions"
        disabled={busy}
        onclick={syncExtensions}
      >
        ↻
      </button>
      <button
        type="button"
        class="zen-icon-btn"
        title="Revenir aux onglets (Échap)"
        aria-label="Revenir aux onglets"
        onclick={() => {
          browser.railTab = 'tabs';
        }}
      >
        ×
      </button>
    </div>
  </div>

  {#if extensionsState.pendingRestart}
    <div class="zen-ext-restart" role="status">
      <span>Redémarrer le navigateur pour appliquer partout</span>
      <button
        type="button"
        class="zen-mini-btn primary"
        disabled={tabsLocked}
        onclick={applyRestart}
      >
        Appliquer
      </button>
    </div>
  {/if}

  {#if extensionsState.lastError}
    <div class="zen-catalog-alert" role="alert">
      <span>{extensionsState.lastError}</span>
    </div>
  {/if}

  <div class="zen-ext-add-bar" role="group" aria-label="Ajouter une extension">
    <button
      type="button"
      class="zen-mini-btn"
      title="Ouvrir le Chrome Web Store dans la session active"
      onclick={openWebStore}
    >
      Web Store
    </button>
    <button
      type="button"
      class="zen-mini-btn"
      title="Charger un dossier d’extension décompressé (manifest.json)"
      disabled={busy}
      onclick={() => pickLocal('folder')}
    >
      + Dossier
    </button>
    <button
      type="button"
      class="zen-mini-btn"
      title="Importer un paquet Chrome (.crx)"
      disabled={busy}
      onclick={() => pickLocal('crx')}
    >
      + .crx
    </button>
  </div>

  <div class="zen-tabs-scroll">
    {#if items.length === 0}
      <div class="zen-empty-note">
        <span>
          Toute extension installée depuis le Chrome Web Store ou chargée localement est
          automatiquement partagée entre toutes les sessions du profil sans partager les cookies.
        </span>
      </div>
    {:else}
      {#each items as item (item.id)}
        <div
          class="zen-ext-row"
          class:disabled={!item.enabled}
          class:confirming={confirmRemoveId === item.id}
        >
          <div class="zen-ext-meta">
            <strong class="zen-ext-name" title={`${item.name} (${item.id})`}>{item.name}</strong>
            <div class="zen-ext-sub">
              <span class="mono">v{item.version}</span>
              <span class="zen-ext-badge" class:local={item.source !== 'webstore'}>
                {sourceBadge(item)}
              </span>
              {#if item.enabled && !item.loaded}
                <span class="zen-ext-pending-tag" title="Actif au prochain redémarrage">•</span>
              {/if}
            </div>
          </div>

          <div class="zen-ext-actions">
            {#if confirmRemoveId === item.id}
              <button
                type="button"
                class="zen-confirm-del"
                onclick={() => handleRemoveClick(item.id)}
              >
                Suppr ?
              </button>
              <button
                type="button"
                class="zen-icon-btn"
                title="Annuler"
                aria-label="Annuler la suppression"
                onclick={() => {
                  confirmRemoveId = null;
                }}
              >
                ×
              </button>
            {:else}
              <button
                type="button"
                class="zen-ext-toggle"
                class:on={item.enabled}
                role="switch"
                aria-checked={item.enabled}
                aria-label={item.enabled ? `Désactiver ${item.name}` : `Activer ${item.name}`}
                title={item.enabled ? 'Désactiver dans le profil' : 'Activer dans le profil'}
                onclick={() => toggleEnabled(item)}
              >
                <span class="zen-ext-toggle-knob"></span>
              </button>
              <button
                type="button"
                class="zen-icon-btn danger"
                title="Supprimer du profil"
                aria-label={`Supprimer ${item.name}`}
                onclick={() => handleRemoveClick(item.id)}
              >
                <Icon name="trash" size={12} />
              </button>
            {/if}
          </div>
        </div>
      {/each}
    {/if}
  </div>
</div>
