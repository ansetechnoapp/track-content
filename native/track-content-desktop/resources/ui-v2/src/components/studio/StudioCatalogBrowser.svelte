<script lang="ts">
  import Icon from '../Icon.svelte';
  import StudioVaultPanel from './StudioVaultPanel.svelte';
  import { app } from '../../lib/state.svelte';
  import { studioCatalog, type StudioCatalogItem } from '../../lib/studio/studioCatalog.svelte';

  let {
    domain,
    title,
    subtitle,
    workshopView = undefined,
    workshopLabel = undefined,
    initialCategory = undefined,
    onPreviewItem = undefined,
  }: {
    domain: 'text_styles' | 'effects' | 'transitions' | 'filters_worlds' | 'templates' | 'template_bricks' | 'audio_sfx';
    title: string;
    subtitle: string;
    workshopView?: string;
    workshopLabel?: string;
    initialCategory?: string;
    onPreviewItem?: (item: StudioCatalogItem) => void;
  } = $props();

  let searchInput = $state('');

  const showAspectPills = $derived(domain === 'templates' || domain === 'filters_worlds');

  $effect(() => {
    const currentDomain = domain;
    searchInput = '';
    void studioCatalog.search(currentDomain, {
      query: '',
      selectedFilter: initialCategory ? 'category' : 'all',
      selectedCategory: initialCategory ?? '',
      aspectFilter: '',
    });
  });

  function handleSearchInput(e: Event): void {
    const val = (e.currentTarget as HTMLInputElement).value;
    searchInput = val;
    void studioCatalog.search(domain, { query: val });
  }

  function selectFilter(mode: 'all' | 'for_niche' | 'favorites' | 'category', cat = ''): void {
    void studioCatalog.search(domain, {
      selectedFilter: mode,
      selectedCategory: cat,
    });
  }

  function selectAspect(ar: string): void {
    void studioCatalog.search(domain, {
      aspectFilter: studioCatalog.aspectFilter === ar ? '' : ar,
    });
  }

  function isVaultCached(item: StudioCatalogItem): boolean {
    return (item.previewStyle as { vaultCached?: boolean } | undefined)?.vaultCached === true;
  }

  function handleDragStart(e: DragEvent, item: StudioCatalogItem): void {
    if (!e.dataTransfer) return;
    e.dataTransfer.setData('application/x-tc-catalog-item', JSON.stringify(item));
    if (item.id.startsWith('text:')) {
      e.dataTransfer.setData('application/x-tc-text-preset', item.id.slice('text:'.length));
    } else if (item.id.startsWith('effect:')) {
      e.dataTransfer.setData('application/x-tc-effect', item.id.slice('effect:'.length));
    } else if (item.id.startsWith('template:')) {
      e.dataTransfer.setData('application/x-tc-template', item.id.slice('template:'.length));
    } else if (item.id.startsWith('transition:')) {
      e.dataTransfer.setData('application/x-tc-transition', item.id.slice('transition:'.length));
    } else if (item.id.startsWith('lut:')) {
      e.dataTransfer.setData('application/x-tc-grade', item.id.slice('lut:'.length));
    }
    e.dataTransfer.effectAllowed = 'copy';
  }
</script>

