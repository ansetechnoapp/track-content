<script lang="ts">
  import { bridge } from '../../lib/ipc';
  import { formatDurationShort } from '../../lib/studio.svelte';
  import { studioProxies } from '../../lib/studio/studioProxies.svelte';

  let {
    path,
    cacheKey = undefined,
    durationUs = 0,
    alt = '',
  }: {
    path: string;
    cacheKey?: string | number;
    durationUs?: number;
    alt?: string;
  } = $props();

  let videoEl = $state<HTMLVideoElement | null>(null);
  let hovering = $state(false);
  let scrubRatio = $state(0);
  let detectedDurationUs = $state(0);
  let rafId = 0;

  const playbackPath = $derived(studioProxies.resolvePlaybackPath(path, 'half'));
  const mediaSrc = $derived(bridge.mediaUrl(playbackPath, cacheKey));
  const effectiveDurationUs = $derived(
    durationUs > 0 ? durationUs : detectedDurationUs,
  );
  const durationSec = $derived(effectiveDurationUs / 1_000_000);

  function restingSampleSec(dur: number): number {
    if (!Number.isFinite(dur) || dur <= 0) return 0;
    return Math.min(0.8, Math.max(0.12, dur * 0.25));
  }

  $effect(() => {
    return () => {
      if (rafId) {
        cancelAnimationFrame(rafId);
        rafId = 0;
      }
    };
  });

  function handleLoadedMetadata(): void {
    const el = videoEl;
    if (!el) return;
    if (Number.isFinite(el.duration) && el.duration > 0) {
      detectedDurationUs = Math.round(el.duration * 1_000_000);
      if (!hovering && el.readyState >= 1) {
        el.currentTime = restingSampleSec(el.duration);
      }
    }
  }

  function handleError(): void {
    if (playbackPath !== path) {
      studioProxies.markProxyFailed(playbackPath);
    }
  }

  function handlePointerEnter(): void {
    hovering = true;
  }

  function handlePointerMove(event: PointerEvent): void {
    const target = event.currentTarget as HTMLElement | null;
    if (!target) return;
    const rect = target.getBoundingClientRect();
    const ratio = Math.max(0, Math.min(1, (event.clientX - rect.left) / Math.max(1, rect.width)));
    scrubRatio = ratio;

    if (rafId) return;
    rafId = requestAnimationFrame(() => {
      rafId = 0;
      const el = videoEl;
      if (!el) return;
      if (
        el.readyState >= 1 &&
        !el.seeking &&
        Number.isFinite(durationSec) &&
        durationSec > 0
      ) {
        el.currentTime = scrubRatio * durationSec;
      }
    });
  }

  function handlePointerLeave(): void {
    if (rafId) {
      cancelAnimationFrame(rafId);
      rafId = 0;
    }
    hovering = false;
    const el = videoEl;
    if (el && el.readyState >= 1 && Number.isFinite(durationSec) && durationSec > 0) {
      el.currentTime = restingSampleSec(durationSec);
    }
  }
</script>

<div
  class="media-hover-scrub-thumb"
  role="presentation"
  aria-label={alt}
  onpointerenter={handlePointerEnter}
  onpointermove={handlePointerMove}
  onpointerleave={handlePointerLeave}
>
  <video
    bind:this={videoEl}
    src={mediaSrc}
    muted
    playsinline
    preload="metadata"
    draggable="false"
    onloadedmetadata={handleLoadedMetadata}
    onerror={handleError}
  ></video>

  {#if hovering}
    <div class="scrub-line" style="left:{scrubRatio * 100}%;"></div>
    {#if effectiveDurationUs > 0}
      <span class="scrub-timecode">
        {formatDurationShort(Math.round(scrubRatio * effectiveDurationUs))}
      </span>
    {/if}
  {/if}
</div>

<style>
  .media-hover-scrub-thumb {
    position: relative;
    width: 100%;
    height: 100%;
    overflow: hidden;
    background: var(--bg-surface);
  }

  .media-hover-scrub-thumb video {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
    pointer-events: none;
  }

  .scrub-line {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 2px;
    background: var(--accent);
    pointer-events: none;
    transform: translateX(-1px);
  }

  .scrub-timecode {
    position: absolute;
    left: 4px;
    bottom: 4px;
    padding: 1px 5px;
    border-radius: var(--radius-sm);
    background: color-mix(in srgb, var(--bg-canvas) 82%, transparent);
    color: var(--text-primary);
    font-size: 10px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    pointer-events: none;
  }
</style>
