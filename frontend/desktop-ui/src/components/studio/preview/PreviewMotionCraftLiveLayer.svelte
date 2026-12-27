<script lang="ts">
  import { untrack } from 'svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { motionCraftLive } from '../../../lib/studio/motionCraftLive.svelte';

  interface SceneSlot {
    clipId: string | null;
    html: string | null;
    width: number;
    height: number;
    ready: boolean;
  }

  let {
    clipId,
    clipStartUs,
    clipDurationUs,
    playheadUs,
    playing,
    compWidth,
    stageScale,
    zIndex,
    interactive = true,
    trackLocked = false,
    onBackgroundClick,
    onAltPick,
    onContextMenuAt,
  }: {
    /** `null` entre deux scènes : le calque reste monté pour préparer la suivante. */
    clipId: string | null;
    clipStartUs: number;
    clipDurationUs: number;
    playheadUs: number;
    playing: boolean;
    compWidth: number;
    stageScale: number;
    zIndex: number;
    interactive?: boolean;
    trackLocked?: boolean;
    onBackgroundClick?: (stageX: number, stageY: number) => void;
    onAltPick?: (stageX: number, stageY: number) => void;
    onContextMenuAt?: (stageX: number, stageY: number) => void;
  } = $props();

  const emptySlot = (): SceneSlot => ({ clipId: null, html: null, width: 1920, height: 1080, ready: false });
  /** Toujours deux iframes au plus : la scène affichée et la prochaine, déjà chargée. */
  let slots = $state<SceneSlot[]>([emptySlot(), emptySlot()]);
  let activeSlot = $state(0);
  let frameEls = $state<Array<HTMLIFrameElement | null>>([null, null]);

  const localTimeSec = $derived(
    Math.max(0, Math.min(clipDurationUs / 1_000_000, (playheadUs - clipStartUs) / 1_000_000)),
  );
  const liveHtml = $derived(clipId && motionCraftLive.clipId === clipId ? motionCraftLive.liveHtml : null);
  const effectiveInteractive = $derived(interactive && !trackLocked);
  const activeReady = $derived(slots[activeSlot].ready && slots[activeSlot].clipId === clipId);
  /** En lecture, un MP4 à jour suffit : l'iframe ne reprend l'écran qu'à l'arrêt ou si elle seule dit vrai. */
  const showLive = $derived(Boolean(clipId) && (!playing || motionCraftLive.isSceneDirty(clipId ?? '')));

  const standby = $derived(motionCraftLive.standbyScene(clipId ?? '', playheadUs));
  const standbyClipId = $derived(standby?.clipId ?? null);
  const standbyHtml = $derived(standby?.html ?? null);

  $effect(() => {
    const id = clipId;
    void studio.activeComp?.revision;
    // La tête de lecture ne doit pas relancer ce chargement à chaque image.
    if (id) untrack(() => void motionCraftLive.loadClip(id, localTimeSec));
  });

  function postToSlot(index: number, msg: Record<string, unknown>): void {
    if (!slots[index].ready) return;
    frameEls[index]?.contentWindow?.postMessage(msg, '*');
  }

  function postToActive(msg: Record<string, unknown>): void {
    if (activeReady) postToSlot(activeSlot, msg);
  }

  /** Remet l'iframe affichée dans l'état du store : elle a pu être chargée avant une retouche. */
  function primeActive(): void {
    postToActive({ type: 'ls-set-interactive', enabled: effectiveInteractive });
    postToActive({ type: 'ls-set-overrides', overrides: $state.snapshot(motionCraftLive.sceneOverrides) });
    postToActive({ type: 'ls-seek', timeSec: localTimeSec });
    if (motionCraftLive.selectedElementId && effectiveInteractive) {
      postToActive({ type: 'ls-select', elementId: motionCraftLive.selectedElementId });
    }
  }

  $effect(() => {
    const id = clipId;
    const html = liveHtml;
    if (!id || !html) return;
    untrack(() => {
      const current = slots[activeSlot];
      if (current.clipId === id && current.html === html) return;
      const other = 1 - activeSlot;
      if (slots[other].clipId === id && slots[other].html === html) {
        activeSlot = other;
        primeActive();
        return;
      }
      slots[activeSlot] = {
        clipId: id,
        html,
        width: motionCraftLive.sceneWidth,
        height: motionCraftLive.sceneHeight,
        ready: false,
      };
    });
  });

  $effect(() => {
    const id = standbyClipId;
    const html = standbyHtml;
    if (!id || !html) return;
    untrack(() => {
      const other = 1 - activeSlot;
      if (slots.some((s) => s.clipId === id && s.html === html)) return;
      slots[other] = {
        clipId: id,
        html,
        width: standby?.width ?? 1920,
        height: standby?.height ?? 1080,
        ready: false,
      };
    });
  });

  function handleFrameLoad(index: number): void {
    slots[index].ready = true;
    if (index === activeSlot) {
      primeActive();
      return;
    }
    postToSlot(index, { type: 'ls-set-interactive', enabled: false });
    postToSlot(index, { type: 'ls-seek', timeSec: 0 });
  }

  $effect(() => motionCraftLive.registerIframeBridge((msg) => postToActive($state.snapshot(msg))));

  $effect(() => {
    const t = localTimeSec;
    if (showLive) postToActive({ type: 'ls-seek', timeSec: t });
  });

  $effect(() => {
    postToActive({ type: 'ls-set-interactive', enabled: effectiveInteractive });
  });

  function handleWindowMessage(evt: MessageEvent): void {
    const data = evt.data as Record<string, unknown> | null;
    if (!data || data.source !== 'tc-live-scene') return;
    const frame = frameEls[activeSlot];
    if (!frame || evt.source !== frame.contentWindow || slots[activeSlot].clipId !== clipId) return;
    if (data.type === 'ls-host-shortcut') {
      if (data.action === 'undo') void studio.undo();
      else if (data.action === 'redo') void studio.redo();
      else if (data.action === 'toggle_play') studio.togglePlay();
      return;
    }
    const x = Number(data.stageX);
    const y = Number(data.stageY);
    if (data.type === 'ls-background-click') {
      onBackgroundClick?.(x, y);
      return;
    }
    if (data.type === 'ls-alt-pick') {
      onAltPick?.(x, y);
      return;
    }
    if (data.type === 'ls-context-menu') {
      onContextMenuAt?.(x, y);
      return;
    }
    motionCraftLive.applyRuntimeMessage(data, localTimeSec);
  }

  $effect(() => {
    window.addEventListener('message', handleWindowMessage);
    return () => window.removeEventListener('message', handleWindowMessage);
  });
