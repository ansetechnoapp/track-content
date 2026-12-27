<script lang="ts">
  import { studio } from '../../../lib/studio.svelte';
  import { motionWorkspace } from '../../../lib/motionWorkspace.svelte';
  import type { CharacterBodyRig, Composition } from '../../../lib/types';
  import { DEFAULT_CHARACTER_RIG } from './motionStageHelpers';

  let {
    comp,
    stageFrameEl,
  }: {
    comp: Composition | null;
    stageFrameEl: HTMLElement | null;
  } = $props();

  type RigPoint = 'head' | 'shoulders' | 'pelvis';

  let localRigDraft = $state<CharacterBodyRig | null>(null);
  let dragPoint = $state<RigPoint | null>(null);
  let boxRect = $state<{ left: number; top: number; width: number; height: number } | null>(null);

  const rigClipId = $derived(motionWorkspace.rigEditClipId);
  const baseRig = $derived<CharacterBodyRig>(
    (rigClipId ? comp?.clip_stage_meta?.[rigClipId]?.body_rig : null) ?? DEFAULT_CHARACTER_RIG,
  );
  const liveRig = $derived<CharacterBodyRig>(localRigDraft ?? baseRig);

  const RIG_LABELS: Record<RigPoint, string> = {
    head: 'Tête',
    shoulders: 'Épaules',
    pelvis: 'Bassin',
  };

  const RIG_POINTS: RigPoint[] = ['head', 'shoulders', 'pelvis'];

  function measureBox(): void {
    if (!stageFrameEl || !rigClipId) {
      boxRect = null;
      return;
    }
    const frame = stageFrameEl.getBoundingClientRect();
    if (frame.width <= 0 || frame.height <= 0) {
      boxRect = null;
      return;
    }
    const target = stageFrameEl.querySelector(`[data-clip-id="${rigClipId}"]`);
    const rect = target ? target.getBoundingClientRect() : frame;
    boxRect = {
      left: rect.left - frame.left,
      top: rect.top - frame.top,
      width: rect.width > 0 ? rect.width : frame.width,
      height: rect.height > 0 ? rect.height : frame.height,
    };
  }

  $effect(() => {
    void rigClipId;
    void stageFrameEl;
    void studio.playheadUs;
    measureBox();
  });

  function pointStyle(point: RigPoint): string {
    if (!boxRect) return 'display:none;';
    const [x, y] = liveRig[point];
    return `left:${(boxRect.width * x) / 100}px;top:${(boxRect.height * y) / 100}px;`;
  }

  function pointerToPercent(e: PointerEvent): [number, number] | null {
    if (!boxRect || !stageFrameEl) return null;
    const frame = stageFrameEl.getBoundingClientRect();
    const x = ((e.clientX - frame.left - boxRect.left) / boxRect.width) * 100;
    const y = ((e.clientY - frame.top - boxRect.top) / boxRect.height) * 100;
    return [
      Number(Math.max(0, Math.min(100, x)).toFixed(2)),
      Number(Math.max(0, Math.min(100, y)).toFixed(2)),
    ];
  }

  function startDrag(e: PointerEvent, point: RigPoint): void {
    if (e.button !== 0 || !rigClipId) return;
    e.stopPropagation();
    e.preventDefault();
    measureBox();
    dragPoint = point;
    localRigDraft = { ...baseRig, [point]: [...baseRig[point]] } as CharacterBodyRig;
    (e.currentTarget as HTMLElement)?.setPointerCapture?.(e.pointerId);
  }

  function moveDrag(e: PointerEvent): void {
    if (!dragPoint || !localRigDraft) return;
    const pt = pointerToPercent(e);
    if (!pt) return;
    localRigDraft = { ...localRigDraft, [dragPoint]: pt } as CharacterBodyRig;
  }

  async function endDrag(e: PointerEvent): Promise<void> {
    const target = e.currentTarget as HTMLElement | null;
    if (target?.hasPointerCapture?.(e.pointerId)) {
      target.releasePointerCapture?.(e.pointerId);
    }
    if (!dragPoint) return;
    const point = dragPoint;
    const draft = localRigDraft;
    dragPoint = null;
    localRigDraft = null;
    if (!draft || !rigClipId) return;
    const movedX = Math.abs(draft[point][0] - baseRig[point][0]) >= 0.01;
    const movedY = Math.abs(draft[point][1] - baseRig[point][1]) >= 0.01;
    if (!movedX && !movedY) return;
    await motionWorkspace.setStageRig(rigClipId, { ...draft, auto_fitted: false, enabled: true });
  }

  function cancelDrag(): void {
    dragPoint = null;
    localRigDraft = null;
  }

  function spinePoints(): string {
    return RIG_POINTS.map((point) => {
      const [x, y] = liveRig[point];
      return `${(boxRect?.width ?? 0) * x / 100},${(boxRect?.height ?? 0) * y / 100}`;
    }).join(' ');
  }
</script>

{#if rigClipId && boxRect}
  <div
    class="stage-rig-overlay"
    style={`position:absolute;left:${boxRect.left}px;top:${boxRect.top}px;width:${boxRect.width}px;height:${boxRect.height}px;z-index:92;pointer-events:none;`}
  >
    <svg class="stage-rig-spine" viewBox={`0 0 ${boxRect.width} ${boxRect.height}`} preserveAspectRatio="none" aria-hidden="true">
      <polyline points={spinePoints()} fill="none" stroke="currentColor" stroke-width="1.5" stroke-dasharray="6 5" />
    </svg>
    {#each RIG_POINTS as point (point)}
      <button
        type="button"
        class="stage-rig-handle"
        class:is-active={dragPoint === point}
        style={pointStyle(point)}
        title={`Repère ${RIG_LABELS[point]}`}
        aria-label={`Repère ${RIG_LABELS[point]}`}
        onpointerdown={(e) => startDrag(e, point)}
        onpointermove={moveDrag}
        onpointerup={(e) => void endDrag(e)}
        onpointercancel={cancelDrag}
        onblur={cancelDrag}
        onclick={(e) => e.stopPropagation()}
        ondblclick={(e) => e.stopPropagation()}
      >
        <span class="stage-rig-handle-label">{RIG_LABELS[point]}</span>
      </button>
    {/each}
  </div>
{/if}
