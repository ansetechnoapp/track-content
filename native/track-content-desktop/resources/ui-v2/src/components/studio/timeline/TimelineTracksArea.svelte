<script lang="ts">
  import Icon from '../../Icon.svelte';
  import { bridge } from '../../../lib/ipc';
  import { studioX5 } from '../../../lib/studio/studioX5.svelte';
  import {
    studio,
    type ExtendedComposition,
    type UnifiedClipRef,
  } from '../../../lib/studio.svelte';
  import {
    formatRulerLabel,
    openMenuPosition,
    type CtxMenuState,
  } from './timelineHelpers';
  import {
    detectExternalDragKind,
    type ClipDragState,
    type ExternalDropPreview,
  } from './timelineDrag';
  import {
    buildWaveformPath,
    clipKeyframeDots,
    clipVisualBadges,
  } from './timelineMediaVisuals';
  import { timelineViewport } from '../../../lib/studio/timelineViewport.svelte';
  import {
    buildPinnedClipIdSet,
    computeVisibleTimeWindowUs,
    filterVisibleTrackClips,
  } from './timelineViewportVirtualizer';

  let {
    comp,
    laneWidthPx,
    pxPerSec,
    fps,
    rulerTicks,
    hiddenTrackIds,
    disabledSet,
    mutedSourceSet,
    linkedClipIds,
    firstVisibleTrackId,
    displayedWorkArea,
    shareRangeDrag,
    externalDrop = $bindable(),
    clipDrag,
    previewAxisUs = $bindable(),
    activeSnapGuideUs,
    createTrackDropActive,
    createTrackDropArmed,
    newTrackMovingGhosts,
    nextTrackLabel,
    audioWaveforms,
    videoThumbs,
    lanesInnerEl = $bindable(),
    suppressNextClipClick = $bindable(),
    ctxMenu = $bindable(),
    effectiveTrackForClip,
    effectiveBoundsForClip,
    clipAssetPath,
    workAreaIncludesTrack,
    startLanePointerDown,
    handleLanesPointerMove,
    updateExternalDrop,
    onLaneDrop,
    onNewTrackDrop,
    startClipPointer,
    snapWithGuide,
    clientXToUs,
  }: {
    comp: ExtendedComposition;
    laneWidthPx: number;
    pxPerSec: number;
    fps: number;
    rulerTicks: { sec: number; major: boolean; label: string }[];
    hiddenTrackIds: Set<string>;
    disabledSet: Set<string>;
    mutedSourceSet: Set<string>;
    linkedClipIds: Set<string>;
    firstVisibleTrackId: string | null;
    displayedWorkArea: { inUs: number | null; outUs: number | null };
    shareRangeDrag: { startUs: number; currentUs: number } | null;
    externalDrop: ExternalDropPreview | null;
    clipDrag: ClipDragState | null;
    previewAxisUs: number | null;
    activeSnapGuideUs: number | null;
    createTrackDropActive: boolean;
    createTrackDropArmed: boolean;
    newTrackMovingGhosts: Array<{ clipId: string; startUs: number; durationUs: number; label: string }>;
    nextTrackLabel: string;
    audioWaveforms: Record<string, number[]>;
    videoThumbs: Record<string, string>;
    lanesInnerEl: HTMLElement | null;
    suppressNextClipClick: boolean;
    ctxMenu: CtxMenuState;
    effectiveTrackForClip: (clip: UnifiedClipRef) => string;
    effectiveBoundsForClip: (clip: UnifiedClipRef) => {
      startUs: number;
      durationUs: number;
      dragging: boolean;
    };
    clipAssetPath: (clip: UnifiedClipRef) => string | null;
    workAreaIncludesTrack: (trackId: string) => boolean;
    startLanePointerDown: (event: PointerEvent) => void;
    handleLanesPointerMove: (event: PointerEvent) => void;
    updateExternalDrop: (
      event: DragEvent,
      trackId: string | null,
      belowLast: boolean,
      hoverClipId: string | null,
    ) => void;
    onLaneDrop: (event: DragEvent, trackId: string) => void | Promise<void>;
    onNewTrackDrop: (event: DragEvent) => Promise<void>;
    startClipPointer: (
      event: PointerEvent,
      clip: UnifiedClipRef,
      mode: 'move' | 'trim-left' | 'trim-right',
    ) => void;
    snapWithGuide: (
      rawUs: number,
      bypassSnap: boolean,
      ignoreIds?: Set<string>,
    ) => { us: number; snapped: boolean; guideUs: number | null };
    clientXToUs: (clientX: number, containerEl: HTMLElement) => number;
  } = $props();

  let showInsertIndicator = $derived(
    Boolean(clipDrag?.moved && clipDrag.mode === 'move' && clipDrag.insertTrackAtIndex !== null),
  );
  let insertTargetIndex = $derived(clipDrag?.insertTrackAtIndex ?? -1);

  const visibleTimeWindow = $derived(
    computeVisibleTimeWindowUs(
      timelineViewport.scrollLeft,
      timelineViewport.viewportWidthPx,
      pxPerSec,
      420,
    ),
  );
  const pinnedClipIds = $derived(
    buildPinnedClipIdSet(
      studio.selectedClipIds,
      clipDrag?.movingClipIds ?? [],
      externalDrop?.hoverClipId,
    ),
  );

  $effect(() => {
    const inner = lanesInnerEl;
    if (!inner) return;
    const scrollEl = inner.closest('.tl-tracks-scroll') as HTMLElement | null;
    if (!scrollEl) return;

    const syncMetrics = (): void => {
      timelineViewport.setViewportWidth(scrollEl.clientWidth);
      timelineViewport.setScrollLeft(scrollEl.scrollLeft);
    };
    syncMetrics();

    const ro = new ResizeObserver(syncMetrics);
    ro.observe(scrollEl);
    scrollEl.addEventListener('scroll', syncMetrics, { passive: true });
    return () => {
      ro.disconnect();
      scrollEl.removeEventListener('scroll', syncMetrics);
    };
  });
