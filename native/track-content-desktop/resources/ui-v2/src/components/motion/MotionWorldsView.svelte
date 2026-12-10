<script lang="ts">
  import { app } from '../../lib/state.svelte';
  import { studio } from '../../lib/studio.svelte';
  import { motionWorkspace } from '../../lib/motionWorkspace.svelte';
  import type { StageWorldPresetInfo } from '../../lib/types';
  import {
    buildWorldBackgroundCss,
    buildWorldTextureDataUri,
    evaluateStageLightAt,
    lightBlendToCss,
  } from '../studio/motion-workspace/motionStageWorldsHelpers';

  let { worlds = [] }: { worlds: StageWorldPresetInfo[] } = $props();

  const CATEGORIES = ['Tous', 'Documentaire', 'Cinéma', 'Tech', 'Studio', 'Stylisé'] as const;
  let activeCategory = $state<string>('Tous');
  let busyWorldId = $state<string | null>(null);

  const filteredWorlds = $derived(
    activeCategory === 'Tous'
      ? worlds
      : worlds.filter((w) => w.category === activeCategory),
  );

  async function handleApplyWorld(world: StageWorldPresetInfo): Promise<void> {
    if (!studio.activeComp) return;
    busyWorldId = world.world_id;
    try {
      await motionWorkspace.applyStageWorld({
        worldId: world.world_id,
        includeDefaultLights: true,
      });
      await app.openStudioView('timeline');
      motionWorkspace.setWorkspaceMode('stage');
    } finally {
      busyWorldId = null;
    }
  }
</script>

<div class="worlds-view">
  <div class="worlds-filter-bar">
    {#each CATEGORIES as cat (cat)}
      <button
        type="button"
        class="btn sm"
        class:primary={activeCategory === cat}
        onclick={() => (activeCategory = cat)}
      >
        {cat}
      </button>
    {/each}
  </div>

  <div class="worlds-grid">
    {#each filteredWorlds as world (world.world_id)}
      {@const tex = buildWorldTextureDataUri(world.config.texture_kind)}
      <div class="world-card">
        <div
          class="world-preview"
          style={`background: ${buildWorldBackgroundCss(world.config)};`}
        >
          {#if tex}
            <div
              class="world-preview-tex"
              style={`background-image:${tex};opacity:${world.config.texture_opacity};`}
            ></div>
          {/if}
          {#each world.default_lights as light (light.light_id)}
            {@const [lx, ly, li, lr] = evaluateStageLightAt(light, 0)}
            <div
              class="world-preview-light"
              style={`left:${lx}%;top:${ly}%;width:${lr * 1.8}%;height:${lr * 1.8}%;opacity:${Math.min(1, li)};mix-blend-mode:${lightBlendToCss(light.blend_mode)};background:radial-gradient(circle, ${light.color_hex} 0%, transparent 70%);`}
            ></div>
          {/each}
          <div class="world-preview-swatches">
            <span class="world-swatch" style={`background:${world.config.background_hex};`}></span>
            {#if world.config.gradient_hex}
              <span class="world-swatch" style={`background:${world.config.gradient_hex};`}></span>
            {/if}
            {#each world.default_lights as light (light.light_id)}
              <span class="world-swatch" style={`background:${light.color_hex};`}></span>
            {/each}
          </div>
        </div>
        <div class="world-card-body">
          <div class="world-card-head">
            <strong>{world.title}</strong>
            <span class="world-cat-badge">{world.category}</span>
          </div>
          <p class="sec world-card-desc">{world.summary}</p>
          <button
            type="button"
            class="btn sm primary"
            disabled={!studio.activeComp || busyWorldId === world.world_id}
            onclick={() => void handleApplyWorld(world)}
          >
            {busyWorldId === world.world_id
              ? 'Application…'
              : studio.activeComp
                ? 'Appliquer au montage actif'
                : 'Ouvrir un montage pour appliquer'}
          </button>
        </div>
      </div>
    {/each}
  </div>
</div>

<style>
  .worlds-view {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 4px 0 16px;
  }
  .worlds-filter-bar {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .worlds-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
    gap: 14px;
  }
  .world-card {
    display: flex;
    flex-direction: column;
    background: var(--bg-panel);
    border: 1px solid var(--separator);
    border-radius: 10px;
    overflow: hidden;
  }
  .world-preview {
    position: relative;
    aspect-ratio: 16 / 9;
    overflow: hidden;
  }
  .world-preview-tex,
  .world-preview-light {
    position: absolute;
    pointer-events: none;
  }
  .world-preview-tex {
    inset: 0;
  }
  .world-preview-light {
    transform: translate(-50%, -50%);
    border-radius: 999px;
  }
  .world-preview-swatches {
    position: absolute;
    left: 8px;
    bottom: 8px;
    display: flex;
    gap: 4px;
    padding: 3px 6px;
    border-radius: 999px;
    background: rgba(0, 0, 0, 0.45);
  }
  .world-swatch {
    width: 10px;
    height: 10px;
    border-radius: 999px;
    border: 1px solid rgba(255, 255, 255, 0.5);
  }
  .world-card-body {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px 12px 12px;
    flex: 1;
  }
  .world-card-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    font-size: 13px;
  }
  .world-cat-badge {
    font-size: 10.5px;
    padding: 2px 7px;
    border-radius: 999px;
    background: var(--bg-app);
    color: var(--text-secondary);
  }
  .world-card-desc {
    margin: 0;
    font-size: 12px;
    line-height: 1.4;
    flex: 1;
  }
</style>
