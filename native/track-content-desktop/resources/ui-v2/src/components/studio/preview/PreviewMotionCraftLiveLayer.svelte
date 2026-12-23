<script lang="ts">
  import { motionCraftLive } from '../../../lib/studio/motionCraftLive.svelte';

  let {
    clipId,
    clipStartUs,
    clipDurationUs,
    playheadUs,
    compWidth,
    compHeight,
    stageScale,
    trackLocked = false,
  }: {
    clipId: string;
    clipStartUs: number;
    clipDurationUs: number;
    playheadUs: number;
    compWidth: number;
    compHeight: number;
    stageScale: number;
    trackLocked?: boolean;
  } = $props();

  let iframeEl = $state<HTMLIFrameElement | null>(null);
  let iframeReady = $state<boolean>(false);
  let lastHtmlSeen = $state<string | null>(null);

  const localTimeSec = $derived(
    Math.max(0, Math.min(clipDurationUs / 1_000_000, (playheadUs - clipStartUs) / 1_000_000)),
  );
  const iframeScale = $derived(
    motionCraftLive.sceneWidth > 0 && compWidth > 0
      ? (compWidth * stageScale) / motionCraftLive.sceneWidth
      : stageScale,
  );
  const liveHtml = $derived(motionCraftLive.clipId === clipId ? motionCraftLive.liveHtml : null);

  $effect(() => {
    const id = clipId;
    if (id) {
      void motionCraftLive.loadClip(id, localTimeSec);
    }
  });

  $effect(() => {
    const html = liveHtml;
    if (html !== lastHtmlSeen) {
      lastHtmlSeen = html;
      iframeReady = false;
    }
  });

  $effect(() => {
    const t = localTimeSec;
    if (!iframeEl || !iframeReady) return;
    try {
      iframeEl.contentWindow?.postMessage({ type: 'mc-seek', timeSec: t }, '*');
    } catch {
      // ignore
    }
  });

  function handleWindowMessage(evt: MessageEvent): void {
    const data = evt.data as Record<string, unknown> | null;
    if (!data || data.source !== 'tc-motion-craft-live') return;
    if (!iframeEl || evt.source !== iframeEl.contentWindow) return;

    if (data.type === 'mc-select') {
      motionCraftLive.selectedBoxId = typeof data.boxId === 'string' ? data.boxId : null;
      return;
    }
    if (data.type === 'mc-patch' && !trackLocked) {
      motionCraftLive.applyCanvasPatch(data);
    }
  }

  $effect(() => {
    window.addEventListener('message', handleWindowMessage);
    return () => window.removeEventListener('message', handleWindowMessage);
  });
</script>

{#if liveHtml}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div
    class="mc-live-overlay"
    class:is-ready={iframeReady}
    onpointerdown={(e) => e.stopPropagation()}
    onclick={(e) => e.stopPropagation()}
    ondblclick={(e) => e.stopPropagation()}
  >
    <iframe
      bind:this={iframeEl}
      class="mc-live-iframe"
      title="Édition directe Motion Craft"
      sandbox="allow-scripts"
      srcdoc={liveHtml}
      style="width:{motionCraftLive.sceneWidth}px; height:{motionCraftLive.sceneHeight}px; transform: scale({iframeScale});"
      onload={() => {
        iframeReady = true;
        try {
          iframeEl?.contentWindow?.postMessage({ type: 'mc-seek', timeSec: localTimeSec }, '*');
        } catch {
          // ignore
        }
      }}
    ></iframe>
  </div>
{/if}

<style>
  .mc-live-overlay {
    position: absolute;
    inset: 0;
    z-index: 42;
    overflow: hidden;
    background: transparent;
    opacity: 0;
    transition: opacity 90ms ease;
    pointer-events: none;
  }
  .mc-live-overlay.is-ready {
    opacity: 1;
    pointer-events: auto;
  }
  .mc-live-iframe {
    position: absolute;
    top: 0;
    left: 0;
    border: none;
    transform-origin: top left;
    display: block;
    background: transparent;
  }
</style>
