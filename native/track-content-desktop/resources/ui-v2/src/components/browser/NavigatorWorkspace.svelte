<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from '../../lib/state.svelte';
  import { studio } from '../../lib/studio.svelte';
  import { browser } from '../../lib/browser.svelte';
  import { voiceStudio } from '../../lib/voiceStudio.svelte';
  import { workspaceHub } from '../../lib/workspaceHub.svelte';
  import { workspaceLeases } from '../../lib/workspaceLeases.svelte';
  import { creatorsRadar } from '../../lib/creatorsRadar.svelte';
  import { codeArtefacts } from '../../lib/codeArtefactsStore.svelte';
  import type { BrowserViewportRect } from '../../lib/types';

  let { mode = 'screen' }: { mode?: 'screen' | 'dock' } = $props();

  let viewportSlot: HTMLDivElement;
  let observer: ResizeObserver | null = null;
  let sessionName = $state('');
  let phaseSinceMs = $state(Date.now());
  let lastObservedPhase = '';
  let nowMs = $state(Date.now());

  const principalViewActive = $derived(
    Boolean((browser.snapshot as { principalView?: boolean } | null)?.principalView),
  );

  const visiblePages = $derived.by(() => {
    const pages = browser.snapshot?.pages ?? [];
    const sid = browser.snapshot?.activeSessionId;
    if (principalViewActive || !sid) return pages;
    return pages.filter((page) => page.sessionId === sid);
  });

  const activePage = $derived.by(() =>
    visiblePages.find((page) => page.id === browser.snapshot?.activePageId) ?? null,
  );

  const activeSessionLabel = $derived.by(() => {
    const sid = browser.snapshot?.activeSessionId;
    if (principalViewActive || !sid) return 'Principal · Tous les onglets';
    const found = browser.snapshot?.sessions.find((session) => session.id === sid);
    return found?.name || 'Session active';
  });

  const targetProjectTitle = $derived(
    browser.snapshot?.flow.targetProject?.title ||
      (app.activeProject.projectId ? app.activeProject.title : '') ||
      'Aucun projet sélectionné',
  );

  const studioModalOverlayActive = $derived(
    app.isStudio &&
      (studio.libraryDrawerOpen ||
        studio.expandedPreviewOpen ||
        studio.skillGuideModal !== null ||
        studio.skillEditModal !== null),
  );

  const externalOverlayActive = $derived(
    app.popover !== null ||
      workspaceLeases.jobsTrayOpen ||
      voiceStudio.labOpen ||
      app.createModalOpen ||
      app.commandPaletteOpen ||
      workspaceHub.modalOpen ||
      workspaceHub.locked ||
      creatorsRadar.activePlayerVideo !== null ||
      app.sidebarHoverOpen ||
      studioModalOverlayActive ||
      codeArtefacts.pendingDeletePaths.length > 0 ||
      (mode === 'screen' && app.workPanelExpanded),
  );

  const overlayHidden = $derived(browser.overlayOccluding || externalOverlayActive);

  const presentationPhase = $derived(browser.snapshot?.flow.presentationPhase ?? 'hidden');

  const phaseElapsedMs = $derived(Math.max(0, nowMs - phaseSinceMs));

  const isColdRestore = $derived(
    (browser.snapshot?.pages.length ?? 0) === 0 || Boolean(browser.snapshot?.tabsLocked),
  );

  const preparingTimedOut = $derived(
    presentationPhase === 'preparing' && phaseElapsedMs >= (isColdRestore ? 22_000 : 12_000),
  );

  const hiddenRetrySuggested = $derived(
    presentationPhase === 'hidden' &&
      !overlayHidden &&
      phaseElapsedMs >= 8_000,
  );

  const showWarmTransitionOverlay = $derived(isColdRestore || phaseElapsedMs >= 280);

  const hiddenStateMessage = $derived.by(() => {
    const raw = (browser.snapshot?.flow.status || '').trim();
    if (
      !raw ||
      raw.includes('ouvre Flow') ||
      raw.includes('sélection et import des médias disponibles')
    ) {
      return 'Préparation de la vue du navigateur…';
    }
    return raw;
  });

  function resetPhaseTimer(): void {
    const now = Date.now();
    phaseSinceMs = now;
    nowMs = now;
  }

  function rectFromSlot(): BrowserViewportRect | null {
    if (!viewportSlot) return null;
    const rect = viewportSlot.getBoundingClientRect();
    if (rect.width <= 1 || rect.height <= 1) return null;
    return { x: rect.left, y: rect.top, width: rect.width, height: rect.height };
  }

  function syncViewport(): void {
    const rect = rectFromSlot();
    const visible =
      mode === 'screen'
        ? app.screen === 'browser' && rect !== null
        : app.screen !== 'browser' &&
          app.workPanelVisible &&
          app.workPanelActiveTab === 'browser' &&
          rect !== null;
    browser.syncViewport(mode, rect, visible, externalOverlayActive);
  }

  onMount(() => {
    if (viewportSlot) {
      observer = new ResizeObserver(syncViewport);
      observer.observe(viewportSlot);
    }
    window.addEventListener('resize', syncViewport);
    void browser.refresh();
    const timer = window.setInterval(() => {
      nowMs = Date.now();
      const phase = browser.snapshot?.flow.presentationPhase ?? 'hidden';
      if (phase !== lastObservedPhase) {
        lastObservedPhase = phase;
        phaseSinceMs = nowMs;
      }
      void browser.refresh();
    }, 500);
    syncViewport();
    return () => {
      observer?.disconnect();
      window.removeEventListener('resize', syncViewport);
      window.clearInterval(timer);
      browser.syncViewport('hidden', null, false, false);
    };
  });

  $effect(() => {
    app.screen;
    app.sidebarOpen;
    app.popover;
    app.createModalOpen;
    app.commandPaletteOpen;
    workspaceHub.modalOpen;
    workspaceHub.locked;
    creatorsRadar.activePlayerVideo;
    app.sidebarHoverOpen;
    app.workPanelVisible;
    app.workPanelActiveTab;
    app.workPanelExpanded;
    app.workPanelWidth;
    app.workPanelHeight;
    app.workPanelDock;
    studioModalOverlayActive;
    browser.overlayOccluding;
    voiceStudio.labOpen;
    workspaceLeases.jobsTrayOpen;
    codeArtefacts.pendingDeletePaths.length;
    requestAnimationFrame(syncViewport);
  });

  function toggleRail(): void {
    browser.call('browser.rail.toggle');
  }

  function selectSurface(surface: 'navigator'): void {
    browser.call('browser.surface.select', { surface });
  }

  function selectSession(view: 'principal' | 'session', sessionId?: string): void {
    resetPhaseTimer();
    browser.call('browser.session.select', sessionId ? { view, sessionId } : { view });
    browser.closeTransientMenus();
  }

  function activatePage(pageId: number): void {
    resetPhaseTimer();
    browser.call('browser.page.activate', { pageId });
    browser.closeTransientMenus();
  }

  function createPage(): void {
    resetPhaseTimer();
    browser.call('browser.page.create');
  }

  function createSession(): void {
    resetPhaseTimer();
    browser.call('browser.session.create', { name: sessionName.trim() || 'Nouvelle session' });
    sessionName = '';
    browser.closeTransientMenus();
  }

  function retryBrowserPresentation(): void {
    resetPhaseTimer();
    browser.call('browser.presentation.retry');
  }
