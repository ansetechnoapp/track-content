<script lang="ts">
  import Icon from '../Icon.svelte';
  import { app } from '../../lib/state.svelte';
  import { studio } from '../../lib/studio.svelte';
  import { studioCatalog } from '../../lib/studio/studioCatalog.svelte';

  let {
    mode,
  }: {
    mode: 'subprojects' | 'generate';
  } = $props();

  let creating = $state(false);
  let newName = $state('');

  const selectedCount = $derived(
    studio.selectedClipIds?.length
      ? studio.selectedClipIds.length
      : studio.selectedClipId
        ? 1
        : 0,
  );

  $effect(() => {
    if (mode === 'subprojects') {
      void studioCatalog.refreshSubprojects();
    }
  });

  async function handleCreate(): Promise<void> {
    if (!newName.trim()) return;
    const ok = await studioCatalog.createSubprojectFromSelection(newName);
    if (ok) {
      newName = '';
      creating = false;
    }
  }
</script>

<div class="subproj-wrap">
  {#if mode === 'subprojects'}
    <div class="sp-top">
      {#if !creating}
        <button
          type="button"
          class="sp-create-btn"
          disabled={selectedCount === 0}
          onclick={() => (creating = true)}
        >
          <Icon name="plus" size={13} />
          <span>Créer depuis la sélection ({selectedCount} clips)</span>
        </button>
      {:else}
        <div class="sp-inline-create">
          <input
            type="text"
            placeholder="Nom du sous-projet..."
            bind:value={newName}
            onkeydown={(e) => e.key === 'Enter' && void handleCreate()}
          />
          <button type="button" class="sp-btn-primary" onclick={() => void handleCreate()}>
            Enregistrer
          </button>
          <button type="button" class="sp-btn-ghost" onclick={() => (creating = false)}>
            Annuler
          </button>
        </div>
      {/if}
    </div>

    {#if studioCatalog.subprojectsLoading}
      <div class="sp-empty">Chargement des sous-projets...</div>
    {:else if studioCatalog.subprojects.length === 0}
      <div class="sp-empty">
        Aucun sous-projet enregistré. Sélectionnez des clips sur la timeline pour en créer un.
      </div>
    {:else}
      <div class="sp-list">
        {#each studioCatalog.subprojects as sp (sp.subprojectId)}
          <div class="sp-item">
            <div class="sp-item-info">
              <div class="sp-item-name">{sp.name}</div>
              <div class="sp-item-meta">
                {sp.clipCount} clips · {(sp.durationUs / 1_000_000).toFixed(1)}s · {sp.aspectRatio}
              </div>
            </div>
            <div class="sp-item-actions">
              <button
                type="button"
                class="sp-btn-primary"
                onclick={() => void studioCatalog.insertSubproject(sp.subprojectId)}
              >
                Insérer
              </button>
              <button
                type="button"
                class="sp-btn-ghost"
                aria-label="Supprimer"
                onclick={() => void studioCatalog.deleteSubproject(sp.subprojectId)}
              >
                ×
              </button>
            </div>
          </div>
        {/each}
      </div>
    {/if}
  {:else}
    <div class="gen-grid">
      <button
        type="button"
        class="gen-card"
        onclick={() => app.openStudioView('audio_workshop')}
      >
        <Icon name="mic" size={16} />
        <div>
          <div class="gen-title">Voix off IA (Voice Studio)</div>
          <div class="gen-sub">Synthèse vocale & narration multi-voix</div>
        </div>
      </button>

      <button
        type="button"
        class="gen-card"
        onclick={() => app.openStudioView('script_visuals')}
      >
        <Icon name="sparkles" size={16} />
        <div>
          <div class="gen-title">Visuels & B-roll IA (Google Flow)</div>
          <div class="gen-sub">Génération d'images et médias dans le hub projet</div>
        </div>
      </button>

      <button
        type="button"
        class="gen-card"
        onclick={() => app.openStudioView('timeline')}
      >
        <Icon name="layers" size={16} />
        <div>
          <div class="gen-title">Scène 2.5D & Worlds</div>
          <div class="gen-sub">Composition plateau 2.5D et éclairages</div>
        </div>
      </button>
    </div>
  {/if}
</div>

<style>
  .subproj-wrap {
    padding: 8px 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
    color: var(--text-primary);
  }
  .sp-create-btn {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 7px 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--accent-stroke);
    background: var(--accent-soft);
    color: var(--accent);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }
  .sp-create-btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  .sp-inline-create {
    display: flex;
    gap: 6px;
  }
  .sp-inline-create input {
    flex: 1;
    min-width: 0;
    padding: 5px 8px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--separator);
    background: var(--bg-surface);
    color: var(--text-primary);
    font-size: 12px;
  }
  .sp-list,
  .gen-grid {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .sp-item,
  .gen-card {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--separator);
    background: var(--bg-surface);
    color: var(--text-primary);
    text-align: left;
  }
  .gen-card {
    justify-content: flex-start;
    cursor: pointer;
  }
  .gen-card:hover {
    background: var(--bg-surface-hover);
    border-color: var(--accent-stroke);
  }
  .sp-item-info {
    min-width: 0;
  }
  .sp-item-name,
  .gen-title {
    font-size: 12px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .sp-item-meta,
  .gen-sub {
    font-size: 11px;
    color: var(--text-secondary);
  }
  .sp-item-actions {
    display: flex;
    gap: 4px;
    flex-shrink: 0;
  }
  .sp-btn-primary {
    padding: 4px 8px;
    border-radius: var(--radius-sm);
    border: 0;
    background: var(--accent);
    color: var(--bg-canvas);
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
  }
  .sp-btn-ghost {
    padding: 4px 8px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--separator);
    background: transparent;
    color: var(--text-secondary);
    font-size: 11px;
    cursor: pointer;
  }
  .sp-empty {
    padding: 16px 8px;
    text-align: center;
    font-size: 11px;
    color: var(--text-secondary);
  }
</style>
