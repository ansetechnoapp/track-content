<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from './Icon.svelte';
  import ActivityBar from './ActivityBar.svelte';
  import SidebarActivePlanTracker from './SidebarActivePlanTracker.svelte';
  import { app } from '../lib/state.svelte';
  import { autopilot } from '../lib/autopilot.svelte';
  import { studio } from '../lib/studio.svelte';
  import { workspaceHub } from '../lib/workspaceHub.svelte';
  import { workspaceLeases, type ResourceLease } from '../lib/workspaceLeases.svelte';
  import { activityDrawerMeta } from '../lib/activityBar';
  import { STUDIO_VIEW_PHASES } from '../lib/catalog';
  import type { ActivityDrawerId, ProjectRow } from '../lib/types';

  let scrollEl: HTMLElement | null = $state(null);
  let searchInputEl: HTMLInputElement | null = $state(null);

  onMount(() => {
    workspaceLeases.init();
  });

  function leaseBadgeTitle(leases: ResourceLease[]): string {
    return leases.map((l) => `${l.ownerLabel} (${l.scopeKind})`).join(', ');
  }

  const autopilotRunning = $derived(autopilot.activeRun?.status === 'running');
  const govHasPending = $derived(autopilot.pendingCount > 0);
  const query = $derived(app.sidebarSearchQuery.trim().toLowerCase());
  const filteredActive = $derived(
    matches(app.activeProjects).filter(
      (row) =>
        !workspaceHub.filterSidebarByChannel ||
        workspaceHub.projectBelongsToActiveChannel(row.project_id),
    ),
  );
  const filteredArchived = $derived(
    matches(app.archivedProjects).filter(
      (row) =>
        !workspaceHub.filterSidebarByChannel ||
        workspaceHub.projectBelongsToActiveChannel(row.project_id),
    ),
  );
  const countLabel = $derived(
    query
      ? `${filteredActive.length} résultat${filteredActive.length === 1 ? '' : 's'}`
      : `${filteredActive.length} projet${filteredActive.length === 1 ? '' : 's'}`,
  );
  const sectionTitle = $derived(
    app.isStudio ? 'Studio de montage' : app.isBrowser ? 'Navigateur' : 'Atelier natif',
  );
  const activeDrawerInfo = $derived(activityDrawerMeta(app.activityDrawer));
  const renderPct = $derived(
    Math.round(Math.min(1, Math.max(0, app.renderStatus.progress)) * 100),
  );

  function matches(rows: ProjectRow[]): ProjectRow[] {
    if (!query) return rows;
    return rows.filter(
      (row) =>
        row.folder_id.toLowerCase().includes(query) || row.title.toLowerCase().includes(query),
    );
  }

  function linkDot(row: ProjectRow): string {
    if (!row.draft_id) return 'dot-muted';
    return row.link_status === 'verified' ? 'dot-accent' : 'dot-warning';
  }

  function openProjectContext(event: MouseEvent, project: ProjectRow): void {
    event.preventDefault();
    app.openPopover('proj-kebab', event.currentTarget as HTMLElement, {
      id: project.project_id,
      project,
    });
  }

  function openLibraryFromDrawer(): void {
    if (!app.isStudio) {
      app.openScreen('editing_studio');
      studio.libraryDrawerOpen = true;
    } else {
      studio.libraryDrawerOpen = !studio.libraryDrawerOpen;
    }
  }

  function toggleGovernanceFromDrawer(): void {
    if (!app.isBrowser && app.workPanelVisible && app.workPanelActiveTab === 'governance') {
      app.closeWorkPanel();
    } else {
      app.openWorkPanelTab('governance');
    }
  }

  // Restaure la position de scroll propre à chaque tiroir (modèle VS Code)
  $effect(() => {
    const drawer: ActivityDrawerId = app.activityDrawer;
    if (!scrollEl) return;
    const saved = app.drawerScrollPositions[drawer] ?? 0;
    queueMicrotask(() => {
      if (scrollEl) scrollEl.scrollTop = saved;
    });
  });

  // Focus auto sur la recherche si déclenchée depuis la loupe
  $effect(() => {
    if (app.activityDrawer === 'projects' && app.sidebarSearchOpen && searchInputEl) {
      searchInputEl.focus();
      searchInputEl.select();
    }
  });

  function onDrawerScroll(): void {
    if (!scrollEl) return;
    app.drawerScrollPositions[app.activityDrawer] = scrollEl.scrollTop;
  }

  const AGENT_SCREENS = [
    { id: 'home', label: 'Accueil agents', icon: 'home' },
    { id: 'planner_canvas', label: 'Toile Planificateur', icon: 'node' },
    { id: 'governance', label: 'Gouvernance & Décisions', icon: 'bell' },
    { id: 'skills_hub', label: 'Hub Skills', icon: 'book' },
    { id: 'agent_scripts', label: 'Scripts agents', icon: 'scripts' },
    { id: 'production', label: 'Veille & Radar', icon: 'production' },
  ] as const;

  const ENGINE_SCREENS = [
    { id: 'browser', label: 'Navigateur intégré', icon: 'browser' },
    { id: 'motion', label: 'Bibliothèque Motion', icon: 'layers' },
  ] as const;

  const QUICK_SPACES = [
    { id: 'editing_studio', label: 'Studio de montage', icon: 'play' },
    { id: 'projects', label: 'Projets & Médias', icon: 'folder' },
    { id: 'settings', label: 'Paramètres', icon: 'settings' },
  ] as const;
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<aside
  class="sidebar"
  class:wide={!app.isStudio}
  class:collapsed={!app.sidebarOpen && !app.sidebarHoverOpen}
  class:hover-overlay={!app.sidebarOpen && app.sidebarHoverOpen}
  onmouseenter={() => app.onSidebarOverlayEnter()}
  onmouseleave={() => app.onSidebarOverlayLeave()}
