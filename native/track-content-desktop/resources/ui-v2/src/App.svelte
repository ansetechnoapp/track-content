<script lang="ts">
  import { onMount } from 'svelte';
  import Tabstrip from './components/Tabstrip.svelte';
  import ActivityBar from './components/ActivityBar.svelte';
  import AsyncView from './components/AsyncView.svelte';
  import { app } from './lib/state.svelte';
  import { studio } from './lib/studio.svelte';
  import { skillsHub } from './lib/skillsHub.svelte';
  import { workspaceHub } from './lib/workspaceHub.svelte';
  import { workspaceLeases } from './lib/workspaceLeases.svelte';
  import { creatorsRadar } from './lib/creatorsRadar.svelte';
  import { ACTIVITY_DRAWER_ORDER } from './lib/activityBar';
  import { disposeUiStateSync, scheduleUiStateSync } from './lib/uiStateSync.svelte';

  const loadTitlebar = () => import('./components/Titlebar.svelte');
  const loadSidebar = () => import('./components/Sidebar.svelte');
  const loadWorkPanel = () => import('./components/WorkPanel.svelte');
  const loadPopoverHost = () => import('./components/PopoverHost.svelte');
  const loadJobsTrayPopover = () => import('./components/modals/JobsTrayPopover.svelte');
  const loadStudioMontage = () => import('./components/studio/StudioMontageView.svelte');
  const loadStudioMotion = () => import('./components/studio/motion-workspace/StudioMotionWorkspace.svelte');
  const loadStudioComparison = () => import('./components/studio/StudioComparisonView.svelte');
  const loadStudioTextAudio = () => import('./components/studio/text/StudioTextAudioView.svelte');
  const loadStudioAudio = () => import('./components/studio/audio/StudioAudioView.svelte');
  const loadStudioVisuals = () => import('./components/studio/visuals/StudioVisualsView.svelte');
  const loadStudioFrameReview = () => import('./components/studio/frame-review/StudioFrameReviewView.svelte');
  const loadStudioVideoReview = () => import('./components/studio/video-review/StudioVideoReviewView.svelte');
  const loadStudioCodeArtefacts = () => import('./components/studio/code-artefacts/StudioCodeArtefactsView.svelte');
  const loadPlannerCanvasScreen = () => import('./components/planner/PlannerCanvasScreen.svelte');
  const loadGovernanceScreen = () => import('./components/governance/GovernanceScreen.svelte');
  const loadSkillsHubScreen = () => import('./components/skills/SkillsHubScreen.svelte');
  const loadMotionScreen = () => import('./components/motion/MotionScreen.svelte');
  const loadProductionScreen = () => import('./components/production/ProductionScreen.svelte');
  const loadWorkspaceScreens = () => import('./components/screens/WorkspaceScreens.svelte');
  const loadNavigatorWorkspace = () => import('./components/browser/NavigatorWorkspace.svelte');
  const loadProjectCreateModal = () => import('./components/modals/ProjectCreateModal.svelte');
  const loadCommandPaletteModal = () => import('./components/modals/CommandPaletteModal.svelte');
  const loadWorkspaceHubModal = () => import('./components/modals/WorkspaceHubModal.svelte');
  const loadCreatorsVideoPlayer = () => import('./components/production/CreatorsVideoPlayerModal.svelte');
  const loadLibraryDrawer = () => import('./components/studio/LibraryDrawer.svelte');
  const loadExpandedPreviewModal = () => import('./components/studio/ExpandedPreviewModal.svelte');

  let cancelCodeArtefactsPrefetch: (() => void) | undefined;

  async function startProductionFromRadar(): Promise<void> {
    const video = creatorsRadar.activePlayerVideo;
    const channel = workspaceHub.activeChannel;
    if (!video || !channel) {
      app.notify('error', 'La vidéo ou la niche active est indisponible.');
      return;
    }

    try {
      const { production } = await import('./lib/production.svelte');
      if (!production.recipes.length) await production.bootstrap();
      const defaultIndex = channel.dna.defaultRecipeId
        ? production.recipes.findIndex((recipe) => recipe.id === channel.dna.defaultRecipeId)
        : -1;
      const recipeIndex = defaultIndex >= 0 ? defaultIndex : production.selectedRecipeIndex;
      if (production.recipes[recipeIndex]) production.selectRecipe(recipeIndex);
      production.brief = creatorsRadar.buildProductionBrief(
        video,
        creatorsRadar.activePatterns,
        channel.dna,
      );
      production.setStage(1);
      if (app.screen !== 'production') {
        app.openScreen('production');
        await new Promise<void>((resolve) => window.requestAnimationFrame(() => resolve()));
      }
      window.dispatchEvent(new Event('creators-radar-workshop'));
      creatorsRadar.closePlayer();
      app.notify('success', 'Référence chargée dans le brief de la nouvelle production.');
    } catch (error) {
      app.notify('error', error instanceof Error ? error.message : 'Impossible de préparer la production.');
    }
  }

  async function closeBrowserTransientState(): Promise<boolean> {
    try {
      const { browser } = await import('./lib/browser.svelte');
      if (browser.mediaGalleryModal) {
        browser.mediaGalleryModal = null;
        return true;
      }
      if (browser.dockOverlayOpen) {
        await browser.call('browser.dock_overlay.set', { open: false });
        return true;
      }
      if (browser.sessionMenuOpen || browser.openPageMenuId !== null) {
        browser.closeTransientMenus();
        return true;
      }
      return false;
    } catch (error) {
      console.error('Fermeture de l’état transitoire du navigateur impossible.', error);
      return false;
    }
  }

  $effect(() => {
    const pid = app.activeProject.projectId;
    let active = true;
    const timer = pid
      ? window.setTimeout(() => {
          void import('./lib/codeArtefactsStore.svelte')
            .then(({ codeArtefacts }) => {
              if (!active) return;
              cancelCodeArtefactsPrefetch = () => codeArtefacts.cancelPrefetch();
              codeArtefacts.prefetchProject(pid, 0);
            })
            .catch((error: unknown) => console.error('Chargement du magasin Code & Artefacts impossible.', error));
        }, 3_000)
      : undefined;

    return () => {
      active = false;
      if (timer !== undefined) window.clearTimeout(timer);
      cancelCodeArtefactsPrefetch?.();
      cancelCodeArtefactsPrefetch = undefined;
    };
  });

  $effect(() => scheduleUiStateSync());
  $effect(() => {
    if (app.data?.workspace) workspaceHub.hydrateFromBootstrap(app.data.workspace);
  });

  onMount(() => {
    void loadStudioMontage().catch((error: unknown) => console.error('Préchargement du montage impossible.', error));
    const prewarmTimer = window.setTimeout(() => {
      void loadStudioAudio().catch(() => undefined);
      void loadStudioTextAudio().catch(() => undefined);
      void loadStudioVisuals().catch(() => undefined);
      void loadProductionScreen().catch(() => undefined);
    }, 1500);
    app.init();
    studio.init();
    // Monté dès le démarrage : la resynchro ne dépend pas de l'ouverture d'une vue Studio.
    void import('./lib/studioLiveSync.svelte').catch((error: unknown) =>
      console.error('Initialisation de la synchro live impossible.', error),
    );
    let unlistenAgentControl = () => {};
    let disposed = false;
    void import('./lib/agentControlHandler')
      .then(({ initAgentControlHandler }) => {
        if (disposed) return;
        unlistenAgentControl = initAgentControlHandler();
      })
      .catch((error: unknown) => console.error('Initialisation du contrôle agent impossible.', error));
    const onCreatorsRadarProduce = () => void startProductionFromRadar();

    const onKeydown = async (event: KeyboardEvent) => {
      if (
        (event.ctrlKey || event.metaKey) &&
        (event.key === '+' || event.key === '=' || event.key === '-' || event.key === '_' || event.key === '0')
      ) {
        event.preventDefault();
        return;
      }
      if (workspaceHub.locked) return;
      if (event.key === 'Escape' && creatorsRadar.activePlayerVideo) {
        event.preventDefault();
        creatorsRadar.closePlayer();
        return;
      }
      if ((event.ctrlKey || event.metaKey) && !event.shiftKey && !event.altKey && event.key.toLowerCase() === 'j') {
        event.preventDefault();
        app.toggleWorkPanel();
        return;
      }
      if ((event.ctrlKey || event.metaKey) && !event.shiftKey && !event.altKey && event.key.toLowerCase() === 'k') {
        event.preventDefault();
        app.toggleCommandPalette();
        return;
      }

      const target = event.target as HTMLElement | null;
      const isEditable = Boolean(
        target &&
          (target.tagName === 'INPUT' ||
            target.tagName === 'TEXTAREA' ||
            target.tagName === 'SELECT' ||
            target.isContentEditable),
      );

      // Raccourcis Barre d'activité (AZERTY-safe via event.code : Ctrl+Maj+1..5 et Ctrl+Maj+B)
      if ((event.ctrlKey || event.metaKey) && event.shiftKey && !event.altKey && !isEditable) {
        const digitMatch = /^Digit([1-5])$/.exec(event.code);
        if (digitMatch) {
          const index = Number(digitMatch[1]) - 1;
          const targetDrawer = ACTIVITY_DRAWER_ORDER[index];
          if (targetDrawer) {
            event.preventDefault();
            app.selectActivityDrawer(targetDrawer, false);
            return;
          }
        }
        if (event.key.toLowerCase() === 'b') {
          event.preventDefault();
          app.toggleSidebar();
          return;
        }
      }

      if (event.key === 'Escape') {
        if (app.commandPaletteOpen) {
          app.closeCommandPalette();
        } else if (workspaceHub.modalOpen) {
          workspaceHub.closeModal();
        } else if (await closeBrowserTransientState()) {
          return;
        } else if (workspaceLeases.jobsTrayOpen) {
          workspaceLeases.closeJobsTray();
        } else if (app.popover) {
          app.closePopover();
        } else if (studio.expandedPreviewOpen) {
          studio.expandedPreviewOpen = false;
        } else if (studio.skillGuideModal) {
          studio.skillGuideModal = null;
        } else if (studio.skillEditModal) {
          studio.skillEditModal = null;
          skillsHub.pendingEditSection = null;
        } else if (studio.libraryDrawerOpen) {
          studio.libraryDrawerOpen = false;
        } else if (app.createModalOpen) {
          app.closeCreateModal();
        } else if (studio.nativeFullscreen) {
          void studio.setNativeFullscreen(false);
        }
      }
    };
    // Empêche WebView2 de zoomer la page entière lors d'un pincement trackpad ou Ctrl+molette hors timeline.
    const onWindowWheel = (event: WheelEvent) => {
      if (event.ctrlKey || event.metaKey) {
        event.preventDefault();
      }
    };
    window.addEventListener('keydown', onKeydown);
    window.addEventListener('wheel', onWindowWheel, { passive: false });
    window.addEventListener('creators-radar-produce', onCreatorsRadarProduce);
    return () => {
      disposed = true;
      window.clearTimeout(prewarmTimer);
      unlistenAgentControl();
      disposeUiStateSync();
      window.removeEventListener('keydown', onKeydown);
      window.removeEventListener('wheel', onWindowWheel);
      window.removeEventListener('creators-radar-produce', onCreatorsRadarProduce);
    };
  });
