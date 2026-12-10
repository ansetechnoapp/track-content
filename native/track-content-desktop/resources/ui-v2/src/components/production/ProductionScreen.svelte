<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from '../../lib/state.svelte';
  import { production, type ProductionStage } from '../../lib/production.svelte';
  import ProductionRecipeStep from './ProductionRecipeStep.svelte';
  import ProductionBriefStep from './ProductionBriefStep.svelte';
  import ProductionPlanStep from './ProductionPlanStep.svelte';
  import ProductionReviewStep from './ProductionReviewStep.svelte';

  let containerEl = $state<HTMLDivElement | null>(null);
  let wideLayout = $state(true);

  const STEPS: Array<{ index: ProductionStage; num: string; label: string }> = [
    { index: 0, num: '01', label: 'Profil' },
    { index: 1, num: '02', label: 'Brief et sources' },
    { index: 2, num: '03', label: 'Plan' },
    { index: 3, num: '04', label: 'Revue humaine' },
  ];

  onMount(() => {
    production.init();
    if (!containerEl || typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver((entries) => {
      for (const entry of entries) {
        wideLayout = entry.contentRect.width >= 1120;
      }
    });
    ro.observe(containerEl);
    return () => ro.disconnect();
  });

  function openProjectsSelector(): void {
    app.openProjectsSidebar();
  }
</script>

<div class="prod-screen" bind:this={containerEl}>
  <div class="page-header prod-header">
    <div>
      <div class="panel-eyebrow">ATELIER NATIF · NOUVELLE PRODUCTION</div>
      <h1 class="page-title">Choisir une recette et préparer son plan</h1>
      <p class="page-sub">
        Prépare la recette et le plan pour le projet actif, lance les contrôles locaux, valide la revue humaine puis poursuis dans Scripts agents ou le Studio.
      </p>
    </div>

    <div class="prod-project-card">
      <div class="panel-eyebrow">
        {app.activeProject.projectId ? 'PROJET ACTIF' : 'CONTEXTE REQUIS'}
      </div>
      <div class="prod-project-title">
        {app.activeProject.title || 'Aucun projet actif'}
      </div>
      <div class="prod-project-id mono">
        projectId : {app.activeProject.projectId || 'aucun'}
      </div>
      <button class="btn small" onclick={openProjectsSelector}>
        Changer de projet actif…
      </button>
    </div>
  </div>

  {#if production.error}
    <div class="prod-banner error">{production.error}</div>
  {/if}
  {#if production.notice}
    <div class="prod-banner notice">{production.notice}</div>
  {/if}

  <div class="prod-body" class:wide={wideLayout}>
    <aside class="prod-rail" class:horizontal={!wideLayout}>
      <div class="panel-eyebrow prod-rail-title">ÉTAPES DE PRODUCTION</div>
      <div class="prod-rail-list" class:horizontal={!wideLayout}>
        {#each STEPS as step (step.index)}
          {@const disabled = (step.index === 2 || step.index === 3) && !production.currentPlan}
          <button
            class="prod-rail-btn"
            class:active={production.stage === step.index}
            {disabled}
            onclick={() => production.setStage(step.index)}
          >
            <span class="mono prod-rail-num">{step.num}</span>
            <span>{step.label}</span>
          </button>
        {/each}
      </div>
    </aside>

    <section class="prod-stage-content">
      {#if production.stage === 0}
        <ProductionRecipeStep />
      {:else if production.stage === 1}
        <ProductionBriefStep />
      {:else if production.stage === 2}
        <ProductionPlanStep />
      {:else}
        <ProductionReviewStep />
      {/if}
    </section>
  </div>
</div>

<style>
  .prod-screen {
    padding: 18px 22px 28px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    height: 100%;
    overflow-y: auto;
    box-sizing: border-box;
  }
  .prod-header {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 16px;
    flex-wrap: wrap;
  }
  .prod-project-card {
    padding: 10px 14px;
    border-radius: 10px;
    background: var(--bg-surface);
    border: 1px solid var(--separator);
    min-width: 240px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .prod-project-title {
    font-weight: 600;
    font-size: 13.5px;
  }
  .prod-project-id {
    font-size: 11.5px;
    color: var(--text-muted);
    margin-bottom: 4px;
  }
  .prod-banner {
    padding: 9px 12px;
    border-radius: 8px;
    font-size: 12.5px;
  }
  .prod-banner.error {
    background: color-mix(in srgb, var(--error) 16%, transparent);
    border: 1px solid color-mix(in srgb, var(--error) 45%, transparent);
    color: var(--error);
  }
  .prod-banner.notice {
    background: color-mix(in srgb, var(--success) 16%, transparent);
    border: 1px solid color-mix(in srgb, var(--success) 45%, transparent);
    color: var(--success);
  }
  .prod-body {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .prod-body.wide {
    flex-direction: row;
    align-items: flex-start;
  }
  .prod-rail {
    width: 100%;
    flex-shrink: 0;
  }
  .prod-body.wide .prod-rail {
    width: 214px;
  }
  .prod-rail-title {
    margin-bottom: 8px;
  }
  .prod-rail-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .prod-rail-list.horizontal {
    flex-direction: row;
    flex-wrap: wrap;
  }
  .prod-rail-btn {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 9px 12px;
    border-radius: 8px;
    border: 1px solid var(--separator);
    background: var(--bg-surface);
    color: var(--text-primary);
    font: inherit;
    font-size: 13px;
    cursor: pointer;
    text-align: left;
  }
  .prod-rail-btn.active {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 16%, transparent);
    font-weight: 600;
  }
  .prod-rail-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }
  .prod-rail-num {
    color: var(--text-muted);
    font-size: 12px;
  }
  .prod-stage-content {
    flex: 1;
    min-width: 0;
  }
</style>
