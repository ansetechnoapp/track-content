<script lang="ts">
  import { studio } from '../../../lib/studio.svelte';
  import { videoReview } from '../../../lib/videoReviewStore.svelte';
  import type { ReviewAnnotationShape } from '../../../lib/videoReviewTypes';

  let {
    onPointPicked,
  }: {
    onPointPicked?: (xPct: number, yPct: number) => void;
  } = $props();

  let layerEl = $state<HTMLDivElement | null>(null);
  let drawing = $state(false);
  let startX = $state(0);
  let startY = $state(0);
  let curX = $state(0);
  let curY = $state(0);
  let freehandPts = $state<Array<[number, number]>>([]);

  const tool = $derived(videoReview.annotationTool);
  const color = $derived(videoReview.annotationColor);

  const playheadUs = $derived(
    videoReview.sourceMode === 'live'
      ? studio.playheadUs
      : Math.round(videoReview.currentTimeSeconds * 1_000_000),
  );

  const visibleSavedShapes = $derived.by(() => {
    const out: ReviewAnnotationShape[] = [];
    for (const c of videoReview.comments) {
      const start = c.timestamp_us;
      const end = c.meta?.endTimestampUs ?? start + 400_000;
      const inWindow =
        c.comment_id === videoReview.selectedCommentId ||
        (playheadUs >= start - 200_000 && playheadUs <= Math.max(start + 200_000, end));
      if (inWindow) {
        out.push(...videoReview.annotationShapesForComment(c));
      }
    }
    return out;
  });

  function pctFromEvent(e: PointerEvent): [number, number] {
    if (!layerEl) return [50, 50];
    const rect = layerEl.getBoundingClientRect();
    const x = Math.max(0, Math.min(100, ((e.clientX - rect.left) / Math.max(1, rect.width)) * 100));
    const y = Math.max(0, Math.min(100, ((e.clientY - rect.top) / Math.max(1, rect.height)) * 100));
    return [Number(x.toFixed(2)), Number(y.toFixed(2))];
  }

  function handlePointerDown(e: PointerEvent): void {
    if (tool === 'none' || e.button !== 0) return;
    e.stopPropagation();
    const [x, y] = pctFromEvent(e);
    if (videoReview.sourceMode === 'live' && videoReview.draftShapes.length === 0) {
      onPointPicked?.(x, y);
    }
    if (tool === 'pin') {
      const shape: ReviewAnnotationShape = { kind: 'pin', xPct: x, yPct: y, color };
      videoReview.draftShapes = [...videoReview.draftShapes, shape];
      videoReview.draftAnnotation = shape;
      if (!videoReview.composing) videoReview.beginComment();
      return;
    }
    drawing = true;
    startX = x;
    startY = y;
    curX = x;
    curY = y;
    freehandPts = tool === 'freehand' ? [[x, y]] : [];
    try {
      (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    } catch {
      // ignore
    }
  }

  function handlePointerMove(e: PointerEvent): void {
    if (!drawing) return;
    const [x, y] = pctFromEvent(e);
    curX = x;
    curY = y;
    if (tool === 'freehand' && freehandPts.length > 0) {
      const [lx, ly] = freehandPts[freehandPts.length - 1];
      if (Math.hypot(x - lx, y - ly) >= 0.6) {
        freehandPts = [...freehandPts, [x, y]];
      }
    }
  }

  function handlePointerUp(e: PointerEvent): void {
    if (!drawing) return;
    drawing = false;
    try {
      (e.currentTarget as HTMLElement).releasePointerCapture(e.pointerId);
    } catch {
      // ignore
    }
    let shape: ReviewAnnotationShape | null = null;
    if (tool === 'arrow') {
      if (Math.hypot(curX - startX, curY - startY) >= 1.5) {
        shape = { kind: 'arrow', x1Pct: startX, y1Pct: startY, x2Pct: curX, y2Pct: curY, color };
      }
    } else if (tool === 'box') {
      const w = Math.abs(curX - startX);
      const h = Math.abs(curY - startY);
      if (w >= 1 && h >= 1) {
        shape = {
          kind: 'box',
          xPct: Math.min(startX, curX),
          yPct: Math.min(startY, curY),
          wPct: w,
          hPct: h,
          color,
        };
      }
    } else if (tool === 'circle') {
      const rx = Math.abs(curX - startX) / 2;
      const ry = Math.abs(curY - startY) / 2;
      if (rx >= 0.8 && ry >= 0.8) {
        shape = {
          kind: 'circle',
          xPct: (startX + curX) / 2,
          yPct: (startY + curY) / 2,
          rxPct: rx,
          ryPct: ry,
          color,
        };
      }
    } else if (tool === 'freehand' && freehandPts.length >= 2) {
      shape = { kind: 'freehand', points: freehandPts, color };
    }
    if (shape) {
      videoReview.draftShapes = [...videoReview.draftShapes, shape];
      videoReview.draftAnnotation = shape;
      if (!videoReview.composing) videoReview.beginComment();
    }
    freehandPts = [];
  }

  function arrowHeadPoints(x1: number, y1: number, x2: number, y2: number): string {
    const angle = Math.atan2(y2 - y1, x2 - x1);
    const len = 3.2;
    const a1 = angle + Math.PI * 0.82;
    const a2 = angle - Math.PI * 0.82;
    return `${x2},${y2} ${x2 + len * Math.cos(a1)},${y2 + len * Math.sin(a1)} ${x2 + len * Math.cos(a2)},${y2 + len * Math.sin(a2)}`;
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="vr-anno-layer"
  class:active={tool !== 'none'}
  bind:this={layerEl}
  onpointerdown={handlePointerDown}
  onpointermove={handlePointerMove}
  onpointerup={handlePointerUp}
>
  <svg class="vr-anno-svg" viewBox="0 0 100 100" preserveAspectRatio="none">
    {#each [...visibleSavedShapes, ...videoReview.draftShapes] as s, idx (idx)}
      {#if s.kind === 'pin'}
        <circle cx={s.xPct} cy={s.yPct} r="1.8" fill={s.color} stroke="var(--bg-canvas)" stroke-width="0.4" />
      {:else if s.kind === 'arrow'}
        <line x1={s.x1Pct} y1={s.y1Pct} x2={s.x2Pct} y2={s.y2Pct} stroke={s.color} stroke-width="2.5" vector-effect="non-scaling-stroke" stroke-linecap="round" />
        <polygon points={arrowHeadPoints(s.x1Pct, s.y1Pct, s.x2Pct, s.y2Pct)} fill={s.color} />
      {:else if s.kind === 'box'}
        <rect x={s.xPct} y={s.yPct} width={s.wPct} height={s.hPct} fill={s.color} fill-opacity="0.14" stroke={s.color} stroke-width="2" vector-effect="non-scaling-stroke" />
      {:else if s.kind === 'circle'}
        <ellipse cx={s.xPct} cy={s.yPct} rx={s.rxPct} ry={s.ryPct} fill={s.color} fill-opacity="0.14" stroke={s.color} stroke-width="2" vector-effect="non-scaling-stroke" />
      {:else if s.kind === 'freehand' && s.points.length >= 2}
        <polyline points={s.points.map(([px, py]) => `${px},${py}`).join(' ')} fill="none" stroke={s.color} stroke-width="2.5" vector-effect="non-scaling-stroke" stroke-linecap="round" stroke-linejoin="round" />
      {/if}
    {/each}

    {#if drawing}
      {#if tool === 'arrow'}
        <line x1={startX} y1={startY} x2={curX} y2={curY} stroke={color} stroke-width="0.65" stroke-dasharray="1.2 0.8" />
      {:else if tool === 'box'}
        <rect x={Math.min(startX, curX)} y={Math.min(startY, curY)} width={Math.abs(curX - startX)} height={Math.abs(curY - startY)} fill={color} fill-opacity="0.12" stroke={color} stroke-width="0.55" stroke-dasharray="1.2 0.8" />
      {:else if tool === 'circle'}
        <ellipse cx={(startX + curX) / 2} cy={(startY + curY) / 2} rx={Math.abs(curX - startX) / 2} ry={Math.abs(curY - startY) / 2} fill={color} fill-opacity="0.12" stroke={color} stroke-width="0.55" stroke-dasharray="1.2 0.8" />
      {:else if tool === 'freehand' && freehandPts.length >= 2}
        <polyline points={freehandPts.map(([px, py]) => `${px},${py}`).join(' ')} fill="none" stroke={color} stroke-width="0.65" stroke-linecap="round" />
      {/if}
    {/if}
  </svg>
</div>

<style>
  .vr-anno-layer {
    position: absolute;
    inset: 0;
    pointer-events: none;
    z-index: 6;
  }
  .vr-anno-layer.active {
    pointer-events: auto;
    cursor: crosshair;
  }
  .vr-anno-svg {
    width: 100%;
    height: 100%;
    display: block;
  }
</style>
