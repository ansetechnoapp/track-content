<script lang="ts">
  import Icon from '../../Icon.svelte';
  import {
    openMenuPosition,
    trackControlsVisibility,
    type CtxMenuState,
    type RenameModalState,
  } from './timelineHelpers';
  import { studio, type ExtendedComposition } from '../../../lib/studio.svelte';
  import { motionWorkspace } from '../../../lib/motionWorkspace.svelte';
  import { retentionRibbon } from '../../../lib/studio/retentionRibbon.svelte';
  import { tooltip } from '../../../lib/tooltip';

  let {
    comp,
    hiddenTrackIds,
    showSoloControls = false,
    rowHeightPx = 36,
    selectedTrackId = $bindable<string | null>(null),
    ctxMenu = $bindable<CtxMenuState>(null),
    renameModal = $bindable<RenameModalState>(null),
    createTrackDropActive = false,
    createTrackDropArmed = false,
    nextTrackLabel = '',
  }: {
    comp: ExtendedComposition;
    hiddenTrackIds: Set<string>;
    showSoloControls?: boolean;
    rowHeightPx?: number;
    selectedTrackId: string | null;
    ctxMenu: CtxMenuState;
    renameModal: RenameModalState;
    createTrackDropActive?: boolean;
    createTrackDropArmed?: boolean;
    nextTrackLabel?: string;
  } = $props();

  function getMasterInstanceForTrack(trackId: string) {
    const instances = comp.template_instances ?? [];
    if (instances.length === 0) return null;
    const trackClipIds = new Set<string>();
    for (const c of comp.video_clips) if (c.track_id === trackId) trackClipIds.add(c.clip_id);
    for (const c of comp.image_clips) if (c.track_id === trackId) trackClipIds.add(c.clip_id);
    for (const c of comp.text_clips) if (c.track_id === trackId) trackClipIds.add(c.clip_id);
    for (const c of comp.graphic_clips) if (c.track_id === trackId) trackClipIds.add(c.clip_id);
    for (const c of comp.audio_clips) if (c.track_id === trackId) trackClipIds.add(c.clip_id);
    return instances.find((inst) => trackClipIds.has(inst.master_clip_id)) ?? null;
  }

  function getTrackFamily(track: { track_id: string; name: string }): 'template' | 'audio' | 'text' | 'visual' | 'empty' {
    if (getMasterInstanceForTrack(track.track_id) || track.name.startsWith('template/')) return 'template';
    const hasVisual =
      comp.video_clips.some((c) => c.track_id === track.track_id) ||
      comp.image_clips.some((c) => c.track_id === track.track_id) ||
      comp.graphic_clips.some((c) => c.track_id === track.track_id) ||
      comp.quiz_clips.some((c) => c.track_id === track.track_id);
    if (hasVisual) return 'visual';
    if (comp.text_clips.some((c) => c.track_id === track.track_id)) return 'text';
    if (comp.audio_clips.some((c) => c.track_id === track.track_id)) return 'audio';
    return 'empty';
  }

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
  {#if retentionRibbon.curve}
    <div class="tl-retention-head" style="height:{retentionRibbon.insetPx}px;" title={retentionRibbon.curve.title}>
      <strong>Rétention</strong>
      {#if retentionRibbon.curve.views !== null}
        <span>{retentionRibbon.curve.views.toLocaleString('fr-FR')} vues</span>
      {/if}
    </div>
  {/if}
  {#each comp.tracks as track, tIdx (track.track_id)}
    {@const vis = trackControlsVisibility(comp, track)}
    {@const masterInstance = getMasterInstanceForTrack(track.track_id)}
    {@const trackFamily = getTrackFamily(track)}
    {@const audioAboveVisual = trackFamily === 'audio' && comp.tracks.slice(tIdx + 1).some((tr) => {
      const f = getTrackFamily(tr);
      return f === 'visual' || f === 'template';
    })}
    {@const isOverAbove = dragOverTrack?.trackId === track.track_id && dragOverTrack.position === 'above'}
    {@const isOverBelow = dragOverTrack?.trackId === track.track_id && dragOverTrack.position === 'below'}
    {#if !hiddenTrackIds.has(track.track_id)}
      <div
        class="tl-track-head"
        style="height:{rowHeightPx}px; min-height:{rowHeightPx}px;"
        class:family-visual={trackFamily === 'visual'}
        class:family-text={trackFamily === 'text'}
        class:family-audio={trackFamily === 'audio'}
        class:family-template={trackFamily === 'template'}
        class:family-empty={trackFamily === 'empty'}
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
        {#if masterInstance}
          <button
            type="button"
            class="track-btn"
            use:tooltip={masterInstance.is_collapsed ? 'Déplier les sous-pistes du gabarit' : 'Replier les sous-pistes du gabarit'}
            onclick={(e) => {
              e.stopPropagation();
              void motionWorkspace.toggleTemplateCollapse(masterInstance.instance_id);
            }}
          >
            <Icon name={masterInstance.is_collapsed ? 'chevronRight' : 'chevronDown'} size={11} />
          </button>
          {#if showSoloControls}
            <button
              type="button"
              class="track-btn"
              use:tooltip={'Isoler la pré-composition du gabarit'}
              onclick={(e) => {
                e.stopPropagation();
                void motionWorkspace.enterTemplateIsolation(masterInstance.instance_id);
              }}
            >
              <Icon name="expand" size={11} />
            </button>
          {/if}
        {/if}
        <span class="tl-track-family-icon" aria-hidden="true">
          {#if trackFamily === 'audio'}
            <Icon name="mic" size={11} />
          {:else if trackFamily === 'text'}
            <Icon name="text" size={11} />
          {:else if trackFamily === 'template'}
            <Icon name="layers" size={11} />
          {:else}
            <Icon name="media" size={11} />
          {/if}
        </span>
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
        {#if audioAboveVisual}
          <span
            style="color:var(--warning); display:inline-flex;"
            use:tooltip={'Piste audio au-dessus de pistes visuelles (haut = premier plan en pile Z)'}
          >
            <Icon name="alertTriangle" size={11} />
          </span>
        {/if}
        <div class="tl-track-actions">
          {#if showSoloControls}
            <button
              type="button"
              class="tl-solo-btn"
              class:active={motionWorkspace.soloTrackIds.includes(track.track_id)}
              use:tooltip={'Solo de piste'}
              onclick={(e) => {
                e.stopPropagation();
                motionWorkspace.toggleSoloTrack(track.track_id);
              }}
            >
              S
            </button>
            <button
              type="button"
              class="tl-shy-btn"
              class:active={motionWorkspace.isTrackShy(track.track_id)}
              use:tooltip={'Marquer la piste comme Shy (secondaire)'}
              onclick={(e) => {
                e.stopPropagation();
                motionWorkspace.toggleShyTrack(track.track_id);
              }}
            >
              H
            </button>
          {/if}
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
