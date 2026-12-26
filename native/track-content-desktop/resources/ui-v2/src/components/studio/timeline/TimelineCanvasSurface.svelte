<script lang="ts">
  import { onMount } from 'svelte';
  import { renderTimelineCanvas } from './timelineCanvasRenderer';
  import { RETENTION_RIBBON_HEIGHT_PX, type RetentionOverlayData } from './timelineRetentionOverlay';
  import { invalidateTimelinePaletteCache, resolveTimelinePalette } from './timelineCanvasTheme';
  import type { CanvasHitTarget, CanvasSelectionRect, CanvasTimelineClip, CanvasTimelineTrack } from './timelineCanvasTypes';
  import { computeHoverCursor, hitTestTimelineCanvas, selectClipsInRect, usToX } from './timelineHitTest';

  interface Props {
    tracks: CanvasTimelineTrack[];
    pixelsPerSecond?: number;
    scrollLeftPx?: number;
    scrollTopPx?: number;
    playheadUs?: number;
    gridStepSeconds?: number;
    snapLineUs?: number | null;
    previewAxisUs?: number | null;
    splitMode?: boolean;
    showPlayhead?: boolean;
    onSelect?: (target: CanvasHitTarget | null, event: PointerEvent) => void;
    onLassoSelect?: (clips: CanvasTimelineClip[]) => void;
    onDoubleClick?: (target: CanvasHitTarget | null, event: MouseEvent) => void;
    onContextMenu?: (target: CanvasHitTarget | null, event: MouseEvent) => void;
    onDragStart?: (target: CanvasHitTarget, event: PointerEvent) => void;
    onDragMove?: (target: CanvasHitTarget, event: PointerEvent) => void;
    onDragEnd?: (target: CanvasHitTarget, event: PointerEvent) => void;
    /** Geste interrompu par le système : l'appelant doit rendre la main sans rien écrire. */
    onDragCancel?: () => void;
    hoveredClipId?: string | null;
    revealHalo?: { clipId: string; startedAtMs: number; untilMs: number } | null;
    retentionOverlay?: RetentionOverlayData | null;
    onPointerHover?: (target: CanvasHitTarget | null, event: PointerEvent) => void;
    onPointerLeave?: () => void;
    onDragOverMedia?: (target: CanvasHitTarget | null, event: DragEvent) => void;
    onDropMedia?: (target: CanvasHitTarget | null, event: DragEvent) => void;
  }

  let {
    tracks,
    pixelsPerSecond = 60,
    scrollLeftPx = 0,
    scrollTopPx = 0,
    playheadUs = 0,
    gridStepSeconds = 1,
    snapLineUs = null,
    previewAxisUs = null,
    splitMode = false,
    showPlayhead = true,
    onSelect,
    onLassoSelect,
    onDoubleClick,
    onContextMenu,
    onDragStart,
    onDragMove,
    onDragEnd,
    onDragCancel,
    hoveredClipId = null,
    revealHalo = null,
    retentionOverlay = null,
    onPointerHover,
    onPointerLeave,
    onDragOverMedia,
    onDropMedia,
  }: Props = $props();

  let containerEl: HTMLDivElement | undefined = $state();
  let canvasEl: HTMLCanvasElement | undefined = $state();
  let widthPx = $state(0);
  let heightPx = $state(0);
  let hoverCursor = $state('default');
  let selectionRect = $state<CanvasSelectionRect | null>(null);
  let activeDragTarget: CanvasHitTarget | null = null;
  /** Clip pressé, même quand l'appelant suit le glisser lui-même au niveau de la fenêtre. */
  let pressedTarget: CanvasHitTarget | null = null;
  let lassoOrigin: { x: number; y: number } | null = null;
  let rafId: number | null = null;

  /** Les pistes commencent sous la courbe de rétention quand elle est affichée. */
  const tracksTopPx = $derived(retentionOverlay ? RETENTION_RIBBON_HEIGHT_PX : 0);
  const playheadX = $derived(usToX(playheadUs, pixelsPerSecond) - scrollLeftPx);
  const snapX = $derived(snapLineUs === null ? null : usToX(snapLineUs, pixelsPerSecond) - scrollLeftPx);
  const previewX = $derived(previewAxisUs === null ? null : usToX(previewAxisUs, pixelsPerSecond) - scrollLeftPx);

  function scheduleRender(): void {
    if (rafId !== null) return;
    rafId = requestAnimationFrame(() => {
      rafId = null;
      draw();
    });
  }

  function draw(): void {
    if (!canvasEl || widthPx <= 0 || heightPx <= 0) return;
    const ctx = canvasEl.getContext('2d');
    if (!ctx) return;
    const dpr = Math.max(1, window.devicePixelRatio || 1);
    const targetW = Math.round(widthPx * dpr);
    const targetH = Math.round(heightPx * dpr);
    if (canvasEl.width !== targetW || canvasEl.height !== targetH) {
      canvasEl.width = targetW;
      canvasEl.height = targetH;
    }
    const palette = resolveTimelinePalette(containerEl);
    renderTimelineCanvas({
      ctx,
      widthPx,
      heightPx,
      dpr,
      scrollLeftPx,
      scrollTopPx,
      pixelsPerSecond,
      tracks,
      palette,
      selectionRect,
      gridStepSeconds,
      hoveredClipId,
      revealHalo,
      retentionOverlay,
      nowMs: performance.now(),
      onImageReady: scheduleRender,
    });
    // La lueur s'anime seule et s'arrête à son échéance : aucune boucle permanente.
    if (revealHalo && performance.now() < revealHalo.untilMs) scheduleRender();
  }

  function localPoint(event: { clientX: number; clientY: number }): { x: number; y: number } {
    const rect = containerEl?.getBoundingClientRect();
    if (!rect) return { x: 0, y: 0 };
    return { x: event.clientX - rect.left, y: event.clientY - rect.top };
  }

  function hitTest(event: { clientX: number; clientY: number }): CanvasHitTarget | null {
    const pt = localPoint(event);
    if (pt.y < tracksTopPx) return null;
    return hitTestTimelineCanvas({ xPx: pt.x, yPx: pt.y, scrollLeftPx, scrollTopPx: scrollTopPx - tracksTopPx, pixelsPerSecond, tracks });
  }

  function handlePointerDown(event: PointerEvent): void {
    // La courbe de rétention se lit : y cliquer ne change ni la sélection ni le lasso.
    if (event.button !== 0 || localPoint(event).y < tracksTopPx) return;
    const target = hitTest(event);
    onSelect?.(target, event);
    if (target && target.kind !== 'empty_track') {
      pressedTarget = target;
      onDragStart?.(target, event);
      if (onDragMove || onDragEnd) {
        activeDragTarget = target;
        containerEl?.setPointerCapture(event.pointerId);
      }
    } else if (onLassoSelect && !splitMode) {
      const pt = localPoint(event);
      lassoOrigin = pt;
      selectionRect = { x0: pt.x, y0: pt.y, x1: pt.x, y1: pt.y };
      containerEl?.setPointerCapture(event.pointerId);
    }
  }

  function handlePointerMove(event: PointerEvent): void {
    if (activeDragTarget) { onDragMove?.(activeDragTarget, event); return; }
    if (lassoOrigin) {
      const pt = localPoint(event);
      selectionRect = { x0: lassoOrigin.x, y0: lassoOrigin.y, x1: pt.x, y1: pt.y };
      scheduleRender();
      return;
    }
    const target = hitTest(event);
    hoverCursor = splitMode ? 'crosshair' : computeHoverCursor(target);
    onPointerHover?.(target, event);
  }

  function handlePointerUp(event: PointerEvent): void {
    pressedTarget = null;
    if (activeDragTarget) {
      onDragEnd?.(activeDragTarget, event);
      activeDragTarget = null;
      if (containerEl?.hasPointerCapture(event.pointerId)) containerEl.releasePointerCapture(event.pointerId);
      return;
    }
    if (lassoOrigin && selectionRect) {
      const moved = Math.abs(selectionRect.x1 - selectionRect.x0) > 4 || Math.abs(selectionRect.y1 - selectionRect.y0) > 4;
      if (moved) {
        onLassoSelect?.(selectClipsInRect(tracks, selectionRect, pixelsPerSecond, scrollLeftPx, scrollTopPx - tracksTopPx));
      }
      lassoOrigin = null;
      selectionRect = null;
      scheduleRender();
      if (containerEl?.hasPointerCapture(event.pointerId)) containerEl.releasePointerCapture(event.pointerId);
    }
  }

  function handlePointerCancel(event: PointerEvent): void {
    if (activeDragTarget || pressedTarget) onDragCancel?.();
    pressedTarget = null;
    activeDragTarget = null;
    lassoOrigin = null;
    selectionRect = null;
    if (containerEl?.hasPointerCapture(event.pointerId)) containerEl.releasePointerCapture(event.pointerId);
    scheduleRender();
  }

  $effect(() => {
    void tracks; void pixelsPerSecond; void scrollLeftPx; void scrollTopPx; void gridStepSeconds; void widthPx; void heightPx;
    void hoveredClipId; void revealHalo; void retentionOverlay;
    scheduleRender();
  });

  onMount(() => {
    if (!containerEl) return;
    const ro = new ResizeObserver((entries) => {
      const entry = entries[0];
      if (!entry) return;
      widthPx = entry.contentRect.width;
      heightPx = entry.contentRect.height;
      scheduleRender();
    });
    ro.observe(containerEl);

    const mo = new MutationObserver(() => { invalidateTimelinePaletteCache(); scheduleRender(); });
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });

    return () => {
      ro.disconnect();
      mo.disconnect();
      if (rafId !== null) { cancelAnimationFrame(rafId); rafId = null; }
    };
  });
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="timeline-canvas-surface"
  bind:this={containerEl}
  style:cursor={hoverCursor}
  onpointerdown={handlePointerDown}
  onpointermove={handlePointerMove}
  onpointerup={handlePointerUp}
  onpointercancel={handlePointerCancel}
  onpointerleave={() => onPointerLeave?.()}
  ondblclick={(e) => onDoubleClick?.(hitTest(e), e)}
  oncontextmenu={(e) => { e.preventDefault(); onContextMenu?.(hitTest(e), e); }}
  ondragover={(e) => { if (onDragOverMedia) onDragOverMedia(hitTest(e), e); else if (onDropMedia) e.preventDefault(); }}
  ondrop={(e) => { if (!onDropMedia) return; e.preventDefault(); onDropMedia(hitTest(e), e); }}
