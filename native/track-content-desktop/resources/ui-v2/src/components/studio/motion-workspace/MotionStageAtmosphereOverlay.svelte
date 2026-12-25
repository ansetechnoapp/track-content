<script lang="ts">
  import { studio } from '../../../lib/studio.svelte';
  import { motionWorkspace } from '../../../lib/motionWorkspace.svelte';
  import type { Composition, StageLight } from '../../../lib/types';
  import { evaluateStageLightAt, stageBackdropMarkup } from '../../../lib/scene-engine/stageWorld';
  import MotionStageRigOverlay from './MotionStageRigOverlay.svelte';

  let {
    layer,
    comp,
    playheadUs,
    stageFrameEl,
    interactiveStageLights = false,
  }: {
    layer: 'backdrop' | 'handles';
    comp: Composition | null;
    playheadUs: number;
    stageFrameEl: HTMLElement | null;
    interactiveStageLights?: boolean;
  } = $props();

  let dragLightId = $state<string | null>(null);
  let liveDraft = $state<{ lightId: string; x: number; y: number } | null>(null);

  const backdrop = $derived(stageBackdropMarkup(comp?.stage_world));
  const lights = $derived((comp?.stage_lights ?? []).filter((l) => l.enabled !== false));
  const fps = $derived((comp?.fps_num || 30) / Math.max(1, comp?.fps_den || 1));
  const playheadFrame = $derived(Math.max(0, Math.round((playheadUs / 1_000_000) * fps)));

  function lightPos(light: StageLight): [number, number, number, number] {
    if (liveDraft && liveDraft.lightId === light.light_id) {
      const [, , i, r] = evaluateStageLightAt(light, playheadFrame);
      return [liveDraft.x, liveDraft.y, i, r];
    }
    return evaluateStageLightAt(light, playheadFrame);
  }

  function pointerToPercent(e: PointerEvent): { x: number; y: number } | null {
    if (!stageFrameEl) return null;
    const rect = stageFrameEl.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return null;
    const x = Math.max(-20, Math.min(120, ((e.clientX - rect.left) / rect.width) * 100));
    const y = Math.max(-20, Math.min(120, ((e.clientY - rect.top) / rect.height) * 100));
    return { x: Number(x.toFixed(2)), y: Number(y.toFixed(2)) };
  }

  function startDrag(e: PointerEvent, light: StageLight): void {
    if (!interactiveStageLights) return;
    if (e.button !== 0) return;
    e.stopPropagation();
    e.preventDefault();
    motionWorkspace.selectedStageLightId = light.light_id;
    studio.selectClip(null);
    dragLightId = light.light_id;
    const [x, y] = lightPos(light);
    liveDraft = { lightId: light.light_id, x, y };
    (e.currentTarget as HTMLElement)?.setPointerCapture?.(e.pointerId);
  }

  function moveDrag(e: PointerEvent): void {
    if (!dragLightId) return;
    const pt = pointerToPercent(e);
    if (!pt) return;
    liveDraft = { lightId: dragLightId, x: pt.x, y: pt.y };
  }

  async function endDrag(e: PointerEvent): Promise<void> {
    if (!dragLightId) return;
    const id = dragLightId;
    const draft = liveDraft;
    dragLightId = null;
    liveDraft = null;
    (e.currentTarget as HTMLElement)?.releasePointerCapture?.(e.pointerId);
    if (!draft) return;
    if (motionWorkspace.cameraRecordArmed) {
      await motionWorkspace.recordLightPoseAtPlayhead(id, draft.x, draft.y);
      return;
    }
    const target = lights.find((l) => l.light_id === id);
    const keys = target?.keyframes ?? [];
    const nearestFrame =
      keys.length > 0
        ? keys.reduce((best, k) =>
            Math.abs(k.frame - playheadFrame) < Math.abs(best.frame - playheadFrame) ? k : best,
          ).frame
        : 0;
    await motionWorkspace.upsertStageLight({
      lightId: id,
      upsertKey: { frame: nearestFrame, x_percent: draft.x, y_percent: draft.y },
    });
  }

  function cancelDrag(): void {
    dragLightId = null;
    liveDraft = null;
  }
</script>

{#if layer === 'backdrop' && backdrop}
  <div class="stage-world-backdrop" style={backdrop.style}>{@html backdrop.html}</div>
{:else if layer === 'handles' && interactiveStageLights}
  <div
    class="stage-light-handles-layer"
    style="position:absolute;inset:0;z-index:90;pointer-events:none;"
  >
    {#each lights as light (light.light_id)}
      {@const [lx, ly] = lightPos(light)}
      <button
        type="button"
        class="stage-light-handle"
        class:is-selected={motionWorkspace.selectedStageLightId === light.light_id}
        style={`left:${lx}%;top:${ly}%;--light-color:${light.color_hex};touch-action:none;`}
        title={`Lumière : ${light.name}`}
        onpointerdown={(e) => startDrag(e, light)}
        onpointermove={moveDrag}
        onpointerup={(e) => void endDrag(e)}
        onpointercancel={cancelDrag}
        onblur={cancelDrag}
        onclick={(e) => e.stopPropagation()}
        ondblclick={(e) => e.stopPropagation()}
      >
        ☀
      </button>
    {/each}
    <MotionStageRigOverlay {comp} {stageFrameEl} />
  </div>
{/if}
