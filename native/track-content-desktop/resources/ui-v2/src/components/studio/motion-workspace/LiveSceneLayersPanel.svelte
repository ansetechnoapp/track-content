<script lang="ts">
  import Icon from '../../Icon.svelte';
  import { tooltip } from '../../../lib/tooltip';
  import { studio } from '../../../lib/studio.svelte';
  import { motionWorkspace } from '../../../lib/motionWorkspace.svelte';
  import { motionCraftLive } from '../../../lib/studio/motionCraftLive.svelte';

  const comp = $derived(studio.activeComp);
  const layers = $derived(motionCraftLive.layers);
  const selectedId = $derived(motionCraftLive.selectedElementId);
  const activeSceneId = $derived(motionWorkspace.activeLiveSceneClipId ?? motionCraftLive.clipId);
  const allLiveScenes = $derived(
    Object.values(motionCraftLive.liveSceneIndex).sort((a, b) => a.startUs - b.startUs),
  );

  function fmtSec(s: number): string {
    return `${s.toFixed(1)}s`;
  }

  function sceneDisplayLabel(clipId: string, component: string): string {
    const ref = studio.allClips.find((c) => c.clipId === clipId);
    if (ref?.label) return ref.label;
    return component.replace(/_/g, ' ');
  }
</script>

