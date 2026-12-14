<script lang="ts">
  import { flushSync } from 'svelte';
  import { app } from '../../../lib/state.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { workspaceLeases } from '../../../lib/workspaceLeases.svelte';
  import {
    timelineViewport,
    TIMELINE_MIN_PX_PER_SEC,
    TIMELINE_MAX_PX_PER_SEC,
  } from '../../../lib/studio/timelineViewport.svelte';
  import { TEXT_AUDIO_LAYOUT, textAudio } from '../../../lib/textAudio.svelte';
  import {
    attachNonPassiveWheel,
    computeWheelZoomFactor,
    isZoomWheelGesture,
    normalizeWheelDelta,
  } from '../../../lib/timelineWheel';
  import { PASSAGE_REVIEW_LABELS } from '../../../lib/catalog';
  import type { ScriptPassage } from '../../../lib/textAudioTypes';
  import { tooltip } from '../../../lib/tooltip';
  import Icon from '../../Icon.svelte';
  import StudioChronologiesStrip from '../timeline/StudioChronologiesStrip.svelte';
  import UnifiedTimelineToolbar from '../timeline/UnifiedTimelineToolbar.svelte';
  import UnifiedTimelineRuler from '../timeline/UnifiedTimelineRuler.svelte';
  import {
    buildRulerTicks,
    computeMajorStepSec,
    computeTimelineHeadWidth,
    trackControlsVisibility,
  } from '../timeline/timelineHelpers';

  interface RowItem {
    clipId: string;
    kind: 'text' | 'audio';
    label: string;
    startUs: number;
    durationUs: number;
  }

  let rootEl = $state<HTMLElement | null>(null);
  let headWidth = $state(172);
  let rulerViewportEl = $state<HTMLElement | null>(null);
  let laneEl = $state<HTMLDivElement | null>(null);
  let contextMenu = $state<{ x: number; y: number; passage: ScriptPassage } | null>(null);
  let dropActive = $state(false);
  let micArmed = $state(false);

  const pxPerSecond = $derived(timelineViewport.pxPerSec);
  let laneScrollRestored = false;
  $effect(() => {
    if (laneEl && !laneScrollRestored) {
      laneScrollRestored = true;
      if (timelineViewport.scrollLeft > 0) {
        laneEl.scrollLeft = timelineViewport.scrollLeft;
        syncRulerScroll();
      }
    }
  });
  const rows = $derived(textAudio.rows);
  const passages = $derived(textAudio.passages);
  const composition = $derived(studio.activeComp);
  const fps = $derived(composition && composition.fps_den > 0 ? composition.fps_num / composition.fps_den : 30);
  const durationUs = $derived.by(() => {
    let maxEnd = studio.durationUs;
    for (const passage of passages) maxEnd = Math.max(maxEnd, passage.end_us);
    return Math.max(maxEnd, 10_000_000);
  });
  const totalSecs = $derived(Math.max(24, Math.ceil(durationUs / 1_000_000) + 8));
  const laneWidthPx = $derived(Math.max(760, Math.ceil(totalSecs * pxPerSecond)));
  const majorStepSec = $derived(computeMajorStepSec(1 / Math.max(1, fps), Math.max(1, pxPerSecond)));
  const gridTicks = $derived(buildRulerTicks(totalSecs, majorStepSec, majorStepSec).filter((t) => t.sec > 0));

  $effect(() => {
    if (!rootEl) return;
    headWidth = computeTimelineHeadWidth(rootEl.clientWidth);
    const ro = new ResizeObserver((entries) => {
      for (const entry of entries) {
        headWidth = computeTimelineHeadWidth(entry.contentRect.width);
      }
    });
    ro.observe(rootEl);
    return () => ro.disconnect();
  });

  function syncRulerScroll(): void {
    if (rulerViewportEl && laneEl) {
      rulerViewportEl.scrollLeft = laneEl.scrollLeft;
    }
    if (laneEl) {
      timelineViewport.setScrollLeft(laneEl.scrollLeft);
    }
  }
  const selectedPassage = $derived(textAudio.selectedPassage);
  const selectedClip = $derived(studio.selectedClip);
  const pill = $derived.by(() => {
    if (selectedPassage) return `Passage · « ${selectedPassage.text.slice(0, 34)} »`;
    if (selectedClip?.kind === 'text') return `Clip texte · « ${selectedClip.label.slice(0, 34)} »`;
    if (selectedClip?.kind === 'audio') return `Clip audio · « ${selectedClip.label.slice(0, 34)} »`;
    return 'Aucune sélection';
  });

  function rowItems(row: { trackId: string | null; clipId?: string }): RowItem[] {
    const comp = composition;
    if (!comp) return [];
    const items: RowItem[] = [];
    const matches = (trackId: string, clipId: string) =>
      row.clipId ? row.clipId === clipId : row.trackId === trackId;
    for (const clip of comp.text_clips) {
      if (matches(clip.track_id, clip.clip_id)) {
        items.push({
          clipId: clip.clip_id,
          kind: 'text',
          label: clip.text || 'Texte',
          startUs: clip.start_us,
          durationUs: clip.duration_us,
        });
      }
    }
    for (const clip of comp.audio_clips) {
      if (matches(clip.track_id, clip.clip_id)) {
        const asset = comp.assets.find((candidate) => candidate.asset_id === clip.asset_id);
        items.push({
          clipId: clip.clip_id,
          kind: 'audio',
          label: clip.narration_text || asset?.name || 'Audio',
          startUs: clip.start_us,
          durationUs: clip.duration_us,
        });
      }
    }
    return items;
  }

  function laneOffset(element: HTMLElement, clientX: number): number {
    return Math.max(0, clientX - element.getBoundingClientRect().left);
  }

  function selectTimelineClip(clipId: string): void {
    textAudio.selectedPassageId = null;
    studio.selectClip(clipId, false);
  }

  function selectTimelinePassage(passage: ScriptPassage): void {
    studio.selectClip(null);
    textAudio.selectPassage(passage.passage_id);
    textAudio.seek(passage.start_us);
  }

  function startClipDrag(event: PointerEvent, item: RowItem): void {
    if (studio.toolMode === 'split') return;
    event.preventDefault();
    event.stopPropagation();
    const element = event.currentTarget as HTMLElement;
    const rect = element.getBoundingClientRect();
    const offsetX = event.clientX - rect.left;
    const mode: 'move' | 'trim-left' | 'trim-right' =
      offsetX < 8 ? 'trim-left' : offsetX > rect.width - 8 ? 'trim-right' : 'move';
    selectTimelineClip(item.clipId);
    const startX = event.clientX;
    const originalStart = item.startUs;
    const originalDuration = item.durationUs;
    let nextStart = originalStart;
    let nextDuration = originalDuration;
    studio.setTimelineDragActive(true);
    if (app.activeProject.projectId) {
      workspaceLeases.touchHumanActivity(app.activeProject.projectId, 'timeline_all', studio.activeCompId || '*');
    }
    const onMove = (ev: PointerEvent) => {
      if (app.activeProject.projectId) {
        workspaceLeases.touchHumanActivity(app.activeProject.projectId, 'timeline_all', studio.activeCompId || '*');
      }
      const snap = studio.autoSnap ? TEXT_AUDIO_LAYOUT.snappingPx : 0;
      const deltaPx = ev.clientX - startX;
      const snapped = snap > 0 ? Math.round(deltaPx / snap) * snap : deltaPx;
      const deltaUs = Math.round((snapped / pxPerSecond) * 1_000_000);
      if (mode === 'move') {
        nextStart = Math.max(0, originalStart + deltaUs);
        element.style.cursor = 'grabbing';
      } else if (mode === 'trim-left') {
        const clamped = Math.min(
          originalStart + originalDuration - 100_000,
          Math.max(0, originalStart + deltaUs),
        );
        nextStart = clamped;
        nextDuration = originalDuration + (originalStart - clamped);
      } else {
        nextDuration = Math.max(100_000, originalDuration + deltaUs);
      }
      element.style.left = `${(nextStart / 1_000_000) * pxPerSecond}px`;
      element.style.width = `${(nextDuration / 1_000_000) * pxPerSecond}px`;
    };
    const cleanup = () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onPointerUp);
      window.removeEventListener('pointercancel', onCancel);
      window.removeEventListener('blur', onCancel);
      studio.setTimelineDragActive(false);
      element.style.cursor = '';
    };
    const onCancel = () => {
      cleanup();
      element.style.left = `${(originalStart / 1_000_000) * pxPerSecond}px`;
      element.style.width = `${Math.max(16, (originalDuration / 1_000_000) * pxPerSecond)}px`;
    };
    const onPointerUp = () => {
      cleanup();
      if (nextStart === originalStart && nextDuration === originalDuration) return;
      void studio.moveOrTrimClip(item.clipId, {
        startUs: Math.round(nextStart),
        durationUs: Math.round(nextDuration),
      });
    };
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onPointerUp);
    window.addEventListener('pointercancel', onCancel);
    window.addEventListener('blur', onCancel);
  }

  function openPassageMenu(event: MouseEvent, passage: ScriptPassage): void {
    event.preventDefault();
    event.stopPropagation();
    studio.selectClip(null);
    textAudio.selectPassage(passage.passage_id);
    contextMenu = { x: event.clientX, y: event.clientY, passage };
  }

  function closeMenu(): void {
    contextMenu = null;
  }

  function canSplit(passage: ScriptPassage | null): boolean {
    if (!passage) return false;
    return studio.playheadUs > passage.start_us && studio.playheadUs < passage.end_us;
  }

  function onDragOver(event: DragEvent): void {
    const types = event.dataTransfer?.types ?? [];
    if (!types.includes('application/x-tc-text-preset')) return;
    event.preventDefault();
    dropActive = true;
  }

  async function createTextTrack(preset: string, startUs: number): Promise<void> {
    await studio.addTextPreset(preset, startUs, undefined, true);
    await textAudio.refresh();
  }

  function onDrop(event: DragEvent): void {
    const preset = event.dataTransfer?.getData('application/x-tc-text-preset');
    dropActive = false;
    if (!preset) return;
    event.preventDefault();
    const target = laneEl ?? (event.currentTarget as HTMLElement);
    const offset = Math.max(0, laneOffset(target, event.clientX) + target.scrollLeft - headWidth);
    const startUs = Math.round((offset / pxPerSecond) * 1_000_000);
    void createTextTrack(preset, startUs);
  }

  function toggleMic(): void {
    app.openStudioView('audio_workshop');
    app.notify('info', 'Atelier Audio ouvert pour l’enregistrement voix-off.');
  }

  function split(): void {
    if (selectedPassage) void textAudio.splitSelectedPassage();
    else void studio.splitAtPlayhead();
  }

  function remove(): void {
    if (selectedPassage) void textAudio.deleteSelectedPassage();
    else void studio.deleteSelectedClip(false);
  }

  function fitZoom(): void {
    const viewportPx = Math.max(240, (laneEl?.clientWidth ?? 900) - headWidth);
    timelineViewport.fitDuration(durationUs, viewportPx);
    if (laneEl) {
      laneEl.scrollLeft = 0;
      syncRulerScroll();
    }
  }

  function onWheel(event: WheelEvent): void {
    if (!laneEl) return;
    if (isZoomWheelGesture(event)) {
      event.preventDefault();
      const factor = computeWheelZoomFactor(event);
      if (factor === 1) return;
      const rect = laneEl.getBoundingClientRect();
      const lanesViewportWidth = Math.max(1, laneEl.clientWidth - headWidth);
      const pointerX = Math.max(
        0,
        Math.min(lanesViewportWidth, event.clientX - (rect.left + headWidth)),
      );
      const oldPx = pxPerSecond;
      const anchorSec = (laneEl.scrollLeft + pointerX) / oldPx;
      let newPx = oldPx;
      flushSync(() => {
        newPx = timelineViewport.setPxPerSec(oldPx * factor);
      });
      laneEl.scrollLeft = Math.max(0, anchorSec * newPx - pointerX);
      syncRulerScroll();
    } else if (
      event.altKey ||
      (laneEl.scrollHeight <= laneEl.clientHeight && Math.abs(event.deltaY) > Math.abs(event.deltaX))
    ) {
      event.preventDefault();
      laneEl.scrollLeft = Math.max(0, laneEl.scrollLeft + normalizeWheelDelta(event));
      syncRulerScroll();
    }
  }

  $effect(() => attachNonPassiveWheel(laneEl, onWheel));
