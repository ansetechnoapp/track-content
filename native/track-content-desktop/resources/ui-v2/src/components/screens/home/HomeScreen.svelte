<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from '../../../lib/state.svelte';
  import { homeStore } from '../../../lib/home.svelte';
  import { workspaceHub } from '../../../lib/workspaceHub.svelte';
  import HomeAgentsPanel from './HomeAgentsPanel.svelte';
  import HomeSitesPanel from './HomeSitesPanel.svelte';
  import HomeOperationsPanel from './HomeOperationsPanel.svelte';
  import AsyncView from '../../AsyncView.svelte';
  import './home.css';

  const loadHomeCapabilityLab = () => import('./HomeCapabilityLabPanel.svelte');

  let rootEl = $state<HTMLElement | null>(null);
  let operationsEl = $state<HTMLElement | null>(null);
  let sitesEl = $state<HTMLElement | null>(null);
  let containerWidth = $state(1280);

  const summary = $derived(app.homeSummary);
  const projectKind = $derived(
    summary?.projectContext?.projectKind ?? (app.activeProject.projectId ? 'active' : 'none'),
  );
  const hasActiveProject = $derived(projectKind === 'active' || projectKind === 'fixture');

  const ribbonLabel = $derived(
    projectKind === 'fixture'
      ? 'DÉMONSTRATION'
      : projectKind === 'active'
        ? 'PROJET ACTIF'
        : projectKind === 'registry_only'
          ? 'PROJET SÉLECTIONNÉ'
          : 'PROJET REQUIS',
  );

  const recentPlansCount = $derived(summary?.recentPlanRuns?.length ?? summary?.counts.recentPlansTotal ?? 0);
  const scriptsTotal = $derived(summary?.counts.scriptsTotal ?? 0);
  const activeScripts = $derived(summary?.counts.activeScripts ?? 0);
  const unresolvedIssues = $derived(summary?.counts.unresolvedIssues ?? 0);
  const studioSnapshot = $derived(summary?.studioSnapshot ?? null);
  const channelMismatch = $derived(
    Boolean(
      studioSnapshot?.owningChannelId &&
        workspaceHub.activeChannel?.channelId &&
        studioSnapshot.owningChannelId !== workspaceHub.activeChannel.channelId,
    ),
  );

  const isWide3Col = $derived(containerWidth >= 1500);
  const isMid2Col = $derived(containerWidth >= 820 && containerWidth < 1500);
  const kpiCols = $derived(containerWidth >= 820 ? 4 : containerWidth >= 520 ? 2 : 1);

  onMount(() => {
    void app.refreshHomeSummary();
    void homeStore.refreshSites(app.activeProject.projectId);

    const observer = new ResizeObserver((entries) => {
      for (const entry of entries) {
        containerWidth = entry.contentRect.width;
      }
    });
    if (rootEl) observer.observe(rootEl);

    const interval = setInterval(() => {
      void app.refreshHomeSummary();
      void homeStore.refreshSites(app.activeProject.projectId);
    }, 15000);

    return () => {
      observer.disconnect();
      clearInterval(interval);
    };
  });

  $effect(() => {
    if (homeStore.focusZone === 'operations' && operationsEl) {
      operationsEl.scrollIntoView({ behavior: 'smooth', block: 'start' });
      homeStore.focusZone = null;
    } else if (homeStore.focusZone === 'sites' && sitesEl) {
      sitesEl.scrollIntoView({ behavior: 'smooth', block: 'start' });
      homeStore.focusZone = null;
    }
  });

  function handleViewExecutions(): void {
    void app.refreshHomeSummary();
    homeStore.focusZone = 'operations';
  }
</script>

