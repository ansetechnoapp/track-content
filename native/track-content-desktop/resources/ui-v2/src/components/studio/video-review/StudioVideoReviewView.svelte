<script lang="ts">
  import { onMount } from 'svelte';
  import VideoReviewStage from './VideoReviewStage.svelte';
  import VideoReviewCommentsPanel from './VideoReviewCommentsPanel.svelte';
  import VideoReviewModals from './VideoReviewModals.svelte';
  import { videoReview } from '../../../lib/videoReviewStore.svelte';
  import { VIDEO_REVIEW_COLUMNS_MIN_WIDTH, VIDEO_REVIEW_LAYOUT } from '../../../lib/catalog';
  import '../../../styles/studio-video-review.css';

  let width = $state(0);
  let height = $state(0);
  let panelOverride = $state<number | null>(null);
  let drag = $state<{ startX: number; startWidth: number } | null>(null);

  const stacked = $derived(width > 0 && width < VIDEO_REVIEW_COLUMNS_MIN_WIDTH);

  /** `panel_resize::maximum_panel_width` puis bornes `220..500 px`. */
  const maximumPanelWidth = $derived(
    Math.max(
      VIDEO_REVIEW_LAYOUT.panelMinWidth,
      Math.min(
        VIDEO_REVIEW_LAYOUT.panelMaxWidth,
        width - VIDEO_REVIEW_LAYOUT.stageMinWidth - VIDEO_REVIEW_LAYOUT.splitterWidth,
      ),
    ),
  );

  /** Largeur automatique : `320..400 px` sous 1100 px, `500 px` au-dessus. */
  const automaticPanelWidth = $derived(
    width < VIDEO_REVIEW_LAYOUT.wideMinWidth
      ? Math.min(
          VIDEO_REVIEW_LAYOUT.automaticPanelMax,
          Math.max(VIDEO_REVIEW_LAYOUT.automaticPanelMin, width * 0.42),
        )
      : VIDEO_REVIEW_LAYOUT.panelMaxWidth,
  );

  const panelWidth = $derived(
    Math.min(
      Math.max(panelOverride ?? automaticPanelWidth, VIDEO_REVIEW_LAYOUT.panelMinWidth),
      maximumPanelWidth,
    ),
  );

  const stageWidth = $derived(
    Math.max(
      VIDEO_REVIEW_LAYOUT.stageMinWidth,
      width - panelWidth - VIDEO_REVIEW_LAYOUT.splitterWidth,
    ),
  );

  const stackedStageHeight = $derived(
    Math.round(
      Math.min(
        VIDEO_REVIEW_LAYOUT.stackedStageMaxHeight,
        Math.max(VIDEO_REVIEW_LAYOUT.stackedStageMinHeight, height * 0.62),
      ),
    ),
  );

  const stackedPanelHeight = $derived(
    Math.round(
      Math.min(
        VIDEO_REVIEW_LAYOUT.stackedPanelMaxHeight,
        Math.max(VIDEO_REVIEW_LAYOUT.stackedPanelMinHeight, height * 0.62),
      ),
    ),
  );

  function isTextField(target: EventTarget | null): boolean {
    const element = target as HTMLElement | null;
    if (!element) return false;
    if (element.isContentEditable) return true;
    return ['INPUT', 'TEXTAREA', 'SELECT'].includes(element.tagName);
  }

  function onKeydown(event: KeyboardEvent): void {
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
        break;
      case 'Escape':
        if (videoReview.stageFullscreen) {
          event.preventDefault();
          videoReview.setStageFullscreen(false);
        } else if (videoReview.annotationTool !== 'none') {
          event.preventDefault();
          videoReview.setAnnotationTool('none');
        }
        break;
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
        event.preventDefault();
        videoReview.setAnnotationTool('pin');
        break;
      case '2':
        event.preventDefault();
        videoReview.setAnnotationTool('arrow');
        break;
      case '3':
        event.preventDefault();
        videoReview.setAnnotationTool('box');
        break;
      case '4':
        event.preventDefault();
        videoReview.setAnnotationTool('circle');
        break;
      case '5':
        event.preventDefault();
        videoReview.setAnnotationTool('freehand');
        break;
      case 'i':
      case 'I':
        event.preventDefault();
        videoReview.beginComment();
        break;
      case 'o':
      case 'O':
        event.preventDefault();
        videoReview.draftEndTimestampUs = Math.round(videoReview.effectiveTimeSeconds * 1_000_000);
        break;
      default:
        break;
    }
  }

  function startDrag(event: PointerEvent): void {
    drag = { startX: event.clientX, startWidth: panelWidth };
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  }

  function moveDrag(event: PointerEvent): void {
    if (!drag) return;
    const next = drag.startWidth - (event.clientX - drag.startX);
    panelOverride = Math.min(
      Math.max(next, VIDEO_REVIEW_LAYOUT.panelMinWidth),
      maximumPanelWidth,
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

<div class="video-review-root" bind:clientWidth={width} bind:clientHeight={height}>
  {#if stacked}
    <div class="vr-stack">
      <VideoReviewStage height={stackedStageHeight} />
      <div class="vr-stack-panel" style={`height:${stackedPanelHeight}px`}>
        <VideoReviewCommentsPanel />
      </div>
    </div>
  {:else}
    <div class="vr-columns">
      <div class="vr-column-stage" style={`width:${stageWidth}px`}>
        <VideoReviewStage />
      </div>
      <div
        class="vr-splitter"
        role="separator"
        aria-orientation="vertical"
        aria-label="Redimensionner la largeur de la revue"
        title="Glisser vers la droite réduit la liste des rendus; vers la gauche, l’élargit."
        onpointerdown={startDrag}
        onpointermove={moveDrag}
        onpointerup={endDrag}
        onpointercancel={endDrag}
      ></div>
      <div class="vr-column-review" style={`width:${panelWidth}px`}>
        <VideoReviewCommentsPanel />
      </div>
    </div>
  {/if}
  <VideoReviewModals />
</div>

<style>
  .video-review-root {
    height: 100%;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: var(--bg-app);
    color: var(--text-primary);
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
  }
  .vr-column-stage {
    flex: 0 0 auto;
  }
  .vr-column-review {
    flex: 0 0 auto;
  }
  .vr-splitter {
    flex: 0 0 8px;
    width: 8px;
    cursor: col-resize;
    background: transparent;
  }
  .vr-splitter:hover,
  .vr-splitter:active {
    background: var(--accent);
    opacity: 0.35;
  }
  .vr-stack {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .vr-stack-panel {
    display: flex;
    min-height: 320px;
  }
</style>
