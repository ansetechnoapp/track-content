<script lang="ts">
  import Icon from '../Icon.svelte';
  import RenderLibraryTab from './video-review/RenderLibraryTab.svelte';
  import { studio } from '../../lib/studio.svelte';

  let search = $state('');
  let renamingId = $state<string | null>(null);
  let renameDraft = $state('');

  const compositions = $derived(studio.compositions);
  const renders = $derived(studio.data?.renders ?? []);

  const filteredComps = $derived.by(() => {
    const q = search.trim().toLowerCase();
    if (!q) return compositions;
    return compositions.filter((c) => c.name.toLowerCase().includes(q));
  });

  async function submitRename(compositionId: string): Promise<void> {
    const trimmed = renameDraft.trim();
    renamingId = null;
    if (!trimmed) return;
    await studio.renameChronology(compositionId, trimmed);
  }
</script>

{#if studio.libraryDrawerOpen}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div class="drawer-scrim" onclick={() => (studio.libraryDrawerOpen = false)}>
    <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
    <div class="library-drawer" onclick={(e) => e.stopPropagation()}>
      <div style="display:flex; align-items:center; justify-content:space-between;">
        <div>
          <div class="panel-eyebrow">Bibliothèque du projet</div>
          <div style="font-size:15px; font-weight:700;">Compositions &amp; Rendus</div>
        </div>
        <button type="button" class="icon-btn" onclick={() => (studio.libraryDrawerOpen = false)}>
          <Icon name="close" size={14} />
        </button>
      </div>

      <div style="display:flex; align-items:center; justify-content:space-between; gap:8px;">
        <div class="seg-group">
          <button
            type="button"
            class="seg-btn"
            class:active={studio.libraryTab === 'compositions'}
            onclick={() => (studio.libraryTab = 'compositions')}
          >
            Compositions ({compositions.length})
          </button>
          <button
            type="button"
            class="seg-btn"
            class:active={studio.libraryTab === 'renders'}
            onclick={() => (studio.libraryTab = 'renders')}
          >
            Rendus ({renders.length})
          </button>
        </div>
        <input
          class="text-input"
          style="height:26px; width:190px;"
          placeholder="Filtrer la bibliothèque…"
          bind:value={search}
        />
      </div>

      {#if studio.libraryTab === 'compositions'}
        <div style="display:flex; gap:6px;">
          <button type="button" class="btn sm primary" onclick={() => void studio.createComposition('16:9')}>
            + Nouveau montage 16:9
          </button>
          <button type="button" class="btn sm" onclick={() => void studio.createComposition('9:16')}>
            + Nouveau montage 9:16
          </button>
        </div>

        <div class="lib-list-scroll">
          {#if filteredComps.length === 0}
            <div class="empty-box">Aucune composition enregistrée dans ce projet.</div>
          {:else}
            {#each filteredComps as c, idx (c.composition_id)}
              <div class="studio-card">
                <div class="studio-card-head">
                  {#if renamingId === c.composition_id}
                    <input
                      class="text-input"
                      style="flex:1; height:24px;"
                      bind:value={renameDraft}
                      onkeydown={(e) => {
                        if (e.key === 'Enter') void submitRename(c.composition_id);
                        if (e.key === 'Escape') renamingId = null;
                      }}
                    />
                    <button type="button" class="btn xs primary" onclick={() => void submitRename(c.composition_id)}>
                      OK
                    </button>
                  {:else}
                    <span class="studio-card-title lib-comp-title">
                      {#if idx === 0}
                        <span class="lib-pin-icon" title="Chronologie principale">
                          <Icon name="pin" size={12} />
                        </span>
                      {/if}
                      <span>{c.name}</span>
                    </span>
                    <span class="badge accent">{c.width}×{c.height}</span>
                  {/if}
                </div>
                <div class="studio-card-desc mono">
                  rév. {c.revision} · {c.tracks.length} piste(s) · {c.assets.length} source(s)
                </div>
                <div class="studio-card-actions">
                  <button
                    type="button"
                    class="btn xs primary"
                    disabled={c.composition_id === studio.activeComp?.composition_id}
                    onclick={() => {
                      studio.selectComposition(c.composition_id);
                      studio.libraryDrawerOpen = false;
                    }}
                  >
                    {c.composition_id === studio.activeComp?.composition_id ? 'Actif' : 'Ouvrir'}
                  </button>
                  <button
                    type="button"
                    class="btn xs"
                    onclick={() => {
                      renamingId = c.composition_id;
                      renameDraft = c.name;
                    }}
                  >
                    Renommer
                  </button>
                  <button
                    type="button"
                    class="btn xs"
                    onclick={() => void studio.duplicateChronology(c.composition_id)}
                  >
                    Dupliquer
                  </button>
                  {#if idx > 0}
                    <button
                      type="button"
                      class="btn xs"
                      onclick={() => void studio.pinChronology(c.composition_id)}
                    >
                      Principale
                    </button>
                  {/if}
                  <button
                    type="button"
                    class="btn xs danger"
                    disabled={compositions.length <= 1}
                    onclick={() => void studio.deleteComposition(c.composition_id)}
                  >
                    Supprimer
                  </button>
                </div>
              </div>
            {/each}
          {/if}
        </div>
      {:else}
        <div class="lib-list-scroll">
          <RenderLibraryTab />
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .lib-list-scroll {
    display: flex;
    flex-direction: column;
    gap: 6px;
    overflow-y: auto;
    max-height: calc(100vh - 220px);
  }
  .lib-comp-title {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .lib-pin-icon {
    display: inline-flex;
    align-items: center;
    color: var(--accent);
    flex-shrink: 0;
  }
</style>
