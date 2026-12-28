<script lang="ts">
  import { localChat, type ChatEffort, type UnifiedChatModel } from '../../lib/localChat.svelte';

  let open = $state(false);
  let search = $state('');
  let wrapEl = $state<HTMLElement | null>(null);

  const active = $derived(localChat.activeModel);
  const query = $derived(search.trim().toLowerCase());

  const filteredModels = $derived.by(() => {
    if (!query) return localChat.models;
    return localChat.models.filter(
      (m) =>
        m.displayName.toLowerCase().includes(query) ||
        m.modelId.toLowerCase().includes(query) ||
        m.providerLabel.toLowerCase().includes(query),
    );
  });

  const favorites = $derived(filteredModels.filter((m) => m.favorite));

  const groupedByProvider = $derived.by(() => {
    const groups: Array<{
      providerId: string;
      label: string;
      ready: boolean;
      status: string;
      items: UnifiedChatModel[];
    }> = [];
    for (const prov of localChat.providers) {
      const items = filteredModels.filter((m) => m.providerId === prov.providerId);
      if (items.length > 0 || !query) {
        groups.push({
          providerId: prov.providerId,
          label: prov.label,
          ready: prov.ready,
          status: prov.statusLabel,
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

  function effortShort(eff: ChatEffort): string {
    if (eff === 'low') return 'Rapide';
    if (eff === 'high' || eff === 'xhigh') return 'Élevé';
    return 'Std';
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
    class="lc-picker-trigger"
    aria-haspopup="listbox"
    aria-expanded={open}
    title="Choisir un modèle parmi vos abonnements Claude Code, Codex et Antigravity"
    onclick={() => (open = !open)}
  >
    <span class="lc-dot" class:ok={active?.providerReady}></span>
    <span class="lc-picker-name">{active?.displayName ?? 'Choisir un modèle'}</span>
    <span class="mono" style="font-size:10px;color:var(--text-muted);">· {effortShort(localChat.selectedEffort)}</span>
    <span style="font-size:10px;color:var(--text-muted);">▾</span>
  </button>

  {#if open}
    <div class="lc-picker-popover" role="dialog" aria-label="Sélecteur de modèles abonnements">
      <div style="display:flex;align-items:center;gap:6px;">
        <input
          class="text-input"
          style="flex:1;height:25px;font-size:11px;"
          type="search"
          placeholder="Filtrer Claude, Codex, Antigravity…"
          bind:value={search}
        />
        <button
          type="button"
          class="btn xs"
          disabled={localChat.refreshingModels}
          title="Rafraîchir la liste réelle des modèles locaux (dont agy.exe models)"
          onclick={() => void localChat.refreshModels()}
        >
          {localChat.refreshingModels ? '…' : '↻'}
        </button>
      </div>

      <div class="lc-picker-list" role="listbox">
        {#if favorites.length > 0}
          <div class="lc-picker-group-head">
            <span>★ Favoris</span>
            <span>{favorites.length}</span>
          </div>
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
                style="border:none;background:transparent;padding:0;text-align:left;cursor:pointer;color:inherit;"
                onclick={() => pick(m)}
              >
                <span class="lc-model-title">{m.displayName}</span>
                <span class="lc-model-desc">{m.providerLabel} · {m.contextLabel}</span>
              </button>
              <span class="lc-dot" class:ok={m.providerReady} title={m.providerStatus}></span>
            </div>
          {/each}
        {/if}

        {#each groupedByProvider as group (group.providerId)}
          <div class="lc-picker-group-head">
            <span>{group.label}</span>
            <span style="color:{group.ready ? 'var(--success)' : 'var(--text-muted)'};">
              {group.status}
            </span>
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
                style="border:none;background:transparent;padding:0;text-align:left;cursor:pointer;color:inherit;"
                onclick={() => pick(m)}
              >
                <span class="lc-model-title">{m.displayName}</span>
                <span class="lc-model-desc">{m.description}</span>
              </button>
              <span class="mono" style="font-size:10px;color:var(--text-muted);">{m.contextLabel}</span>
            </div>
          {/each}
        {/each}
      </div>

      <div class="lc-effort-bar">
        <span style="font-size:10.5px;color:var(--text-muted);font-weight:600;">Réflexion</span>
        <div class="lc-mode-switch" role="group" aria-label="Niveau de réflexion">
          {#each EFFORTS as eff (eff.id)}
            <button
              type="button"
              class="lc-mode-btn"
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
