<script lang="ts">
  import { onMount } from 'svelte';
  import { initAgentControlHandler } from './lib/agentControlHandler';
  import Titlebar from './components/Titlebar.svelte';
  import Tabstrip from './components/Tabstrip.svelte';
  import ActivityBar from './components/ActivityBar.svelte';
  import Sidebar from './components/Sidebar.svelte';
  import WorkPanel from './components/WorkPanel.svelte';
  import PopoverHost from './components/PopoverHost.svelte';
  import ProjectCreateModal from './components/modals/ProjectCreateModal.svelte';
  import CommandPaletteModal from './components/modals/CommandPaletteModal.svelte';
  import LibraryDrawer from './components/studio/LibraryDrawer.svelte';
  import ExpandedPreviewModal from './components/studio/ExpandedPreviewModal.svelte';
  import StudioMontageView from './components/studio/StudioMontageView.svelte';
  import StudioMotionWorkspace from './components/studio/motion-workspace/StudioMotionWorkspace.svelte';
  import StudioComparisonView from './components/studio/StudioComparisonView.svelte';
  import StudioTextAudioView from './components/studio/text/StudioTextAudioView.svelte';
  import StudioAudioView from './components/studio/audio/StudioAudioView.svelte';
  import StudioVisualsView from './components/studio/visuals/StudioVisualsView.svelte';
  import StudioFrameReviewView from './components/studio/frame-review/StudioFrameReviewView.svelte';
  import StudioVideoReviewView from './components/studio/video-review/StudioVideoReviewView.svelte';
  import StudioCodeArtefactsView from './components/studio/code-artefacts/StudioCodeArtefactsView.svelte';
  import MotionScreen from './components/motion/MotionScreen.svelte';
  import ProductionScreen from './components/production/ProductionScreen.svelte';
  import WorkspaceScreens from './components/screens/WorkspaceScreens.svelte';
  import NavigatorWorkspace from './components/browser/NavigatorWorkspace.svelte';
  import HyperframesStudioWorkspace from './components/hyperframes/HyperframesStudioWorkspace.svelte';
  import { app } from './lib/state.svelte';
  import { studio } from './lib/studio.svelte';
  import { browser } from './lib/browser.svelte';
  import { codeArtefacts } from './lib/codeArtefactsStore.svelte';
  import { ACTIVITY_DRAWER_ORDER } from './lib/activityBar';
  import { disposeUiStateSync, scheduleUiStateSync } from './lib/uiStateSync.svelte';

  $effect(() => {
    const pid = app.activeProject.projectId;
    if (pid) {
      codeArtefacts.prefetchProject(pid, 3_000);
    } else {
      codeArtefacts.cancelPrefetch();
    }
  });

  $effect(() => scheduleUiStateSync());

  onMount(() => {
    app.init();
    studio.init();
    const unlistenAgentControl = initAgentControlHandler();

    const onKeydown = (event: KeyboardEvent) => {
      if (
        (event.ctrlKey || event.metaKey) &&
        (event.key === '+' || event.key === '=' || event.key === '-' || event.key === '_' || event.key === '0')
      ) {
        event.preventDefault();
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
        } else if (browser.mediaGalleryModal) {
          browser.mediaGalleryModal = null;
        } else if (browser.dockOverlayOpen) {
          browser.call('browser.dock_overlay.set', { open: false });
        } else if (browser.sessionMenuOpen || browser.openPageMenuId !== null) {
          browser.closeTransientMenus();
        } else if (app.popover) {
          app.closePopover();
        } else if (studio.expandedPreviewOpen) {
          studio.expandedPreviewOpen = false;
        } else if (studio.skillGuideModal) {
          studio.skillGuideModal = null;
        } else if (studio.skillEditModal) {
          studio.skillEditModal = null;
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
    return () => {
      unlistenAgentControl();
      disposeUiStateSync();
      codeArtefacts.cancelPrefetch();
      window.removeEventListener('keydown', onKeydown);
      window.removeEventListener('wheel', onWindowWheel);
    };
  });
</script>

<Titlebar />
<Tabstrip />

<div class="shell-body" class:has-activity-rail={app.activityBarPosition === 'side'}>
  {#if app.activityBarPosition === 'side'}
    <ActivityBar placement="side" />
  {/if}
  <Sidebar />

  <div class="workspace-area" class:dock-bottom={app.effectiveDock === 'bottom'}>
    <main
      class="central-stage"
      class:hidden-by-expanded={app.workPanelVisible && app.workPanelExpanded}
    >
      {#if !app.data}
        <div class="boot-center">Connexion au moteur Rust Track Content…</div>
      {:else if app.screen === 'editing_studio' && app.studioView === 'timeline'}
        <StudioMotionWorkspace />
      {:else if app.screen === 'editing_studio' && (app.studioView === 'montage_video' || app.studioView === 'rhythm')}
        <StudioMontageView mode={app.studioView === 'rhythm' ? 'rhythm' : 'montage'} />
      {:else if app.screen === 'editing_studio' && app.studioView === 'reference_comparison'}
        <StudioComparisonView />
      {:else if app.screen === 'editing_studio' && app.studioView === 'text_audio_workshop'}
        <StudioTextAudioView />
      {:else if app.screen === 'editing_studio' && app.studioView === 'audio_workshop'}
        <StudioAudioView />
      {:else if app.screen === 'editing_studio' && app.studioView === 'script_visuals'}
        <StudioVisualsView />
      {:else if app.screen === 'editing_studio' && app.studioView === 'frame_review'}
        <StudioFrameReviewView />
      {:else if app.screen === 'editing_studio' && app.studioView === 'video_review'}
        <StudioVideoReviewView />
      {:else if app.screen === 'editing_studio' && app.studioView === 'code_artefacts'}
        <StudioCodeArtefactsView />
      {:else if app.screen === 'motion'}
        <MotionScreen />
      {:else if app.screen === 'production'}
        <ProductionScreen />
      {:else if app.screen === 'browser'}
        <NavigatorWorkspace mode="screen" />
      {:else if app.screen === 'hyperframes_studio'}
        <HyperframesStudioWorkspace />
      {:else}
        <WorkspaceScreens />
      {/if}
    </main>

    {#if !app.isBrowser}
      <WorkPanel />
    {/if}
  </div>
</div>

<PopoverHost />
<ProjectCreateModal />
<CommandPaletteModal />
{#if app.isStudio}
  <LibraryDrawer />
  <ExpandedPreviewModal />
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