>
  <div class="sb-header">
    <button
      type="button"
      class="sb-brand-btn"
      title="Section active : {sectionTitle}"
      onclick={(event) => app.openPopover('section-selector', event.currentTarget)}
    >
      <span>Track Content</span>
      <Icon name="chevronDown" size={12} />
    </button>
    <div class="sb-header-actions">
      <button
        type="button"
        class="sb-square-btn"
        class:active={app.popover?.kind === 'create-menu'}
        title="Nouveau projet ou montage"
        onclick={(event) => app.openPopover('create-menu', event.currentTarget)}
      >
        <Icon name="plus" size={13} />
      </button>
      <button
        type="button"
        class="sb-square-btn"
        class:active={app.activityDrawer === 'projects' && app.sidebarSearchOpen}
        title="Rechercher un projet"
        onclick={() => app.toggleSearch()}
      >
        <Icon name="search" size={13} />
      </button>
    </div>
  </div>

  {#if app.activityBarPosition === 'top'}
    <ActivityBar placement="top" />
  {/if}

  <div class="sb-drawer-body" bind:this={scrollEl} onscroll={onDrawerScroll}>
    {#if app.activityDrawer === 'studio'}
      <button
        type="button"
        class="sb-project-pill"
        title="Projet actif · Cliquer pour changer dans Projets"
        onclick={() => app.selectActivityDrawer('projects', false)}
      >
        <span
          class="sb-proj-dot"
          class:dot-accent={Boolean(app.activeProject.draftId)}
          class:dot-muted={!app.activeProject.draftId}
        ></span>
        <span class="sb-proj-folder">{app.activeProject.folderId || '—'}</span>
        <span class="sb-proj-title">{app.activeProject.title || 'Aucun projet actif'}</span>
        {#if app.activeProject.projectId && workspaceLeases.agentLeasesForProject(app.activeProject.projectId).length > 0}
          <span
            class="sb-agent-lease-pill"
            title={leaseBadgeTitle(workspaceLeases.agentLeasesForProject(app.activeProject.projectId))}
          >
            ⚡ {workspaceLeases.agentLeasesForProject(app.activeProject.projectId).length}
          </span>
        {/if}
        <Icon name="chevronRight" size={11} />
      </button>

      <SidebarActivePlanTracker />

      <div class="sb-section-head">
        <span class="sb-section-title">Vues du Studio</span>
        <button
          type="button"
          class="icon-btn sb-views-toggle"
          disabled={!app.activeProject.projectId}
          title={app.activeProject.projectId ? 'Afficher ou masquer les vues du Studio' : 'Aucun projet actif'}
          onclick={(event) => app.openPopover('studio-views', event.currentTarget, null, false, 'start')}
        >
          <Icon name="views" size={12} />
        </button>
      </div>

      <div class="sb-views-list">
        {#each STUDIO_VIEW_PHASES as phase (phase.id)}
          {@const phaseViews = app.visibleStudioViews.filter((v) => phase.viewIds.includes(v.id))}
          {#if phaseViews.length > 0}
            <div class="sb-phase-label">{phase.label}</div>
            {#each phaseViews as view (view.id)}
              <button
                type="button"
                class="sb-row"
                class:active={app.isStudio && app.studioView === view.id}
                title={view.detail}
                onclick={() => app.openStudioView(view.id)}
              >
                <span class="sb-row-icon"><Icon name={view.icon} size={14} /></span>
                <span class="sb-row-label">{view.label}</span>
              </button>
            {/each}
          {/if}
        {/each}
      </div>

      <div class="sb-spacer"></div>

      <div class="sb-drawer-footer">
        <button
          type="button"
          class="sb-row"
          class:active={!app.isBrowser && app.workPanelVisible && app.workPanelActiveTab === 'governance'}
          title={!app.isBrowser && app.workPanelVisible && app.workPanelActiveTab === 'governance'
            ? 'Fermer le panneau Gouvernance'
            : govHasPending
              ? `Gouvernance · ${autopilot.pendingCount} décision(s) en attente`
              : autopilotRunning
                ? 'Gouvernance · Autopilote actif'
                : 'Ouvrir le panneau Gouvernance'}
          onclick={toggleGovernanceFromDrawer}
        >
          <span class="sb-row-icon"><Icon name="bell" size={14} /></span>
          <span class="sb-row-label sb-gov-label">
            <span
              class="sb-gov-mark"
              class:running={autopilotRunning && !govHasPending}
              class:pending={govHasPending}
              aria-hidden="true"
            >◆</span>
            <span>Gouvernance</span>
          </span>
          {#if govHasPending}
            <span class="sb-badge-inline warn">{autopilot.pendingCount}</span>
          {/if}
        </button>
        <button
          type="button"
          class="sb-row"
          class:active={app.isStudio && studio.libraryDrawerOpen}
          title={studio.libraryDrawerOpen ? 'Fermer la bibliothèque du projet' : 'Ouvrir la bibliothèque du projet'}
          onclick={openLibraryFromDrawer}
        >
          <span class="sb-row-icon"><Icon name="bookmark" size={14} /></span>
          <span class="sb-row-label">Bibliothèque</span>
        </button>
      </div>

    {:else if app.activityDrawer === 'projects'}
      <div class="sb-search-wrap">
        <span class="muted"><Icon name="search" size={13} /></span>
        <input
          bind:this={searchInputEl}
          type="text"
          bind:value={app.sidebarSearchQuery}
          placeholder="Filtrer par numéro ou titre…"
          onkeydown={(e) => {
            if (e.key === 'Enter' && filteredActive.length > 0) {
              void app.activateProject(filteredActive[0].project_id);
              app.sidebarSearchQuery = '';
            }
          }}
        />
        {#if app.sidebarSearchQuery}
          <button
            type="button"
            class="sb-search-clear"
            title="Effacer la recherche"
            onclick={() => (app.sidebarSearchQuery = '')}
          >
            <Icon name="close" size={11} />
          </button>
        {/if}
      </div>

      {#if workspaceHub.activeChannel}
        <div class="sb-channel-filter" role="group" aria-label="Filtrer les projets par niche">
          <button
            type="button"
            class:active={!workspaceHub.filterSidebarByChannel}
            onclick={() => (workspaceHub.filterSidebarByChannel = false)}
          >Toutes les niches</button>
          <button
            type="button"
            class:active={workspaceHub.filterSidebarByChannel}
            title={workspaceHub.activeChannel.name}
            onclick={() => (workspaceHub.filterSidebarByChannel = true)}
          >{workspaceHub.activeChannel.name}</button>
        </div>
      {/if}

      <button
        type="button"
        class="sb-primary-btn"
        onclick={(event) => app.openPopover('create-menu', event.currentTarget)}
      >
        <Icon name="plus" size={14} />
        <span>Nouveau projet / montage</span>
      </button>

      <div class="sb-section-head" style="margin-top:8px;">
        <span class="sb-section-title">Projets actifs</span>
        <span class="sb-section-count">{countLabel}</span>
      </div>

      <div class="sb-projects-list">
        {#if filteredActive.length === 0}
          <div class="muted sb-empty-note">Aucun projet trouvé</div>
        {:else}
          {#each filteredActive as project (project.project_id)}
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <div
              class="sb-project-row"
              class:active={project.project_id === app.activeProject.projectId}
              oncontextmenu={(event) => openProjectContext(event, project)}
            >
              <button
                type="button"
                class="sb-proj-main"
                title="{project.title}&#10;{project.project_id}"
                onclick={() => void app.activateProject(project.project_id)}
              >
                <span
                  class="sb-proj-dot"
                  class:dot-muted={linkDot(project) === 'dot-muted'}
                  class:dot-accent={linkDot(project) === 'dot-accent'}
                  class:dot-warning={linkDot(project) === 'dot-warning'}
                ></span>
                <span class="sb-proj-folder">{project.folder_id}</span>
                <span class="sb-proj-title">{project.title}</span>
                {#if workspaceLeases.agentLeasesForProject(project.project_id).length > 0}
                  <span
                    class="sb-agent-lease-pill"
                    title={leaseBadgeTitle(workspaceLeases.agentLeasesForProject(project.project_id))}
                  >
                    ⚡ {workspaceLeases.agentLeasesForProject(project.project_id).length}
                  </span>
                {/if}
              </button>
              <button
                type="button"
                class="sb-kebab"
                title="Actions du projet"
                onclick={(event) =>
                  app.openPopover('proj-kebab', event.currentTarget, {
                    id: project.project_id,
                    project,
                  })}
              >
                <Icon name="kebab" size={13} />
              </button>
            </div>
          {/each}
        {/if}

        {#if filteredArchived.length > 0}
          <button
            type="button"
            class="sb-projects-head archived-head"
            onclick={() => (app.archivedExpanded = !app.archivedExpanded)}
          >
            <Icon name={app.archivedExpanded ? 'chevronDown' : 'chevronRight'} size={11} />
            <span class="sec archived-label">Projets archivés</span>
            <span class="count">{filteredArchived.length}</span>
          </button>
          {#if app.archivedExpanded}
            {#each filteredArchived as project (project.project_id)}
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <div
                class="sb-project-row archived"
                oncontextmenu={(event) => openProjectContext(event, project)}
              >
                <div
                  class="sb-proj-main archived-passive"
                  title="{project.title} · Projet archivé (lecture seule)"
                >
                  <span class="sb-proj-dot dot-muted"></span>
                  <span class="sb-proj-folder">{project.folder_id}</span>
                  <span class="sb-proj-title">{project.title}</span>
                </div>
                <button
                  type="button"
                  class="sb-kebab"
                  title="Actions du projet archivé"
                  onclick={(event) =>
                    app.openPopover('proj-kebab', event.currentTarget, {
                      id: project.project_id,
                      project,
                    })}
                >
                  <Icon name="kebab" size={13} />
                </button>
              </div>
            {/each}
          {/if}
        {/if}
      </div>

      <div class="sb-spacer"></div>

      <div class="sb-drawer-footer">
        <button
          type="button"
          class="sb-row"
          class:active={app.screen === 'projects'}
          onclick={() => app.openScreen('projects')}
        >
          <span class="sb-row-icon"><Icon name="folder" size={14} /></span>
          <span class="sb-row-label">Projets & Médias</span>
        </button>
      </div>

    {:else if app.activityDrawer === 'agents'}
      <div class="sb-section-head">
        <span class="sb-section-title">Ateliers agents</span>
      </div>
      <div class="sb-views-list">
        {#each AGENT_SCREENS as entry (entry.id)}
          <button
            type="button"
            class="sb-row"
            class:active={app.screen === entry.id}
            onclick={() => app.openScreen(entry.id)}
          >
            <span class="sb-row-icon"><Icon name={entry.icon} size={14} /></span>
            <span class="sb-row-label" class:sb-gov-label={entry.id === 'governance'}>
              {#if entry.id === 'governance'}
                <span
                  class="sb-gov-mark"
                  class:running={autopilotRunning && !govHasPending}
                  class:pending={govHasPending}
                  aria-hidden="true"
                >◆</span>
              {/if}
              <span>{entry.label}</span>
            </span>
            {#if entry.id === 'governance' && govHasPending}
              <span class="sb-badge-inline warn">{autopilot.pendingCount}</span>
            {/if}
          </button>
        {/each}
      </div>

      <SidebarActivePlanTracker />

    {:else if app.activityDrawer === 'workspaces'}
      <div class="sb-section-head">
        <span class="sb-section-title">Moteurs embarqués</span>
      </div>
      <div class="sb-views-list">
        {#each ENGINE_SCREENS as entry (entry.id)}
          <button
            type="button"
            class="sb-row"
            class:active={app.screen === entry.id}
            onclick={() => app.openScreen(entry.id)}
          >
            <span class="sb-row-icon"><Icon name={entry.icon} size={14} /></span>
            <span class="sb-row-label">{entry.label}</span>
          </button>
        {/each}
      </div>

      <div class="sb-sep"></div>

      <div class="sb-section-head">
        <span class="sb-section-title">Accès rapide</span>
      </div>
      <div class="sb-views-list">
        {#each QUICK_SPACES as entry (entry.id)}
          <button
            type="button"
            class="sb-row"
            class:active={app.screen === entry.id}
            onclick={() => app.openScreen(entry.id)}
          >
            <span class="sb-row-icon"><Icon name={entry.icon} size={14} /></span>
            <span class="sb-row-label">{entry.label}</span>
          </button>
        {/each}
      </div>

    {:else if app.activityDrawer === 'activity'}
      <div class="sb-section-head">
        <span class="sb-section-title">{activeDrawerInfo.label}</span>
      </div>

      <div class="sb-activity-card">
        <div class="sb-activity-eyebrow">Messages du Studio</div>
        {#if app.renderStatus.running}
          <div class="sb-activity-title">Rendu en cours · {renderPct}%</div>
          <div class="sb-progress-bar">
            <div class="sb-progress-fill" style="width:{renderPct}%"></div>
          </div>
          <div class="muted sb-activity-sub">{app.renderStatus.message || 'Export actif…'}</div>
          <div class="sb-activity-actions">
            <button type="button" class="btn xs danger" onclick={() => void studio.cancelExport()}>
              Annuler
            </button>
          </div>
        {:else if app.renderStatus.error}
          <div class="sb-activity-title tone-err">Échec du rendu</div>
          <div class="muted sb-activity-sub">{app.renderStatus.error}</div>
        {:else if app.renderStatus.completedFileName}
          <div class="sb-activity-title tone-ok">Dernier rendu terminé</div>
          <div class="mono sb-activity-sub">{app.renderStatus.completedFileName}</div>
        {:else}
          <div class="muted sb-activity-sub">Aucun rendu en cours.</div>
        {/if}
      </div>

      <div class="sb-activity-card">
        <div class="sb-activity-head-row">
          <span class="sb-activity-eyebrow">Google Drive</span>
          <span
            class="status-dot"
            class:dot-error={app.driveStatusTone === 'error'}
            class:dot-warning={app.driveStatusTone === 'warning' || app.driveStatusTone === 'syncing'}
            class:dot-success={app.driveStatusTone === 'ready'}
            class:dot-muted={app.driveStatusTone === 'idle'}
          ></span>
        </div>
        <div class="sb-activity-title">{app.driveLabel}</div>
        <div class="muted sb-activity-sub">
          {app.data?.drive.detection.summary || 'État Drive indisponible'}
        </div>
        <div class="sb-activity-actions">
          <button
            type="button"
            class="btn xs"
            disabled={app.syncingDrive}
            onclick={() => void app.driveSync()}
          >
            <Icon name="refresh" size={11} />
            <span>Sync</span>
          </button>
          <button type="button" class="btn xs" onclick={() => app.driveOpen()}>
            Ouvrir
          </button>
          <button type="button" class="btn xs" onclick={() => app.openScreen('settings')}>
            Réglages
          </button>
        </div>
      </div>

      <div class="sb-activity-card">
        <div class="sb-activity-eyebrow">Contexte actif</div>
        <div class="sb-activity-title">{app.currentScreenMeta.label}</div>
        <div class="muted sb-activity-sub">
          {app.activeProject.title || 'Aucun projet actif'}
        </div>
        <div class="mono muted sb-activity-sub">
          {app.activeProject.folderId ? `Dossier ${app.activeProject.folderId}` : '—'}
        </div>
        <div style="margin-top:5px;">
          {#if app.activeProject.draftId}
            <span class="badge accent">CapCut lié</span>
          {:else}
            <span class="badge">Sans liaison CapCut</span>
          {/if}
        </div>
        {#if app.activeProject.projectId || app.activeProject.draftId}
          <div class="sb-activity-actions">
            {#if app.activeProject.projectId}
              <button
                type="button"
                class="btn xs"
                onclick={() => app.copyText(app.activeProject.projectId, 'projectId copié.')}
              >
                <Icon name="copy" size={11} />
                <span>projectId</span>
              </button>
            {/if}
            {#if app.activeProject.draftId}
              <button
                type="button"
                class="btn xs"
                onclick={() => app.copyText(app.activeProject.draftId, 'draftId CapCut copié.')}
              >
                <Icon name="copy" size={11} />
                <span>draftId</span>
              </button>
            {/if}
          </div>
        {/if}
        {#if app.unresolvedIssueCount > 0}
          <button
            type="button"
            class="btn xs"
            style="width:100%; margin-top:6px;"
            onclick={() => app.openWorkPanelTab('home')}
          >
            Voir {app.unresolvedIssueCount} point(s) Copilote
          </button>
        {/if}
      </div>
    {/if}
  </div>

  {#if app.activityBarPosition === 'bottom'}
    <ActivityBar placement="bottom" />
  {/if}
</aside>

<style>
  .sb-phase-label {
    font-size: 9.5px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-muted);
    padding: 6px 8px 2px;
  }
  .sb-gov-label {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .sb-gov-mark {
    font-size: 9px;
    line-height: 1;
    color: var(--text-muted);
    flex-shrink: 0;
    transition: color 120ms ease;
  }
  .sb-row.active .sb-gov-mark,
  .sb-gov-mark.running {
    color: var(--accent);
  }
  .sb-gov-mark.pending {
    color: var(--warning);
  }
  .archived-head { margin-top: 8px; }
  .archived-label { font-size: 11.5px; font-weight: 600; }
  .archived-passive { cursor: default; opacity: 0.72; }
  .sb-views-toggle { width: 22px; height: 20px; }
  .sb-empty-note { font-size: 11.5px; padding: 6px; }
  .sb-spacer { flex: 1; min-height: 6px; }
  .sb-section-count { font-size: 10px; color: var(--text-muted); }
  .sb-search-clear {
    width: 18px;
    height: 18px;
    border: none;
    border-radius: 4px;
    background: transparent;
    color: var(--text-muted);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    padding: 0;
  }
  .sb-search-clear:hover {
    background: var(--bg-surface-hover);
    color: var(--text-primary);
  }
  .sb-channel-filter {
    display: flex;
    gap: 4px;
    margin: 5px 0 1px;
    padding: 2px;
    border: 1px solid var(--border);
    border-radius: 7px;
    background: var(--bg-surface);
  }
  .sb-channel-filter button {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    padding: 4px 6px;
    border: 0;
    border-radius: 5px;
    background: transparent;
    color: var(--text-muted);
    font: inherit;
    font-size: 10px;
    text-overflow: ellipsis;
    white-space: nowrap;
    cursor: pointer;
  }
  .sb-channel-filter button.active {
    background: var(--bg-surface-hover);
    color: var(--text-primary);
  }
  .sb-agent-lease-pill {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    padding: 1px 6px;
    font-size: 10px;
    font-weight: 600;
    background: var(--accent-soft);
    color: var(--accent);
    border: 1px solid var(--accent-stroke);
    border-radius: var(--radius-capsule);
    flex-shrink: 0;
  }
</style>
