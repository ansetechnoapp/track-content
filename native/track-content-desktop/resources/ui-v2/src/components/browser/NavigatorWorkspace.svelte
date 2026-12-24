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
  import NavigatorRail from './NavigatorRail.svelte';
  import '../../styles/navigator-workspace.css';
  import type { BrowserViewportRect } from '../../lib/types';

  let { mode = 'screen' }: { mode?: 'screen' | 'dock' } = $props();

  let viewportSlot: HTMLDivElement;
  let observer: ResizeObserver | null = null;
  let phaseSinceMs = $state(Date.now());
  let lastObservedPhase = '';
  let nowMs = $state(Date.now());

  const principalViewActive = $derived(Boolean(browser.snapshot?.principalView));

  const visiblePages = $derived.by(() => {
    const pages = browser.snapshot?.pages ?? [];
    const sid = browser.snapshot?.activeSessionId;
    if (principalViewActive || !sid) return pages;
    return pages.filter((page) => page.sessionId === sid);
  });

  const activePage = $derived.by(
    () => visiblePages.find((page) => page.id === browser.snapshot?.activePageId) ?? null,
  );

  const isAuthPage = $derived.by(() => {
    const url = (activePage?.url ?? '').toLowerCase();
    return (
      url.includes('accounts.google.com') ||
      url.includes('/signin') ||
      url.includes('/login') ||
      url.includes('/oauth')
    );
  });

  const activeProjectId = $derived(
    browser.snapshot?.flow.targetProject?.projectId || app.activeProject.projectId || '',
  );

  const projectMediaCount = $derived(
    activeProjectId && studio.data?.projectId === activeProjectId
      ? (studio.data?.hubMedia?.length ?? null)
      : null,
  );

  const picking = $derived(Boolean(browser.snapshot?.flow.picking));
  const selectedCount = $derived(browser.snapshot?.flow.selectedCount ?? 0);
  const pendingImport = $derived(browser.snapshot?.flow.pendingImport ?? null);
  const captureModeActive = $derived(picking || selectedCount > 0 || pendingImport !== null);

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
  const presentationErrorRaw = $derived((browser.snapshot?.flow.presentationError ?? '').trim());
  const phaseElapsedMs = $derived(Math.max(0, nowMs - phaseSinceMs));

  // M45: Deduplicate footer errors against the central presentationError so the user never sees the exact same CDP error twice.
  const dedupedFooterErrors = $derived.by(() => {
    const raw = browser.snapshot?.footerErrors.messages ?? [];
    const seen = new Set<string>();
    const out: typeof raw = [];
    for (const item of raw) {
      const msg = (item.message || '').trim();
      if (!msg) continue;
      if (presentationPhase === 'error' && presentationErrorRaw && (msg === presentationErrorRaw || presentationErrorRaw.includes(msg))) {
        continue;
      }
      if (seen.has(msg)) continue;
      seen.add(msg);
      out.push(item);
    }
    return out;
  });

  const isColdRestore = $derived(
    (browser.snapshot?.pages.length ?? 0) === 0 || Boolean(browser.snapshot?.tabsLocked),
  );

  const preparingTimedOut = $derived(
    presentationPhase === 'preparing' && phaseElapsedMs >= (isColdRestore ? 22_000 : 12_000),
  );

  const hiddenRetrySuggested = $derived(
    presentationPhase === 'hidden' && !overlayHidden && phaseElapsedMs >= 8_000,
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
    const isRouteAllowed =
      mode === 'screen'
        ? app.screen === 'browser'
        : app.screen !== 'browser' && app.workPanelVisible && app.workPanelActiveTab === 'browser';
    // M47: Immediately hide CEF slot when leaving the browser route to eliminate z-order leakage.
    if (!isRouteAllowed) {
      browser.syncViewport('hidden', null, false, false);
      return;
    }
    const rect = rectFromSlot();
    browser.syncViewport(mode, rect, rect !== null, externalOverlayActive);
  }

  onMount(() => {
    if (viewportSlot) {
      observer = new ResizeObserver(syncViewport);
      observer.observe(viewportSlot);
    }
    window.addEventListener('resize', syncViewport);
    window.visualViewport?.addEventListener('resize', syncViewport);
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
      window.visualViewport?.removeEventListener('resize', syncViewport);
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
    syncViewport();
    requestAnimationFrame(syncViewport);
  });

  function openMediaOrProject(): void {
    const target = browser.snapshot?.flow.targetProject;
    if (target) {
      browser.mediaGalleryModal = { projectId: target.projectId, operationId: null };
    } else if (app.activeProject.projectId) {
      browser.mediaGalleryModal = { projectId: app.activeProject.projectId, operationId: null };
    } else {
      app.openProjectsSidebar();
    }
  }

  function retryBrowserPresentation(): void {
    resetPhaseTimer();
    browser.call('browser.presentation.retry');
  }

  function openInVisuals(): void {
    app.openStudioView('script_visuals');
  }