</script>

<AsyncView loader={loadTitlebar} />
<Tabstrip />

<div class="shell-body" class:has-activity-rail={app.activityBarPosition === 'side'}>
  {#if app.activityBarPosition === 'side'}
    <ActivityBar placement="side" />
  {/if}
  <AsyncView loader={loadSidebar} />

  <div class="workspace-area" class:dock-bottom={app.effectiveDock === 'bottom'}>
    <main
      class="central-stage"
      class:hidden-by-expanded={app.workPanelVisible && app.workPanelExpanded}
    >
      {#if !app.data}
        <div class="boot-center">Connexion au moteur Rust Track Content…</div>
      {:else if app.screen === 'editing_studio' && app.studioView === 'timeline'}
        <AsyncView loader={loadStudioMotion} />
      {:else if app.screen === 'editing_studio' && (app.studioView === 'montage_video' || app.studioView === 'rhythm')}
        <AsyncView
          loader={loadStudioMontage}
          props={{ mode: app.studioView === 'rhythm' ? 'rhythm' : 'montage' }}
        />
      {:else if app.screen === 'editing_studio' && app.studioView === 'reference_comparison'}
        <AsyncView loader={loadStudioComparison} />
      {:else if app.screen === 'editing_studio' && app.studioView === 'text_audio_workshop'}
        <AsyncView loader={loadStudioTextAudio} />
      {:else if app.screen === 'editing_studio' && app.studioView === 'audio_workshop'}
        <AsyncView loader={loadStudioAudio} />
      {:else if app.screen === 'editing_studio' && app.studioView === 'script_visuals'}
        <AsyncView loader={loadStudioVisuals} />
      {:else if app.screen === 'editing_studio' && app.studioView === 'frame_review'}
        <AsyncView loader={loadStudioFrameReview} />
      {:else if app.screen === 'editing_studio' && app.studioView === 'video_review'}
        <AsyncView loader={loadStudioVideoReview} />
      {:else if app.screen === 'editing_studio' && app.studioView === 'code_artefacts'}
        <AsyncView loader={loadStudioCodeArtefacts} />
      {:else if app.screen === 'planner_canvas'}
        <AsyncView loader={loadPlannerCanvasScreen} />
      {:else if app.screen === 'governance'}
        <AsyncView loader={loadGovernanceScreen} />
      {:else if app.screen === 'skills_hub'}
        <AsyncView loader={loadSkillsHubScreen} />
      {:else if app.screen === 'motion'}
        <AsyncView loader={loadMotionScreen} />
      {:else if app.screen === 'production'}
        <AsyncView loader={loadProductionScreen} />
      {:else if app.screen === 'browser'}
        <AsyncView loader={loadNavigatorWorkspace} props={{ mode: 'screen' }} />
      {:else}
        <AsyncView loader={loadWorkspaceScreens} />
      {/if}
    </main>

    {#if !app.isBrowser}
      <AsyncView loader={loadWorkPanel} />
    {/if}
  </div>
</div>

<AsyncView loader={loadPopoverHost} compact />
{#if workspaceLeases.jobsTrayOpen}
  <AsyncView loader={loadJobsTrayPopover} compact />
{/if}
{#if app.createModalOpen}
  <AsyncView loader={loadProjectCreateModal} compact />
{/if}
{#if app.commandPaletteOpen}
  <AsyncView loader={loadCommandPaletteModal} compact />
{/if}
{#if workspaceHub.modalOpen || workspaceHub.locked}
  <AsyncView loader={loadWorkspaceHubModal} compact />
{/if}
{#if app.isStudio && studio.libraryDrawerOpen}
  <AsyncView loader={loadLibraryDrawer} compact />
{/if}
{#if app.isStudio && studio.expandedPreviewOpen}
  <AsyncView loader={loadExpandedPreviewModal} compact />
{/if}
{#if creatorsRadar.activePlayerVideo && !workspaceHub.locked}
  <AsyncView loader={loadCreatorsVideoPlayer} compact />
{/if}

<!-- Toast d'action -->
{#if app.toast}
  <div class="toast {app.toast.kind}" role="status">
    <span>{app.toast.text}</span>
  </div>
{/if}

<style>
  .boot-center {
    flex: 1;
    display: grid;
    place-items: center;
    color: var(--text-secondary);
    font-size: 13px;
  }
</style>
