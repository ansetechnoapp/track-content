<script lang="ts">
  import { localChat, type ChatEffort, type UnifiedChatModel } from '../../lib/localChat.svelte';
  import { compactProviderQuotaLine } from '../../lib/localChatUsage';

  let open = $state(false);
  let search = $state('');
  let filterTab = $state<'all' | 'favorites'>('all');
  let wrapEl = $state<HTMLElement | null>(null);

  const active = $derived(localChat.activeModel);
  const query = $derived(search.trim().toLowerCase());

  const filteredModels = $derived.by(() => {
    let base = localChat.models;
    if (filterTab === 'favorites') {
      base = base.filter((m) => m.favorite);
    }
    if (!query) return base;
    return base.filter(
      (m) =>
        m.displayName.toLowerCase().includes(query) ||
        m.modelId.toLowerCase().includes(query) ||
        m.providerLabel.toLowerCase().includes(query),
    );
  });

  const favorites = $derived(filteredModels.filter((m) => m.favorite));
  const totalFavoritesCount = $derived(localChat.favoriteModels.length);

  const groupedByProvider = $derived.by(() => {
    const groups: Array<{
      providerId: string;
      label: string;
      ready: boolean;
      status: string;
      quotaText: string | null;
      quotaTone: 'neutral' | 'warn' | 'danger';
      items: UnifiedChatModel[];
    }> = [];
    for (const prov of localChat.providers) {
      const items = filteredModels.filter((m) => m.providerId === prov.providerId);
      if (items.length > 0 || (!query && filterTab === 'all')) {
        const qLine = compactProviderQuotaLine(localChat.quotaForProvider(prov.providerId));
        groups.push({
          providerId: prov.providerId,
          label: prov.label,
          ready: prov.ready,
          status: prov.statusLabel,
          quotaText: qLine.text,
          quotaTone: qLine.tone,
          items,
        });
      }
    }
    return groups;
  });

  const EFFORTS: Array<{ id: ChatEffort; label: string }> = [
    { id: 'low', label: 'Rapide' },
    { id: 'medium', label: 'Standard' },
    { id: 'high', label: 'Élevé' },
  ];

  function compactModelLabel(model: UnifiedChatModel | null): string {
    if (!model) return 'Modèle';
    return model.displayName
      .replace(/\s*\(Abonnement\)$/i, '')
      .replace(/\s*\(Antigravity\)$/i, '')
      .replace(/\s*\(Codex\)$/i, '')
      .replace(/\s*\(Configuré\)$/i, '')
      .trim();
  }

  function effortBadge(eff: ChatEffort): string {
    if (eff === 'low') return 'Rapide';
    if (eff === 'high' || eff === 'xhigh') return 'Élevé';
    return '';
  }

  function pick(m: UnifiedChatModel): void {
    localChat.selectModel(m.providerId, m.modelId);
    open = false;
  }

  function handleWindowPointerDown(event: PointerEvent): void {
    if (!open || !wrapEl) return;
    if (!wrapEl.contains(event.target as Node)) {
      open = false;
    }
  }
</script>

<svelte:window
  onpointerdown={handleWindowPointerDown}
  onkeydown={(e) => {
    if (open && e.key === 'Escape') open = false;
  }}
/>