</script>

<div
  class="tl-lanes-wrap"
  class:split-mode={studio.toolMode === 'split'}
  class:is-clip-dragging={Boolean(clipDrag?.moved)}
>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    bind:this={lanesInnerEl}
    style="width:{laneWidthPx}px; position:relative; min-height:100%;"
    onpointerdown={startLanePointerDown}
    onpointermove={handleLanesPointerMove}
    onpointerleave={() => (previewAxisUs = null)}
  >
    {#each rulerTicks as tick (tick.sec)}
      {#if tick.sec > 0 && tick.major}
        <div class="tl-gridline" style="left:{tick.sec * pxPerSec}px;"></div>
      {/if}
    {/each}

    {#if studio.shareSelectionEnabled && shareRangeDrag}
      {@const a = Math.min(shareRangeDrag.startUs, shareRangeDrag.currentUs)}
      {@const b = Math.max(shareRangeDrag.startUs, shareRangeDrag.currentUs)}
      <div
        class="tl-share-band"
        style="left:{(a / 1_000_000) * pxPerSec}px; width:{Math.max(4, ((b - a) / 1_000_000) * pxPerSec)}px;"
      ></div>
    {/if}

    {#each comp.tracks as track, tIdx (track.track_id)}
      {@const clips = studio.allClips.filter((c) => effectiveTrackForClip(c) === track.track_id)}
      {@const visibleClips = filterVisibleTrackClips(clips, visibleTimeWindow, effectiveBoundsForClip, pinnedClipIds)}
      {@const isDropTarget = externalDrop?.trackId === track.track_id && !externalDrop.belowLast}
      {#if showInsertIndicator && insertTargetIndex === tIdx}
        <div class="tl-insert-indicator">
          <span class="tl-insert-indicator-pill">+ Nouvelle piste ici · {nextTrackLabel}</span>
          {#each newTrackMovingGhosts as ghost (ghost.clipId)}
            <div
              class="tl-drop-ghost"
              style="left:{(ghost.startUs / 1_000_000) * pxPerSec}px; width:{Math.max(26, (ghost.durationUs / 1_000_000) * pxPerSec)}px;"
            >
              <span>{ghost.label}</span>
            </div>
          {/each}
        </div>
      {/if}
      {#if !hiddenTrackIds.has(track.track_id)}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          class="tl-lane"
          class:is-even={tIdx % 2 === 1}
          class:locked={track.locked}
          class:track-hidden={!track.visible}
          class:has-selected-clip={clips.some((c) => studio.selectedClipIds.includes(c.clipId))}
          class:drop-target={isDropTarget && !track.locked}
          class:drop-locked={isDropTarget && track.locked}
          class:drag-target-valid={clipDrag?.moved && clipDrag.mode === 'move' && clipDrag.insertTrackAtIndex === null && clipDrag.previewTrackId === track.track_id && !clipDrag.targetTrackLocked && !clipDrag.willAutoStack}
          class:drag-target-autostack={clipDrag?.moved && clipDrag.mode === 'move' && clipDrag.insertTrackAtIndex === null && clipDrag.previewTrackId === track.track_id && clipDrag.willAutoStack}
          class:drag-target-locked={clipDrag?.moved && clipDrag.mode === 'move' && clipDrag.previewTrackId === track.track_id && clipDrag.targetTrackLocked}
          data-track-id={track.track_id}
          data-track-index={tIdx}
          ondragover={(e) => updateExternalDrop(e, track.track_id, false, null)}
          ondrop={(e) => onLaneDrop(e, track.track_id)}
        >
          {#if displayedWorkArea.inUs !== null && displayedWorkArea.outUs !== null && displayedWorkArea.outUs > displayedWorkArea.inUs && workAreaIncludesTrack(track.track_id)}
            <div
              class="tl-work-band tl-work-band-lane"
              style="left:{(displayedWorkArea.inUs / 1_000_000) * pxPerSec}px; width:{((displayedWorkArea.outUs - displayedWorkArea.inUs) / 1_000_000) * pxPerSec}px;"
            ></div>
          {/if}

          {#if studio.shareSelectionEnabled}
            {#each studio.shareTargets as target, sIdx (sIdx)}
              {#if target.kind === 'range' && (!target.trackIds || target.trackIds.includes(track.track_id))}
                <div
                  class="tl-share-band"
                  style="left:{(target.startUs / 1_000_000) * pxPerSec}px; width:{Math.max(4, ((target.endUs - target.startUs) / 1_000_000) * pxPerSec)}px;"
                >
                  <span class="tl-share-badge">{String.fromCharCode(65 + sIdx)}</span>
                </div>
              {/if}
            {/each}
          {/if}

          {#if isDropTarget && externalDrop && externalDrop.kind !== 'effect'}
            <div
              class="tl-drop-ghost"
              class:locked={track.locked}
              style="left:{(externalDrop.startUs / 1_000_000) * pxPerSec}px; width:{Math.max(42, (externalDrop.durationUs / 1_000_000) * pxPerSec)}px;"
            >
              <span>{track.locked ? 'Piste verrouillée → nouvelle piste' : externalDrop.label}</span>
            </div>
          {:else if studio.allClips.length === 0 && track.track_id === firstVisibleTrackId}
            <span class="tl-lane-empty-hint">Glisser un média ou un texte ici pour commencer</span>
          {/if}

          {#each visibleClips as clip (clip.clipId)}
            {@const bounds = effectiveBoundsForClip(clip)}
            {@const effStart = bounds.startUs}
            {@const effDur = bounds.durationUs}
            {@const isDisabled = disabledSet.has(clip.clipId)}
            {@const isMutedSrc = mutedSourceSet.has(clip.clipId)}
            {@const isLinked = linkedClipIds.has(clip.clipId)}
            {@const badges = clipVisualBadges(comp, clip)}
            {@const kfDots = clipKeyframeDots(comp, clip, fps)}
            {@const assetPath = clipAssetPath(clip)}
            {@const wavePeaks = clip.kind === 'audio' && assetPath ? (audioWaveforms[assetPath] ?? null) : null}
            {@const assetObj = clip.assetId ? comp.assets.find((a) => a.asset_id === clip.assetId) : undefined}
            {@const thumbBg =
              clip.kind === 'image' && assetPath
                ? bridge.mediaUrl(assetPath, assetObj?.sha256 ? assetObj.sha256.slice(0, 12) : comp.revision)
                : clip.kind === 'video' && assetPath
                  ? (videoThumbs[assetPath] ?? null)
                  : null}
            {@const inShare = studio.shareTargets.some((t) => t.kind === 'clip' && t.clipId === clip.clipId)}
            {@const isEffectDropTarget = externalDrop?.kind === 'effect' && externalDrop.hoverClipId === clip.clipId}
            <div
              class="tl-clip {clip.kind}"
              class:selected={studio.selectedClipIds.includes(clip.clipId) || inShare}
              class:disabled={isDisabled}
              class:track-hidden={!track.visible}
              class:dragging={bounds.dragging}
              class:effect-drop-target={isEffectDropTarget}
              data-clip-id={clip.clipId}
              style="left:{(effStart / 1_000_000) * pxPerSec}px; width:{Math.max(26, (effDur / 1_000_000) * pxPerSec)}px;"
              role="button"
              tabindex="0"
              title={clipDrag?.moved ? undefined : `${clip.label} · ${formatRulerLabel(effStart / 1_000_000)}–${formatRulerLabel((effStart + effDur) / 1_000_000)} (${(effDur / 1_000_000).toFixed(2)} s)`}
              onpointerdown={(e) => startClipPointer(e, clip, 'move')}
              onclick={(e) => {
                e.stopPropagation();
                if (suppressNextClipClick) {
                  suppressNextClipClick = false;
                  return;
                }
                if (studio.toolMode === 'split' && lanesInnerEl) {
                  const clickedUs = snapWithGuide(clientXToUs(e.clientX, lanesInnerEl), e.ctrlKey).us;
                  void studio.splitClipAtTime(clip.clipId, clickedUs);
                  return;
                }
                if (studio.linkPendingClipId && studio.linkPendingClipId !== clip.clipId) {
                  const pending = studio.linkPendingClipId;
                  studio.linkPendingClipId = null;
                  studio.setSelection([pending, clip.clipId]);
                  void studio.toggleLinkSelection(clip.clipId);
                } else if (studio.shareSelectionEnabled) {
                  studio.toggleShareClip(clip.clipId);
                } else {
                  studio.selectClip(clip.clipId, e.ctrlKey || e.shiftKey);
                }
              }}
              oncontextmenu={(e) => {
                e.preventDefault();
                e.stopPropagation();
                if (!studio.selectedClipIds.includes(clip.clipId)) studio.selectClip(clip.clipId, false);
                const timeUs = lanesInnerEl ? clientXToUs(e.clientX, lanesInnerEl) : clip.startUs;
                const pos = openMenuPosition(e.clientX, e.clientY);
                ctxMenu = { kind: 'clip', x: pos.left, y: pos.top, clip, timeUs };
              }}
              ondragover={(e) => {
                if (detectExternalDragKind(e.dataTransfer) === 'effect') {
                  e.stopPropagation();
                  updateExternalDrop(e, track.track_id, false, clip.clipId);
                } else {
                  updateExternalDrop(e, track.track_id, false, null);
                }
              }}
              ondrop={(e) => {
                const eff = e.dataTransfer?.getData('application/x-tc-effect');
                const trSlug = e.dataTransfer?.getData('application/x-tc-transition');
                const lutSlug = e.dataTransfer?.getData('application/x-tc-grade');
                if (eff || trSlug || lutSlug) {
                  e.preventDefault();
                  e.stopPropagation();
                  externalDrop = null;
                  if (eff) void studio.toggleEffectOnClip(eff, clip.clipId);
                  else if (trSlug) void studioX5.setTransition(trSlug, undefined, clip.clipId);
                  else if (lutSlug) void studioX5.applyGrade({ lut_preset: lutSlug, intensity: 1 }, clip.clipId);
                }
              }}
              onkeydown={(e) => { if (e.key === 'Enter') studio.selectClip(clip.clipId); }}
            >
              <span class="tl-clip-head" aria-hidden="true"></span>
              {#if thumbBg}
                <span
                  class="tl-clip-thumbs"
                  aria-hidden="true"
                  style="background-image:url('{thumbBg}');"
                ></span>
              {/if}
              {#if wavePeaks && wavePeaks.length > 0}
                <svg class="tl-clip-wave" viewBox={`0 0 ${wavePeaks.length} 28`} preserveAspectRatio="none" aria-hidden="true">
                  <path d={buildWaveformPath(wavePeaks, 28)} />
                </svg>
              {/if}
              <span class="tl-clip-body">
                {#if isLinked}<Icon name="link" size={10} />{/if}
                {#if isMutedSrc}<Icon name="volumeOff" size={10} />{/if}
                <span style="overflow:hidden; text-overflow:ellipsis;">{clip.label}</span>
                {#if badges.isCandidate}
                  <span class="tl-clip-badge warn">À VALIDER</span>
                {/if}
                {#if badges.fxCount > 0}
                  <span class="tl-clip-badge fx">FX·{badges.fxCount}</span>
                {/if}
                {#if badges.varCount > 0}
                  <span class="tl-clip-badge var">VAR·{badges.varCount}</span>
                {/if}
                {#if badges.playbackRate !== null}
                  <span class="tl-clip-badge">{badges.playbackRate.toFixed(1)}×</span>
                {/if}
              </span>
              {#if kfDots.length > 0}
                <span class="tl-clip-kf-bar">
                  {#each kfDots as dot (dot.frame)}
                    <button
                      type="button"
                      class="tl-clip-kf-diamond"
                      style="left:{(dot.offsetUs / Math.max(1, effDur)) * 100}%;"
                      title={`Image-clé · frame ${dot.frame} (${dot.properties.join(', ')})`}
                      onpointerdown={(e) => e.stopPropagation()}
                      onclick={(e) => {
                        e.stopPropagation();
                        studio.selectClip(clip.clipId, false);
                        studio.seek(dot.absUs);
                      }}
                    ></button>
                  {/each}
                </span>
              {/if}
              {#if !track.locked && studio.toolMode !== 'split'}
                <span
                  class="tl-clip-handle tl-clip-handle-start"
                  title="Glisser pour rogner le début (point d’entrée In)"
                  role="separator"
                  tabindex="-1"
                  onpointerdown={(e) => startClipPointer(e, clip, 'trim-left')}
                ></span>
                <span
                  class="tl-clip-handle tl-clip-handle-end"
                  title="Glisser pour rogner la fin (point de sortie Out)"
                  role="separator"
                  tabindex="-1"
                  onpointerdown={(e) => startClipPointer(e, clip, 'trim-right')}
                ></span>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    {/each}

    {#if createTrackDropActive}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div
        class="tl-lane-drop"
        class:armed={createTrackDropArmed}
        ondragover={(e) => updateExternalDrop(e, null, true, null)}
        ondrop={(e) => void onNewTrackDrop(e)}
      >
        {#if externalDrop?.belowLast && externalDrop.kind !== 'effect'}
          <div
            class="tl-drop-ghost"
            style="left:{(externalDrop.startUs / 1_000_000) * pxPerSec}px; width:{Math.max(42, (externalDrop.durationUs / 1_000_000) * pxPerSec)}px;"
          >
            <span>{externalDrop.label}</span>
          </div>
        {:else if createTrackDropArmed && newTrackMovingGhosts.length > 0}
          {#each newTrackMovingGhosts as ghost (ghost.clipId)}
            <div
              class="tl-drop-ghost"
              style="left:{(ghost.startUs / 1_000_000) * pxPerSec}px; width:{Math.max(26, (ghost.durationUs / 1_000_000) * pxPerSec)}px;"
            >
              <span>{ghost.label}</span>
            </div>
          {/each}
        {:else}
          <span class="tl-lane-drop-label">+ Glisser ici pour créer « {nextTrackLabel} »</span>
        {/if}
      </div>
    {/if}

    {#if previewAxisUs !== null}
      <div
        class="tl-preview-axis"
        class:blade={studio.toolMode === 'split'}
        style="left:{(previewAxisUs / 1_000_000) * pxPerSec}px;"
      ></div>
    {/if}

    {#if activeSnapGuideUs !== null}
      <div class="tl-snap-guide" style="left:{(activeSnapGuideUs / 1_000_000) * pxPerSec}px;"></div>
    {/if}

    <div class="tl-playhead" style="left:{(studio.playheadUs / 1_000_000) * pxPerSec}px;"></div>
  </div>
</div>
