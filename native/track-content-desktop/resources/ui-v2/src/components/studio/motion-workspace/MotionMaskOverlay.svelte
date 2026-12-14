<script lang="ts">
  import { onDestroy } from 'svelte';
  import { motionWorkspace } from '../../../lib/motionWorkspace.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import type { ClipMaskShape, Composition, CompositionClipMask } from '../../../lib/types';
  import {
    buildMaskFromCanvasDrag,
    canvasPointToMaskPct,
    computeClipStageBoundsPct,
    maskToCanvasRect,
    resizeMaskByHandle,
    type ClipCanvasBox,
    type MaskResizeHandle,
  } from './motionMaskHelpers';

  let {
    comp,
    stageFrameEl,
    selectedBox,
  }: {
    comp: Composition;
    stageFrameEl: HTMLElement | null;
    selectedBox: ClipCanvasBox | null;
  } = $props();

  let dragStart = $state<{ x: number; y: number } | null>(null);
  let dragEnd = $state<{ x: number; y: number } | null>(null);
  let defaultShape = $state<ClipMaskShape>('rounded_rect');

  const clipId = $derived(studio.selectedClipId ?? null);
  const bounds = $derived(computeClipStageBoundsPct(comp, selectedBox));
  const activeMask = $derived<CompositionClipMask | null>(
    !clipId
      ? null
      : motionWorkspace.liveMaskOverride?.clipId === clipId
        ? motionWorkspace.liveMaskOverride.mask
        : (comp.clip_masks?.[clipId] ?? null),
  );
  const maskRect = $derived(activeMask ? maskToCanvasRect(activeMask, bounds) : null);

  onDestroy(() => {
    if (clipId && motionWorkspace.liveMaskOverride?.clipId === clipId) {
      motionWorkspace.liveMaskOverride = null;
    }
  });

  function toCanvasPct(e: PointerEvent): { x: number; y: number } {
    if (!stageFrameEl) return { x: 50, y: 50 };
    const r = stageFrameEl.getBoundingClientRect();
    return {
      x: Math.max(0, Math.min(100, ((e.clientX - r.left) / Math.max(1, r.width)) * 100)),
      y: Math.max(0, Math.min(100, ((e.clientY - r.top) / Math.max(1, r.height)) * 100)),
    };
  }

  function commitMask(next: CompositionClipMask | null): void {
    if (!clipId) return;
    motionWorkspace.liveMaskOverride = null;
    void motionWorkspace.setClipMask(clipId, next);
  }

  function handleOverlayPointerDown(e: PointerEvent): void {
    if ((e.target as HTMLElement | null)?.closest('.motion-pen-bar')) return;
    if (e.button !== 0 || !clipId || activeMask) return;
    e.stopPropagation();
    const start = toCanvasPct(e);
    dragStart = start;
    dragEnd = start;
    let moved = false;
    let shift = e.shiftKey;

    const onMove = (ev: PointerEvent) => {
      const pt = toCanvasPct(ev);
      if (Math.hypot(pt.x - start.x, pt.y - start.y) > 1.2) moved = true;
      dragEnd = pt;
      shift = ev.shiftKey;
      if (moved) {
        motionWorkspace.liveMaskOverride = {
          clipId,
          mask: buildMaskFromCanvasDrag(start, pt, bounds, defaultShape, shift),
        };
      }
    };

    const onUp = () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      const end = dragEnd ?? start;
      dragStart = null;
      dragEnd = null;
      if (moved) {
        commitMask(buildMaskFromCanvasDrag(start, end, bounds, defaultShape, shift));
      } else {
        const local = canvasPointToMaskPct(start, bounds);
        commitMask({
          shape: defaultShape,
          x_percent: Math.round(local.x * 100) / 100,
          y_percent: Math.round(local.y * 100) / 100,
          width_percent: 60,
          height_percent: 60,
          corner_radius_px: defaultShape === 'rounded_rect' ? 14 : 0,
          feather_px: 0,
          invert: false,
        });
      }
    };

    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
  }

  function startMoveMask(e: PointerEvent): void {
    if (e.button !== 0 || !clipId || !activeMask) return;
    e.stopPropagation();
    const orig = structuredClone($state.snapshot(activeMask));
    const startLocal = canvasPointToMaskPct(toCanvasPct(e), bounds);
    let latest = orig;
    let moved = false;

    const onMove = (ev: PointerEvent) => {
      moved = true;
      const cur = canvasPointToMaskPct(toCanvasPct(ev), bounds);
      latest = {
        ...orig,
        x_percent: Math.max(0, Math.min(100, Math.round((orig.x_percent + (cur.x - startLocal.x)) * 100) / 100)),
        y_percent: Math.max(0, Math.min(100, Math.round((orig.y_percent + (cur.y - startLocal.y)) * 100) / 100)),
      };
      motionWorkspace.liveMaskOverride = { clipId, mask: latest };
    };

    const onUp = () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      if (moved) {
        commitMask(latest);
      } else {
        motionWorkspace.liveMaskOverride = null;
      }
    };

    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
  }

  function startResizeMask(e: PointerEvent, handle: MaskResizeHandle): void {
    if (e.button !== 0 || !clipId || !activeMask) return;
    e.stopPropagation();
    const orig = structuredClone($state.snapshot(activeMask));
    const startLocal = canvasPointToMaskPct(toCanvasPct(e), bounds);
    let latest = orig;
    let moved = false;

    const onMove = (ev: PointerEvent) => {
      moved = true;
      const cur = canvasPointToMaskPct(toCanvasPct(ev), bounds);
      latest = resizeMaskByHandle(orig, handle, cur.x - startLocal.x, cur.y - startLocal.y, ev.shiftKey);
      motionWorkspace.liveMaskOverride = { clipId, mask: latest };
    };

    const onUp = () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      if (moved) {
        commitMask(latest);
      } else {
        motionWorkspace.liveMaskOverride = null;
      }
    };

    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
  }

  function startCornerRadiusDrag(e: PointerEvent): void {
    if (e.button !== 0 || !clipId || !activeMask) return;
    e.stopPropagation();
    const orig = structuredClone($state.snapshot(activeMask));
    const startPt = toCanvasPct(e);
    let latest = orig;
    let moved = false;

    const onMove = (ev: PointerEvent) => {
      moved = true;
      const pt = toCanvasPct(ev);
      const delta = ((pt.x - startPt.x) + (pt.y - startPt.y)) * 0.5;
      latest = {
        ...orig,
        corner_radius_px: Math.max(0, Math.min(120, Math.round((orig.corner_radius_px ?? 14) + delta * 3))),
      };
      motionWorkspace.liveMaskOverride = { clipId, mask: latest };
    };

    const onUp = () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      if (moved) {
        commitMask(latest);
      } else {
        motionWorkspace.liveMaskOverride = null;
      }
    };

    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
  }

  const handles: Array<{ id: MaskResizeHandle; hx: (r: { left: number; top: number; width: number; height: number }) => number; hy: (r: { left: number; top: number; width: number; height: number }) => number }> = [
    { id: 'nw', hx: (r) => r.left, hy: (r) => r.top },
    { id: 'n', hx: (r) => r.left + r.width * 0.5, hy: (r) => r.top },
    { id: 'ne', hx: (r) => r.left + r.width, hy: (r) => r.top },
    { id: 'e', hx: (r) => r.left + r.width, hy: (r) => r.top + r.height * 0.5 },
    { id: 'se', hx: (r) => r.left + r.width, hy: (r) => r.top + r.height },
    { id: 's', hx: (r) => r.left + r.width * 0.5, hy: (r) => r.top + r.height },
    { id: 'sw', hx: (r) => r.left, hy: (r) => r.top + r.height },
    { id: 'w', hx: (r) => r.left, hy: (r) => r.top + r.height * 0.5 },
  ];
