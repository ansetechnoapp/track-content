<script lang="ts">
  import { onMount } from 'svelte';
  import { bridge } from '../../../lib/ipc';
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

  function plural(n: number, singular: string, pluralForm = `${singular}s`): string {
    return `${n} ${n <= 1 ? singular : pluralForm}`;
  }

  onMount(() => {
    void app.refreshHomeSummary();
    void homeStore.refreshSites(app.activeProject.projectId);

    const observer = new ResizeObserver((entries) => {
      for (const entry of entries) {
        containerWidth = entry.contentRect.width;
      }
    });
    if (rootEl) observer.observe(rootEl);

    // Réveil événementiel pur (zéro setInterval 15 s au repos), coalescé à 600 ms.
    let refreshTimer: number | null = null;
    const scheduleRefresh = () => {
      if (refreshTimer !== null) return;
      refreshTimer = window.setTimeout(() => {
        refreshTimer = null;
        void app.refreshHomeSummary();
        void homeStore.refreshSites(app.activeProject.projectId);
      }, 600);
    };

    const unsub = bridge.onEvent((event) => {
      if (
        event === 'dispatch.summary.changed' ||
        event === 'projects.updated' ||
        event === 'active_planner.updated' ||
        event === 'autopilot.updated' ||
        event === 'workspace.leases.changed'
      ) {
        scheduleRefresh();
      }
    });

    return () => {
      observer.disconnect();
      unsub();
      if (refreshTimer !== null) window.clearTimeout(refreshTimer);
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
        Supervise les plans actifs, le contexte projet et chaque module de production.
      </p>
    </div>
    <div style="display:flex; gap:8px; flex-wrap:wrap;">
      <button type="button" class="btn" onclick={() => app.openScreen('planner_canvas')}>
        Planificateur
      </button>
      <button
        type="button"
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
          <span title={summary?.projectContext?.projectId || app.activeProject.projectId}>
            Dossier · {app.activeProject.folderId || '—'}
          </span>
          <span>
            CapCut · {summary?.projectContext?.draftId || app.activeProject.draftId ? 'lié' : 'non lié'}
          </span>
        </div>
        {#if studioSnapshot && studioSnapshot.timelineClipCount > 0}
          <div class="ribbon-studio-row">
            <span class="ribbon-stat-pill">
              {plural(studioSnapshot.timelineClipCount, 'élément')} timeline · {plural(studioSnapshot.visualClipCount, 'visuel')} · {plural(studioSnapshot.audioClipCount, 'piste')} audio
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
      {:else}
        <div class="ribbon-title">Aucun projet sélectionné</div>
        <div class="page-sub">
          Sélectionne un projet pour associer les plans et exécutions à son espace de travail.
        </div>
      {/if}
    </div>
  </div>

  <div class="home-quick-actions">
    <button type="button" class="btn sm" onclick={() => app.openScreen('projects')}>Projets &amp; Médias</button>
    <button type="button" class="btn sm" onclick={() => app.openScreen('governance')}>Gouvernance</button>
    <button type="button" class="btn sm" onclick={handleViewExecutions}>Exécutions</button>
    <button type="button" class="btn sm" onclick={() => void app.refreshHomeSummary()}>Actualiser</button>
  </div>

  <div class="home-kpi-grid" style="grid-template-columns: repeat({kpiCols}, minmax(0, 1fr));">
    <div class="metric-card">
      <div class="metric-label">PLANS RÉCENTS</div>
      <div class="metric-val-row">
        <span class="metric-val">{recentPlansCount}</span>
        <span class="metric-detail">
          {recentPlansCount === 0 && (studioSnapshot?.timelineClipCount ?? 0) > 0
            ? 'Montage actif sans plan lié'
            : 'liés au projet'}
        </span>
      </div>
    </div>
    <div class="metric-card">
      <div class="metric-label">EXÉCUTIONS</div>
      <div class="metric-val-row">
        <span class="metric-val">{scriptsTotal}</span>
        <span class="metric-detail">historique scripts</span>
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
        <span class="metric-detail">{unresolvedIssues <= 1 ? 'point ouvert' : 'points ouverts'}</span>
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
