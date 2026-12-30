<script lang="ts">
  import { untrack } from 'svelte';
  import Icon from './Icon.svelte';
  import AsyncView from './AsyncView.svelte';
  import TitlebarFactoryPill from './TitlebarFactoryPill.svelte';
  import { bridge } from '../lib/ipc';
  import { app } from '../lib/state.svelte';
  import { studio } from '../lib/studio.svelte';
  import { autopilot } from '../lib/autopilot.svelte';
  import { workspaceHub } from '../lib/workspaceHub.svelte';
  import { workspaceLeases } from '../lib/workspaceLeases.svelte';
  import { voiceStudio } from '../lib/voiceStudio.svelte';
  import { STUDIO_PILLARS, workspaceLayout } from '../lib/workspaceLayout.svelte';
  import { isFixedRightDock, workPanelDockTooltip } from '../lib/catalog';
  import { tooltip } from '../lib/tooltip';

  const loadNavigatorActions = () => import('./browser/NavigatorActions.svelte');

  const activeTasksCount = $derived.by(() => {
    const agentLeases = workspaceLeases.leases.filter(
      (l) =>
        l.ownerKind !== 'human_ui' &&
        !(app.renderStatus.running && l.scopeKind === 'render') &&
        !(voiceStudio.activeSessionIds.length > 0 && l.scopeKind === 'audio_voice_queue'),
    ).length;
    return agentLeases + voiceStudio.activeSessionIds.length + (app.renderStatus.running ? 1 : 0);
  });

  const projectTitle = $derived(app.activeProject.title || 'Aucun projet actif');
  const activeProjectId = $derived(app.activeProject.projectId);
  const projectChannel = $derived(
    activeProjectId ? workspaceHub.channelForProject(activeProjectId) : null,
  );
  const channelMismatch = $derived(
    Boolean(
      activeProjectId &&
        workspaceHub.activeChannel &&
        !workspaceHub.projectBelongsToActiveChannel(activeProjectId),
    ),
  );
  const rightActive = $derived(!app.isBrowser && app.workPanelVisible && app.effectiveDock === 'right');
  const bottomActive = $derived(!app.isBrowser && app.workPanelVisible && app.effectiveDock === 'bottom');
  const bottomDisabled = $derived(isFixedRightDock(app.screen));

  const rightTooltip = $derived(
    workPanelDockTooltip(app.screen, 'right', app.workPanelDock, app.workPanelVisible),
  );
  const bottomTooltip = $derived(
    workPanelDockTooltip(app.screen, 'bottom', app.workPanelDock, app.workPanelVisible),
  );

  $effect(() => {
    const view = app.studioView;
    untrack(() => workspaceLayout.recordStudioView(view));
  });

  $effect(() => {
    const projectId = app.activeProject.projectId;
    const channelId = workspaceHub.activeChannel?.channelId;
    if (channelId) {
      untrack(() => void autopilot.loadForProject(projectId || undefined, { quiet: true }).catch(() => undefined));
    }
  });

  $effect(() => {
    const syncMaximized = () => {
      const availW = window.screen?.availWidth ?? 0;
      const availH = window.screen?.availHeight ?? 0;
      if (availW <= 0 || availH <= 0) return;
      app.windowMaximized =
        window.innerWidth >= availW - 4 && window.innerHeight >= availH - 4;
    };
    syncMaximized();
    window.addEventListener('resize', syncMaximized);
    return () => {
      window.removeEventListener('resize', syncMaximized);
    };
  });

  const copiloteIssues = $derived(app.unresolvedIssueCount + autopilot.pendingCount);
  const copiloteBadgeText = $derived(copiloteIssues > 9 ? '9+' : String(copiloteIssues));
  const copiloteTooltip = $derived(
    copiloteIssues > 0
      ? {
          label: `Copilote · ${copiloteIssues} point${copiloteIssues > 1 ? 's' : ''} d’attention`,
          detail:
            autopilot.pendingCount > 0
              ? `${autopilot.pendingCount} décision${autopilot.pendingCount > 1 ? 's' : ''} en attente · ouvrir le Copilote`
              : 'Ouvrir les tâches et exécutions sur ce projet',
        }
      : {
          label: 'Copilote',
          detail: 'Tâches, gouvernance et exécutions sur ce projet',
        },
  );

  const montageStatusMeta = $derived.by(() => {
    switch (studio.saveStatus) {
      case 'error':
        return {
          icon: 'alertTriangle',
          tone: 'tone-err',
          dot: 'dot-error',
          spin: false,
          clickable: true,
          tip: {
            label: 'Montage en erreur',
            detail: studio.error || 'Erreur de sauvegarde — cliquer pour réessayer',
          },
        };
      case 'loading':
        return {
          icon: 'loader',
          tone: 'tone-warn is-passive',
          dot: '',
          spin: true,
          clickable: false,
          tip: { label: 'Chargement…', detail: 'Chargement du montage en cours' },
        };
      case 'saving':
        return {
          icon: 'loader',
          tone: 'tone-warn is-passive',
          dot: '',
          spin: true,
          clickable: false,
          tip: { label: 'Enregistrement…', detail: 'Sauvegarde du montage en cours' },
        };
      case 'dirty':
        return {
          icon: 'saveDisk',
          tone: 'tone-warn',
          dot: 'dot-warning',
          spin: false,
          clickable: true,
          tip: { label: 'À enregistrer', detail: 'Modifications non enregistrées — cliquer pour sauvegarder' },
        };
      case 'saved':
        return {
          icon: 'saveCheck',
          tone: 'tone-saved is-passive',
          dot: '',
          spin: false,
          clickable: false,
          tip: {
            label: 'Montage enregistré',
            detail: `Révision ${studio.activeComp?.revision ?? 0} synchronisée`,
          },
        };
      default:
        return {
          icon: 'circleDashed',
          tone: 'is-passive',
          dot: '',
          spin: false,
          clickable: false,
          tip: { label: 'Aucun montage', detail: 'Aucun montage actif dans ce projet' },
        };
    }
  });

  const renderPct = $derived(
    Math.round(Math.min(1, Math.max(0, app.renderStatus.progress)) * 100),
  );

  const driveTone = $derived(app.driveStatusTone);
  const driveTooltip = $derived(
    app.popover?.kind === 'drive'
      ? null
      : {
          label: app.driveLabel,
          detail: app.data?.drive.detection.summary || 'Ouvrir les paramètres et la synchro Google Drive',
        },
  );

  const contextTooltip = $derived(
    app.popover?.kind === 'context'
      ? null
      : app.renderBadgeKind === 'error'
        ? { label: 'Contexte actif', detail: 'Erreur de rendu récente — cliquer pour inspecter' }
        : app.renderBadgeKind === 'active'
          ? { label: 'Contexte actif', detail: `Rendu en cours (${renderPct}%) — cliquer pour suivre` }
          : { label: 'Contexte actif', detail: 'Projet, liaison CapCut et messages du Studio' },
  );

  const INTERACTIVE_SELECTOR =
    'button:not(:disabled):not([data-drag-passthrough="true"]), a, input, select, textarea, [role="button"]:not([data-drag-passthrough="true"])';
  const DRAG_THRESHOLD_PX = 4;

  let dragCandidate: {
    pointerId: number;
    startX: number;
    startY: number;
    triggered: boolean;
  } | null = null;

  function startDrag(): void {
    void bridge.call('window.command', { action: 'start_drag' }).catch(() => undefined);
  }
  function toggleMaximize(): void {
    app.windowMaximized = !app.windowMaximized;
    void bridge.call('window.command', { action: 'toggle_maximize' }).catch(() => undefined);
  }
  function windowAction(action: 'minimize' | 'toggle_maximize' | 'close'): void {
    void bridge.call('window.command', { action }).catch(() => undefined);
  }

  function clearDragCandidate(): void {
    dragCandidate = null;
    window.removeEventListener('pointermove', onWindowPointerMove);
    window.removeEventListener('pointerup', clearDragCandidate);
    window.removeEventListener('pointercancel', clearDragCandidate);
    window.removeEventListener('blur', clearDragCandidate);
  }

  function onWindowPointerMove(event: PointerEvent): void {
    if (!dragCandidate || dragCandidate.triggered || event.pointerId !== dragCandidate.pointerId) {
      return;
    }
    if ((event.buttons & 1) === 0) {
      clearDragCandidate();
      return;
    }
    const dx = event.clientX - dragCandidate.startX;
    const dy = event.clientY - dragCandidate.startY;
    if (Math.hypot(dx, dy) >= DRAG_THRESHOLD_PX) {
      dragCandidate.triggered = true;
      clearDragCandidate();
      startDrag();
    }
  }

  function onTitlebarPointerDown(event: PointerEvent): void {
    if (event.button !== 0) return;
    const target = event.target as HTMLElement | null;
    if (target?.closest(INTERACTIVE_SELECTOR)) return;
    event.preventDefault();
    clearDragCandidate();
    dragCandidate = {
      pointerId: event.pointerId,
      startX: event.clientX,
      startY: event.clientY,
      triggered: false,
    };
    window.addEventListener('pointermove', onWindowPointerMove);
    window.addEventListener('pointerup', clearDragCandidate);
    window.addEventListener('pointercancel', clearDragCandidate);
    window.addEventListener('blur', clearDragCandidate);
  }

  function onTitlebarDblClick(event: MouseEvent): void {
    const target = event.target as HTMLElement | null;
    if (target?.closest(INTERACTIVE_SELECTOR)) return;
    clearDragCandidate();
    toggleMaximize();
  }

  $effect(() => () => clearDragCandidate());
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<header
  class="titlebar"
  class:is-browser={app.isBrowser}
  onpointerdown={onTitlebarPointerDown}
  ondblclick={onTitlebarDblClick}
