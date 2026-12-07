<script lang="ts">
  import Icon from '../../Icon.svelte';
  import {
    openMenuPosition,
    trackControlsVisibility,
    type CtxMenuState,
    type RenameModalState,
  } from './timelineHelpers';
  import { studio, type ExtendedComposition } from '../../../lib/studio.svelte';

  let {
    comp,
    hiddenTrackIds,
    selectedTrackId = $bindable<string | null>(null),
    ctxMenu = $bindable<CtxMenuState>(null),
    renameModal = $bindable<RenameModalState>(null),
    createTrackDropActive = false,
    createTrackDropArmed = false,
    nextTrackLabel = '',
  }: {
    comp: ExtendedComposition;
    hiddenTrackIds: Set<string>;
    selectedTrackId: string | null;
    ctxMenu: CtxMenuState;
    renameModal: RenameModalState;
    createTrackDropActive?: boolean;
    createTrackDropArmed?: boolean;
    nextTrackLabel?: string;
  } = $props();

  let dragTrackId = $state<string | null>(null);
  let dragOverTrack = $state<{ trackId: string; position: 'above' | 'below' } | null>(null);

  function startTrackDrag(event: DragEvent, trackId: string): void {
    if (!event.dataTransfer) return;
    dragTrackId = trackId;
    event.dataTransfer.effectAllowed = 'move';
    event.dataTransfer.setData('application/x-tc-track-reorder', trackId);
  }

  function handleTrackDragOver(event: DragEvent, trackId: string): void {
    if (!dragTrackId || dragTrackId === trackId) return;
    event.preventDefault();
    if (event.dataTransfer) event.dataTransfer.dropEffect = 'move';
    const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
    const position: 'above' | 'below' = event.clientY < rect.top + rect.height / 2 ? 'above' : 'below';
    dragOverTrack = { trackId, position };
  }

  function handleTrackDrop(event: DragEvent, targetIndex: number): void {
    event.preventDefault();
    const sourceId = dragTrackId ?? event.dataTransfer?.getData('application/x-tc-track-reorder');
    const pos = dragOverTrack?.position ?? 'above';
    dragTrackId = null;
    dragOverTrack = null;
    if (!sourceId) return;
    const sourceIndex = comp.tracks.findIndex((t) => t.track_id === sourceId);
    if (sourceIndex < 0) return;
    let nextIndex = pos === 'below' ? targetIndex + 1 : targetIndex;
    if (sourceIndex < nextIndex) nextIndex -= 1;
    nextIndex = Math.max(0, Math.min(comp.tracks.length - 1, nextIndex));
    if (nextIndex !== sourceIndex) {
      void studio.moveTrack(sourceId, nextIndex);
    }
  }
</script>

<div class="tl-headers">
  {#each comp.tracks as track, tIdx (track.track_id)}
    {@const vis = trackControlsVisibility(comp, track)}
    {@const isOverAbove = dragOverTrack?.trackId === track.track_id && dragOverTrack.position === 'above'}
    {@const isOverBelow = dragOverTrack?.trackId === track.track_id && dragOverTrack.position === 'below'}
    {#if !hiddenTrackIds.has(track.track_id)}
      <div
        class="tl-track-head"
        role="button"
        tabindex="0"
        draggable="true"
        class:selected={selectedTrackId === track.track_id}
        class:dragging-track={dragTrackId === track.track_id}
        class:drag-over-above={isOverAbove}
        class:drag-over-below={isOverBelow}
        ondragstart={(e) => startTrackDrag(e, track.track_id)}
        ondragover={(e) => handleTrackDragOver(e, track.track_id)}
        ondragleave={() => {
          if (dragOverTrack?.trackId === track.track_id) dragOverTrack = null;
        }}
        ondrop={(e) => handleTrackDrop(e, tIdx)}
        ondragend={() => {
          dragTrackId = null;
          dragOverTrack = null;
        }}
        onclick={() => (selectedTrackId = track.track_id)}
        onkeydown={(e) => {
          if (e.key === 'Enter') selectedTrackId = track.track_id;
        }}
        oncontextmenu={(e) => {
          e.preventDefault();
          e.stopPropagation();
          selectedTrackId = track.track_id;
          const pos = openMenuPosition(e.clientX, e.clientY);
          ctxMenu = { kind: 'track', x: pos.left, y: pos.top, trackId: track.track_id, index: tIdx };
        }}
      >
        <span class="tl-track-grip" title="Glisser pour réordonner la piste" aria-hidden="true">⋮⋮</span>
        <span
          class="track-name"
          role="button"
          tabindex="0"
          title={`${track.name} — double-clic pour renommer · glisser pour réordonner`}
          onkeydown={(e) => {
            if (e.key === 'F2' || e.key === 'Enter') {
              e.stopPropagation();
              renameModal = { kind: 'track', id: track.track_id, currentName: track.name, draft: track.name };
            }
          }}
          ondblclick={(e) => {
            e.stopPropagation();
            renameModal = { kind: 'track', id: track.track_id, currentName: track.name, draft: track.name };
          }}
        >
          {track.name}
        </span>
        <div style="display:flex; gap:1px;">
          <button
            class="icon-btn"
            style="width:20px; height:20px;"
            class:active={track.locked}
            title={track.locked ? `Déverrouiller la piste « ${track.name} »` : `Verrouiller la piste « ${track.name} »`}
            onclick={(e) => {
              e.stopPropagation();
              void studio.toggleTrackField(track.track_id, 'locked');
            }}
          >
            <Icon name={track.locked ? 'lock' : 'unlock'} size={11} />
          </button>
          {#if vis.showEye}
            <button
              class="icon-btn"
              style="width:20px; height:20px;"
              class:active={!track.visible}
              title={track.visible ? `Masquer la piste « ${track.name} »` : `Afficher la piste « ${track.name} »`}
              onclick={(e) => {
                e.stopPropagation();
                void studio.toggleTrackField(track.track_id, 'visible');
              }}
            >
              <Icon name={track.visible ? 'eye' : 'eyeOff'} size={11} />
            </button>
          {/if}
          {#if vis.showSpeaker}
            <button
              class="icon-btn"
              style="width:20px; height:20px;"
              class:active={track.muted}
              title={track.muted ? `Activer le son de la piste « ${track.name} »` : `Couper le son de la piste « ${track.name} »`}
              onclick={(e) => {
                e.stopPropagation();
                void studio.toggleTrackField(track.track_id, 'muted');
              }}
            >
              <Icon name={track.muted ? 'volumeOff' : 'volume'} size={11} />
            </button>
          {/if}
          <button
            class="icon-btn"
            style="width:18px; height:20px;"
            title={`Actions de la piste « ${track.name} »`}
            onclick={(e) => {
              e.stopPropagation();
              selectedTrackId = track.track_id;
              const pos = openMenuPosition(e.clientX, e.clientY);
              ctxMenu = { kind: 'track', x: pos.left, y: pos.top, trackId: track.track_id, index: tIdx };
            }}
          >
            <Icon name="kebab" size={11} />
          </button>
        </div>
      </div>
    {/if}
  {/each}

  {#if createTrackDropActive}
    <div
      class="tl-track-head tl-track-head-placeholder"
      class:armed={createTrackDropArmed}
      aria-hidden="true"
    >
      <span class="tl-track-grip">+</span>
      <span class="track-name">{nextTrackLabel || `Piste ${comp.tracks.length + 1}`}</span>
      <div class="tl-track-placeholder-icons">
        <Icon name="unlock" size={11} />
        <Icon name="eye" size={11} />
        <Icon name="volume" size={11} />
      </div>
    </div>
  {/if}
</div>