<aside class="ls-layers-panel">
  <div class="ls-panel-head">
    <span class="ls-panel-title">Calques ({layers.length})</span>
    <div class="ls-add-bar">
      <button type="button" class="btn xs" use:tooltip={{ label: 'Ajouter un texte libre' }} onclick={() => motionCraftLive.addElement('text')}>+ Texte</button>
      <button type="button" class="btn xs" use:tooltip={{ label: 'Ajouter un badge' }} onclick={() => motionCraftLive.addElement('badge')}>+ Badge</button>
      <button type="button" class="btn xs" use:tooltip={{ label: 'Ajouter une flèche' }} onclick={() => motionCraftLive.addElement('arrow')}>+ →</button>
    </div>
  </div>

  <div class="ls-layers-list">
    {#if !activeSceneId}
      <div class="ls-empty">
        Sélectionne une scène ci-dessous ou double-clique un clip Motion Craft dans la timeline.
      </div>
    {:else if layers.length === 0}
      <div class="ls-empty">Analyse des éléments de la scène…</div>
    {:else}
      {#each layers as item (item.id)}
        {@const isSel = selectedId === item.id}
        <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
        <div
          class="ls-layer-row"
          class:is-selected={isSel}
          class:is-hidden={item.hidden}
          onclick={() => motionCraftLive.selectElement(item.id)}
        >
          <span class="ls-kind-dot" data-kind={item.kind}></span>
          <div class="ls-layer-meta">
            <span class="ls-layer-name" title={item.label}>{item.label}</span>
            <span class="ls-layer-sub mono">
              {item.kind} · {fmtSec(item.startSec)}–{fmtSec(item.startSec + item.durationSec)}
            </span>
          </div>
          <div class="ls-row-actions">
            <button
              type="button"
              class="ls-icon-btn"
              class:is-active={item.hidden}
              use:tooltip={{ label: item.hidden ? 'Afficher' : 'Masquer' }}
              onclick={(e) => {
                e.stopPropagation();
                motionCraftLive.removeOrHideElement(item.id);
              }}
            >
              <Icon name="eye" size={11.5} />
            </button>
            <button
              type="button"
              class="ls-icon-btn"
              class:is-active={item.locked}
              use:tooltip={{ label: item.locked ? 'Déverrouiller' : 'Verrouiller' }}
              onclick={(e) => {
                e.stopPropagation();
                motionCraftLive.toggleLayerLocked(item.id);
              }}
            >
              <Icon name="lock" size={11.5} />
            </button>
            <button
              type="button"
              class="ls-icon-btn"
              use:tooltip={{ label: 'Monter au premier plan' }}
              onclick={(e) => {
                e.stopPropagation();
                motionCraftLive.reorderLayerZ(item.id, 1);
              }}
            >
              ↑
            </button>
            <button
              type="button"
              class="ls-icon-btn"
              use:tooltip={{ label: 'Dupliquer' }}
              onclick={(e) => {
                e.stopPropagation();
                motionCraftLive.duplicateElement(item.id);
              }}
            >
              <Icon name="copy" size={11.5} />
            </button>
          </div>
        </div>
      {/each}
    {/if}
  </div>

  {#if allLiveScenes.length > 0 && comp}
    <div class="ls-scenes-foot">
      <div class="ls-foot-title">Scènes du montage ({allLiveScenes.length})</div>
      <div class="ls-scenes-list">
        {#each allLiveScenes as sc, idx (sc.clipId)}
          <button
            type="button"
            class="ls-scene-pill"
            class:is-active={activeSceneId === sc.clipId}
            onclick={() => motionWorkspace.focusLiveSceneClip(sc.clipId)}
            title={sceneDisplayLabel(sc.clipId, sc.component)}
          >
            <span class="mono">S{idx + 1}</span>
            <span class="ls-scene-name">{sc.component.replace(/_/g, ' ')}</span>
            <span class="mono ls-scene-t">{(sc.startUs / 1_000_000).toFixed(1)}s</span>
          </button>
        {/each}
      </div>
    </div>
  {/if}
</aside>

<style>
  .ls-layers-panel {
    width: 244px;
    flex: 0 0 244px;
    display: flex;
    flex-direction: column;
    min-height: 0;
    background: var(--bg-panel);
    border-radius: var(--radius-panel);
    box-shadow: var(--shadow-island);
    overflow: hidden;
  }
  .ls-panel-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 7px 8px;
    border-bottom: 1px solid var(--separator);
    background: var(--bg-surface);
    gap: 4px;
  }
  .ls-panel-title {
    font-size: 11.5px;
    font-weight: 700;
    color: var(--text-primary);
    white-space: nowrap;
  }
  .ls-add-bar {
    display: inline-flex;
    gap: 3px;
  }
  .ls-layers-list {
    flex: 1 1 0;
    min-height: 0;
    overflow-y: auto;
    padding: 6px;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .ls-empty {
    padding: 16px 8px;
    font-size: 11px;
    color: var(--text-muted);
    text-align: center;
    line-height: 1.4;
  }
  .ls-layer-row {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 5px 6px;
    border-radius: 6px;
    border: 1px solid transparent;
    background: var(--bg-surface);
    cursor: pointer;
  }
  .ls-layer-row:hover {
    border-color: var(--separator);
    background: var(--bg-surface-hover);
  }
  .ls-layer-row.is-selected {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .ls-layer-row.is-hidden {
    opacity: 0.48;
  }
  .ls-kind-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    flex-shrink: 0;
    background: var(--accent);
  }
  .ls-kind-dot[data-kind='text'] { background: var(--track-text); }
  .ls-kind-dot[data-kind='image'] { background: var(--track-visual); }
  .ls-kind-dot[data-kind='badge'] { background: var(--warning); }
  .ls-layer-meta {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .ls-layer-name {
    font-size: 11px;
    font-weight: 600;
    color: var(--text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .ls-layer-sub {
    font-size: 9.5px;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }
  .ls-row-actions {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    flex-shrink: 0;
    opacity: 0.72;
  }
  .ls-layer-row:hover .ls-row-actions,
  .ls-layer-row.is-selected .ls-row-actions {
    opacity: 1;
  }
  .ls-icon-btn {
    width: 20px;
    height: 20px;
    border: none;
    border-radius: 4px;
    background: transparent;
    color: var(--text-secondary);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 10px;
    cursor: pointer;
    padding: 0;
  }
  .ls-icon-btn:hover {
    background: var(--bg-surface-hover);
    color: var(--text-primary);
  }
  .ls-icon-btn.is-active {
    color: var(--accent);
    background: var(--accent-soft);
  }
  .ls-scenes-foot {
    border-top: 1px solid var(--separator);
    background: var(--bg-surface);
    padding: 6px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    max-height: 150px;
    overflow-y: auto;
  }
  .ls-foot-title {
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-muted);
    padding: 0 2px;
  }
  .ls-scenes-list {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .ls-scene-pill {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 6px;
    border-radius: 5px;
    border: 1px solid transparent;
    background: var(--bg-panel);
    color: var(--text-secondary);
    font-size: 10.5px;
    cursor: pointer;
    text-align: left;
  }
  .ls-scene-pill:hover {
    background: var(--bg-surface-hover);
    color: var(--text-primary);
  }
  .ls-scene-pill.is-active {
    border-color: var(--accent-stroke);
    background: var(--accent-soft);
    color: var(--accent);
    font-weight: 600;
  }
  .ls-scene-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .ls-scene-t {
    font-size: 9.5px;
    opacity: 0.75;
    flex-shrink: 0;
  }
</style>
