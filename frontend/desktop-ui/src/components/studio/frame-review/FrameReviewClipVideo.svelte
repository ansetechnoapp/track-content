<script lang="ts">
  import { bridge } from '../../../lib/ipc';
  import { studioProxies } from '../../../lib/studio/studioProxies.svelte';

  let {
    path,
    targetSec,
    playing,
    zoom,
  }: { path: string; targetSec: number; playing: boolean; zoom: number } = $props();

  let videoEl = $state<HTMLVideoElement | null>(null);
  const playbackPath = $derived(studioProxies.resolvePlaybackPath(path, 'half'));

  /** En lecture on tolère une petite dérive ; à l'arrêt (scrub) on vise l'image exacte. */
  function sync(): void {
    const el = videoEl;
    // Lus avant toute sortie anticipée, sinon l'effet ne suit plus la tête de lecture.
    const target = targetSec;
    const run = playing;
    if (!el || el.readyState < 1) return;
    const drift = Math.abs(el.currentTime - target);
    if (!el.seeking && drift > (run ? 0.2 : 0.02)) el.currentTime = target;
    if (run && el.paused) void el.play().catch(() => {});
    else if (!run && !el.paused) el.pause();
  }

  $effect(sync);
</script>

<!-- svelte-ignore a11y_media_has_caption -->
<video
  bind:this={videoEl}
  src={bridge.mediaUrl(playbackPath)}
  muted
  playsinline
  preload="auto"
  style={`transform:scale(${zoom})`}
  onloadedmetadata={sync}
  onseeked={sync}
  onerror={() => {
    if (playbackPath !== path) studioProxies.markProxyFailed(playbackPath);
  }}
></video>

<style>
  video { max-width:100%; max-height:100%; min-width:0; min-height:0; width:100%; height:100%; object-fit:contain; transition:transform .08s linear; }
</style>
