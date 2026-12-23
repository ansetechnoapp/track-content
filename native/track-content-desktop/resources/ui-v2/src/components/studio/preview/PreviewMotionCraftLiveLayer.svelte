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
    interactive = true,
    trackLocked = false,
  }: {
    clipId: string;
    clipStartUs: number;
    clipDurationUs: number;
    playheadUs: number;
    compWidth: number;
    compHeight: number;
    stageScale: number;
    interactive?: boolean;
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
  const effectiveInteractive = $derived(interactive && !trackLocked);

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

  function postToIframe(msg: Record<string, unknown>): void {
    if (!iframeEl || !iframeReady) return;
    try {
      iframeEl.contentWindow?.postMessage(msg, '*');
    } catch {
      // ignore
    }
  }

  $effect(() => {
    return motionCraftLive.registerIframeBridge((msg) => postToIframe(msg));
  });

  $effect(() => {
    const t = localTimeSec;
    postToIframe({ type: 'ls-seek', timeSec: t });
  });

  $effect(() => {
    const on = effectiveInteractive;
    postToIframe({ type: 'ls-set-interactive', enabled: on });
  });

  function handleWindowMessage(evt: MessageEvent): void {
    const data = evt.data as Record<string, unknown> | null;
    if (!data || data.source !== 'tc-live-scene') return;
    if (!iframeEl || evt.source !== iframeEl.contentWindow) return;
    motionCraftLive.applyRuntimeMessage(data, localTimeSec);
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
    class:is-interactive={effectiveInteractive}
    onpointerdown={(e) => { if (effectiveInteractive) e.stopPropagation(); }}
    onclick={(e) => { if (effectiveInteractive) e.stopPropagation(); }}
    ondblclick={(e) => { if (effectiveInteractive) e.stopPropagation(); }}
  >
    <iframe
      bind:this={iframeEl}
      class="mc-live-iframe"
      title="Scène vivante LiveScene"
      sandbox="allow-scripts"
      srcdoc={liveHtml}
      style="width:{motionCraftLive.sceneWidth}px; height:{motionCraftLive.sceneHeight}px; transform: scale({iframeScale});"
      onload={() => {
        iframeReady = true;
        postToIframe({ type: 'ls-set-interactive', enabled: effectiveInteractive });
        postToIframe({ type: 'ls-set-overrides', overrides: motionCraftLive.sceneOverrides });
        postToIframe({ type: 'ls-seek', timeSec: localTimeSec });
        if (motionCraftLive.selectedElementId && effectiveInteractive) {
          postToIframe({ type: 'ls-select', elementId: motionCraftLive.selectedElementId });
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
    transition: opacity 75ms ease;
    pointer-events: none;
  }
  .mc-live-overlay.is-ready {
    opacity: 1;
  }
  .mc-live-overlay.is-ready.is-interactive {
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