<div class="catalog-browser">
  <header class="cb-header">
    <div class="cb-title-row">
      <div>
        <h3 class="cb-title">{title}</h3>
        <p class="cb-sub">{subtitle}</p>
      </div>
      {#if studioCatalog.channelName}
        <span class="cb-channel-badge">{studioCatalog.channelName}</span>
      {/if}
    </div>

    <div class="cb-search-row">
      <div class="cb-search-box">
        <Icon name="search" size={13} />
        <input
          type="search"
          placeholder="Rechercher..."
          value={searchInput}
          oninput={handleSearchInput}
        />
      </div>
      {#if showAspectPills}
        <div class="cb-aspect-pills">
          {#each ['16:9', '9:16'] as ar}
            <button
              type="button"
              class="cb-pill"
              class:active={studioCatalog.aspectFilter === ar}
              onclick={() => selectAspect(ar)}
            >
              {ar}
            </button>
          {/each}
        </div>
      {/if}
    </div>
  </header>

  <div class="cb-body">
    <aside class="cb-sidebar">
      <button
        type="button"
        class="cb-nav-btn"
        class:active={studioCatalog.selectedFilter === 'all'}
        onclick={() => selectFilter('all')}
      >
        <span>Tout</span>
      </button>
      <button
        type="button"
        class="cb-nav-btn"
        class:active={studioCatalog.selectedFilter === 'for_niche'}
        onclick={() => selectFilter('for_niche')}
      >
        <span>Pour cette niche</span>
        <span class="cb-count">{studioCatalog.nicheMatchCount}</span>
      </button>
      <button
        type="button"
        class="cb-nav-btn"
        class:active={studioCatalog.selectedFilter === 'favorites'}
        onclick={() => selectFilter('favorites')}
      >
        <span>Favoris ☆</span>
        <span class="cb-count">{studioCatalog.favoriteCount}</span>
      </button>

      {#if studioCatalog.categories.length > 0}
        <div class="cb-divider"></div>
        {#each studioCatalog.categories as cat}
          <button
            type="button"
            class="cb-nav-btn"
            class:active={studioCatalog.selectedFilter === 'category' &&
              studioCatalog.selectedCategory === cat}
            onclick={() => selectFilter('category', cat)}
          >
            <span class="cb-cat-label">{cat}</span>
          </button>
        {/each}
      {/if}

      {#if workshopView && workshopLabel}
        <button
          type="button"
          class="cb-workshop-link"
          onclick={() => app.openStudioView(workshopView)}
        >
          <span>{workshopLabel} →</span>
        </button>
      {/if}
    </aside>

    <div class="cb-grid-wrap">
      {#if studioCatalog.loading}
        <div class="cb-empty">Chargement du catalogue...</div>
      {:else if studioCatalog.error}
        <div class="cb-empty cb-error">{studioCatalog.error}</div>
      {:else if studioCatalog.items.length === 0}
        <div class="cb-empty">Aucun élément pour ce filtre.</div>
      {:else}
        <div class="cb-grid">
          {#each studioCatalog.items as item (item.id)}
            <div
              class="cb-card"
              role="listitem"
              draggable="true"
              ondragstart={(e) => handleDragStart(e, item)}
            >
              <div
                class="cb-thumb"
                style:background={item.previewStyle?.gradientHex || item.previewStyle?.bgHex || 'var(--bg-surface)'}
                style:color={item.previewStyle?.colorHex || 'var(--text-primary)'}
                style:border-color={item.previewStyle?.borderHex || 'var(--separator)'}
              >
                <span class="cb-thumb-pill">{item.previewStyle?.pill || item.category}</span>
                <button
                  type="button"
                  class="cb-fav-btn"
                  class:is-fav={item.favorite}
                  aria-label="Favori"
                  onclick={() => studioCatalog.toggleFavorite(item)}
                >
                  {item.favorite ? '★' : '☆'}
                </button>
                <button
                  type="button"
                  class="cb-apply-btn"
                  aria-label="Appliquer"
                  onclick={() => studioCatalog.applyItem(item)}
                >
                  +
                </button>
                {#if item.id.startsWith('vault:')}
                  <span class="cb-vault-badge" class:cached={isVaultCached(item)}>
                    {isVaultCached(item) ? 'En cache' : 'Cloud 0 €'}
                  </span>
                {:else if onPreviewItem}
                  <button
                    type="button"
                    class="cb-preview-btn"
                    aria-label="Écouter aperçu"
                    onclick={() => onPreviewItem(item)}
                  >
                    <Icon name="play" size={10} />
                  </button>
                {/if}
              </div>
              <div class="cb-card-meta">
                <div class="cb-card-title" title={item.title}>{item.title}</div>
                <div class="cb-card-sub">
                  {#if item.slotCount}{item.slotCount} clips · {/if}
                  {#if item.durationSec}{item.durationSec}s{:else}{item.category}{/if}
                </div>
              </div>
            </div>
          {/each}
        </div>
      {/if}
    </div>
  </div>

  <StudioVaultPanel />
</div>

<style>
  .catalog-browser {
    position: relative;
    container-type: inline-size;
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    color: var(--text-primary);
  }
  .cb-header {
    padding: 10px 12px 8px;
    border-bottom: 1px solid var(--separator);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .cb-title-row {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 8px;
  }
  .cb-title {
    margin: 0;
    font-size: 13px;
    font-weight: 600;
  }
  .cb-sub {
    margin: 2px 0 0;
    font-size: 11px;
    color: var(--text-secondary);
  }
  .cb-channel-badge {
    font-size: 10px;
    padding: 2px 6px;
    border-radius: var(--radius-pill);
    background: var(--accent-soft);
    color: var(--accent);
    white-space: nowrap;
    max-width: 132px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .cb-search-row {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .cb-search-box {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 8px;
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    border: 1px solid var(--separator);
    color: var(--text-secondary);
  }
  .cb-search-box input {
    flex: 1;
    border: 0;
    background: transparent;
    color: var(--text-primary);
    font-size: 12px;
    outline: none;
    min-width: 0;
  }
  .cb-aspect-pills {
    display: flex;
    gap: 4px;
  }
  .cb-pill {
    padding: 3px 7px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--separator);
    background: var(--bg-surface);
    color: var(--text-secondary);
    font-size: 11px;
    cursor: pointer;
  }
  .cb-pill.active {
    background: var(--accent-soft);
    color: var(--accent);
    border-color: var(--accent-stroke);
  }
  .cb-body {
    overflow: hidden;
    flex: 1;
    min-height: 0;
    display: flex;
  }
  .cb-sidebar {
    width: 112px;
    flex-shrink: 0;
    border-right: 1px solid var(--separator);
    padding: 8px 6px;
    display: flex;
    flex-direction: column;
    gap: 3px;
    overflow-y: auto;
  }
  .cb-nav-btn {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 4px;
    width: 100%;
    padding: 5px 7px;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-secondary);
    font-size: 11px;
    text-align: left;
    cursor: pointer;
  }
  .cb-nav-btn:hover {
    background: var(--bg-surface-hover);
    color: var(--text-primary);
  }
  .cb-nav-btn.active {
    background: var(--accent-soft);
    color: var(--accent);
    font-weight: 600;
  }
  .cb-cat-label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .cb-count {
    font-size: 10px;
    opacity: 0.8;
  }
  .cb-divider {
    height: 1px;
    background: var(--separator);
    margin: 4px 0;
  }
  .cb-workshop-link {
    margin-top: auto;
    padding: 6px 7px;
    border: 1px solid var(--separator);
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    color: var(--accent);
    font-size: 11px;
    text-align: left;
    cursor: pointer;
  }
  .cb-grid-wrap {
    flex: 1;
    min-width: 0;
    overflow-y: auto;
    padding: 10px;
  }
  .cb-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(96px, 1fr));
    gap: 8px;
  }
  .cb-card {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  @container (max-width: 319px) {
    .cb-body { flex-direction: column; }
    .cb-sidebar {
      width: 100%;
      border-right: none;
      border-bottom: 1px solid var(--separator);
      flex-direction: row;
      flex-wrap: nowrap;
      overflow-x: auto;
      padding: 6px 8px;
      gap: 4px;
    }
    .cb-nav-btn { width: auto; flex-shrink: 0; white-space: nowrap; }
    .cb-divider { width: 1px; height: 18px; margin: 2px; }
    .cb-workshop-link { margin-top: 0; flex-shrink: 0; white-space: nowrap; }
  }
  .cb-thumb {
    position: relative;
    height: 62px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--separator);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 6px;
    overflow: hidden;
  }
  .cb-thumb-pill {
    font-size: 10.5px;
    font-weight: 600;
    letter-spacing: 0.02em;
    text-align: center;
    padding: 2px 7px;
    border-radius: var(--radius-pill);
    background: color-mix(in srgb, var(--bg-canvas) 62%, transparent);
    backdrop-filter: blur(4px);
  }
  .cb-fav-btn,
  .cb-apply-btn {
    position: absolute;
    top: 4px;
    width: 20px;
    height: 20px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--separator);
    background: color-mix(in srgb, var(--bg-canvas) 84%, transparent);
    color: var(--text-primary);
    font-size: 11px;
    line-height: 1;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    opacity: 0;
    transition: opacity 120ms ease;
  }
  .cb-card:hover .cb-fav-btn,
  .cb-card:focus-within .cb-fav-btn,
  .cb-card:hover .cb-apply-btn,
  .cb-card:focus-within .cb-apply-btn {
    opacity: 1;
  }
  .cb-vault-badge {
    position: absolute;
    left: 4px;
    bottom: 4px;
    padding: 0 5px;
    border-radius: var(--radius-pill);
    background: color-mix(in srgb, var(--bg-canvas) 84%, transparent);
    color: var(--accent);
    font-size: 9px;
    line-height: 14px;
  }
  .cb-vault-badge.cached {
    color: var(--success);
  }
  .cb-fav-btn {
    left: 4px;
  }
  .cb-fav-btn.is-fav {
    color: var(--warning);
    opacity: 1;
  }
  .cb-apply-btn {
    right: 4px;
    background: var(--accent);
    color: var(--bg-canvas);
    border-color: transparent;
  }
  .cb-preview-btn {
    position: absolute;
    right: 4px;
    bottom: 4px;
    width: 20px;
    height: 20px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--separator);
    background: color-mix(in srgb, var(--bg-canvas) 84%, transparent);
    color: var(--text-primary);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }
  .cb-card-meta {
    min-width: 0;
  }
  .cb-card-title {
    font-size: 11px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .cb-card-sub {
    font-size: 10px;
    color: var(--text-secondary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .cb-empty {
    padding: 24px 12px;
    text-align: center;
    font-size: 12px;
    color: var(--text-secondary);
  }
  .cb-error {
    color: var(--error);
  }
</style>
