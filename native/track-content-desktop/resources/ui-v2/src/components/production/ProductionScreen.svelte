<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from '../../lib/state.svelte';
  import { activePlanner } from '../../lib/activePlanner.svelte';
  import { production, type ProductionStage } from '../../lib/production.svelte';
  import AsyncView from '../AsyncView.svelte';
  import ProductionRecipeStep from './ProductionRecipeStep.svelte';
  import ProductionBriefStep from './ProductionBriefStep.svelte';
  import ProductionPlanStep from './ProductionPlanStep.svelte';
  import ProductionReviewStep from './ProductionReviewStep.svelte';

  let containerEl = $state<HTMLDivElement | null>(null);
  let wideLayout = $state(true);
  let activeSection = $state<'radar' | 'workshop'>('workshop');

  const loadCreatorsRadar = () => import('./CreatorsRadarView.svelte');

  function openUnifiedPlanner(mode: 'channel' | 'plan'): void {
    activePlanner.setWorkspaceMode(mode);
    app.openScreen('planner_canvas');
  }

  const STEPS: Array<{ index: ProductionStage; num: string; label: string }> = [
    { index: 0, num: '01', label: 'Profil' },
    { index: 1, num: '02', label: 'Brief et sources' },
    { index: 2, num: '03', label: 'Plan' },
    { index: 3, num: '04', label: 'Revue humaine' },
  ];

  onMount(() => {
    production.init();
    const showWorkshop = () => (activeSection = 'workshop');
    window.addEventListener('creators-radar-workshop', showWorkshop);
    const ro = containerEl && typeof ResizeObserver !== 'undefined'
      ? new ResizeObserver((entries) => {
          for (const entry of entries) wideLayout = entry.contentRect.width >= 1120;
        })
      : null;
    if (containerEl) ro?.observe(containerEl);
    return () => {
      window.removeEventListener('creators-radar-workshop', showWorkshop);
      ro?.disconnect();
    };
  });

  function openProjectsSelector(): void {
    app.openProjectsSidebar();
  }
</script>

<div class="prod-screen" bind:this={containerEl}>
  <nav class="prod-segments" aria-label="Production">
    <button type="button" class:active={activeSection === 'radar'} aria-pressed={activeSection === 'radar'} onclick={() => (activeSection = 'radar')}>
      Hub Créateurs &amp; Veille
    </button>
    <button type="button" class:active={activeSection === 'workshop'} aria-pressed={activeSection === 'workshop'} onclick={() => (activeSection = 'workshop')}>
      Atelier de production
    </button>
  </nav>

  {#if activeSection === 'radar'}
    <AsyncView loader={loadCreatorsRadar} />
  {:else}
    <div class="page-header prod-header">
      <div>
        <div class="panel-eyebrow">PRESETS DE DÉMARRAGE · RECETTES DE SECOURS</div>
        <h1 class="page-title">Choisir une recette et préparer son plan</h1>
        <p class="page-sub">
          Presets rapides de démarrage si la niche n'a pas encore son Plan Chaîne ou son Gabarit compilé. Pour planifier une série et lancer un montage vivant suivi par l'agent, utilise le Cockpit Plan Chaîne / Plan Projet.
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

    <div class="prod-unified-bridge">
      <div class="prod-unified-copy">
        <strong>Cockpit unifié (recommandé)</strong>
        <span>Planifie tes futurs sujets dans le Plan Chaîne et lance-les en 1 clic vers un Plan Projet vivant sur la Toile.</span>
      </div>
      <div class="prod-unified-actions">
        <button type="button" class="btn small primary" onclick={() => openUnifiedPlanner('channel')}>
          Ouvrir Plan Chaîne
        </button>
        <button type="button" class="btn small" onclick={() => openUnifiedPlanner('plan')}>
          Ouvrir Plan Projet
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
  {/if}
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
  .prod-segments {
    display: flex;
    align-self: flex-start;
    gap: 3px;
    padding: 4px;
    border: 1px solid var(--separator);
    border-radius: var(--radius-panel);
    background: var(--bg-surface);
  }
  .prod-segments button {
    padding: 8px 12px;
    border: 0;
    border-radius: var(--radius-capsule);
    background: transparent;
    color: var(--text-secondary);
    font: inherit;
    font-size: 12px;
    cursor: pointer;
  }
  .prod-segments button.active {
    background: var(--accent-soft);
    color: var(--accent);
    font-weight: 650;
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
  .prod-unified-bridge {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
    padding: 10px 12px;
    border-radius: var(--radius-card);
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
  }
  .prod-unified-copy {
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 12px;
    color: var(--text-secondary);
  }
  .prod-unified-copy strong {
    color: var(--text-primary);
    font-size: 12.5px;
  }
  .prod-unified-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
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
