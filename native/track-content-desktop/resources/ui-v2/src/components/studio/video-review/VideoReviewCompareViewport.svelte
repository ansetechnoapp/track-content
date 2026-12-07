<script lang="ts">
  import Icon from '../../Icon.svelte';
  import { bridge } from '../../../lib/ipc';
  import { videoReview } from '../../../lib/videoReviewStore.svelte';
  import VideoReviewAnnotationLayer from './VideoReviewAnnotationLayer.svelte';

  let {
    videoEl = $bindable<HTMLVideoElement | null>(null),
    mediaError = null,
    onLoadedMetadata,
    onTimeUpdate,
    onSeeked,
    onPlay,
    onPause,
    onEnded,
    onError,
  }: {
    videoEl: HTMLVideoElement | null;
    mediaError?: string | null;
    onLoadedMetadata: () => void;
    onTimeUpdate: () => void;
    onSeeked: () => void;
    onPlay: () => void;
    onPause: () => void;
    onEnded: () => void;
    onError: () => void;
  } = $props();

  let compareVideoEl = $state<HTMLVideoElement | null>(null);
  let wipeWrapEl = $state<HTMLDivElement | null>(null);
  let vpWidth = $state(0);
  let vpHeight = $state(0);
  let wiping = $state(false);

  const mediaUrl = $derived(
    videoReview.storagePath ? bridge.mediaUrl(videoReview.storagePath) : '',
  );
  const compareVersion = $derived(videoReview.compareVersion);
  const compareMediaUrl = $derived(
    compareVersion?.storage_path ? bridge.mediaUrl(compareVersion.storage_path) : '',
  );

  /** Dimensionne `.vr-media-box` exactement sur l'image vidéo utile en mode Cadre. */
  const fittedBoxStyle = $derived.by(() => {
    if (videoReview.fitMode === 'actual') return '';
    const vw = videoReview.currentVersion?.width ?? 0;
    const vh = videoReview.currentVersion?.height ?? 0;
    if (vw <= 0 || vh <= 0 || vpWidth <= 0 || vpHeight <= 0) return 'width:100%;height:100%;';
    const scale = Math.min(vpWidth / vw, vpHeight / vh);
    return `width:${Math.max(1, Math.round(vw * scale))}px;height:${Math.max(1, Math.round(vh * scale))}px;`;
  });

  $effect(() => {
    if (videoEl) {
      videoEl.playbackRate = videoReview.playbackRate;
    }
    if (compareVideoEl) {
      compareVideoEl.playbackRate = videoReview.playbackRate;
    }
  });

  function syncCompareVideo(el: HTMLVideoElement | null) {
    if (!el || videoReview.compareMode === 'single' || !compareMediaUrl) return;
    el.playbackRate = videoReview.playbackRate;
    const targetSec = videoReview.currentTimeSeconds;
    if (
      Math.abs(el.currentTime - targetSec) > 0.1 &&
      !el.seeking &&
      el.readyState >= 1
    ) {
      try {
        el.currentTime = Math.max(0, targetSec);
      } catch {
        // ignore
      }
    }
    if (videoReview.isPlaying && el.paused) {
      void el.play().catch(() => undefined);
    } else if (!videoReview.isPlaying && !el.paused) {
      el.pause();
    }
  }

  $effect(() => {
    void videoReview.currentTimeSeconds;
    void videoReview.seekToken;
    void videoReview.isPlaying;
    void videoReview.playbackRate;
    syncCompareVideo(compareVideoEl);
  });

  function handleViewportClick() {
    if (videoReview.annotationTool !== 'none' || wiping) return;
    videoReview.togglePlay();
  }

  function handleViewportDblClick() {
    if (videoReview.annotationTool !== 'none' || wiping) return;
    videoReview.toggleStageFullscreen();
  }

  function startWipeDrag(e: PointerEvent) {
    if (e.button !== 0 || !wipeWrapEl) return;
    e.stopPropagation();
    wiping = true;
    const handleEl = e.currentTarget as HTMLElement;
    try {
      handleEl.setPointerCapture(e.pointerId);
    } catch {
      // ignore
    }

    const updateFromX = (clientX: number) => {
      if (!wipeWrapEl) return;
      const rect = wipeWrapEl.getBoundingClientRect();
      if (rect.width <= 0) return;
      videoReview.setWipePercent(((clientX - rect.left) / rect.width) * 100);
    };

    const onMove = (me: PointerEvent) => updateFromX(me.clientX);
    const onUp = () => {
      try {
        handleEl.releasePointerCapture(e.pointerId);
      } catch {
        // ignore
      }
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      window.removeEventListener('pointercancel', onUp);
      window.setTimeout(() => (wiping = false), 60);
    };

    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
    window.addEventListener('pointercancel', onUp);
  }

  function handleTimeUpdate() {
    onTimeUpdate();
    if (
      videoEl &&
      videoReview.isPlaying &&
      videoReview.loopMode === 'comment' &&
      videoReview.activeLoopWindow
    ) {
      const win = videoReview.activeLoopWindow;
      if (videoEl.currentTime >= win.endSec) {
        videoEl.currentTime = win.startSec;
      }
    }
  }

  function handleEnded() {
    if (videoEl && videoReview.loopMode === 'all') {
      videoEl.currentTime = 0;
      void videoEl.play().catch(() => undefined);
      return;
    }
    onEnded();
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions a11y_click_events_have_key_events -->
<div
  class="vr-viewport"
  class:actual={videoReview.fitMode === 'actual'}
  bind:clientWidth={vpWidth}
  bind:clientHeight={vpHeight}
  onclick={handleViewportClick}
  ondblclick={handleViewportDblClick}
>
  {#if !mediaUrl}
    <div class="vr-empty-stage">Sélectionnez ou présentez un rendu</div>
  {:else if videoReview.compareMode === 'wipe' && compareMediaUrl}
    <div bind:this={wipeWrapEl} class="vr-wipe-wrap">
      <!-- svelte-ignore a11y_media_has_caption -->
      <video
        bind:this={compareVideoEl}
        class="vr-video vr-wipe-before"
        class:is-actual={videoReview.fitMode === 'actual'}
        style="clip-path: inset(0 {100 - videoReview.wipePercent}% 0 0)"
        src={compareMediaUrl}
        muted
        playsinline
        preload="auto"
        onloadedmetadata={() => syncCompareVideo(compareVideoEl)}
      ></video>
      <!-- svelte-ignore a11y_media_has_caption -->
      <video
        bind:this={videoEl}
        class="vr-video vr-wipe-after"
        class:is-actual={videoReview.fitMode === 'actual'}
        style="clip-path: inset(0 0 0 {videoReview.wipePercent}%)"
        src={mediaUrl}
        playsinline
        preload="auto"
        onloadedmetadata={onLoadedMetadata}
        ontimeupdate={handleTimeUpdate}
        onseeked={onSeeked}
        onplay={onPlay}
        onpause={onPause}
        onended={handleEnded}
        onerror={onError}
      ></video>
      <div class="vr-compare-badge is-left">Avant · v{compareVersion?.version_number ?? '?'}</div>
      <div class="vr-compare-badge is-right">Après · v{videoReview.currentVersion?.version_number ?? '?'}</div>
      <div class="vr-wipe-line" style="left:{videoReview.wipePercent}%"></div>
      <button
        type="button"
        class="vr-wipe-handle"
        aria-label="Glisser le rideau Avant / Après"
        style="left:{videoReview.wipePercent}%"
        onpointerdown={startWipeDrag}
        onclick={(e) => e.stopPropagation()}
        onkeydown={(e) => {
          if (e.key === 'ArrowLeft') {
            e.preventDefault();
            e.stopPropagation();
            videoReview.setWipePercent(videoReview.wipePercent - 5);
          } else if (e.key === 'ArrowRight') {
            e.preventDefault();
            e.stopPropagation();
            videoReview.setWipePercent(videoReview.wipePercent + 5);
          }
        }}
      >
        <Icon name="splitWipe" size={13} />
      </button>
    </div>
  {:else if videoReview.compareMode === 'side_by_side' && compareMediaUrl}
    <div class="vr-compare-grid">
      <div class="vr-compare-cell">
        <div class="vr-compare-badge is-left">Avant · v{compareVersion?.version_number ?? '?'}</div>
        <!-- svelte-ignore a11y_media_has_caption -->
        <video
          bind:this={compareVideoEl}
          class="vr-video"
          class:is-actual={videoReview.fitMode === 'actual'}
          src={compareMediaUrl}
          muted
          playsinline
          preload="auto"
          onloadedmetadata={() => syncCompareVideo(compareVideoEl)}
        ></video>
      </div>
      <div class="vr-compare-cell">
        <div class="vr-compare-badge is-right">Après · v{videoReview.currentVersion?.version_number ?? '?'}</div>
        <!-- svelte-ignore a11y_media_has_caption -->
        <video
          bind:this={videoEl}
          class="vr-video"
          class:is-actual={videoReview.fitMode === 'actual'}
          src={mediaUrl}
          playsinline
          preload="auto"
          onloadedmetadata={onLoadedMetadata}
          ontimeupdate={handleTimeUpdate}
          onseeked={onSeeked}
          onplay={onPlay}
          onpause={onPause}
          onended={handleEnded}
          onerror={onError}
        ></video>
      </div>
    </div>
  {:else}
    <div
      class="vr-media-box"
      class:is-actual={videoReview.fitMode === 'actual'}
      style={fittedBoxStyle}
    >
      <!-- svelte-ignore a11y_media_has_caption -->
      <video
        bind:this={videoEl}
        class="vr-video"
        class:is-actual={videoReview.fitMode === 'actual'}
        src={mediaUrl}
        playsinline
        preload="auto"
        onloadedmetadata={onLoadedMetadata}
        ontimeupdate={handleTimeUpdate}
        onseeked={onSeeked}
        onplay={onPlay}
        onpause={onPause}
        onended={handleEnded}
        onerror={onError}
      ></video>
      <VideoReviewAnnotationLayer />
    </div>
  {/if}

  {#if mediaError}
    <div class="vr-stage-error" role="alert">{mediaError}</div>
  {/if}
  {#if videoReview.frameIndexError}
    <div class="vr-stage-error" role="alert">{videoReview.frameIndexError}</div>
  {/if}
</div>