</script>

<section class="navigator-workspace" class:dock-mode={mode === 'dock'}>
  {#if browser.sessionMenuOpen || browser.openPageMenuId !== null}
    <button
      type="button"
      class="rail-menu-scrim"
      aria-label="Fermer le menu du navigateur"
      onclick={() => browser.closeTransientMenus()}
    ></button>
  {/if}

  {#if mode === 'screen' && !browser.snapshot?.railCollapsed}
    <aside class="navigator-rail">
      <div class="surface-picker">
        <button class="surface-main" onclick={() => selectSurface('navigator')}>
          <span class="surface-dot"></span>
          <span><strong>Navigateur</strong><small>Web et sessions</small></span>
        </button>
      </div>
      <div class="rail-separator"></div>
      <div class="rail-section">
        <div class="rail-heading">SESSION</div>
        <button class="session-button" onclick={() => { browser.sessionMenuOpen = !browser.sessionMenuOpen; }}>
          <span class="session-live"></span>
          <span>{activeSessionLabel}</span>
          <span>⌄</span>
        </button>
        {#if browser.sessionMenuOpen}
          <div class="session-menu">
            <button onclick={() => selectSession('principal')}>Principal · Tous les onglets</button>
            {#each browser.snapshot?.sessions ?? [] as session (session.id)}
              <button onclick={() => selectSession('session', session.id)}>{session.name}</button>
            {/each}
            {#if browser.snapshot?.catalogNeedsRetry}
              <button onclick={() => browser.call('browser.session.retry_catalog')}>Réessayer le chargement</button>
            {/if}
            {#if browser.nameEditorOpen}
              <input bind:value={sessionName} placeholder="Nom de la session" />
              <button onclick={createSession}>Créer</button>
              <button onclick={() => browser.closeTransientMenus()}>Annuler</button>
            {:else}
              <button onclick={() => browser.startNameEditor('')}>+ Nouvelle session</button>
            {/if}
          </div>
        {/if}
      </div>
      <div class="rail-section tabs-section">
        <div class="rail-heading tabs-heading">
          <span>ONGLETS</span>
          <span class="count-pill">{String(visiblePages.length).padStart(2, '0')}</span>
          <button class="tab-add" onclick={createPage}>+</button>
        </div>
        <div class="tabs-list">
          {#if visiblePages.length === 0}
            <div class="empty-tabs">Aucun onglet</div>
          {:else}
            {#each visiblePages as page (page.id)}
              <div class="tab-row" class:active={browser.snapshot?.activePageId === page.id} class:discarded={page.discarded}>
                <button class="tab-main" onclick={() => activatePage(page.id)}>
                  <span class="tab-dot">{page.title?.trim().charAt(0).toUpperCase() || '·'}</span>
                  <span class="tab-copy">
                    <strong>{page.title || 'Nouvel onglet'}</strong>
                    <small>{page.discarded ? '☾ Veille' : page.subtitle || page.url}</small>
                  </span>
                </button>
                <button class="tab-menu" title="Ouvrir dans…" onclick={() => { browser.openPageMenuId = browser.openPageMenuId === page.id ? null : page.id; }}>…</button>
                <button class="tab-close" title="Fermer cette page" onclick={() => browser.call('browser.page.close', { pageId: page.id })}>×</button>
                {#if browser.openPageMenuId === page.id}
                  <div class="page-menu">
                    {#if !page.discarded}
                      <button
                        disabled={browser.snapshot?.activePageId === page.id || browser.snapshot?.tabsLocked}
                        title="Libérer le renderer de cet onglet"
                        onclick={() => { browser.discardPage(page.id); browser.closeTransientMenus(); }}
                      >Mettre en veille</button>
                    {/if}
                    {#each browser.snapshot?.sessions ?? [] as session (session.id)}
                      <button onclick={() => { resetPhaseTimer(); browser.call('browser.page.open_in_session', { url: page.url, sessionId: session.id }); browser.closeTransientMenus(); }}>
                        Ouvrir dans {session.name}
                      </button>
                    {/each}
                  </div>
                {/if}
              </div>
            {/each}
          {/if}
        </div>
      </div>
      <button class="rail-collapse" title="Replier le rail" onclick={toggleRail}>‹</button>
    </aside>
  {:else if mode === 'screen'}
    <button class="rail-expand" title="Afficher les sessions et onglets" onclick={toggleRail}>›</button>
  {/if}

  <div class="navigator-main">
    <header class="navigator-toolbar">
      <div class="project-zone">
        <span class="flow-pill"><i></i>FLOW</span>
        <div class="target-project">
          <small>PROJET CIBLE</small>
          <strong>{targetProjectTitle}</strong>
        </div>
        <button class="toolbar-btn" onclick={() => {
          if (browser.snapshot?.flow.targetProject) {
            browser.mediaGalleryModal = {
              projectId: browser.snapshot.flow.targetProject.projectId,
              operationId: null,
            };
          } else {
            app.openProjectsSidebar();
          }
        }}>
          {browser.snapshot?.flow.targetProject || app.activeProject.projectId ? 'Médias' : 'Choisir un projet'}
        </button>
      </div>
      <div class="toolbar-actions">
        {#if activePage}
          <button
            class="toolbar-btn"
            title="Ouvrir dans une fenêtre autonome pour connexion Google 2FA / Passkeys"
            onclick={() => activePage?.detached ? browser.reattachPage(activePage.id) : browser.detachPage(activePage.id)}
          >{activePage.detached ? 'Ré-ancrer' : 'Détacher'}</button>
        {/if}
        {#if browser.snapshot?.flow.downloadRetryAvailable}
          <button class="toolbar-btn" onclick={() => browser.call('browser.media.retry_downloads')}>Reprendre les téléchargements</button>
        {/if}
        <button class="toolbar-btn" class:active={browser.snapshot?.flow.picking} onclick={() => browser.call('browser.media.toggle_picker')}>
          {browser.snapshot?.flow.picking ? 'Mettre en pause la sélection' : 'Sélectionner les médias'}
        </button>
        <button class="toolbar-btn" onclick={() => browser.call('browser.media.import')}>
          {browser.snapshot?.flow.pendingImport ? 'Reprendre la vérification de l’import' : 'Importer les médias'}
        </button>
        <button class="toolbar-btn" onclick={() => { resetPhaseTimer(); browser.call('browser.nav', { action: 'open_bookmarks' }); }}>Favoris</button>
        {#if mode === 'screen'}
          <button class="toolbar-btn" onclick={() => app.openScreen(app.browserReturnScreen || 'editing_studio')}>Revenir à l’écran précédent</button>
        {:else}
          <button class="toolbar-btn" onclick={() => browser.call('browser.dock_overlay.set', { open: !browser.dockOverlayOpen })}>
            Sessions et onglets
          </button>
        {/if}
      </div>
    </header>

    {#if browser.snapshot?.bookmarks.lastError}
      <div class="transient-banner">
        <span>{browser.snapshot.bookmarks.lastError}</span>
        <button onclick={() => browser.call('browser.bookmarks.retry')}>Réessayer</button>
      </div>
    {/if}
    {#if browser.snapshot?.flow.pendingImport}
      <div class="transient-banner pending-import">
        <span>Reprise de l’import en attente</span>
        <button onclick={() => browser.call('browser.media.reverify')}>Reprendre la vérification</button>
        <button onclick={() => browser.call('browser.media.open_folder')}>Afficher le dossier conservé</button>
        <button onclick={() => browser.call('browser.media.release_pending')}>Libérer le projet</button>
      </div>
    {/if}
    {#if browser.snapshot?.flow.importReport}
      <div class="transient-banner import-report">
        <span>Rapport d’import</span>
        <button onclick={() => {
          const target = browser.snapshot?.flow.targetProject;
          if (target) browser.mediaGalleryModal = { projectId: target.projectId, operationId: null };
        }}>Voir les médias</button>
        <button onclick={() => browser.call('browser.media.open_folder')}>Afficher le dossier</button>
        <button onclick={() => { browser.showReportDetails = !browser.showReportDetails; }}>Voir les détails</button>
        <button onclick={() => browser.call('browser.media.reverify')}>Vérifier à nouveau</button>
      </div>
    {/if}
    {#if browser.snapshot?.flow.nativeNavigationReady === false && presentationPhase === 'visible'}
      <div class="fallback-nav">
        <button onclick={() => browser.call('browser.nav', { action: 'back' })}>Retour</button>
        <button onclick={() => browser.call('browser.nav', { action: 'forward' })}>Avancer</button>
        <button onclick={() => browser.call('browser.nav', { action: 'reload' })}>Recharger</button>
      </div>
    {/if}

    <div
      class="browser-viewport-slot"
      class:cef-visible={presentationPhase === 'visible' && !overlayHidden}
      bind:this={viewportSlot}
    >
      {#if presentationPhase === 'preparing'}
        {#if showWarmTransitionOverlay}
          <div class="viewport-state">
            <span class="spinner"></span>
            <strong>
              {preparingTimedOut
                ? 'Le navigateur met du temps à démarrer.'
                : 'Initialisation du navigateur…'}
            </strong>
            {#if preparingTimedOut}
              <button onclick={retryBrowserPresentation}>Relancer</button>
            {/if}
          </div>
        {/if}
      {:else if presentationPhase === 'error'}
        <div class="viewport-state">
          <strong>Le navigateur n’a pas pu s’afficher.</strong>
          {#if browser.snapshot?.flow.presentationError}<span>{browser.snapshot.flow.presentationError}</span>{/if}
          <button onclick={retryBrowserPresentation}>Relancer</button>
        </div>
      {:else if presentationPhase === 'hidden' && !overlayHidden}
        {#if showWarmTransitionOverlay}
          <div class="viewport-state">
            <span class="spinner"></span>
            <strong>{hiddenStateMessage}</strong>
            {#if hiddenRetrySuggested}
              <button onclick={retryBrowserPresentation}>Relancer</button>
            {/if}
          </div>
        {/if}
      {:else if presentationPhase === 'hidden' && overlayHidden}
        <div class="viewport-state overlay-paused" aria-hidden="true"></div>
      {/if}
    </div>

    {#if (browser.snapshot?.footerErrors.messages.length ?? 0) > 0}
      <footer class="browser-error-footer">
        <span class="error-mark">!</span>
        <div class="error-list">
          {#each browser.snapshot?.footerErrors.messages ?? [] as error (error.key)}
            <span>{error.source} · {error.message}</span>
          {/each}
        </div>
        {#if browser.snapshot?.footerErrors.showRetryBrowser}
          <button onclick={() => browser.call('browser.errors.retry')}>Réessayer</button>
        {/if}
        <button onclick={() => browser.call('browser.errors.dismiss')}>Fermer</button>
      </footer>
    {/if}
  </div>

  {#if mode === 'dock' && browser.dockOverlayOpen}
    <button type="button" class="dock-scrim" aria-label="Fermer les sessions et onglets" onclick={() => browser.call('browser.dock_overlay.set', { open: false })}></button>
    <aside class="dock-rail">
      <div class="dock-rail-head">
        <strong>Sessions et onglets</strong>
        <button onclick={() => browser.call('browser.dock_overlay.set', { open: false })}>×</button>
      </div>
      {#each browser.snapshot?.sessions ?? [] as session (session.id)}
        <button class="session-button" onclick={() => selectSession('session', session.id)}>
          {session.name}
        </button>
      {/each}
      {#each visiblePages as page (page.id)}
        <button class="dock-page" onclick={() => activatePage(page.id)}>{page.title || page.url}</button>
      {/each}
    </aside>
  {/if}

  {#if browser.mediaGalleryModal}
    <button type="button" class="media-modal-scrim" aria-label="Fermer la galerie médias" onclick={() => browser.mediaGalleryModal = null}></button>
    <div class="media-modal" role="dialog" aria-modal="true" aria-label="Médias du projet" tabindex="-1">
      <div class="media-modal-head">
        <strong>Médias du projet</strong>
        <button onclick={() => browser.mediaGalleryModal = null}>×</button>
      </div>
      <div class="sec">Projet : {browser.mediaGalleryModal.projectId}</div>
      {#if browser.mediaGalleryModal.operationId}
        <div class="sec">Opération : {browser.mediaGalleryModal.operationId}</div>
      {/if}
    </div>
  {/if}
</section>

<style>
  .navigator-workspace { width:100%; height:100%; display:flex; background:var(--bg-canvas); color:var(--text-primary); overflow:hidden; position:relative; }
  .rail-menu-scrim { position:absolute; inset:0; z-index:30; border:0; background:transparent; cursor:default; }
  .navigator-rail { width:220px; flex:0 0 220px; background:var(--bg-sidebar); border-right:1px solid var(--separator); padding:12px 10px; box-sizing:border-box; position:relative; z-index:35; display:flex; flex-direction:column; overflow:hidden; }
  .rail-expand { position:absolute; z-index:20; left:8px; top:8px; width:32px; height:32px; border:1px solid var(--border); border-radius:var(--radius-sm); background:var(--bg-panel); color:var(--text-primary); cursor:pointer; }
  .surface-picker { display:flex; border:1px solid var(--border); border-radius:8px; background:var(--bg-panel); overflow:hidden; flex-shrink:0; }
  .surface-main { flex:1; display:flex; align-items:center; gap:8px; border:0; background:transparent; color:var(--text-primary); text-align:left; padding:8px; cursor:pointer; }
  .surface-main strong,.surface-main small { display:block; }
  .surface-main small { color:var(--text-muted); font-size:10px; }
  .surface-dot,.session-live { width:8px; height:8px; border-radius:50%; background:var(--success); flex-shrink:0; }
  .rail-separator { height:1px; background:var(--separator); margin:12px 0; flex-shrink:0; }
  .rail-section { position:relative; flex-shrink:0; }
  .rail-heading { display:flex; align-items:center; gap:6px; min-height:26px; font-size:10px; letter-spacing:.08em; color:var(--text-muted); font-weight:800; }
  .session-button { width:100%; min-height:34px; display:flex; align-items:center; gap:8px; border:1px solid var(--border); border-radius:7px; background:var(--bg-panel); color:var(--text-primary); padding:7px 8px; text-align:left; cursor:pointer; }
  .session-button:hover { background:var(--bg-surface-hover); }
  .session-menu,.page-menu { position:absolute; z-index:40; left:0; right:0; background:var(--bg-panel); border:1px solid var(--border); box-shadow:var(--shadow-popup); border-radius:8px; padding:6px; display:flex; flex-direction:column; gap:4px; }
  .session-menu button,.page-menu button { border:0; background:transparent; color:var(--text-primary); text-align:left; padding:7px; border-radius:5px; cursor:pointer; }
  .session-menu button:hover,.page-menu button:hover { background:var(--bg-surface-hover); }
  .page-menu button:disabled { color:var(--text-muted); cursor:not-allowed; }
  .session-menu input { width:100%; box-sizing:border-box; border:1px solid var(--border); border-radius:5px; background:var(--bg-surface); color:var(--text-primary); padding:5px 7px; }
  .tabs-section { margin-top:16px; flex:1 1 auto; min-height:0; display:flex; flex-direction:column; }
  .tabs-heading { display:grid; grid-template-columns:1fr auto auto; flex-shrink:0; }
  .tabs-list { flex:1 1 auto; min-height:0; overflow-y:auto; padding-bottom:36px; display:flex; flex-direction:column; gap:2px; }
  .count-pill { border-radius:9px; background:var(--bg-surface); color:var(--text-secondary); padding:3px 7px; }
  .tab-add { border:1px solid var(--border-subtle); width:26px; height:26px; border-radius:6px; background:var(--bg-surface); color:var(--text-primary); cursor:pointer; }
  .tab-add:hover { background:var(--bg-surface-hover); }
  .tab-row { min-height:44px; display:grid; grid-template-columns:1fr auto auto; align-items:center; border-radius:7px; position:relative; flex-shrink:0; }
  .tab-row.discarded { opacity:.68; }
  .tab-row:hover { background:var(--bg-surface-hover); }
  .tab-row.active { background:var(--bg-panel); box-shadow:inset 3px 0 var(--accent); }
  .tab-main { min-width:0; display:flex; align-items:center; gap:8px; border:0; background:transparent; color:var(--text-primary); text-align:left; padding:6px; cursor:pointer; }
  .tab-dot { width:24px; height:24px; flex:0 0 24px; border-radius:50%; background:var(--accent-soft); color:var(--accent); display:grid; place-items:center; font-size:10px; font-weight:700; }
  .tab-copy { min-width:0; display:flex; flex-direction:column; }
  .tab-copy strong,.tab-copy small { overflow:hidden; text-overflow:ellipsis; white-space:nowrap; max-width:120px; }
  .tab-copy small { color:var(--text-muted); }
  .tab-menu,.tab-close { border:0; background:transparent; color:var(--text-secondary); width:24px; height:24px; cursor:pointer; border-radius:4px; }
  .tab-menu:hover,.tab-close:hover { background:var(--bg-surface-hover); color:var(--text-primary); }
  .page-menu { left:28px; right:28px; top:38px; }
  .empty-tabs { color:var(--text-muted); font-size:12px; padding:12px 4px; }
  .rail-collapse { position:absolute; left:8px; bottom:8px; width:26px; height:26px; z-index:36; border:1px solid var(--border); border-radius:6px; background:var(--bg-panel); color:var(--text-primary); cursor:pointer; }
  .navigator-main { min-width:0; flex:1; display:flex; flex-direction:column; background:var(--bg-canvas); }
  .navigator-toolbar { height:66px; flex:0 0 66px; background:var(--bg-titlebar); color:var(--text-primary); border-bottom:1px solid var(--separator); display:flex; align-items:center; justify-content:space-between; gap:10px; padding:8px 10px; box-sizing:border-box; }
  .project-zone,.toolbar-actions { display:flex; align-items:center; gap:8px; min-width:0; }
  .flow-pill { display:flex; align-items:center; gap:5px; border:1px solid var(--border-strong); border-radius:var(--radius-pill); background:var(--bg-surface); color:var(--text-primary); padding:6px 9px; font-size:11px; font-weight:800; }
  .flow-pill i { width:8px; height:8px; border-radius:50%; background:var(--success); }
  .target-project { min-width:120px; max-width:220px; display:flex; flex-direction:column; }
  .target-project small { color:var(--text-muted); font-size:8px; letter-spacing:.08em; }
  .target-project strong { overflow:hidden; text-overflow:ellipsis; white-space:nowrap; font-size:11px; color:var(--text-primary); }
  .toolbar-btn { min-height:32px; border:1px solid var(--border); border-radius:var(--radius-capsule); background:var(--bg-surface); color:var(--text-primary); padding:6px 8px; font-size:11px; cursor:pointer; }
  .toolbar-btn:hover { background:var(--bg-surface-hover); border-color:var(--border-strong); }
  .toolbar-btn.active { border-color:var(--accent); background:var(--accent-soft); color:var(--accent); font-weight:600; }
  .transient-banner,.fallback-nav { min-height:38px; display:flex; align-items:center; gap:8px; padding:6px 10px; background:var(--warning-soft); color:var(--text-primary); border-bottom:1px solid var(--separator); font-size:12px; }
  .fallback-nav { background:var(--bg-surface); }
  .transient-banner button,.fallback-nav button,.viewport-state button,.browser-error-footer button { border:1px solid var(--border); border-radius:6px; background:var(--bg-panel); color:var(--text-primary); padding:5px 10px; cursor:pointer; }
  .transient-banner button:hover,.fallback-nav button:hover,.viewport-state button:hover,.browser-error-footer button:hover { background:var(--bg-surface-hover); }
  .browser-viewport-slot { flex:1; min-height:0; background:var(--bg-canvas); display:grid; place-items:center; color:var(--text-secondary); }
  .browser-viewport-slot.cef-visible { background:transparent; }
  .viewport-state { display:flex; flex-direction:column; align-items:center; gap:10px; text-align:center; padding:16px; color:var(--text-secondary); }
  .viewport-state strong { color:var(--text-primary); }
  .spinner { width:24px; height:24px; border:3px solid var(--border-strong); border-top-color:var(--accent); border-radius:50%; animation:spin 1s linear infinite; }
  @keyframes spin { to { transform:rotate(360deg); } }
  .browser-error-footer { max-height:80px; min-height:44px; display:flex; align-items:center; gap:8px; background:var(--error-soft); color:var(--text-primary); border-top:1px solid var(--separator); padding:6px 10px; }
  .error-mark { width:22px; height:22px; border-radius:50%; background:var(--error); color:var(--accent-fg); display:grid; place-items:center; font-weight:900; flex-shrink:0; }
  .error-list { min-width:0; flex:1; max-height:68px; overflow:auto; display:flex; flex-direction:column; }
  .dock-scrim { position:absolute; z-index:50; inset:66px 0 0 0; border:0; background:color-mix(in srgb, var(--bg-app) 55%, transparent); }
  .dock-rail { position:absolute; z-index:51; left:0; top:66px; bottom:0; width:220px; background:var(--bg-sidebar); border-right:1px solid var(--separator); padding:10px; box-sizing:border-box; display:flex; flex-direction:column; gap:6px; overflow-y:auto; }
  .dock-rail-head { display:flex; justify-content:space-between; align-items:center; margin-bottom:8px; }
  .dock-rail-head button { border:0; background:transparent; color:var(--text-secondary); cursor:pointer; }
  .dock-page { border:1px solid var(--border-subtle); background:var(--bg-panel); color:var(--text-primary); border-radius:6px; padding:8px; text-align:left; cursor:pointer; }
  .dock-page:hover { background:var(--bg-surface-hover); }
  .media-modal-scrim { position:absolute; z-index:80; inset:0; border:0; background:color-mix(in srgb, var(--bg-app) 55%, transparent); }
  .media-modal { position:absolute; z-index:81; left:50%; top:50%; transform:translate(-50%, -50%); width:min(520px, calc(100% - 32px)); background:var(--bg-panel); color:var(--text-primary); border:1px solid var(--border); border-radius:var(--radius-panel); box-shadow:var(--shadow-floating); padding:14px; box-sizing:border-box; }
  .media-modal-head { display:flex; align-items:center; justify-content:space-between; margin-bottom:10px; }
  .media-modal-head button { width:28px; height:28px; border:1px solid var(--border); border-radius:6px; background:var(--bg-surface); color:var(--text-primary); cursor:pointer; }
  @media (max-width:422px) { .navigator-toolbar { height:96px; flex-basis:96px; align-items:flex-start; flex-wrap:wrap; } }
</style>
