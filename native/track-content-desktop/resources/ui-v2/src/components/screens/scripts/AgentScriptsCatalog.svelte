<script lang="ts">
  import { scriptsStore } from '../../../lib/scripts.svelte';

  interface Props {
    compact: boolean;
  }

  let { compact }: Props = $props();

  const TYPE_FILTERS = [
    { id: 'all', label: 'Tous' },
    { id: 'task', label: 'Tâche' },
    { id: 'workflow', label: 'Workflow' },
    { id: 'utility', label: 'Utilitaire' },
    { id: 'template', label: 'Modèle' },
  ];

  const RISK_FILTERS = [
    { id: 'all', label: 'Tous les risques' },
    { id: 'read', label: 'Lecture' },
    { id: 'write', label: 'Écriture' },
    { id: 'render', label: 'Rendu' },
    { id: 'favorites', label: '★ Favoris' },
  ];
</script>

<aside class="as-catalog panel-card" class:compact>
  <div class="as-cat-controls">
    <div class="as-search-row">
      <input
        class="as-input"
        type="text"
        placeholder="Nom, identifiant, description…"
        value={scriptsStore.search}
        oninput={(e) => (scriptsStore.search = (e.currentTarget as HTMLInputElement).value)}
      />
      {#if scriptsStore.search}
        <button class="btn" onclick={() => (scriptsStore.search = '')} title="Vider">×</button>
      {/if}
    </div>

    <div class="as-chip-row">
      {#each TYPE_FILTERS as tf (tf.id)}
        <button
          class="as-chip"
          class:active={scriptsStore.typeFilter === tf.id}
          onclick={() => (scriptsStore.typeFilter = tf.id)}
        >
          {tf.label}
        </button>
      {/each}
    </div>

    <div class="as-chip-row">
      {#each RISK_FILTERS as rf (rf.id)}
        <button
          class="as-chip"
          class:active={scriptsStore.riskFilter === rf.id}
          onclick={() => (scriptsStore.riskFilter = rf.id)}
        >
          {rf.label}
        </button>
      {/each}
    </div>

    <div class="as-family-row">
      <select
        class="as-select"
        value={scriptsStore.familyFilter}
        onchange={(e) => (scriptsStore.familyFilter = (e.currentTarget as HTMLSelectElement).value)}
      >
        <option value="all">Famille · toutes les {scriptsStore.families.length} familles</option>
        {#each scriptsStore.families as fam (fam)}
          <option value={fam}>{fam}</option>
        {/each}
      </select>
      <span class="sec">{scriptsStore.filteredCatalog.length} résultat(s)</span>
    </div>
  </div>

  <div class="as-cat-list">
    {#if scriptsStore.filteredCatalog.length === 0}
      <div class="empty-box">Aucune action ne correspond aux filtres.</div>
    {:else}
      {#each scriptsStore.filteredCatalog as item (item.id)}
        {@const selected = scriptsStore.selectedScriptId === item.id}
        {@const fav = scriptsStore.isFavorite(item.id)}
        <div
          class="as-cat-item"
          class:selected
          role="button"
          tabindex="0"
          onclick={() => scriptsStore.selectScript(item.id)}
          onkeydown={(e) => e.key === 'Enter' && scriptsStore.selectScript(item.id)}
        >
          <div class="as-cat-item-head">
            <button
              class="as-fav-btn"
              class:fav
              title={fav ? 'Retirer des favoris' : 'Ajouter aux favoris'}
              onclick={(e) => {
                e.stopPropagation();
                scriptsStore.toggleFavorite(item.id);
              }}
            >
              {fav ? '★' : '☆'}
            </button>
            <strong class="as-cat-name">{item.name || item.id}</strong>
            {#if item.executionDisabledReason}
              <span class="badge warn">Indisponible</span>
            {/if}
          </div>
          <div class="as-cat-meta sec">
            <span>{item.family || 'général'} · risque {item.risk || 'read'}</span>
          </div>
          <div class="as-cat-id mono sec">{item.id}</div>
        </div>
      {/each}
    {/if}
  </div>
</aside>

<style>
  .as-catalog {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 10px;
    min-height: 0;
    height: 100%;
  }
  .as-cat-controls {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .as-search-row {
    display: flex;
    gap: 6px;
  }
  .as-input,
  .as-select {
    width: 100%;
    background: var(--bg-surface);
    color: var(--text-primary);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 6px 8px;
    font-size: 12px;
  }
  .as-chip-row {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .as-chip {
    background: var(--bg-surface);
    color: var(--text-secondary);
    border: 1px solid var(--border);
    border-radius: 999px;
    padding: 2px 8px;
    font-size: 11px;
    cursor: pointer;
  }
  .as-chip:hover {
    background: var(--bg-surface-hover);
    color: var(--text-primary);
  }
  .as-chip.active {
    background: var(--accent);
    color: var(--accent-fg);
    border-color: transparent;
    font-weight: 600;
  }
  .as-family-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .as-cat-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    overflow-y: auto;
    min-height: 0;
    flex: 1;
  }
  .as-cat-item {
    padding: 8px 10px;
    border-radius: 8px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    color: var(--text-primary);
    cursor: pointer;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .as-cat-item:hover {
    background: var(--bg-surface-hover);
  }
  .as-cat-item.selected {
    border-color: var(--accent);
    background: var(--bg-selection);
  }
  .as-cat-item-head {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .as-fav-btn {
    background: transparent;
    border: none;
    color: var(--text-muted);
    cursor: pointer;
    padding: 0;
    font-size: 14px;
    line-height: 1;
  }
  .as-fav-btn.fav {
    color: var(--warning);
  }
  .as-cat-name {
    font-size: 13px;
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .as-cat-meta,
  .as-cat-id {
    font-size: 11px;
  }
</style>