</script>

{#each slots as slot, index (index)}
  {#if slot.html}
    {@const isActive = index === activeSlot && slot.clipId === clipId}
    <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
    <div
      class={isActive ? 'mc-live-overlay' : 'mc-live-standby'}
      class:is-ready={slot.ready && isActive && showLive}
      class:is-interactive={isActive && effectiveInteractive && showLive}
      style:z-index={zIndex}
      onpointerdown={(e) => { if (effectiveInteractive) e.stopPropagation(); }}
      onclick={(e) => { if (effectiveInteractive) e.stopPropagation(); }}
      ondblclick={(e) => { if (effectiveInteractive) e.stopPropagation(); }}
    >
      <iframe
        bind:this={frameEls[index]}
        class="mc-live-iframe"
        title={isActive ? 'Scène vivante LiveScene' : 'Scène suivante (préparation)'}
        sandbox="allow-scripts"
        srcdoc={slot.html}
        style="width:{slot.width}px; height:{slot.height}px; transform: scale({slot.width > 0 && compWidth > 0 ? (compWidth * stageScale) / slot.width : stageScale});"
        onload={() => handleFrameLoad(index)}
      ></iframe>
    </div>
  {/if}
{/each}

<style>
  .mc-live-overlay,
  .mc-live-standby {
    position: absolute;
    inset: 0;
    overflow: hidden;
    background: transparent;
    opacity: 0;
    pointer-events: none;
  }
  .mc-live-standby {
    visibility: hidden;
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
