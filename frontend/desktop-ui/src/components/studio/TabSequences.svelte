<script lang="ts">
  import Icon from '../Icon.svelte';
  import { formatTimecode, studio } from '../../lib/studio.svelte';

  type LayerFilter = 'all' | 'video' | 'image' | 'text' | 'audio' | 'other';

  let newSeqName = $state('');
  let renamingSeqId = $state<string | null>(null);
  let renameDraft = $state('');
  let layerSearch = $state('');
  let layerFilter = $state<LayerFilter>('all');

  const comp = $derived(studio.activeComp);
  const fps = $derived(comp && comp.fps_den > 0 ? comp.fps_num / comp.fps_den : 30);
  const sequences = $derived(comp?.sequences ?? []);
  const clipsById = $derived(new Map(studio.allClips.map((c) => [c.clipId, c])));

  const layerCounts = $derived.by(() => {
    const counts = { all: studio.allClips.length, video: 0, image: 0, text: 0, audio: 0, other: 0 };
    for (const clip of studio.allClips) {
      if (clip.kind === 'video') counts.video += 1;
      else if (clip.kind === 'image') counts.image += 1;
      else if (clip.kind === 'text') counts.text += 1;
      else if (clip.kind === 'audio') counts.audio += 1;
      else counts.other += 1;
    }
    return counts;
  });

  $effect(() => {
    void studio.activeCompId;
    renamingSeqId = null;
    layerSearch = '';
    layerFilter = 'all';
  });

  $effect(() => {
    if (layerFilter !== 'all' && layerCounts[layerFilter] === 0) {
      layerFilter = 'all';
    }
  });

  const filteredLayers = $derived.by(() => {
    const q = layerSearch.trim().toLowerCase();
    return studio.allClips.filter((clip) => {
      if (layerFilter === 'video' && clip.kind !== 'video') return false;
      if (layerFilter === 'image' && clip.kind !== 'image') return false;
      if (layerFilter === 'text' && clip.kind !== 'text') return false;
      if (layerFilter === 'audio' && clip.kind !== 'audio') return false;
      if (layerFilter === 'other' && clip.kind !== 'graphic' && clip.kind !== 'quiz') return false;
      if (q && !clip.label.toLowerCase().includes(q) && !clip.kind.toLowerCase().includes(q)) {
        return false;
      }
      return true;
    });
  });

  const kindLabelMap: Record<string, string> = {
    video: 'Vidéo',
    image: 'Image',
    text: 'Texte',
    audio: 'Audio',
    graphic: 'Graph.',
    quiz: 'Quiz',
  };

  async function createSequence(): Promise<void> {
    const clipIds =
      studio.selectedClipIds.length > 0
        ? studio.selectedClipIds
        : studio.allClips.slice(0, 2).map((c) => c.clipId);
    if (clipIds.length === 0) return;
    await studio.mutate('studio.sequence.create', {
      name: newSeqName.trim() || `Séquence ${sequences.length + 1}`,
      clipIds,
    });
    newSeqName = '';
  }

  async function reorderClip(sequenceId: string, clipId: string, targetIndex: number): Promise<void> {
    await studio.mutate('studio.sequence.reorder_clip', {
      sequenceId,
      clipId,
      targetIndex,
    });
  }

  async function removeClip(sequenceId: string, clipId: string): Promise<void> {
    await studio.mutate('studio.sequence.remove_clip', { sequenceId, clipId });
  }

  async function addSelectedToSequence(sequenceId: string): Promise<void> {
    if (!studio.selectedClipId) return;
    await studio.mutate('studio.sequence.add_clip', {
      sequenceId,
      clipId: studio.selectedClipId,
    });
  }

  async function commitRename(sequenceId: string): Promise<void> {
    const next = renameDraft.trim();
    if (!next) {
      renamingSeqId = null;
      return;
    }
    await studio.mutate('studio.sequence.rename', { sequenceId, name: next });
    renamingSeqId = null;
  }

  async function deleteSequence(sequenceId: string): Promise<void> {
    await studio.mutate('studio.sequence.delete', { sequenceId });
  }
</script>

