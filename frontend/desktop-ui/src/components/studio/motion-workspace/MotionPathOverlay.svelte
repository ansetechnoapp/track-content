<script lang="ts">
  import { motionWorkspace } from '../../../lib/motionWorkspace.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { normalizeAnimationProperty, normalizeKeyframeInterpolation } from '../../../lib/studio/studioHelpers';
  import { buildSpatialMotionPath, type MotionPathComp, type MotionPathKeyPoint } from './motionPathHelpers';

  let {
    comp,
    stageFrameEl,
    clipId,
  }: {
    comp: MotionPathComp;
    stageFrameEl: HTMLElement | null;
    clipId: string;
  } = $props();

  let dragPoint = $state<{ frame: number; posX: number; posY: number } | null>(null);

  const pathData = $derived(
    buildSpatialMotionPath({
      comp,
      clipId,
      evaluateProperty: (id, p, t) => studio.evaluateProperty(id, p, t),
      liveOverride: dragPoint,
    }),
  );

  const currentFrame = $derived.by(() => {
    if (!pathData) return -1;
    const localUs = Math.max(0, studio.playheadUs - pathData.startUs);
    return Math.round((localUs / 1_000_000) * pathData.fps);
  });

  function toCanvasPct(e: PointerEvent): { x: number; y: number } {
    if (!stageFrameEl) return { x: 50, y: 50 };
    const r = stageFrameEl.getBoundingClientRect();
    return {
      x: Math.max(0, Math.min(100, ((e.clientX - r.left) / Math.max(1, r.width)) * 100)),
      y: Math.max(0, Math.min(100, ((e.clientY - r.top) / Math.max(1, r.height)) * 100)),
    };
  }

  function resolveExistingInterpolation(prop: 'position_x' | 'position_y', frame: number) {
    const kf = (comp.keyframes ?? []).find(
      (k) => k.clip_id === clipId && k.frame === frame && normalizeAnimationProperty(k.property) === prop,
    );
    if (!kf) return { interpolation: 'Linear' as const };
    const norm = normalizeKeyframeInterpolation(kf.interpolation as Parameters<typeof normalizeKeyframeInterpolation>[0]);
    return norm.kind === 'CubicBezier'
      ? { interpolation: 'CubicBezier' as const, x1: norm.x1, y1: norm.y1, x2: norm.x2, y2: norm.y2 }
      : { interpolation: norm.kind };
  }

  function startKeyPointDrag(e: PointerEvent, kp: MotionPathKeyPoint): void {
    if (e.button !== 0 || !pathData) return;
    e.stopPropagation();
    const startClientX = e.clientX;
    const startClientY = e.clientY;
    let moved = false;
    let latestPos = { posX: kp.posX, posY: kp.posY };

    const onMove = (ev: PointerEvent) => {
      if (Math.hypot(ev.clientX - startClientX, ev.clientY - startClientY) > 3) {
        moved = true;
      }
      if (!moved || !pathData) return;
      const pct = toCanvasPct(ev);
      const nextPosX = (pct.x / 100) * comp.width - pathData.baseCenterX;
      const nextPosY = (pct.y / 100) * comp.height - pathData.baseCenterY;
      latestPos = { posX: nextPosX, posY: nextPosY };
      dragPoint = { frame: kp.frame, posX: nextPosX, posY: nextPosY };
    };

    const onUp = () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      dragPoint = null;
      if (!moved) {
        void studio.seek(pathData.startUs + kp.timeUs);
        return;
      }
      void motionWorkspace.batchUpdateKeyframes(clipId, [], [
        { property: 'PositionX', frame: kp.frame, value: Math.round(latestPos.posX * 10) / 10, ...resolveExistingInterpolation('position_x', kp.frame) },
        { property: 'PositionY', frame: kp.frame, value: Math.round(latestPos.posY * 10) / 10, ...resolveExistingInterpolation('position_y', kp.frame) },
      ]);
    };

    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
  }
</script>

{#if pathData}
  <div class="motion-path-overlay">
    <svg viewBox="0 0 100 100" preserveAspectRatio="none" style="width:100%;height:100%;display:block;overflow:visible;">
      <polyline
        points={pathData.samplePoints.map((p) => `${p.canvasX},${p.canvasY}`).join(' ')}
        fill="none"
        stroke="#22b8cf"
        stroke-width="0.35"
        stroke-dasharray="0.9 0.7"
      />
      {#each pathData.samplePoints as sp, idx (idx)}
        <circle cx={sp.canvasX} cy={sp.canvasY} r="0.28" fill="rgba(34,184,207,0.75)" />
      {/each}
      {#each pathData.keyPoints as kp (kp.frame)}
        {@const isCurrent = kp.frame === currentFrame}
        <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
        <rect
          x={kp.canvasX - 0.8}
          y={kp.canvasY - 0.8}
          width="1.6"
          height="1.6"
          transform={`rotate(45 ${kp.canvasX} ${kp.canvasY})`}
          fill={isCurrent ? '#f59e0b' : '#ffffff'}
          stroke="#22b8cf"
          stroke-width="0.3"
          class="motion-path-key"
          onpointerdown={(e) => startKeyPointDrag(e, kp)}
          onclick={(e) => e.stopPropagation()}
          ondblclick={(e) => e.stopPropagation()}
        />
      {/each}
    </svg>

    {#if dragPoint}
      <div class="motion-drag-dims">
        F{dragPoint.frame} · X {Math.round(dragPoint.posX)} · Y {Math.round(dragPoint.posY)}
      </div>
    {/if}
  </div>
{/if}
