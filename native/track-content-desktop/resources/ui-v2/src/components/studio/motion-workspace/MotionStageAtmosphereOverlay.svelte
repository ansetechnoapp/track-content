<script lang="ts">
  import { studio } from '../../../lib/studio.svelte';
  import { motionWorkspace } from '../../../lib/motionWorkspace.svelte';
  import type { Composition, StageLight } from '../../../lib/types';
    import MotionStageRigOverlay from './MotionStageRigOverlay.svelte';
  import { buildWorldBackgroundCss,
    buildWorldGradeFilterCss,
    buildWorldTextureDataUri,
    evaluateStageLightAt,
    lightBlendToCss,
  } from './motionStageWorldsHelpers';

  let {
    layer,
    comp,
    playheadUs,
    stageFrameEl,
    interactiveStageLights = false,
  }: {
    layer: 'backdrop' | 'lights' | 'handles';
    comp: Composition | null;
    playheadUs: number;
    stageFrameEl: HTMLElement | null;
    interactiveStageLights?: boolean;
  } = $props();

  let dragLightId = $state<string | null>(null);
  let liveDraft = $state<{ lightId: string; x: number; y: number } | null>(null);

  const world = $derived(comp?.stage_world ?? null);
  const lights = $derived((comp?.stage_lights ?? []).filter((l) => l.enabled !== false));
  const fps = $derived((comp?.fps_num || 30) / Math.max(1, comp?.fps_den || 1));
  const playheadFrame = $derived(Math.max(0, Math.round((playheadUs / 1_000_000) * fps)));

  const textureUri = $derived(world ? buildWorldTextureDataUri(world.texture_kind) : null);
  const grainUri = $derived(buildWorldTextureDataUri('film_grain'));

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

{#if layer === 'backdrop' && world}
  <div
    class="stage-world-backdrop"
    style={`position:absolute;inset:0;z-index:0;pointer-events:none;background:${buildWorldBackgroundCss(world)};opacity:${Math.max(0, Math.min(1, 1 - (world.blend_with_original ?? 0)))};filter:${buildWorldGradeFilterCss(world)};`}
  >
    {#if textureUri && world.texture_opacity > 0}
      <div
        class="stage-world-texture"
        style={`position:absolute;inset:0;pointer-events:none;background-image:${textureUri};opacity:${world.texture_opacity};`}
      ></div>
    {/if}
  </div>
{:else if layer === 'lights' && (lights.length > 0 || (world && (world.vignette > 0 || world.grain > 0)))}
  <div class="stage-lights-layer" style="position:absolute;inset:0;z-index:88;pointer-events:none;">
    {#each lights as light (light.light_id)}
      {@const [lx, ly, li, lr] = lightPos(light)}
      <div
        class="stage-light-halo"
        style={`position:absolute;left:${lx}%;top:${ly}%;width:${lr * 2}%;height:${lr * 2}%;transform:translate(-50%,-50%);border-radius:999px;pointer-events:none;opacity:${Math.max(0, Math.min(1, li))};mix-blend-mode:${lightBlendToCss(light.blend_mode)};background:radial-gradient(circle, ${light.color_hex} 0%, ${light.color_hex}55 ${Math.round((1 - light.softness * 0.5) * 70)}%, transparent 72%);`}
      ></div>
    {/each}

    {#if world && world.grain > 0}
      <div
        class="stage-world-grain"
        style={`position:absolute;inset:0;pointer-events:none;background-image:${grainUri};opacity:${Math.min(1, world.grain)};mix-blend-mode:overlay;`}
      ></div>
    {/if}

    {#if world && world.vignette > 0}
      <div
        class="stage-world-vignette"
        style={`position:absolute;inset:0;pointer-events:none;background:radial-gradient(circle, rgba(0,0,0,0) 45%, rgba(0,0,0,${Math.min(0.85, world.vignette * 0.75).toFixed(2)}) 100%);`}
      ></div>
    {/if}
  </div>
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