</script>

{#snippet selectionIsland()}
  <span class="tl-context-pill" use:tooltip={{ label: pill }}>{pill}</span>
{/snippet}

<!-- svelte-ignore a11y_no_noninteractive_element_interactions, a11y_click_events_have_key_events -->
<section
  class="studio-timeline is-fill tt-root"
  bind:this={rootEl}
  style="--tl-head-w:{headWidth}px;"
  aria-label="Timeline Texte & Audio"
  onclick={() => closeMenu()}
  ondragover={onDragOver}
  ondragleave={() => (dropActive = false)}
  ondrop={onDrop}
>
  <StudioChronologiesStrip summary={composition ? `${composition.name} · ${passages.length} passage(s)` : undefined} />
  <UnifiedTimelineToolbar
    comp={composition}
    {fps}
    {durationUs}
    canSplit={Boolean(selectedPassage || studio.selectedClipId || composition)}
    splitLabel={selectedPassage ? 'Scinder le passage au curseur' : 'Couper au curseur'}
    canDelete={Boolean(selectedPassage || studio.selectedClipId)}
    canRippleDelete={Boolean(studio.selectedClipId)}
    onSplit={split}
    onDelete={remove}
    onRippleDelete={() => void studio.deleteSelectedClip(true)}
    micActive={micArmed}
    onMic={toggleMic}
    showPreviewAxis={false}
    zoomValue={pxPerSecond}
    zoomMin={TIMELINE_MIN_PX_PER_SEC}
    zoomMax={TIMELINE_MAX_PX_PER_SEC}
    zoomLabel={`${Math.round((pxPerSecond / 48) * 100)} %`}
    onZoomOut={() => timelineViewport.setPxPerSec(pxPerSecond / 1.4)}
    onZoomIn={() => timelineViewport.setPxPerSec(pxPerSecond * 1.4)}
    onZoomChange={(next) => timelineViewport.setPxPerSec(next)}
    onFit={fitZoom}
    contextualIsland={selectedPassage || selectedClip ? selectionIsland : undefined}
  />

  <UnifiedTimelineRuler
    cornerLabel={`Pistes (${rows.length + 1})`}
    {laneWidthPx}
    pxPerSec={pxPerSecond}
    {fps}
    {totalSecs}
    playheadUs={studio.playheadUs}
    markers={composition?.timeline_markers ?? []}
    bind:rulerViewportEl
    onSeek={(us) => studio.seek(us)}
    onDeleteMarker={(id) => void studio.deleteMarker(id)}
  />

  <div class="tl-tracks-scroll tt-scroll" class:split-mode={studio.toolMode === 'split'} bind:this={laneEl} onscroll={syncRulerScroll}>
    <div class="tl-tracks-canvas" style="width:calc(var(--tl-head-w, 172px) + {laneWidthPx}px);">
      <div class="tl-headers">
        <div class="tl-track-head tt-passages-head">
          <span class="tl-track-name">Passages ({passages.length})</span>
        </div>
        {#each rows as row (row.id)}
          {@const track = composition?.tracks.find((t) => t.track_id === row.trackId)}
          {@const ctrl = track && composition ? trackControlsVisibility(composition, track) : null}
          <div class="tl-track-head tt-row-head" class:locked={Boolean(track?.locked)}>
            <span class="tl-track-name" use:tooltip={{ label: row.label }}>{row.label}</span>
            {#if track && ctrl}
              <div class="tl-track-actions">
                <button
                  type="button"
                  class="icon-btn"
                  class:active={track.locked}
                  use:tooltip={{ label: track.locked ? 'Déverrouiller la piste' : 'Verrouiller la piste' }}
                  onclick={() => void studio.toggleTrackField(track.track_id, 'locked')}
                >
                  <Icon name={track.locked ? 'lock' : 'unlock'} size={11} />
                </button>
                {#if ctrl.showEye}
                  <button
                    type="button"
                    class="icon-btn"
                    class:active={!track.visible}
                    use:tooltip={{ label: track.visible ? 'Masquer la piste' : 'Afficher la piste' }}
                    onclick={() => void studio.toggleTrackField(track.track_id, 'visible')}
                  >
                    <Icon name={track.visible ? 'eye' : 'eyeOff'} size={11} />
                  </button>
                {/if}
                {#if ctrl.showSpeaker}
                  <button
                    type="button"
                    class="icon-btn"
                    class:active={track.muted}
                    use:tooltip={{ label: track.muted ? 'Réactiver le son' : 'Couper le son' }}
                    onclick={() => void studio.toggleTrackField(track.track_id, 'muted')}
                  >
                    <Icon name={track.muted ? 'volumeOff' : 'volume'} size={11} />
                  </button>
                {/if}
              </div>
            {/if}
          </div>
        {/each}
        <div class="tl-track-head tt-new-track-head" class:active={dropActive}>
          <span class="tl-track-name muted">+ Nouvelle piste texte</span>
        </div>
      </div>

      <div class="tl-lanes-wrap" style="width:{laneWidthPx}px;">
        {#each gridTicks as t (t.sec)}
          <div class="tl-gridline" style="left:{t.sec * pxPerSecond}px;"></div>
        {/each}

        <div class="tt-passages-lane">
          {#each passages as passage (passage.passage_id)}
            <button
              class="tt-passage"
              class:selected={textAudio.selectedPassageId === passage.passage_id}
              class:live={studio.playheadUs >= passage.start_us && studio.playheadUs < passage.end_us}
              style="left:{(passage.start_us / 1_000_000) * pxPerSecond}px; width:{Math.max(
                18,
                ((passage.end_us - passage.start_us) / 1_000_000) * pxPerSecond,
              )}px;"
              use:tooltip={{ label: PASSAGE_REVIEW_LABELS[passage.review_state], detail: passage.text }}
              onclick={(event) => {
                event.stopPropagation();
                if (studio.toolMode === 'split') {
                  const parentRect = (event.currentTarget.parentElement as HTMLElement)?.getBoundingClientRect();
                  const x = parentRect ? Math.max(0, event.clientX - parentRect.left) : 0;
                  const clickedUs = Math.round((x / pxPerSecond) * 1_000_000);
                  studio.selectClip(null);
                  textAudio.selectPassage(passage.passage_id);
                  studio.seek(clickedUs);
                  void textAudio.splitSelectedPassage();
                  return;
                }
                selectTimelinePassage(passage);
              }}
              oncontextmenu={(event) => openPassageMenu(event, passage)}
            >
              {passage.text.slice(0, 28)}
            </button>
          {/each}
          {#if passages.length === 0}
            <span class="tt-empty muted">Aucun passage</span>
          {/if}
        </div>

        {#each rows as row, tIdx (row.id)}
          {@const track = composition?.tracks.find((t) => t.track_id === row.trackId)}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div
            class="tl-lane"
            class:is-even={tIdx % 2 === 1}
            class:locked={Boolean(track?.locked)}
            class:track-hidden={track ? !track.visible : false}
            onpointerdown={(event) => {
              if ((event.target as HTMLElement).closest('.tl-clip')) return;
              const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
              const x = Math.max(0, event.clientX - rect.left);
              studio.seek(Math.round((x / pxPerSecond) * 1_000_000));
              studio.selectClip(null);
              textAudio.selectedPassageId = null;
            }}
          >
            {#each rowItems(row) as item (item.clipId)}
              <button
                id={`ta-clip-${item.clipId}`}
                class="tl-clip {item.kind}"
                class:selected={studio.selectedClipId === item.clipId}
                style="left:{(item.startUs / 1_000_000) * pxPerSecond}px; width:{Math.max(
                  16,
                  (item.durationUs / 1_000_000) * pxPerSecond,
                )}px;"
                use:tooltip={{ label: item.label, detail: item.kind === 'text' ? 'Clip texte' : 'Clip audio' }}
                onpointerdown={(event) => startClipDrag(event, item)}
                onclick={(event) => {
                  event.stopPropagation();
                  if (studio.toolMode === 'split') {
                    const parentRect = (event.currentTarget.parentElement as HTMLElement)?.getBoundingClientRect();
                    const x = parentRect ? Math.max(0, event.clientX - parentRect.left) : 0;
                    const clickedUs = Math.round((x / pxPerSecond) * 1_000_000);
                    void studio.splitClipAtTime(item.clipId, clickedUs);
                    return;
                  }
                  selectTimelineClip(item.clipId);
                }}
              >
                <span class="tl-clip-head" aria-hidden="true"></span>
                <span class="tl-clip-body"><span>{item.label}</span></span>
                {#if studio.toolMode !== 'split'}
                  <span class="tl-clip-handle tl-clip-handle-start" aria-hidden="true"></span>
                  <span class="tl-clip-handle tl-clip-handle-end" aria-hidden="true"></span>
                {/if}
              </button>
            {/each}
          </div>
        {/each}

        {#if rows.length === 0}
          <div class="tt-empty-row muted">Texte &amp; Audio (vide)</div>
        {/if}

        <div class="tt-new-track" class:active={dropActive}></div>

        <div class="tl-playhead" style="left:{(studio.playheadUs / 1_000_000) * pxPerSecond}px;"></div>
      </div>
    </div>
  </div>

  {#if contextMenu}
    <div class="tt-menu" style="left:{contextMenu.x}px; top:{contextMenu.y}px;" role="menu">
      <div class="tt-menu-title">{contextMenu.passage.text.slice(0, 40) || 'Passage'}</div>
      <div class="tt-menu-sep"></div>
      <button
        class="tt-menu-item"
        disabled={!canSplit(contextMenu.passage)}
        onclick={() => {
          closeMenu();
          void textAudio.splitSelectedPassage();
        }}
      >
        ✂ Scinder au curseur (S)
      </button>
      <button
        class="tt-menu-item"
        onclick={() => {
          closeMenu();
          void textAudio.deleteSelectedPassage();
        }}
      >
        Supprimer ce passage
      </button>
      <div class="tt-menu-sep"></div>
      <button
        class="tt-menu-item"
        onclick={() => {
          const passage = contextMenu?.passage;
          closeMenu();
          if (passage) void textAudio.markPassage(passage.passage_id, 'reviewed');
        }}
      >
        ✓ Marquer comme Revu
      </button>
      <button
        class="tt-menu-item"
        onclick={() => {
          const passage = contextMenu?.passage;
          closeMenu();
          if (passage) void textAudio.markPassage(passage.passage_id, 'in_progress');
        }}
      >
        Marquer En travail
      </button>
      <button
        class="tt-menu-item"
        onclick={() => {
          const passage = contextMenu?.passage;
          closeMenu();
          if (passage) void textAudio.markPassage(passage.passage_id, 'needs_review');
        }}
      >
        Marquer À revoir
      </button>
    </div>
  {/if}
</section>

<style>
  .tt-root {
    min-height: 0;
    position: relative;
    font-size: 11.5px;
  }
  .tt-passages-head {
    height: 30px;
    min-height: 30px;
    font-weight: 600;
  }
  .tt-row-head {
    height: 36px;
  }
  .tt-new-track-head {
    height: 28px;
    min-height: 28px;
    border-bottom: 1px dashed var(--separator);
  }
  .tt-new-track-head.active {
    color: var(--accent);
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .tt-passages-lane {
    position: relative;
    height: 30px;
    border-bottom: 1px solid var(--separator);
    background: var(--bg-surface);
  }
  .tt-passage {
    position: absolute;
    top: 4px;
    height: 21px;
    border-radius: 5px;
    border: 1px solid color-mix(in srgb, var(--warning) 55%, transparent);
    background: var(--warning-soft);
    color: var(--text-primary);
    font-size: 10px;
    padding: 0 5px;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    cursor: pointer;
  }
  .tt-passage.selected {
    border: 2px solid var(--accent);
    background: color-mix(in srgb, var(--accent) 22%, var(--bg-panel));
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 35%, transparent), 0 2px 8px rgba(0, 0, 0, 0.16);
    font-weight: 700;
    z-index: 6;
  }
  .tt-passage.live {
    background: color-mix(in srgb, var(--warning) 36%, transparent);
  }
  .tt-empty {
    position: absolute;
    left: 6px;
    top: 7px;
    font-size: 10px;
  }
  .tt-new-track {
    height: 28px;
    border-bottom: 1px dashed var(--separator);
  }
  .tt-new-track.active {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .tt-empty-row {
    padding: 8px;
    font-size: 10.5px;
  }
  .tt-menu {
    position: fixed;
    z-index: 60;
    min-width: 220px;
    padding: 4px;
    border-radius: 8px;
    border: 1px solid var(--border);
    background: var(--bg-panel);
    box-shadow: var(--shadow-popup);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .tt-menu-title {
    font-size: 10.5px;
    padding: 4px 6px;
    color: var(--text-secondary);
  }
  .tt-menu-sep {
    height: 1px;
    background: var(--separator);
    margin: 2px 0;
  }
  .tt-menu-item {
    text-align: left;
    background: none;
    border: none;
    color: var(--text-primary);
    font-size: 11.5px;
    padding: 5px 7px;
    border-radius: 6px;
    cursor: pointer;
  }
  .tt-menu-item:hover:not(:disabled) {
    background: var(--bg-surface-hover);
  }
  .tt-menu-item:disabled {
    color: var(--text-secondary);
    opacity: 0.55;
    cursor: default;
  }
</style>