</script>

<section class="navigator-workspace" class:dock-mode={mode === 'dock'}>
  {#if mode === 'screen'}
    <NavigatorRail {visiblePages} onResetPhaseTimer={resetPhaseTimer} />
  {/if}

  <div class="navigator-main">
    <header class="navigator-toolbar">
      <div class="toolbar-left">
        <button type="button" class="media-pill-btn" onclick={openMediaOrProject}>
          <span>{activeProjectId ? 'Médias' : 'Choisir un projet'}</span>
          {#if projectMediaCount !== null}
            <span class="media-pill-count mono">{projectMediaCount}</span>
          {/if}
        </button>
        {#if mode === 'dock'}
          <button
            type="button"
            class="toolbar-btn"
            onclick={() => browser.call('browser.dock_overlay.set', { open: !browser.dockOverlayOpen })}
          >Sessions et onglets</button>
        {/if}
      </div>

      <div class="toolbar-right">
        {#if captureModeActive}
          <span class="capture-status-pill mono">
            <i></i>
            <span>Capture · {selectedCount} {selectedCount <= 1 ? 'sélectionné' : 'sélectionnés'}</span>
          </span>
          {#if selectedCount > 0 || pendingImport}
            <button
              type="button"
              class="toolbar-btn primary"
              onclick={() => browser.call('browser.media.import')}
            >
              {pendingImport ? 'Reprendre l’import' : `Importer (${selectedCount})`}
            </button>
          {/if}
          {#if picking}
            <button
              type="button"
              class="toolbar-btn icon-only"
              title="Quitter le mode capture"
              aria-label="Quitter le mode capture"
              onclick={() => browser.call('browser.media.toggle_picker')}
            >×</button>
          {/if}
        {:else}
          {#if activePage?.detached}
            <button
              type="button"
              class="toolbar-btn primary"
              onclick={() => browser.reattachPage(activePage.id)}
            >Ré-ancrer</button>
          {:else if activePage && isAuthPage}
            <button
              type="button"
              class="toolbar-btn"
              title="Ouvrir dans une fenêtre autonome pour connexion Google 2FA / Passkeys"
              onclick={() => browser.detachPage(activePage.id)}
            >Détacher (2FA)</button>
          {/if}
          <button
            type="button"
            class="toolbar-btn primary"
            onclick={() => browser.call('browser.media.toggle_picker')}
          >Capturer des médias</button>
        {/if}
      </div>
    </header>

    {#if browser.snapshot?.flow.downloadRetryAvailable}
      <div class="transient-banner">
        <span>Téléchargements en attente</span>
        <button type="button" onclick={() => browser.call('browser.media.retry_downloads')}>
          Reprendre
        </button>
      </div>
    {/if}
    {#if pendingImport}
      <div class="transient-banner pending-import">
        <span>Reprise de l’import en attente</span>
        <button type="button" onclick={() => browser.call('browser.media.reverify')}>Vérifier</button>
        <button type="button" onclick={() => browser.call('browser.media.open_folder')}>Dossier</button>
        <button type="button" onclick={() => browser.call('browser.media.release_pending')}>Libérer</button>
        <button type="button" onclick={openInVisuals}>Ouvrir dans Visuels</button>
      </div>
    {/if}
    {#if browser.snapshot?.flow.importReport}
      <div class="transient-banner import-report">
        <span>Import terminé — médias ajoutés au projet</span>
        <button type="button" onclick={openMediaOrProject}>Voir les médias</button>
        <button type="button" onclick={openInVisuals}>Ouvrir dans Visuels</button>
        <button type="button" onclick={() => browser.call('browser.media.open_folder')}>Dossier</button>
      </div>
    {/if}
    {#if browser.snapshot?.flow.nativeNavigationReady === false && presentationPhase === 'visible'}
      <div class="fallback-nav">
        <button type="button" onclick={() => browser.call('browser.nav', { action: 'back' })}>Retour</button>
        <button type="button" onclick={() => browser.call('browser.nav', { action: 'forward' })}>Avancer</button>
        <button type="button" onclick={() => browser.call('browser.nav', { action: 'reload' })}>Recharger</button>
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
              <button type="button" class="btn sm primary" onclick={retryBrowserPresentation}>Relancer</button>
            {/if}
          </div>
        {/if}
      {:else if presentationPhase === 'error'}
        <div class="viewport-state nav-recovery-card" role="alert">
          <strong>La session navigateur s’est interrompue</strong>
          <p class="nav-recovery-sub">
            Tu peux relancer immédiatement cette session sans perdre ton projet.
          </p>
          <div class="nav-recovery-actions">
            <button type="button" class="btn sm primary" onclick={retryBrowserPresentation}>
              Relancer la session
            </button>
          </div>
          {#if presentationErrorRaw}
            <details class="nav-tech-details">
              <summary>Détails techniques</summary>
              <code class="mono">{presentationErrorRaw}</code>
            </details>
          {/if}
        </div>
      {:else if presentationPhase === 'hidden' && !overlayHidden}
        {#if showWarmTransitionOverlay}
          <div class="viewport-state">
            <span class="spinner"></span>
            <strong>{hiddenStateMessage}</strong>
            {#if hiddenRetrySuggested}
              <button type="button" class="btn sm primary" onclick={retryBrowserPresentation}>Relancer</button>
            {/if}
          </div>
        {/if}
      {:else if presentationPhase === 'hidden' && overlayHidden}
        <div class="viewport-state overlay-paused" aria-hidden="true"></div>
      {/if}
    </div>

    {#if dedupedFooterErrors.length > 0}
      <footer class="browser-error-footer">
        <span class="error-mark">!</span>
        <div class="error-list">
          {#each dedupedFooterErrors as error (error.key)}
            <span>{error.source} · {error.message}</span>
          {/each}
        </div>
        {#if browser.snapshot?.footerErrors.showRetryBrowser}
          <button type="button" onclick={() => browser.call('browser.errors.retry')}>Réessayer</button>
        {/if}
        <button type="button" onclick={() => browser.call('browser.errors.dismiss')}>Fermer</button>
      </footer>
    {/if}
  </div>

  {#if mode === 'dock' && browser.dockOverlayOpen}
    <button
      type="button"
      class="dock-scrim"
      aria-label="Fermer les sessions et onglets"
      onclick={() => browser.call('browser.dock_overlay.set', { open: false })}
    ></button>
    <aside class="dock-rail">
      <div class="dock-rail-head">
        <strong>Sessions et onglets</strong>
        <button type="button" onclick={() => browser.call('browser.dock_overlay.set', { open: false })}>×</button>
      </div>
      {#each browser.snapshot?.sessions ?? [] as session (session.id)}
        <button
          type="button"
          class="dock-page"
          onclick={() => { resetPhaseTimer(); browser.selectSession('session', session.id); }}
        >{session.name}</button>
      {/each}
      {#each visiblePages as page (page.id)}
        <button
          type="button"
          class="dock-page"
          onclick={() => { resetPhaseTimer(); browser.call('browser.page.activate', { pageId: page.id }); }}
        >{page.title || page.url}</button>
      {/each}
    </aside>
  {/if}

  {#if browser.mediaGalleryModal}
    <button
      type="button"
      class="media-modal-scrim"
      aria-label="Fermer la galerie médias"
      onclick={() => { browser.mediaGalleryModal = null; }}
    ></button>
    <div class="media-modal" role="dialog" aria-modal="true" aria-label="Médias du projet" tabindex="-1">
      <div class="media-modal-head">
        <strong>Médias du projet</strong>
        <button type="button" onclick={() => { browser.mediaGalleryModal = null; }}>×</button>
      </div>
      <div class="sec">Projet : {browser.mediaGalleryModal.projectId}</div>
      {#if browser.mediaGalleryModal.operationId}
        <div class="sec">Opération : {browser.mediaGalleryModal.operationId}</div>
      {/if}
    </div>
  {/if}
</section>

<style>
  .nav-recovery-card {
    max-width: 440px;
    padding: 20px 22px;
    border-radius: var(--radius-panel);
    background: var(--bg-panel);
    border: 1px solid var(--border-subtle);
    box-shadow: var(--shadow-island);
    text-align: center;
  }
  .nav-recovery-sub {
    margin: 4px 0 10px;
    font-size: 12px;
    color: var(--text-secondary);
    line-height: 1.45;
  }
  .nav-recovery-actions {
    display: flex;
    justify-content: center;
    gap: 8px;
  }
  .nav-tech-details {
    margin-top: 12px;
    padding-top: 8px;
    border-top: 1px solid var(--separator);
    font-size: 11px;
    color: var(--text-muted);
    text-align: left;
    width: 100%;
  }
  .nav-tech-details summary {
    cursor: pointer;
    user-select: none;
  }
  .nav-tech-details code {
    display: block;
    margin-top: 6px;
    padding: 7px 9px;
    border-radius: var(--radius-sm);
    background: var(--bg-code);
    color: var(--text-secondary);
    font-size: 10.5px;
    word-break: break-word;
  }
</style>
