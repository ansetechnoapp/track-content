<script lang="ts">
  import { formatTimecode, studio } from '../../../lib/studio.svelte';

  let { fps = 30 }: { fps?: number } = $props();

  let trackEl = $state<HTMLDivElement | null>(null);
  let dragging = $state(false);
  let hoverRatio = $state<number | null>(null);

  const comp = $derived(studio.activeComp);
  const totalUs = $derived(Math.max(studio.durationUs, 1));
  const progressPct = $derived(Math.max(0, Math.min(100, (studio.playheadUs / totalUs) * 100)));

  const workAreaInPct = $derived(
    studio.workArea.inUs !== null ? Math.max(0, Math.min(100, (studio.workArea.inUs / totalUs) * 100)) : null,
  );
  const workAreaOutPct = $derived(
    studio.workArea.outUs !== null ? Math.max(0, Math.min(100, (studio.workArea.outUs / totalUs) * 100)) : null,
  );

  function ratioFromClientX(clientX: number): number {
    if (!trackEl) return 0;
    const rect = trackEl.getBoundingClientRect();
    if (rect.width <= 0) return 0;
    return Math.max(0, Math.min(1, (clientX - rect.left) / rect.width));
  }

  function onPointerDown(e: PointerEvent) {
    if (e.button !== 0 || !trackEl) return;
    dragging = true;
    try {
      trackEl.setPointerCapture(e.pointerId);
    } catch {
      // ignore if capture unavailable
    }
    studio.seek(ratioFromClientX(e.clientX) * totalUs);
  }

  function onPointerMove(e: PointerEvent) {
    const r = ratioFromClientX(e.clientX);
    hoverRatio = r;
    if (dragging) {
      studio.seek(r * totalUs);
    }
  }

  function onPointerUp(e: PointerEvent) {
    if (!dragging) return;
    dragging = false;
    try {
      trackEl?.releasePointerCapture(e.pointerId);
    } catch {
      // ignore
    }
  }

  $effect(() => {
    const onKeydown = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement | null;
      const tag = target?.tagName;
      if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || target?.isContentEditable) {
        return;
      }

      const ctrl = event.ctrlKey || event.metaKey;
      const key = event.key.toLowerCase();

      if (event.key === 'Escape') {
        event.preventDefault();
        event.stopPropagation();
        studio.expandedPreviewOpen = false;
      } else if (event.code === 'Space') {
        event.preventDefault();
        event.stopPropagation();
        studio.togglePlay();
      } else if (event.key === 'ArrowLeft' && !ctrl) {
        event.preventDefault();
        event.stopPropagation();
        if (event.shiftKey) studio.seek(Math.max(0, studio.playheadUs - 1_000_000));
        else studio.stepFrame(-1);
      } else if (event.key === 'ArrowRight' && !ctrl) {
        event.preventDefault();
        event.stopPropagation();
        if (event.shiftKey) studio.seek(studio.playheadUs + 1_000_000);
        else studio.stepFrame(1);
      } else if (event.key === 'Home') {
        event.preventDefault();
        event.stopPropagation();
        studio.seek(0);
      } else if (event.key === 'End') {
        event.preventDefault();
        event.stopPropagation();
        studio.seek(studio.durationUs);
      } else if (!ctrl && !event.altKey && !event.shiftKey && key === 'j') {
        event.preventDefault();
        event.stopPropagation();
        studio.shuttleReverse();
      } else if (!ctrl && !event.altKey && !event.shiftKey && key === 'k') {
        event.preventDefault();
        event.stopPropagation();
        studio.shuttleStop();
      } else if (!ctrl && !event.altKey && !event.shiftKey && key === 'l') {
        event.preventDefault();
        event.stopPropagation();
        studio.shuttleForward();
      } else if (!ctrl && !event.altKey && event.shiftKey && key === 'm') {
        event.preventDefault();
        event.stopPropagation();
        studio.toggleMasterMuted();
      }
    };

    window.addEventListener('keydown', onKeydown, true);
    return () => window.removeEventListener('keydown', onKeydown, true);
  });
</script>

<div class="exp-scrubber">
  <div
    class="exp-scrubber-track"
    role="slider"
    tabindex="0"
    aria-label="Barre de lecture"
    aria-valuemin={0}
    aria-valuemax={totalUs}
    aria-valuenow={Math.round(studio.playheadUs)}
    bind:this={trackEl}
    onpointerdown={onPointerDown}
    onpointermove={onPointerMove}
    onpointerup={onPointerUp}
    onpointercancel={onPointerUp}
    onpointerleave={() => (hoverRatio = null)}
  >
    {#if workAreaInPct !== null && workAreaOutPct !== null && workAreaOutPct > workAreaInPct}
      <div
        class="exp-scrubber-workarea"
        style="left:{workAreaInPct}%;width:{workAreaOutPct - workAreaInPct}%"
      ></div>
    {/if}

    <div class="exp-scrubber-fill" style="width:{progressPct}%"></div>

    {#if comp?.timeline_markers}
      {#each comp.timeline_markers as marker (marker.marker_id)}
        {@const markerPct = Math.max(0, Math.min(100, (marker.time_us / totalUs) * 100))}
        <button
          type="button"
          class="exp-scrubber-marker"
          style="left:{markerPct}%"
          aria-label="{marker.label} · {formatTimecode(marker.time_us, fps)}"
          title="{marker.label} · {formatTimecode(marker.time_us, fps)}"
          onpointerdown={(e) => e.stopPropagation()}
          onclick={(e) => {
            e.stopPropagation();
            studio.seek(marker.time_us);
          }}
        ></button>
      {/each}
    {/if}

    <div class="exp-scrubber-thumb" style="left:{progressPct}%"></div>

    {#if hoverRatio !== null}
      <div class="exp-scrubber-tip mono" style="left:{hoverRatio * 100}%">
        {formatTimecode(hoverRatio * totalUs, fps)}
      </div>
    {/if}
  </div>
</div>