>
  <canvas class="timeline-canvas" bind:this={canvasEl}></canvas>

  {#if previewX !== null && previewX >= -2 && previewX <= widthPx + 2}
    <div class="timeline-preview-axis" class:blade={splitMode} style:transform={`translate3d(${previewX}px, 0, 0)`}></div>
  {/if}
  {#if snapX !== null && snapX >= -2 && snapX <= widthPx + 2}
    <div class="timeline-snap-line" style:transform={`translate3d(${snapX}px, 0, 0)`}></div>
  {/if}
  {#if showPlayhead && playheadX >= -2 && playheadX <= widthPx + 2}
    <div class="timeline-playhead" style:transform={`translate3d(${playheadX}px, 0, 0)`}></div>
  {/if}
</div>

<style>
  .timeline-canvas-surface { position: relative; width: 100%; height: 100%; overflow: hidden; user-select: none; touch-action: none; background: var(--bg-canvas); }
  .timeline-canvas { display: block; width: 100%; height: 100%; }
  .timeline-playhead { position: absolute; top: 0; bottom: 0; left: 0; width: 2px; background: var(--accent); pointer-events: none; will-change: transform; }
  .timeline-snap-line { position: absolute; top: 0; bottom: 0; left: 0; width: 1px; background: var(--warning); pointer-events: none; will-change: transform; }
  .timeline-preview-axis { position: absolute; top: 0; bottom: 0; left: 0; width: 1px; background: color-mix(in srgb, var(--text-secondary) 55%, transparent); pointer-events: none; will-change: transform; }
  .timeline-preview-axis.blade { background: var(--error); width: 1.5px; }
</style>