<div class="lc-picker-wrap" bind:this={wrapEl}>
  <button
    type="button"
    class="lc-ghost-trigger"
    class:is-open={open}
    aria-haspopup="listbox"
    aria-expanded={open}
    title="{active?.displayName ?? 'Choisir un modèle'} · {localChat.readyProvidersCount}/3 abonnements CLI prêts (0 € API)"
    onclick={() => (open = !open)}
  >
    <span class="lc-dot" class:ok={active?.providerReady}></span>
    <span class="lc-picker-name">{compactModelLabel(active)}</span>
    {#if effortBadge(localChat.selectedEffort)}
      <span class="lc-picker-eff">{effortBadge(localChat.selectedEffort)}</span>
    {/if}
    <span class="lc-caret" aria-hidden="true">▾</span>
  </button>

  {#if open}
    <div class="lc-picker-popover" role="dialog" aria-label="Sélecteur de modèles abonnements">
      <div class="lc-picker-tabs-row">
        <div class="lc-picker-tabs" role="tablist" aria-label="Filtrer les modèles">
          <button
            type="button"
            role="tab"
            aria-selected={filterTab === 'all'}
            class="lc-picker-tab"
            class:active={filterTab === 'all'}
            onclick={() => (filterTab = 'all')}
          >Tous</button>
          <button
            type="button"
            role="tab"
            aria-selected={filterTab === 'favorites'}
            class="lc-picker-tab"
            class:active={filterTab === 'favorites'}
            onclick={() => (filterTab = 'favorites')}
          >★ Favoris{totalFavoritesCount > 0 ? ` (${totalFavoritesCount})` : ''}</button>
        </div>
        <span class="lc-picker-ready-meta" title="Abonnements CLI locaux prêts (0 € API)">
          {localChat.readyProvidersCount}/3 prêts
        </span>
        <button
          type="button"
          class="lc-icon-btn"
          disabled={localChat.refreshingModels}
          title="Rafraîchir la liste réelle des modèles locaux"
          onclick={() => void localChat.refreshModels()}
        >
          {localChat.refreshingModels ? '…' : '↻'}
        </button>
      </div>

      <input
        class="lc-picker-search"
        type="search"
        placeholder="Filtrer Claude, Codex, Antigravity…"
        bind:value={search}
      />

      <div class="lc-picker-list" role="listbox">
        {#if filterTab === 'favorites'}
          {#if favorites.length === 0}
            <div class="lc-picker-empty">
              Clique sur ☆ à côté d’un modèle pour l’épingler ici.
            </div>
          {:else}
            {#each favorites as m (`fav:${m.providerId}:${m.modelId}`)}
              {@const isActive =
                localChat.selectedProviderId === m.providerId &&
                localChat.selectedModelId === m.modelId}
              <div class="lc-model-row" class:active={isActive} role="option" aria-selected={isActive}>
                <button
                  type="button"
                  class="lc-star-btn fav"
                  title="Retirer des favoris"
                  onclick={(e) => {
                    e.stopPropagation();
                    void localChat.toggleFavorite(m.providerId, m.modelId);
                  }}
                >★</button>
                <button
                  type="button"
                  class="lc-model-main"
                  onclick={() => pick(m)}
                >
                  <span class="lc-model-title">{m.displayName}</span>
                  <span class="lc-model-desc">{m.providerLabel}</span>
                </button>
                <span class="lc-model-ctx">{m.contextLabel}</span>
              </div>
            {/each}
          {/if}
        {:else}
          {#if favorites.length > 0}
            <div class="lc-picker-group-head">
              <span>★ Favoris</span>
              <span>{favorites.length}</span>
            </div>
            {#each favorites as m (`pin:${m.providerId}:${m.modelId}`)}
              {@const isActive =
                localChat.selectedProviderId === m.providerId &&
                localChat.selectedModelId === m.modelId}
              <div class="lc-model-row" class:active={isActive} role="option" aria-selected={isActive}>
                <button
                  type="button"
                  class="lc-star-btn fav"
                  title="Retirer des favoris"
                  onclick={(e) => {
                    e.stopPropagation();
                    void localChat.toggleFavorite(m.providerId, m.modelId);
                  }}
                >★</button>
                <button
                  type="button"
                  class="lc-model-main"
                  onclick={() => pick(m)}
                >
                  <span class="lc-model-title">{m.displayName}</span>
                  <span class="lc-model-desc">{m.providerLabel}</span>
                </button>
                <span class="lc-model-ctx">{m.contextLabel}</span>
              </div>
            {/each}
          {/if}

          {#each groupedByProvider as group (group.providerId)}
            <div class="lc-picker-group-head">
              <span>{group.label}</span>
              {#if group.quotaText}
                <span
                  class="lcq-picker-quota"
                  class:is-warn={group.quotaTone === 'warn'}
                  class:is-danger={group.quotaTone === 'danger'}
                >{group.quotaText}</span>
              {:else}
                <span class:lc-status-ok={group.ready}>{group.status}</span>
              {/if}
            </div>
            {#each group.items as m (`${m.providerId}:${m.modelId}`)}
              {@const isActive =
                localChat.selectedProviderId === m.providerId &&
                localChat.selectedModelId === m.modelId}
              <div class="lc-model-row" class:active={isActive} role="option" aria-selected={isActive}>
                <button
                  type="button"
                  class="lc-star-btn"
                  class:fav={m.favorite}
                  title={m.favorite ? 'Retirer des favoris' : 'Épingler en favori'}
                  onclick={(e) => {
                    e.stopPropagation();
                    void localChat.toggleFavorite(m.providerId, m.modelId);
                  }}
                >{m.favorite ? '★' : '☆'}</button>
                <button
                  type="button"
                  class="lc-model-main"
                  onclick={() => pick(m)}
                >
                  <span class="lc-model-title">{m.displayName}</span>
                  <span class="lc-model-desc">{m.description}</span>
                </button>
                <span class="lc-model-ctx">{m.contextLabel}</span>
              </div>
            {/each}
          {/each}
        {/if}
      </div>

      <div class="lc-effort-bar">
        <span class="lc-effort-label">Réflexion</span>
        <div class="lc-effort-pills" role="group" aria-label="Niveau de réflexion">
          {#each EFFORTS as eff (eff.id)}
            <button
              type="button"
              class="lc-effort-btn"
              class:active={localChat.selectedEffort === eff.id}
              onclick={() => (localChat.selectedEffort = eff.id)}
            >
              {eff.label}
            </button>
          {/each}
        </div>
      </div>
    </div>
  {/if}
</div>
