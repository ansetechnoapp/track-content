<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import VideoReviewStage from './VideoReviewStage.svelte';
  import VideoReviewCommentsPanel from './VideoReviewCommentsPanel.svelte';
  import VideoReviewModals from './VideoReviewModals.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { videoReview } from '../../../lib/videoReviewStore.svelte';
  import {
    nextCommentsModeOnTierChange,
    resolveCommentsRevealAction,
    resolveVideoReviewEscapeAction,
    resolveVideoReviewLayout,
    shouldStartLiveSync,
    VIDEO_REVIEW_UI_THRESHOLDS,
    type VideoReviewCommentsMode,
  } from '../../../lib/videoReviewUiLogic';
  import '../../../styles/studio-video-review.css';

  let width = $state(0);
  let panelOverride = $state<number | null>(null);
  let drag = $state<{ startX: number; startWidth: number } | null>(null);
  let commentsMode = $state<VideoReviewCommentsMode>('auto');

  const layout = $derived(
    resolveVideoReviewLayout({
      width,
      panelOverride,
      commentsMode,
      stageFullscreen: videoReview.stageFullscreen,
    }),
  );

  function toggleCommentsPanel(): void {
    commentsMode = layout.commentsVisible ? 'closed' : 'open';
  }

  function ensureCommentsVisible(): void {
    const action = resolveCommentsRevealAction({
      stageFullscreen: videoReview.stageFullscreen,
      commentsVisible: layout.commentsVisible,
    });
    if (action === 'open_fullscreen_drawer') {
      videoReview.fullscreenDrawerOpen = true;
    } else if (action === 'open_comments_panel') {
      commentsMode = 'open';
    }
  }

  function canUseAnnotationShortcuts(): boolean {
    if (!videoReview.hasActiveSource) return false;
    return videoReview.sourceMode === 'live' || videoReview.compareMode === 'single';
  }

  // Repasse en mode 'auto' au franchissement du seuil 840 px pour éviter qu'un panneau ouvert reste collant.
  let prevDrawerTier: boolean | null = null;
  $effect(() => {
    const tier = layout.isDrawerTier;
    const next = nextCommentsModeOnTierChange(prevDrawerTier, tier, commentsMode);
    if (next !== commentsMode) commentsMode = next;
    prevDrawerTier = tier;
  });

  // Synchronise la revue live (commentaires, brouillon, preuves) quand projet ou chronologie active change.
  let lastSyncedKey = '';
  let inFlightKey = '';
  $effect(() => {
    const mode = videoReview.sourceMode;
    const projectId = videoReview.projectId;
    const activeCompId = studio.activeComp?.composition_id ?? '';
    if (mode !== 'live') {
      lastSyncedKey = '';
      inFlightKey = '';
      return;
    }
    const syncKey = shouldStartLiveSync({
      sourceMode: mode,
      projectId,
      compositionId: activeCompId,
      lastSyncedKey,
      inFlightKey,
    });
    if (!syncKey) return;
    inFlightKey = syncKey;
    untrack(() => {
      if (videoReview.liveCompositionId && videoReview.liveCompositionId !== activeCompId) {
        if (videoReview.composing || videoReview.draftDirty) {
          videoReview.suspendComposerForSwitch();
        }
        videoReview.selectedCommentId = null;
        videoReview.correctionReview = null;
      }
      void videoReview.loadLiveReview(activeCompId).then((ok) => {
        if (inFlightKey === syncKey) inFlightKey = '';
        if (ok) lastSyncedKey = syncKey;
      });
    });
  });

  // Auto-ouvre le panneau Commentaires (docké, tiroir ou plein écran) lors d'une nouvelle remarque ou sélection de marqueur.
  let prevComposing = false;
  let prevSelectedId: string | null = null;
  $effect(() => {
    const composing = videoReview.composing;
    const selectedId = videoReview.selectedCommentId;
    const openedComposer = composing && !prevComposing;
    const pickedComment = selectedId !== null && selectedId !== prevSelectedId;
    prevComposing = composing;
    prevSelectedId = selectedId;
    if (openedComposer || pickedComment) {
      untrack(() => ensureCommentsVisible());
    }
  });

  function isTextField(target: EventTarget | null): boolean {
    const element = target as HTMLElement | null;
    if (!element) return false;
    if (element.isContentEditable) return true;
    return ['INPUT', 'TEXTAREA', 'SELECT'].includes(element.tagName);
  }

  function onKeydown(event: KeyboardEvent): void {
    if (event.defaultPrevented) return;
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    if (isTextField(event.target)) return;
    switch (event.key) {
      case ' ':
        event.preventDefault();
        videoReview.togglePlay();
        break;
      case 'Home':
        event.preventDefault();
        videoReview.goFirst();
        break;
      case 'End':
        event.preventDefault();
        videoReview.goLast();
        break;
      case 'ArrowLeft':
        event.preventDefault();
        if (event.shiftKey) videoReview.seekSeconds(videoReview.effectiveTimeSeconds - 1);
        else videoReview.step(-1);
        break;
      case 'ArrowRight':
        event.preventDefault();
        if (event.shiftKey) videoReview.seekSeconds(videoReview.effectiveTimeSeconds + 1);
        else videoReview.step(1);
        break;
      case 'c':
      case 'C':
        event.preventDefault();
        videoReview.beginComment();
        ensureCommentsVisible();
        break;
      case 'v':
      case 'V':
        if (!videoReview.hasActiveSource) return;
        event.preventDefault();
        if (!videoReview.composing) videoReview.beginComment();
        ensureCommentsVisible();
        videoReview.voiceDictationNonce += 1;
        break;
      case 'Escape': {
        const esc = resolveVideoReviewEscapeAction({
          annotationTool: videoReview.annotationTool,
          stageFullscreen: videoReview.stageFullscreen,
          fullscreenDrawerOpen: videoReview.fullscreenDrawerOpen,
          drawerOpen: layout.drawerOpen,
        });
        if (esc === 'clear_annotation_tool') {
          event.preventDefault();
          videoReview.setAnnotationTool('none');
        } else if (esc === 'close_fullscreen_drawer') {
          event.preventDefault();
          videoReview.fullscreenDrawerOpen = false;
        } else if (esc === 'close_drawer') {
          event.preventDefault();
          commentsMode = 'closed';
        } else if (esc === 'exit_fullscreen') {
          event.preventDefault();
          videoReview.setStageFullscreen(false);
        }
        break;
      }
      case 'f':
      case 'F':
        event.preventDefault();
        videoReview.toggleStageFullscreen();
        break;
      case 'm':
      case 'M':
        event.preventDefault();
        videoReview.toggleMuted();
        break;
      case 'j':
      case 'J':
        event.preventDefault();
        videoReview.shuttleReverse();
        break;
      case 'k':
      case 'K':
        event.preventDefault();
        videoReview.shuttleStop();
        break;
      case 'l':
      case 'L':
        event.preventDefault();
        videoReview.shuttleForward();
        break;
      case '1':
        if (!canUseAnnotationShortcuts()) return;
        event.preventDefault();
        videoReview.setAnnotationTool('pin');
        break;
      case '2':
        if (!canUseAnnotationShortcuts()) return;
        event.preventDefault();
        videoReview.setAnnotationTool('arrow');
        break;
      case '3':
        if (!canUseAnnotationShortcuts()) return;
        event.preventDefault();
        videoReview.setAnnotationTool('box');
        break;
      case '4':
        if (!canUseAnnotationShortcuts()) return;
        event.preventDefault();
        videoReview.setAnnotationTool('circle');
        break;
      case '5':
        if (!canUseAnnotationShortcuts()) return;
        event.preventDefault();
        videoReview.setAnnotationTool('freehand');
        break;
      case 'i':
      case 'I':
        event.preventDefault();
        videoReview.beginComment();
        ensureCommentsVisible();
        break;
      case 'o':
      case 'O':
        event.preventDefault();
        videoReview.draftEndTimestampUs = Math.round(videoReview.effectiveTimeSeconds * 1_000_000);
        ensureCommentsVisible();
        break;
      default:
        break;
    }
  }

  function startDrag(event: PointerEvent): void {
    drag = { startX: event.clientX, startWidth: layout.panelWidth };
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  }

  function moveDrag(event: PointerEvent): void {
    if (!drag) return;
    const next = drag.startWidth - (event.clientX - drag.startX);
    panelOverride = Math.min(
      Math.max(next, VIDEO_REVIEW_UI_THRESHOLDS.panelMinWidth),
      layout.maximumPanelWidth,
    );
  }

  function endDrag(): void {
    drag = null;
  }

  onMount(() => {
    window.addEventListener('keydown', onKeydown);
    const dispose = videoReview.init();
    return () => {
      window.removeEventListener('keydown', onKeydown);
      dispose();
    };
  });