</script>

<!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
<div
  class="motion-mask-overlay"
  onclick={(e) => e.stopPropagation()}
  ondblclick={(e) => e.stopPropagation()}
  onpointerdown={handleOverlayPointerDown}
>
  <svg viewBox="0 0 100 100" preserveAspectRatio="none" class="motion-mask-overlay-svg">
    {#if activeMask && maskRect}
      {#if activeMask.shape === 'ellipse'}
        <ellipse
          cx={maskRect.cx}
          cy={maskRect.cy}
          rx={maskRect.width * 0.5}
          ry={maskRect.height * 0.5}
          fill="rgba(245,158,11,0.08)"
          stroke="#f59e0b"
          stroke-width="0.45"
          stroke-dasharray="1.2 0.8"
          style="cursor: move;"
          onpointerdown={startMoveMask}
        />
      {:else}
        <rect
          x={maskRect.left}
          y={maskRect.top}
          width={maskRect.width}
          height={maskRect.height}
          rx={activeMask.shape === 'rounded_rect' ? Math.min(maskRect.width * 0.45, maskRect.height * 0.45, (activeMask.corner_radius_px ?? 0) * 0.15) : 0}
          fill="rgba(245,158,11,0.08)"
          stroke="#f59e0b"
          stroke-width="0.45"
          stroke-dasharray="1.2 0.8"
          style="cursor: move;"
          onpointerdown={startMoveMask}
        />
      {/if}

      {#each handles as h (h.id)}
        {@const px = h.hx(maskRect)}
        {@const py = h.hy(maskRect)}
        <rect
          x={px - 0.85}
          y={py - 0.85}
          width="1.7"
          height="1.7"
          fill="#ffffff"
          stroke="#f59e0b"
          stroke-width="0.3"
          class="motion-mask-handle"
          onpointerdown={(e) => startResizeMask(e, h.id)}
        />
      {/each}

      {#if activeMask.shape === 'rounded_rect'}
        <circle
          cx={maskRect.left + Math.min(maskRect.width * 0.35, 2.5 + (activeMask.corner_radius_px ?? 0) * 0.08)}
          cy={maskRect.top + Math.min(maskRect.height * 0.35, 2.5 + (activeMask.corner_radius_px ?? 0) * 0.08)}
          r="0.75"
          fill="#22b8cf"
          stroke="#ffffff"
          stroke-width="0.2"
          class="motion-mask-handle"
          onpointerdown={startCornerRadiusDrag}
        />
      {/if}
    {:else if dragStart && dragEnd}
      {@const l = Math.min(dragStart.x, dragEnd.x)}
      {@const t = Math.min(dragStart.y, dragEnd.y)}
      {@const w = Math.abs(dragEnd.x - dragStart.x)}
      {@const h = Math.abs(dragEnd.y - dragStart.y)}
      <rect x={l} y={t} width={w} height={h} fill="rgba(245,158,11,0.12)" stroke="#f59e0b" stroke-width="0.45" stroke-dasharray="1 1" />
    {/if}
  </svg>

  {#if activeMask && motionWorkspace.liveMaskOverride?.clipId === clipId}
    <div class="motion-drag-dims">
      {Math.round(activeMask.width_percent)}% × {Math.round(activeMask.height_percent)}% · R {Math.round(activeMask.corner_radius_px ?? 0)}px
    </div>
  {/if}

  {#if !clipId}
    <div class="motion-pen-bar">
      <span style="font-size:11.5px; color:var(--text-primary);">Sélectionnez un calque visuel pour dessiner ou éditer son masque</span>
    </div>
  {:else if activeMask}
    <div class="motion-pen-bar">
      <select
        class="motion-curve-prop-select"
        value={activeMask.shape}
        onchange={(e) => {
          const shape = (e.currentTarget as HTMLSelectElement).value as ClipMaskShape;
          commitMask({ ...$state.snapshot(activeMask), shape });
        }}
      >
        <option value="rectangle">Rectangle</option>
        <option value="rounded_rect">Arrondi</option>
        <option value="ellipse">Ellipse</option>
      </select>
      <button
        type="button"
        class="motion-mini-btn"
        class:active={activeMask.invert}
        onclick={() => commitMask({ ...$state.snapshot(activeMask), invert: !activeMask.invert })}
      >
        Inverser
      </button>
      <label style="display:inline-flex;align-items:center;gap:4px;font-size:11px;color:var(--text-primary);">
        Adoucir
        <input
          class="motion-input"
          type="number"
          min="0"
          max="60"
          step="1"
          style="width:52px;"
          value={activeMask.feather_px ?? 0}
          onchange={(e) => {
            const feather_px = Math.max(0, Math.min(60, Number((e.currentTarget as HTMLInputElement).value)));
            commitMask({ ...$state.snapshot(activeMask), feather_px });
          }}
        />
      </label>
      <button type="button" class="motion-mini-btn" onclick={() => commitMask(null)}>Supprimer</button>
    </div>
  {:else}
    <div class="motion-pen-bar">
      <select class="motion-curve-prop-select" bind:value={defaultShape}>
        <option value="rectangle">Rectangle</option>
        <option value="rounded_rect">Arrondi</option>
        <option value="ellipse">Ellipse</option>
      </select>
      <span style="font-size:11px; color:var(--text-primary);">Glisser sur le cadre pour tracer le masque</span>
    </div>
  {/if}
</div>
