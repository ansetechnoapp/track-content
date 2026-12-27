<script lang="ts">
  import type { ReferenceMediaCandidate } from '../../lib/types';

  interface Props {
    source: ReferenceMediaCandidate;
    playing: boolean;
    muted: boolean;
    seekNonce: number;
    seekSec: number;
    onOpenInBrowser: () => void;
  }

  let {
    source,
    playing,
    muted,
    seekNonce,
    seekSec,
    onOpenInBrowser,
  }: Props = $props();

  let iframeEl = $state<HTMLIFrameElement | null>(null);
  let lastSeekNonce = $state(0);

  let embedSrc = $derived(
    source.embedUrl ||
      (source.youtubeVideoId
        ? `https://www.youtube-nocookie.com/embed/${source.youtubeVideoId}?rel=0&modestbranding=1&enablejsapi=1`
        : ''),
  );

  function postCommand(func: string, args: unknown[] = []): void {
    const win = iframeEl?.contentWindow;
    if (!win) return;
    win.postMessage(
      JSON.stringify({
        event: 'command',
        func,
        args,
      }),
      '*',
    );
  }

  $effect(() => {
    postCommand(playing ? 'playVideo' : 'pauseVideo');
  });

  $effect(() => {
    postCommand(muted ? 'mute' : 'unMute');
  });

  $effect(() => {
    if (seekNonce !== lastSeekNonce) {
      lastSeekNonce = seekNonce;
      postCommand('seekTo', [Math.max(0, seekSec), true]);
    }
  });
</script>

<div class="yt-embed-wrap">
  {#if embedSrc}
    <iframe
      bind:this={iframeEl}
      class="yt-embed-frame"
      src={embedSrc}
      title={source.label}
      allow="accelerometer; autoplay; clipboard-write; encrypted-media; gyroscope; picture-in-picture"
      allowfullscreen
    ></iframe>
  {/if}
  <div class="yt-embed-bar">
    <span class="yt-badge">YouTube · Sans téléchargement</span>
    {#if typeof source.outlierRatio === 'number' && source.outlierRatio > 0}
      <span class="yt-ratio">×{source.outlierRatio.toFixed(1)}</span>
    {/if}
    <button
      type="button"
      class="yt-open-btn"
      onclick={(e) => {
        e.stopPropagation();
        onOpenInBrowser();
      }}
      title="Ouvrir la vidéo dans le navigateur si l'intégration est bloquée"
    >
      Ouvrir dans Navigateur
    </button>
  </div>
</div>

<style>
  .yt-embed-wrap {
    position: relative;
    width: 100%;
    height: 100%;
    background: var(--bg-app);
    display: flex;
    flex-direction: column;
  }

  .yt-embed-frame {
    width: 100%;
    flex: 1 1 auto;
    border: 0;
    background: var(--bg-app);
  }

  .yt-embed-bar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 8px;
    background: var(--bg-surface);
    border-top: 1px solid var(--border-subtle);
    font-size: 11px;
    color: var(--text-muted);
  }

  .yt-badge {
    font-weight: 600;
    color: var(--text-primary);
  }

  .yt-ratio {
    padding: 1px 6px;
    border-radius: 999px;
    background: var(--bg-elevated);
    color: var(--accent);
    font-variant-numeric: tabular-nums;
  }

  .yt-open-btn {
    margin-left: auto;
    background: transparent;
    border: 1px solid var(--border-subtle);
    border-radius: 4px;
    color: var(--text-secondary);
    font-size: 11px;
    padding: 2px 8px;
    cursor: pointer;
  }

  .yt-open-btn:hover {
    color: var(--text-primary);
    border-color: var(--border-strong);
  }
</style>