</script>

<div class="video-review-root" bind:clientWidth={width}>
  <div class="vr-columns">
    <div
      class="vr-column-stage"
      style={layout.dockedOpen && !videoReview.stageFullscreen && width > 0
        ? `width:${layout.stageWidth}px`
        : 'flex: 1 1 auto;'}
    >
      <VideoReviewStage
        commentsOpen={layout.commentsVisible}
        commentsIsDrawer={layout.isDrawerTier}
        onToggleComments={toggleCommentsPanel}
      />
    </div>

    {#if layout.dockedOpen && !videoReview.stageFullscreen}
      <div
        class="vr-splitter"
        role="separator"
        aria-orientation="vertical"
        aria-label="Redimensionner la largeur des commentaires"
        title="Glisser pour redimensionner · Double-clic pour réinitialiser"
        onpointerdown={startDrag}
        onpointermove={moveDrag}
        onpointerup={endDrag}
        onpointercancel={endDrag}
        ondblclick={() => (panelOverride = null)}
      ></div>
      <div class="vr-column-review" style={`width:${layout.panelWidth}px`}>
        <VideoReviewCommentsPanel />
      </div>
    {/if}
  </div>

  {#if layout.drawerOpen && !videoReview.stageFullscreen}
    <button
      type="button"
      class="vr-drawer-scrim"
      aria-label="Fermer le panneau Commentaires"
      onclick={() => (commentsMode = 'closed')}
    ></button>
    <aside
      class="vr-drawer-panel"
      class:is-full={layout.isFullOverlayTier}
      aria-label="Commentaires"
    >
      <VideoReviewCommentsPanel
        isDrawer={true}
        isFullOverlay={layout.isFullOverlayTier}
        onClose={() => (commentsMode = 'closed')}
      />
    </aside>
  {/if}

  <VideoReviewModals />
</div>

<style>
  .video-review-root {
    position: relative;
    height: 100%;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: var(--bg-app);
    color: var(--text-primary);
    overflow: hidden;
  }
  .vr-columns {
    flex: 1;
    min-height: 0;
    display: flex;
    align-items: stretch;
    gap: 0;
  }
  .vr-column-stage,
  .vr-column-review {
    display: flex;
    min-height: 0;
    min-width: 0;
    flex: 0 0 auto;
  }
  .vr-splitter {
    flex: 0 0 8px;
    width: 8px;
    cursor: col-resize;
    background: transparent;
    transition: background 0.14s var(--ease-smooth);
  }
  .vr-splitter:hover,
  .vr-splitter:active {
    background: var(--accent-soft);
  }
  .vr-drawer-scrim {
    position: absolute;
    inset: 0;
    z-index: 30;
    border: none;
    padding: 0;
    background: color-mix(in srgb, var(--bg-app) 45%, transparent);
    backdrop-filter: blur(1px);
    cursor: default;
  }
  .vr-drawer-panel {
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    width: min(370px, 92%);
    z-index: 35;
    display: flex;
    min-height: 0;
    box-shadow: var(--shadow-floating);
    border-radius: var(--radius-panel);
    animation: vr-drawer-in 0.16s var(--ease-smooth);
  }
  .vr-drawer-panel.is-full {
    left: 0;
    width: 100%;
  }
  @keyframes vr-drawer-in {
    from {
      opacity: 0;
      transform: translateX(14px);
    }
    to {
      opacity: 1;
      transform: translateX(0);
    }
  }
</style>
