<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from '../../lib/state.svelte';
  import { studio } from '../../lib/studio.svelte';
  import { browser } from '../../lib/browser.svelte';
  import { navigatorActions } from '../../lib/navigatorActions.svelte';
  import { voiceStudio } from '../../lib/voiceStudio.svelte';
  import { workspaceHub } from '../../lib/workspaceHub.svelte';
  import { workspaceLayout } from '../../lib/workspaceLayout.svelte';
  import { creatorsRadar } from '../../lib/creatorsRadar.svelte';
  import { codeArtefacts } from '../../lib/codeArtefactsStore.svelte';
  import { floatingRectsOver, watchFloatingSurfaces } from '../../lib/viewportOcclusion';
  import NavigatorRail from './NavigatorRail.svelte';
  import NavigatorActions from './NavigatorActions.svelte';
  import '../../styles/navigator-workspace.css';
  import type { BrowserViewportRect } from '../../lib/types';

  let { mode = 'screen' }: { mode?: 'screen' | 'dock' } = $props();

  let viewportSlot: HTMLDivElement;
  let observer: ResizeObserver | null = null;
  let rectBeforeResize: BrowserViewportRect | null = null;
  let phaseSinceMs = $state(Date.now());
  let lastObservedPhase = '';
  let nowMs = $state(Date.now());

  const visiblePages = $derived(navigatorActions.visiblePages);
  const pendingImport = $derived(navigatorActions.pendingImport);
  const failedCount = $derived(navigatorActions.importReportFailedCount);
  const savedCount = $derived(navigatorActions.importReportSavedCount);

  const studioModalOverlayActive = $derived(
    app.isStudio &&
      (studio.libraryDrawerOpen ||
        studio.expandedPreviewOpen ||
        studio.skillGuideModal !== null ||
        studio.skillEditModal !== null),
  );

  // Fenêtres modales seulement : les surfaces flottantes sont découpées dans la
  // page par `viewportOcclusion.ts` et laissent le navigateur visible.
  const externalOverlayActive = $derived(
    voiceStudio.labOpen ||
      app.createModalOpen ||
      app.commandPaletteOpen ||
      workspaceHub.modalOpen ||
      workspaceHub.locked ||
      creatorsRadar.activePlayerVideo !== null ||
      studioModalOverlayActive ||
      codeArtefacts.pendingDeletePaths.length > 0 ||
      workspaceLayout.panelResizing ||
      (mode === 'screen' && app.workPanelExpanded),
  );

  // Un menu qui couvre presque toute la page la masque côté hôte : ne pas annoncer une panne.
  let floatingSurfaceOpen = $state(false);
  const overlayHidden = $derived(
    browser.overlayOccluding || externalOverlayActive || floatingSurfaceOpen,
  );
  const presentationPhase = $derived(browser.snapshot?.flow.presentationPhase ?? 'hidden');
  const presentationErrorRaw = $derived((browser.snapshot?.flow.presentationError ?? '').trim());
  const phaseElapsedMs = $derived(Math.max(0, nowMs - phaseSinceMs));

  const dedupedFooterErrors = $derived.by(() => {
    const raw = browser.snapshot?.footerErrors.messages ?? [];
    const seen = new Set<string>();
    const out: typeof raw = [];
    for (const item of raw) {
      const msg = (item.message || '').trim();
      if (!msg) continue;
      if (
        presentationPhase === 'error' &&
        presentationErrorRaw &&
        (msg === presentationErrorRaw || presentationErrorRaw.includes(msg))
      ) {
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
    if (!isRouteAllowed) {
      browser.releaseViewport(mode);
      return;
    }
    // Pendant un redimensionnement, la page reste masquée à son ancienne taille :
    // Chromium ne reçoit qu’un seul rectangle, au relâchement.
    const rect = workspaceLayout.panelResizing
      ? (rectBeforeResize ??= rectFromSlot())
      : rectFromSlot();
    if (!workspaceLayout.panelResizing) rectBeforeResize = null;
    const occlusions = rect ? floatingRectsOver(rect) : [];
    floatingSurfaceOpen = occlusions.length > 0;
    browser.syncViewport(mode, rect, externalOverlayActive, occlusions);
  }

  onMount(() => {
    if (viewportSlot) {
      observer = new ResizeObserver(syncViewport);
      observer.observe(viewportSlot);
    }
    // Un clic dans la page Chromium n’atteint pas l’interface : la perte de focus
    // ferme les menus, comme dans une application native.
    const onWindowBlur = () => {
      app.closePopover();
      workspaceLayout.closeContextMenu();
    };
    const stopWatching = watchFloatingSurfaces(syncViewport);
    window.addEventListener('resize', syncViewport);
    window.visualViewport?.addEventListener('resize', syncViewport);
    window.addEventListener('blur', onWindowBlur);
    void browser.refresh();
    syncViewport();
    return () => {
      observer?.disconnect();
      window.removeEventListener('resize', syncViewport);
      window.visualViewport?.removeEventListener('resize', syncViewport);
      window.removeEventListener('blur', onWindowBlur);
      stopWatching();
      browser.releaseViewport(mode);
    };
  });

  // Suivi réactif de la phase de présentation (alimenté par le push `browser.state.updated`).
  $effect(() => {
    const phase = presentationPhase;
    if (phase !== lastObservedPhase) {
      lastObservedPhase = phase;
      const now = Date.now();
      phaseSinceMs = now;
      nowMs = now;
    }
  });

  // Minuterie active uniquement hors phase `visible` : 0 timer et 0 polling RPC en régime permanent.
  $effect(() => {
    if (presentationPhase === 'visible') return;
    nowMs = Date.now();
    let ticks = 0;
    const timer = window.setInterval(() => {
      nowMs = Date.now();
      ticks += 1;
      if (ticks % 3 === 0 && !overlayHidden) {
        void browser.refresh();
      }
    }, 500);
    return () => window.clearInterval(timer);
  });

  $effect(() => {
    app.screen;
    app.sidebarOpen;
    app.createModalOpen;
    app.commandPaletteOpen;
    workspaceHub.modalOpen;
    workspaceHub.locked;
    creatorsRadar.activePlayerVideo;
    app.workPanelVisible;
    app.workPanelActiveTab;
    app.workPanelExpanded;
    app.workPanelWidth;
    app.workPanelHeight;
    app.workPanelDock;
    workspaceLayout.panelResizing;
    studioModalOverlayActive;
    browser.overlayOccluding;
    browser.snapshot?.railCollapsed;
    voiceStudio.labOpen;
    codeArtefacts.pendingDeletePaths.length;
    syncViewport();
  });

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
    {#if mode === 'dock'}
      <header class="navigator-toolbar">
        <NavigatorActions variant="dock" />
      </header>
    {/if}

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
    {#if navigatorActions.importReportVisible}
      <div class="transient-banner import-report">
        <span>
          {failedCount > 0
            ? `${savedCount > 0 ? 'Import partiel' : 'Import échoué'} — ${failedCount} média(s) en échec`
            : `Import terminé — ${savedCount} média(s) dans le projet`}
        </span>
        {#if failedCount > 0}
          <button type="button" onclick={() => browser.call('browser.media.retry_failures')}>
            Réessayer les échecs
          </button>
        {/if}
        <button type="button" onclick={openInVisuals}>Ouvrir dans Visuels</button>
        <button type="button" onclick={() => browser.call('browser.media.open_folder')}>Dossier</button>
        <button type="button" class="banner-close" onclick={() => navigatorActions.dismissImportReport()}>
          Fermer
        </button>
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
      class:cef-visible={presentationPhase === 'visible' && !externalOverlayActive && !browser.overlayOccluding}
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
              <button type="button" class="btn sm primary" onclick={retryBrowserPresentation}>
                Relancer
              </button>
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
              <button type="button" class="btn sm primary" onclick={retryBrowserPresentation}>
                Relancer
              </button>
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
            <span>{error.message}</span>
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
        <button
          type="button"
          onclick={() => browser.call('browser.dock_overlay.set', { open: false })}
        >
          ×
        </button>
      </div>
      {#each browser.snapshot?.sessions ?? [] as session (session.id)}
        <button
          type="button"
          class="dock-page"
          onclick={() => {
            resetPhaseTimer();
            browser.selectSession('session', session.id);
          }}
        >
          {session.name}
        </button>
      {/each}
      {#each visiblePages as page (page.id)}
        <button
          type="button"
          class="dock-page"
          onclick={() => {
            resetPhaseTimer();
            browser.call('browser.page.activate', { pageId: page.id });
          }}
        >
          {page.title || page.url}
        </button>
      {/each}
    </aside>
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