>
  <div class="tb-left">
    <button
      type="button"
      class="icon-btn lg"
      class:active={app.sidebarOpen || app.sidebarHoverOpen}
      aria-label={app.sidebarOpen ? 'Masquer la barre latérale' : 'Afficher la barre latérale'}
      title={app.isBrowser
        ? app.sidebarOpen
          ? 'Masquer la barre latérale'
          : 'Afficher la barre latérale'
        : undefined}
      use:tooltip={app.isBrowser
        ? null
        : {
            label: app.sidebarOpen ? 'Masquer la barre latérale' : 'Afficher la barre latérale',
            shortcut: 'Ctrl+Maj+B',
            detail: app.sidebarOpen ? 'Libère de la largeur pour le lecteur' : 'Survoler pour un aperçu rapide',
          }}
      onclick={() => app.toggleSidebar()}
      onmouseenter={() => {
        if (!app.isBrowser) app.onSidebarToggleEnter();
      }}
      onmouseleave={() => {
        if (!app.isBrowser) app.onSidebarToggleLeave();
      }}
    >
      <Icon name="sidebar" size={15} />
    </button>
    <button
      type="button"
      class="tb-menu-btn"
      class:open={app.popover?.kind === 'app-menu'}
      title={app.isBrowser ? 'Menu principal' : undefined}
      use:tooltip={app.isBrowser || app.popover?.kind === 'app-menu'
        ? null
        : { label: 'Menu principal', detail: 'Fichier, Modifier, Affichage et Aide' }}
      onclick={(event) => app.openPopover('app-menu', event.currentTarget)}
    >
      <span>Menu</span>
      <span class="tb-menu-caret"><Icon name="chevronDown" size={10} /></span>
    </button>
    <button
      type="button"
      class="icon-btn"
      class:active={app.commandPaletteOpen}
      aria-label="Palette de commandes"
      title={app.isBrowser ? 'Palette de commandes (Ctrl+K)' : undefined}
      use:tooltip={app.isBrowser
        ? null
        : { label: 'Palette de commandes', shortcut: 'Ctrl+K', detail: 'Rechercher un écran, une vue Studio, un projet ou une action' }}
      onclick={() => app.toggleCommandPalette()}
    >
      <Icon name="search" size={14} />
    </button>

    <div class="tb-breadcrumb-group">
      {#if workspaceHub.activeAccount && workspaceHub.activeChannel}
        {@const parentBrand = workspaceHub.primaryParentFor(workspaceHub.activeChannel)}
        {@const capsuleLabel = parentBrand ? `${parentBrand.channelName} · ${workspaceHub.activeChannel.name}` : workspaceHub.activeChannel.name}
        <button
          type="button"
          class="workspace-capsule"
          class:active={app.popover?.kind === 'workspace-switcher'}
          aria-label={`Compte ${workspaceHub.activeAccount.displayName}, chaîne ${capsuleLabel}`}
          title={app.isBrowser
            ? `${capsuleLabel} (${workspaceHub.activeAccount.displayName})`
            : undefined}
          use:tooltip={app.isBrowser
            ? null
            : { label: capsuleLabel, detail: 'Changer de chaîne ou de niche exploitée' }}
          onclick={(event) => app.openPopover('workspace-switcher', event.currentTarget)}
        >
          <span class="workspace-dot" style={`--workspace-accent:${workspaceHub.activeChannel.accentColor}`}></span>
          <span class="workspace-channel-name">{capsuleLabel}</span>
          <span class="workspace-account-name">{workspaceHub.activeAccount.displayName}</span>
          {#if workspaceHub.locked}<Icon name="lock" size={11} />{/if}
        </button>
      {/if}
      <button
        type="button"
        class="project-capsule"
        class:mismatch={channelMismatch}
        title={app.isBrowser ? projectTitle : undefined}
        use:tooltip={app.isBrowser
          ? null
          : {
              label: projectTitle,
              detail: channelMismatch
                ? `Discordance niche : projet rattaché à ${projectChannel?.name ?? 'une autre chaîne'}`
                : 'Changer de projet ou ouvrir le tiroir Projets',
            }}
        onclick={() => app.openProjectsSidebar()}
      >
        <span class="cap-icon"><Icon name="folder" size={13} /></span>
        <span class="cap-title">{projectTitle}</span>
        {#if channelMismatch}
          <span class="cap-mismatch" aria-label="Discordance niche et projet">!</span>
        {/if}
        <span class="cap-caret"><Icon name="chevronDown" size={10.5} /></span>
      </button>
    </div>
  </div>

  <div class="tb-center">
    <div class="tb-drag"></div>
    {#if app.isStudio}
      <nav class="tb-mode-switcher" aria-label="Espaces du Studio">
        {#each STUDIO_PILLARS as pillar (pillar.id)}
          {@const isActive = workspaceLayout.activeStudioPillar === pillar.id}
          <button
            type="button"
            class="tb-mode-btn"
            class:active={isActive}
            aria-current={isActive ? 'page' : undefined}
            use:tooltip={{ label: pillar.label, detail: pillar.tooltip }}
            onclick={() => workspaceLayout.activatePillar(pillar.id)}
          >
            <Icon name={pillar.icon} size={12.5} />
            <span>{pillar.label}</span>
          </button>
        {/each}
      </nav>
    {:else}
      <button
        type="button"
        class="tb-back-studio-btn"
        title={app.isBrowser ? 'Revenir au Studio de montage' : undefined}
        use:tooltip={app.isBrowser
          ? null
          : { label: 'Revenir au Studio de montage', detail: 'Ouvrir immédiatement votre montage actif' }}
        onclick={() => app.openScreen('editing_studio')}
      >
        <Icon name="chevronLeft" size={12} />
        <span>Studio</span>
      </button>
    {/if}
    <div class="tb-drag"></div>
  </div>

  <div class="tb-right">
    {#if app.isBrowser}
      <div class="tb-browser-group" role="group" aria-label="Actions du navigateur">
        <AsyncView loader={loadNavigatorActions} props={{ variant: 'titlebar' }} compact />
        <div class="tb-vdiv subtle"></div>
      </div>
    {/if}

    <TitlebarFactoryPill />

    <button
      type="button"
      class="icon-btn"
      class:active={workspaceLeases.jobsTrayOpen}
      aria-label="Centre de tâches et agents"
      title={app.isBrowser
        ? activeTasksCount > 0
          ? `Centre de tâches · ${activeTasksCount} actif(s)`
          : 'Centre de tâches & Agents'
        : undefined}
      use:tooltip={app.isBrowser
        ? null
        : {
            label:
              activeTasksCount > 0
                ? `Centre de tâches · ${activeTasksCount} actif${activeTasksCount > 1 ? 's' : ''}`
                : 'Centre de tâches & Agents',
          }}
      onclick={() => workspaceLeases.toggleJobsTray()}
    >
      <Icon name="layers" size={14} />
      {#if activeTasksCount > 0}
        <span class="icon-badge-count">{activeTasksCount > 9 ? '9+' : activeTasksCount}</span>
      {/if}
    </button>

    {#if app.isStudio}
      <div class="tb-studio-group" role="group" aria-label="Actions du Studio">
        {#if autopilot.pendingCount > 0}
          <button
            type="button"
            class="tb-governance-pill"
            use:tooltip={{
              label: 'Gouvernance & Décisions',
              detail: `${autopilot.pendingCount} décision(s) en attente · ouvrir le tiroir`,
            }}
            onclick={() => app.openWorkPanelTab('governance')}
          >
            ◆ {autopilot.pendingCount > 9 ? '9+' : autopilot.pendingCount}
          </button>
        {/if}
        <button
          type="button"
          class="icon-btn tb-copilot-btn"
          class:active={app.workPanelVisible && (app.workPanelActiveTab === 'home' || app.workPanelActiveTab === 'governance')}
          class:tone-warn={copiloteIssues > 0}
          use:tooltip={copiloteTooltip}
          onclick={() => app.openWorkPanelTab('home')}
        >
          <Icon name="sparkles" size={13.5} />
          <span class="tb-copilot-label">Copilote</span>
          {#if copiloteIssues > 0}
            <span class="icon-badge-count">{copiloteBadgeText}</span>
          {/if}
        </button>

        <button
          type="button"
          class="icon-btn {montageStatusMeta.tone}"
          class:is-saved={studio.saveStatus === 'saved'}
          data-drag-passthrough={montageStatusMeta.clickable ? undefined : 'true'}
          aria-disabled={!montageStatusMeta.clickable}
          use:tooltip={montageStatusMeta.tip}
          onclick={() => {
            if (montageStatusMeta.clickable) void studio.retrySave();
          }}
        >
          <span class:tb-spin={montageStatusMeta.spin} class="tb-icon-inner">
            <Icon name={montageStatusMeta.icon} size={14} />
          </span>
          {#if montageStatusMeta.dot}
            <span class="icon-badge-status {montageStatusMeta.dot}"></span>
          {/if}
        </button>

        <button
          type="button"
          class="icon-btn tb-views-btn"
          class:active={app.popover?.kind === 'studio-views'}
          disabled={!app.activeProject.projectId}
          aria-label="Configurer les vues du Studio"
          use:tooltip={app.popover?.kind === 'studio-views'
            ? null
            : app.activeProject.projectId
              ? { label: 'Vues du Studio', detail: 'Afficher ou masquer les ateliers de la barre latérale' }
              : { label: 'Vues du Studio', detail: 'Aucun projet actif' }}
          onclick={(event) => app.openPopover('studio-views', event.currentTarget)}
        >
          <Icon name="views" size={14} />
        </button>

        {#if app.renderStatus.running}
          <button
            type="button"
            class="tb-export-icon-btn cancel"
            use:tooltip={{
              label: `Annuler le rendu (${renderPct}%)`,
              detail: app.renderStatus.message || 'Export en cours — cliquer pour interrompre',
            }}
            onclick={() => void studio.cancelExport()}
          >
            <Icon name="close" size={13} />
            <span class="tb-export-label tabular">Annuler {renderPct}%</span>
            <span class="tb-export-pulse"></span>
          </button>
        {:else}
          <button
            type="button"
            class="tb-export-icon-btn"
            disabled={!studio.canExport}
            use:tooltip={{
              label: 'Exporter la timeline',
              detail: studio.exportTooltip,
            }}
            onclick={() => void studio.exportActiveComposition()}
          >
            <Icon name="export" size={13} />
            <span class="tb-export-label">Exporter</span>
          </button>
        {/if}

        <div class="tb-vdiv"></div>
      </div>
    {/if}

    <div class="tb-actions-group">
      {#if !app.isBrowser}
        <button
          type="button"
          class="icon-btn"
          class:active={app.popover?.kind === 'drive'}
          class:tone-warn={driveTone === 'warning' || driveTone === 'syncing'}
          class:tone-err={driveTone === 'error'}
          aria-label="Synchronisation Google Drive"
          use:tooltip={driveTooltip}
          onclick={(event) => app.openPopover('drive', event.currentTarget)}
        >
          <Icon name="cloud" size={14.5} />
          <span
            class="icon-badge-status"
            class:dot-error={driveTone === 'error'}
            class:dot-warning={driveTone === 'warning' || driveTone === 'syncing'}
            class:dot-success={driveTone === 'ready'}
            class:dot-muted={driveTone === 'idle'}
            class:pulse={driveTone === 'syncing'}
          ></span>
        </button>
      {/if}

      <button
        type="button"
        class="icon-btn"
        class:active={app.isBrowser}
        aria-label={app.isBrowser ? 'Quitter le navigateur' : 'Ouvrir le navigateur intégré'}
        title={app.isBrowser ? 'Revenir à l’écran précédent (Ctrl+Maj+E)' : undefined}
        use:tooltip={app.isBrowser
          ? null
          : {
              label: 'Navigateur intégré',
              shortcut: 'Ctrl+Maj+E',
              detail: 'Recherche B-Roll et capture média isolée',
            }}
        onclick={() => app.toggleBrowser()}
      >
        <Icon name="browser" size={14} />
      </button>

      {#if !app.isBrowser}
        <button
          type="button"
          class="icon-btn tb-context-btn"
          class:active={app.popover?.kind === 'context'}
          aria-label="Contexte actif"
          use:tooltip={contextTooltip}
          onclick={(event) => {
            app.cancelContextHoverOpen();
            app.cancelContextHoverClose();
            app.openPopover('context', event.currentTarget);
          }}
          onmouseenter={(event) => app.onContextTriggerEnter(event.currentTarget)}
          onmouseleave={() => app.onContextTriggerLeave()}
        >
          <Icon name="context" size={14} />
          {#if app.renderBadgeKind === 'active'}
            <span class="icon-badge-dot"></span>
          {:else if app.renderBadgeKind === 'error'}
            <span class="icon-badge-err">!</span>
          {/if}
        </button>

        <div class="tb-panel-cluster" role="group" aria-label="Panneau de travail">
          <button
            type="button"
            class="icon-btn"
            class:active={app.popover?.kind === 'work-panel-add'}
            aria-label="Outils du panneau"
            use:tooltip={app.popover?.kind === 'work-panel-add'
              ? null
              : { label: 'Outils du panneau', detail: 'Ouvrir Copilote, Gouvernance, Terminal ou Dossier' }}
            onclick={(event) => app.openPopover('work-panel-add', event.currentTarget)}
          >
            <Icon name="plus" size={13.5} />
          </button>

          <button
            type="button"
            class="icon-btn"
            class:active={rightActive}
            aria-label="Afficher ou masquer le panneau droit"
            use:tooltip={{ label: 'Panneau droit', shortcut: 'Ctrl+J', detail: rightTooltip }}
            onclick={() => app.toggleWorkPanelDock('right')}
          >
            <Icon name="rightPanel" size={13.5} />
          </button>

          {#if !bottomDisabled}
            <button
              type="button"
              class="icon-btn"
              class:active={bottomActive}
              aria-label="Afficher ou masquer le panneau inférieur"
              use:tooltip={{ label: 'Panneau inférieur', detail: bottomTooltip }}
              onclick={() => app.toggleWorkPanelDock('bottom')}
            >
              <Icon name="bottomPanel" size={13.5} />
            </button>
          {/if}
        </div>
      {/if}

      <button
        type="button"
        class="icon-btn"
        class:active={app.windowFullscreen}
        aria-label={app.windowFullscreen ? 'Quitter le plein écran' : 'Passer en plein écran'}
        aria-pressed={app.windowFullscreen}
        title={app.isBrowser
          ? app.windowFullscreen
            ? 'Quitter le plein écran (Échap)'
            : 'Passer en plein écran'
          : undefined}
        use:tooltip={app.isBrowser
          ? null
          : {
              label: app.windowFullscreen ? 'Quitter le plein écran' : 'Plein écran',
              shortcut: app.windowFullscreen ? 'Échap' : undefined,
              detail: app.windowFullscreen
                ? 'Restaure la barre des tâches et le cadre de la fenêtre'
                : 'Affiche la fenêtre Track Content en plein écran sans bordure',
            }}
        onclick={() => void app.setWindowFullscreen(!app.windowFullscreen)}
      >
        <Icon name={app.windowFullscreen ? 'exitFullscreen' : 'fullscreen'} size={13.5} />
      </button>
    </div>

    <div class="tb-vdiv subtle"></div>

    <div class="win-controls">
      <button
        type="button"
        class="win-btn"
        aria-label="Réduire"
        title={app.isBrowser ? 'Réduire' : undefined}
        use:tooltip={app.isBrowser ? null : { label: 'Réduire' }}
        onclick={() => windowAction('minimize')}
      >
        <Icon name="min" size={11.5} />
      </button>
      <button
        type="button"
        class="win-btn"
        aria-label={app.windowMaximized ? 'Restaurer' : 'Agrandir'}
        title={app.isBrowser ? (app.windowMaximized ? 'Restaurer' : 'Agrandir') : undefined}
        use:tooltip={app.isBrowser ? null : { label: app.windowMaximized ? 'Restaurer' : 'Agrandir' }}
        onclick={() => {
          app.windowMaximized = !app.windowMaximized;
          windowAction('toggle_maximize');
        }}
      >
        <Icon name={app.windowMaximized ? 'windowRestore' : 'max'} size={10.5} />
      </button>
      <button
        type="button"
        class="win-btn close"
        aria-label="Fermer"
        title={app.isBrowser ? 'Fermer' : undefined}
        use:tooltip={app.isBrowser ? null : { label: 'Fermer' }}
        onclick={() => windowAction('close')}
      >
        <Icon name="close" size={11.5} />
      </button>
    </div>
  </div>
</header>

<style>
  .workspace-capsule {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    max-width: 268px;
    height: 26px;
    padding: 0 8px;
    border: 1px solid var(--border-subtle);
    border-radius: 7px;
    background: var(--bg-surface);
    color: var(--text-secondary);
    font: inherit;
    font-size: 11px;
    cursor: pointer;
    flex: 0 0 auto;
    min-width: 0;
    transition: border-color 120ms ease, color 120ms ease;
  }
  .workspace-capsule:hover,
  .workspace-capsule.active {
    border-color: var(--accent-stroke);
    color: var(--text-primary);
  }
  .workspace-dot {
    width: 7px;
    height: 7px;
    flex: 0 0 auto;
    border-radius: 50%;
    background: var(--workspace-accent);
  }
  .workspace-channel-name,
  .workspace-account-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .workspace-channel-name {
    max-width: 152px;
    color: var(--text-primary);
    font-weight: 600;
  }
  .workspace-account-name {
    max-width: 112px;
    color: var(--text-muted);
  }
  .project-capsule.mismatch {
    border-color: var(--warning);
    background: var(--warning-soft);
  }
  .cap-mismatch {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 14px;
    height: 14px;
    border-radius: var(--radius-pill);
    background: var(--warning);
    color: var(--bg-app);
    font-size: 10px;
    font-weight: 800;
    flex-shrink: 0;
  }
  @media (max-width: 1520px) {
    .workspace-capsule {
      max-width: 176px;
    }
    .workspace-account-name {
      display: none;
    }
  }
  @media (max-width: 1420px) {
    .workspace-capsule {
      max-width: 156px;
    }
  }
  @media (max-width: 1340px) {
    .workspace-capsule {
      display: none;
    }
  }
</style>
