<script lang="ts">
  import { onDestroy } from 'svelte';
  import { audioEngine } from '../../lib/audioEngine';
  import { bridge } from '../../lib/ipc';
  import { studio } from '../../lib/studio.svelte';
  import { pickTopmostClipAtPoint } from '../../lib/videoReviewLive';
  import { videoReview } from '../../lib/videoReviewStore.svelte';
  import MotionStageAtmosphereOverlay from './motion-workspace/MotionStageAtmosphereOverlay.svelte';
  import { buildAudioPlaybackSpecs } from './preview/previewHelpers';
  import VideoReviewAnnotationLayer from './video-review/VideoReviewAnnotationLayer.svelte';

  let stageEl = $state<HTMLDivElement | null>(null);
  let boxEl = $state<HTMLDivElement | null>(null);
  let stageWidth = $state(960);
  let stageHeight = $state(540);
  let videoRefs = $state<Record<string, HTMLVideoElement>>({});

  let comp = $derived(studio.activeComp);
  let compWidth = $derived(comp?.width || 1920);
  let compHeight = $derived(comp?.height || 1080);
  let isActual = $derived(videoReview.fitMode === 'actual');

  let boxDims = $derived.by(() => {
    if (isActual) {
      return { w: Math.max(160, Math.round(compWidth)), h: Math.max(90, Math.round(compHeight)) };
    }
    const ratio = compWidth / Math.max(1, compHeight);
    let w = stageWidth;
    let h = w / ratio;
    if (h > stageHeight) {
      h = stageHeight;
      w = h * ratio;
    }
    return { w: Math.max(160, Math.floor(w)), h: Math.max(90, Math.floor(h)) };
  });

  function isClipVisible(clip: { clip_id: string; track_id: string; start_us: number; duration_us: number }): boolean {
    if (studio.playheadUs < clip.start_us || studio.playheadUs > clip.start_us + clip.duration_us) return false;
    const track = comp?.tracks?.find((t) => t.track_id === clip.track_id);
    if (track && track.visible === false) return false;
    if (comp?.disabled_clip_ids?.includes(clip.clip_id)) return false;
    return true;
  }

  let activeVideos = $derived((comp?.video_clips ?? []).filter(isClipVisible));
  let activeImages = $derived((comp?.image_clips ?? []).filter(isClipVisible));
  let activeTexts = $derived((comp?.text_clips ?? []).filter(isClipVisible));

  function assetUrl(assetId: string): string {
    const p = comp?.assets.find((a) => a.asset_id === assetId)?.path;
    return p ? bridge.mediaUrl(p) : '';
  }

  $effect(() => {
    if (!stageEl) return;
    const ro = new ResizeObserver((entries) => {
      for (const entry of entries) {
        stageWidth = Math.max(200, entry.contentRect.width);
        stageHeight = Math.max(140, entry.contentRect.height);
      }
    });
    ro.observe(stageEl);
    return () => ro.disconnect();
  });

  $effect(() => {
    if (!comp || videoReview.sourceMode !== 'live') return;
    const specs = buildAudioPlaybackSpecs(comp, (path: string) => bridge.mediaUrl(path));
    audioEngine.setMasterVolume(videoReview.muted ? 0 : videoReview.volume);
    void audioEngine.sync(studio.playheadUs, studio.playing, specs, videoReview.playbackRate);

    for (const vc of activeVideos) {
      const el = videoRefs[vc.clip_id];
      if (!el) continue;
      const targetSec = Math.max(0, (vc.source_in_us + (studio.playheadUs - vc.start_us)) / 1_000_000);
      if (Math.abs(el.currentTime - targetSec) > 0.08) {
        try {
          el.currentTime = targetSec;
        } catch {
          // ignore
        }
      }
      el.playbackRate = videoReview.playbackRate;
      el.muted = videoReview.muted;
      el.volume = videoReview.muted ? 0 : videoReview.volume;
      if (studio.playing && el.paused) {
        void el.play().catch(() => undefined);
      } else if (!studio.playing && !el.paused) {
        el.pause();
      }
    }

    if (studio.playing && videoReview.loopMode === 'comment' && videoReview.activeLoopWindow) {
      const win = videoReview.activeLoopWindow;
      if (studio.playheadUs / 1_000_000 >= win.endSec) {
        studio.seek(Math.round(win.startSec * 1_000_000));
      }
    }
  });

  onDestroy(() => {
    audioEngine.stopAll();
  });

  function handlePointPicked(xPct: number, yPct: number): void {
    const picked = pickTopmostClipAtPoint(comp, studio.playheadUs, xPct, yPct);
    if (picked) {
      videoReview.draftTargetClip = {
        clipId: picked.clipId,
        trackId: picked.trackId,
        label: picked.label,
        offsetInClipUs: picked.offsetInClipUs,
      };
    }
  }

  function handleStageClick(): void {
    if (videoReview.annotationTool === 'none') {
      videoReview.togglePlay();
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
<div
  class="vr-live-stage"
  class:is-actual={isActual}
  bind:this={stageEl}
  onclick={handleStageClick}
  ondblclick={() => videoReview.toggleStageFullscreen()}
>
  {#if comp}
    <div
      class="vr-media-box vr-live-box"
      bind:this={boxEl}
      style="width: {boxDims.w}px; height: {boxDims.h}px;"
    >
      <MotionStageAtmosphereOverlay
        layer="backdrop"
        {comp}
        playheadUs={studio.playheadUs}
        stageFrameEl={boxEl}
      />
      {#each activeVideos as vc (vc.clip_id)}
        {@const url = assetUrl(vc.asset_id)}
        {#if url}
          <!-- svelte-ignore a11y_media_has_caption -->
          <video
            class="vr-live-media"
            src={url}
            bind:this={videoRefs[vc.clip_id]}
            playsinline
          ></video>
        {/if}
      {/each}
      {#each activeImages as ic (ic.clip_id)}
        {@const url = assetUrl(ic.asset_id)}
        {#if url}
          <img class="vr-live-media" src={url} alt={ic.clip_id} />
        {/if}
      {/each}
      {#each activeTexts as tc (tc.clip_id)}
        <div
          class="vr-live-text"
          style="left: {tc.x_percent ?? 50}%; top: {tc.y_percent ?? 80}%;"
        >
          {tc.text}
        </div>
      {/each}
      <VideoReviewAnnotationLayer onPointPicked={handlePointPicked} />
    </div>
  {:else}
    <div class="vr-live-empty">Aucune composition active</div>
  {/if}
</div>

<style>
  .vr-live-stage {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    position: relative;
    overflow: hidden;
    background: var(--player-bg, #0d0f14);
  }
  .vr-live-stage.is-actual {
    overflow: auto;
    align-items: flex-start;
    justify-content: flex-start;
  }
  .vr-live-box {
    position: relative;
    overflow: hidden;
    border-radius: var(--radius-sm);
    box-shadow: 0 0 0 1px var(--border-subtle);
    background: var(--player-bg, #0d0f14);
  }
  .vr-live-media {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: contain;
    pointer-events: none;
  }
  .vr-live-text {
    position: absolute;
    transform: translate(-50%, -50%);
    color: var(--yt-dark-text, #f1f1f1);
    text-shadow: 0 1px 4px var(--preview-vignette);
    font-weight: 700;
    font-size: 1.15rem;
    text-align: center;
    pointer-events: none;
    z-index: 3;
  }
  .vr-live-empty {
    color: var(--yt-dark-muted, #aaaaaa);
    font-size: 0.9rem;
  }
</style>