<div class="seq-wrap">
  <div class="seq-create-row">
    <input
      class="text-input"
      style="flex:1; min-width:0;"
      placeholder="Nom de la séquence narrative…"
      bind:value={newSeqName}
      onkeydown={(e) => {
        if (e.key === 'Enter' && comp && studio.allClips.length > 0) {
          void createSequence();
        }
      }}
    />
    <button
      type="button"
      class="btn sm primary"
      disabled={!comp || studio.allClips.length === 0}
      title={studio.selectedClipIds.length > 0
        ? `Créer avec les ${studio.selectedClipIds.length} clip(s) sélectionné(s)`
        : 'Créer avec les premiers clips du montage'}
      onclick={() => void createSequence()}
    >
      <Icon name="plus" size={12} />
      <span>Séquence</span>
    </button>
  </div>

  {#if sequences.length === 0}
    <div class="empty-box">
      Aucune séquence narrative définie. Sélectionne un ou plusieurs clips sur la timeline puis clique sur <strong>+ Séquence</strong>.
    </div>
  {:else}
    {#each sequences as seq (seq.sequence_id)}
      <div class="studio-card">
        <div class="studio-card-head">
          {#if renamingSeqId === seq.sequence_id}
            <input
              class="text-input"
              style="flex:1; height:24px;"
              bind:value={renameDraft}
              onkeydown={(e) => {
                if (e.key === 'Enter') void commitRename(seq.sequence_id);
                if (e.key === 'Escape') renamingSeqId = null;
              }}
            />
            <button type="button" class="btn xs primary" onclick={() => void commitRename(seq.sequence_id)}>OK</button>
          {:else}
            <span class="studio-card-title">{seq.name}</span>
            <div style="display:flex; align-items:center; gap:3px;">
              <span class="badge mono">{seq.clip_ids.length}</span>
              {#if studio.selectedClipId && !seq.clip_ids.includes(studio.selectedClipId)}
                <button
                  type="button"
                  class="btn xs"
                  title="Ajouter le clip sélectionné"
                  onclick={() => void addSelectedToSequence(seq.sequence_id)}
                >
                  + Clip
                </button>
              {/if}
              <button
                type="button"
                class="icon-btn"
                style="width:22px; height:22px;"
                title="Renommer la séquence"
                onclick={() => {
                  renamingSeqId = seq.sequence_id;
                  renameDraft = seq.name;
                }}
              >
                <Icon name="edit" size={11} />
              </button>
              <button
                type="button"
                class="icon-btn"
                style="width:22px; height:22px;"
                title="Supprimer la séquence"
                onclick={() => void deleteSequence(seq.sequence_id)}
              >
                <Icon name="trash" size={11} />
              </button>
            </div>
          {/if}
        </div>

        <div class="seq-clips">
          {#each seq.clip_ids as clipId, idx (clipId)}
            {@const clip = clipsById.get(clipId)}
            <div
              class="seq-clip-row"
              class:selected={studio.selectedClipId === clipId}
              role="button"
              tabindex="0"
              onclick={() => {
                studio.selectClip(clipId);
                if (clip) studio.seek(clip.startUs);
              }}
              onkeydown={(e) => {
                if (e.key === 'Enter') {
                  studio.selectClip(clipId);
                  if (clip) studio.seek(clip.startUs);
                }
              }}
            >
              <span class="mono muted" style="font-size:10px;">#{idx + 1}</span>
              <span class="seq-clip-label">{clip?.label ?? clipId.slice(0, 8)}</span>
              {#if clip}
                <span class="seq-clip-tc mono">{formatTimecode(clip.startUs, fps)}</span>
              {/if}
              <div class="seq-clip-btns">
                <button
                  type="button"
                  class="icon-btn"
                  style="width:20px; height:20px;"
                  disabled={idx === 0}
                  title="Monter"
                  onclick={(e) => {
                    e.stopPropagation();
                    void reorderClip(seq.sequence_id, clipId, idx - 1);
                  }}
                >
                  <Icon name="arrowUp" size={11} />
                </button>
                <button
                  type="button"
                  class="icon-btn"
                  style="width:20px; height:20px;"
                  disabled={idx === seq.clip_ids.length - 1}
                  title="Descendre"
                  onclick={(e) => {
                    e.stopPropagation();
                    void reorderClip(seq.sequence_id, clipId, idx + 1);
                  }}
                >
                  <Icon name="arrowDown" size={11} />
                </button>
                <button
                  type="button"
                  class="icon-btn"
                  style="width:20px; height:20px;"
                  title="Retirer de la séquence"
                  onclick={(e) => {
                    e.stopPropagation();
                    void removeClip(seq.sequence_id, clipId);
                  }}
                >
                  <Icon name="close" size={10} />
                </button>
              </div>
            </div>
          {/each}
        </div>
      </div>
    {/each}
  {/if}

  <div class="flat-section-title">
    Calques du montage ({filteredLayers.length}{#if filteredLayers.length !== studio.allClips.length} / {studio.allClips.length}{/if})
  </div>

  {#if studio.allClips.length === 0}
    <div class="muted" style="font-size:11.5px;">Aucun clip posé sur la timeline.</div>
  {:else}
    <div class="seq-filter-row">
      <div class="seq-search-box">
        <Icon name="search" size={12} />
        <input
          class="seq-search-input"
          type="text"
          placeholder="Filtrer les calques…"
          bind:value={layerSearch}
        />
        {#if layerSearch}
          <button
            type="button"
            class="seq-search-clear"
            aria-label="Effacer le filtre"
            onclick={() => (layerSearch = '')}
          >
            <Icon name="close" size={10} />
          </button>
        {/if}
      </div>
      <div class="seq-filter-pills">
        <button
          type="button"
          class="seq-pill"
          class:active={layerFilter === 'all'}
          onclick={() => (layerFilter = 'all')}
        >
          Tous ({layerCounts.all})
        </button>
        {#if layerCounts.video > 0}
          <button
            type="button"
            class="seq-pill"
            class:active={layerFilter === 'video'}
            onclick={() => (layerFilter = 'video')}
          >
            Vidéo ({layerCounts.video})
          </button>
        {/if}
        {#if layerCounts.image > 0}
          <button
            type="button"
            class="seq-pill"
            class:active={layerFilter === 'image'}
            onclick={() => (layerFilter = 'image')}
          >
            Images ({layerCounts.image})
          </button>
        {/if}
        {#if layerCounts.text > 0}
          <button
            type="button"
            class="seq-pill"
            class:active={layerFilter === 'text'}
            onclick={() => (layerFilter = 'text')}
          >
            Texte ({layerCounts.text})
          </button>
        {/if}
        {#if layerCounts.audio > 0}
          <button
            type="button"
            class="seq-pill"
            class:active={layerFilter === 'audio'}
            onclick={() => (layerFilter = 'audio')}
          >
            Audio ({layerCounts.audio})
          </button>
        {/if}
        {#if layerCounts.other > 0}
          <button
            type="button"
            class="seq-pill"
            class:active={layerFilter === 'other'}
            onclick={() => (layerFilter = 'other')}
          >
            Autres ({layerCounts.other})
          </button>
        {/if}
      </div>
    </div>

    {#if filteredLayers.length === 0}
      <div class="muted" style="font-size:11.5px; padding:4px 0;">
        Aucun calque ne correspond au filtre.
      </div>
    {:else}
      <div class="seq-clips">
        {#each filteredLayers as clip (clip.clipId)}
          <button
            type="button"
            class="seq-clip-row"
            class:selected={studio.selectedClipId === clip.clipId}
            onclick={() => {
              studio.selectClip(clip.clipId);
              studio.seek(clip.startUs);
            }}
          >
            <span class="badge seq-kind-badge">{kindLabelMap[clip.kind] ?? clip.kind}</span>
            <span class="seq-clip-label">{clip.label}</span>
            <span class="seq-clip-tc mono">{formatTimecode(clip.startUs, fps)}</span>
          </button>
        {/each}
      </div>
    {/if}
  {/if}
</div>

<style>
  .seq-wrap { display: flex; flex-direction: column; gap: 8px; }
  .seq-create-row { display: flex; align-items: center; gap: 6px; }
  .seq-filter-row { display: flex; flex-direction: column; gap: 5px; }
  .seq-search-box {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 26px;
    padding: 0 8px;
    border-radius: 6px;
    background: var(--bg-app);
    color: var(--text-muted);
  }
  .seq-search-input {
    flex: 1;
    min-width: 0;
    border: none;
    background: transparent;
    color: var(--text-primary);
    font-size: 11px;
    outline: none;
  }
  .seq-search-clear {
    border: none;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    padding: 2px;
    display: inline-flex;
    align-items: center;
  }
  .seq-search-clear:hover { color: var(--text-primary); }
  .seq-filter-pills { display: flex; flex-wrap: wrap; gap: 4px; }
  .seq-pill {
    height: 22px;
    padding: 0 7px;
    border: none;
    border-radius: 999px;
    background: var(--bg-surface);
    color: var(--text-secondary);
    font-size: 10px;
    font-weight: 500;
    cursor: pointer;
    transition: background 110ms ease, color 110ms ease;
  }
  .seq-pill:hover { background: var(--bg-surface-hover); color: var(--text-primary); }
  .seq-pill.active { background: var(--accent-soft); color: var(--accent); font-weight: 600; }
  .seq-clips { display: flex; flex-direction: column; gap: 3px; }
  .seq-clip-row {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 7px;
    border-radius: 6px;
    border: none;
    background: var(--bg-app);
    color: var(--text-primary);
    font-size: 11.5px;
    cursor: pointer;
    text-align: left;
  }
  .seq-clip-row:hover { background: var(--bg-surface-hover); }
  .seq-clip-row.selected { box-shadow: inset 0 0 0 1.5px var(--accent); }
  .seq-kind-badge { flex-shrink: 0; font-size: 9.5px; }
  .seq-clip-label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .seq-clip-tc {
    font-size: 10px;
    color: var(--text-muted);
    flex-shrink: 0;
  }
  .seq-clip-btns { display: flex; align-items: center; gap: 1px; }
</style>
