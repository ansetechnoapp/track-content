<script lang="ts">
  import { formatTimecode, studio } from '../../../lib/studio.svelte';
  import { app } from '../../../lib/state.svelte';
  import { createDragEntity, sendEntityToChat } from '../../../lib/dragEntity';

  let {
    fps,
    shareScopeOpen = $bindable<number | null>(null),
  }: {
    fps: number;
    shareScopeOpen: number | null;
  } = $props();

  let shareChipScroller = $state<HTMLElement | null>(null);
  const comp = $derived(studio.activeComp);

  function sendTargetsToChat(): void {
    for (const target of studio.shareTargets) {
      if (target.kind === 'range') {
        const rangeLabel = `${formatTimecode(target.startUs, fps)}–${formatTimecode(target.endUs, fps)}`;
        sendEntityToChat(
          createDragEntity({
            kind: 'time_range',
            id: `${Math.round(target.startUs / 1000)}-${Math.round(target.endUs / 1000)}`,
            label: `Plage ${rangeLabel}`,
            startUs: target.startUs,
            endUs: target.endUs,
            projectId: app.activeProject.projectId,
            compositionId: comp?.composition_id,
          }),
          { openPanel: true },
        );
      } else {
        const clip = studio.allClips.find((c) => c.clipId === target.clipId);
        sendEntityToChat(
          createDragEntity({
            kind: 'clip',
            id: target.clipId,
            label: clip?.label ?? target.clipId.slice(0, 8),
            startUs: clip?.startUs,
            endUs: clip ? clip.startUs + clip.durationUs : undefined,
            projectId: app.activeProject.projectId,
            compositionId: comp?.composition_id,
          }),
          { openPanel: true },
        );
      }
    }
  }
</script>

<!-- Barre À PARTAGER (`share_selection.rs::selection_bar`) -->
<div class="tl-share-bar">
  <span class="tl-share-label">À PARTAGER</span>
  {#if studio.shareTargets.length > 1}
    <button
      class="tl-tool-btn"
      title="Faire défiler les cibles vers la gauche"
      onclick={() => shareChipScroller?.scrollBy({ left: -160, behavior: 'smooth' })}
    >
      ‹
    </button>
    <button
      class="tl-tool-btn"
      title="Faire défiler les cibles vers la droite"
      onclick={() => shareChipScroller?.scrollBy({ left: 160, behavior: 'smooth' })}
    >
      ›
    </button>
  {/if}
  <div class="tl-share-chips" bind:this={shareChipScroller}>
    {#if studio.shareTargets.length === 0}
      <span class="muted" style="font-size:11px;">
        Glisse sur la timeline pour ajouter un passage · clique un clip pour l’ajouter entier
      </span>
    {:else}
      {#each studio.shareTargets as target, idx (idx)}
        <span class="tl-share-chip">
          <strong style="color:var(--accent);">{String.fromCharCode(65 + idx)}</strong>
          {#if target.kind === 'range'}
            <span>
              PASSAGE · {formatTimecode(target.startUs, fps)}–{formatTimecode(target.endUs, fps)}
            </span>
            <button
              class="tl-share-scope"
              title="Choisir les pistes visées par ce passage"
              onclick={(e) => {
                e.stopPropagation();
                shareScopeOpen = shareScopeOpen === idx ? null : idx;
              }}
            >
              {target.trackIds ? `Pistes : ${target.trackIds.length}` : 'Pistes : toutes'}
            </button>
            {#if shareScopeOpen === idx}
              <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
              <div
                class="tl-ctx-menu"
                style="left:0; top:20px; min-width:160px;"
                onclick={(e) => e.stopPropagation()}
              >
                <button
                  class="tl-ctx-item"
                  disabled={(comp?.tracks.length ?? 0) <= 1}
                  onclick={() => {
                    studio.setShareRangeAllTracks(idx);
                    shareScopeOpen = null;
                  }}
                >
                  <span>{target.trackIds ? '○' : '●'} Toutes les pistes</span>
                </button>
                <div class="tl-ctx-sep"></div>
                {#each comp?.tracks ?? [] as tr (tr.track_id)}
                  {@const checked = !target.trackIds || target.trackIds.includes(tr.track_id)}
                  <button
                    class="tl-ctx-item"
                    disabled={(comp?.tracks.length ?? 0) <= 1}
                    onclick={() => studio.toggleShareRangeTrack(idx, tr.track_id)}
                  >
                    <span>{checked ? '☑' : '☐'} {tr.name}</span>
                  </button>
                {/each}
              </div>
            {/if}
          {:else}
            {@const clip = studio.allClips.find((c) => c.clipId === target.clipId)}
            <span>CLIP · {clip?.label ?? target.clipId.slice(0, 8)}</span>
          {/if}
          <button
            class="tl-share-x"
            title="Retirer cette cible"
            onclick={() => studio.removeShareTarget(idx)}
          >
            ×
          </button>
        </span>
      {/each}
    {/if}
  </div>
  <div style="display:flex; gap:5px; flex-shrink:0;">
    <button
      class="btn xs primary"
      disabled={studio.shareTargets.length === 0}
      title="Joindre ces cibles directement dans le Chat intégré"
      onclick={sendTargetsToChat}
    >
      → Chat
    </button>
    <button
      class="btn xs"
      disabled={studio.shareTargets.length === 0}
      onclick={() => studio.clearShareTargets()}
    >
      Tout effacer
    </button>
  </div>
</div>

<style>
  .tl-share-bar {
    height: 34px;
    min-height: 34px;
    padding: 0 8px;
    background: var(--bg-app);
    border-bottom: 1px solid var(--separator);
    display: flex;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
  }
  .tl-share-label {
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.05em;
    color: var(--text-muted);
    flex-shrink: 0;
  }
  .tl-share-chips {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .tl-share-chips::-webkit-scrollbar { display: none; }
  .tl-share-chip {
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 2px 7px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    font-size: 11px;
    white-space: nowrap;
  }
  .tl-share-scope {
    border: 1px solid var(--border-subtle);
    background: var(--bg-panel);
    color: var(--text-secondary);
    border-radius: var(--radius-pill);
    padding: 1px 6px;
    font-size: 10px;
    cursor: pointer;
  }
  .tl-share-x {
    border: none;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    padding: 0 2px;
    font-size: 13px;
  }
</style>