<div class="home-root" bind:this={rootEl}>
  <div class="home-header" class:stacked={containerWidth < 820}>
    <div>
      <h1 class="page-title">Espace de production des agents</h1>
      <p class="page-sub">
        Prépare les plans, garde le contexte projet visible et retrouve chaque module de production.
      </p>
    </div>
    <div>
      <button
        class="btn primary"
        disabled={!hasActiveProject}
        onclick={() => app.openScreen('production')}
      >
        ＋ Créer un plan agent
      </button>
    </div>
  </div>

  <div class="home-ribbon">
    <div class="home-ribbon-accent"></div>
    <div class="home-ribbon-body">
      <div class="ribbon-eyebrow">{ribbonLabel}</div>
      {#if projectKind === 'active' || projectKind === 'fixture'}
        <div class="ribbon-title">{summary?.projectContext?.title || app.activeProject.title}</div>
        <div class="ribbon-meta">
          <span>projectId · {summary?.projectContext?.projectId || app.activeProject.projectId}</span>
          <span>draftId CapCut · {summary?.projectContext?.draftId || app.activeProject.draftId || 'aucune liaison'}</span>
        </div>
        {#if studioSnapshot && studioSnapshot.timelineClipCount > 0}
          <div class="ribbon-studio-row">
            <span class="ribbon-stat-pill">
              {studioSnapshot.timelineClipCount} éléments timeline · {studioSnapshot.visualClipCount} visuels · {studioSnapshot.audioClipCount} pistes audio
            </span>
            <button
              type="button"
              class="btn xs"
              onclick={() => app.openStudioView('montage_video')}
            >Ouvrir dans le Studio</button>
          </div>
        {/if}
        {#if channelMismatch && studioSnapshot?.owningChannelId}
          <div class="home-channel-alert" role="status">
            <span>
              Ce projet appartient à la chaîne « {studioSnapshot.owningChannelName || studioSnapshot.owningChannelId} »
              (chaîne active : « {workspaceHub.activeChannel?.name || 'inconnue'} »).
            </span>
            <button
              type="button"
              class="btn xs"
              onclick={() => void workspaceHub.activateChannel(studioSnapshot.owningChannelId!)}
            >Basculer sur {studioSnapshot.owningChannelName || 'la chaîne'}</button>
          </div>
        {/if}
      {:else if projectKind === 'registry_only'}
        <div class="ribbon-title">{summary?.projectContext?.title || app.activeProject.title}</div>
        <div class="home-warn-text">
          Identité synchronisée · données métier non importées dans Desktop.
        </div>
        <div class="ribbon-meta">
          <span>projectId · {summary?.projectContext?.projectId || app.activeProject.projectId}</span>
          <span>draftId CapCut · {summary?.projectContext?.draftId || 'aucune liaison'}</span>
        </div>
      {:else}
        <div class="ribbon-title">Aucun projet importé ou sélectionné.</div>
        <div class="page-sub">
          Sélectionne un projet pour associer les plans et les résultats à son projectId.
        </div>
      {/if}
    </div>
  </div>

  <div class="home-quick-actions">
    <button class="btn" onclick={() => app.openScreen('projects')}>Projets</button>
    <button class="btn" onclick={handleViewExecutions}>Voir les exécutions</button>
    <button class="btn" onclick={() => void app.refreshHomeSummary()}>Actualiser le suivi</button>
  </div>

  <div class="home-kpi-grid" style="grid-template-columns: repeat({kpiCols}, minmax(0, 1fr));">
    <div class="metric-card">
      <div class="metric-label">PLANS RÉCENTS</div>
      <div class="metric-val-row">
        <span class="metric-val">{recentPlansCount}</span>
        <span class="metric-detail">
          {recentPlansCount === 0 && (studioSnapshot?.timelineClipCount ?? 0) > 0
            ? 'Montage déjà actif · aucun plan agent rattaché'
            : 'liés au projet actif'}
        </span>
      </div>
    </div>
    <div class="metric-card">
      <div class="metric-label">EXÉCUTIONS</div>
      <div class="metric-val-row">
        <span class="metric-val">{scriptsTotal}</span>
        <span class="metric-detail">historique de scripts</span>
      </div>
    </div>
    <div class="metric-card">
      <div class="metric-label">ACTIVES</div>
      <div class="metric-val-row">
        <span class="metric-val">{activeScripts}</span>
        <span class="metric-detail">en cours</span>
      </div>
    </div>
    <div class="metric-card">
      <div class="metric-label">À REPRENDRE</div>
      <div class="metric-val-row">
        <span class="metric-val">{unresolvedIssues}</span>
        <span class="metric-detail">erreurs non résolues</span>
      </div>
    </div>
  </div>

  {#if isWide3Col}
    <div class="home-main-grid cols-3">
      <HomeAgentsPanel />
      <div bind:this={sitesEl}><HomeSitesPanel /></div>
      <div bind:this={operationsEl}>
        <HomeOperationsPanel />
      </div>
    </div>
  {:else if isMid2Col}
    <div class="home-main-grid cols-2">
      <div class="home-stack-col">
        <HomeAgentsPanel />
        <div bind:this={sitesEl}><HomeSitesPanel /></div>
      </div>
      <div bind:this={operationsEl}>
        <HomeOperationsPanel />
      </div>
    </div>
  {:else}
    <div class="home-main-grid cols-1">
      <HomeAgentsPanel />
      <div bind:this={sitesEl}><HomeSitesPanel /></div>
      <div bind:this={operationsEl}>
        <HomeOperationsPanel />
      </div>
    </div>
  {/if}
  <AsyncView loader={loadHomeCapabilityLab} />
</div>
