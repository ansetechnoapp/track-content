<script lang="ts">
  import {
    buildRulerTicks,
    computeMajorStepSec,
    formatRulerLabel,
  } from './timelineHelpers';
  import { tooltip } from '../../../lib/tooltip';
  import { studioLiveSync } from '../../../lib/studioLiveSync.svelte';

  export interface TimelineMarkerItem {
    marker_id: string;
    time_us: number;
    label: string;
  }

  let {
    cornerLabel,
    laneWidthPx,
    pxPerSec,
    fps,
    totalSecs,
    playheadUs,
    markers = [],
    rulerViewportEl = $bindable<HTMLElement | null>(null),
    dragActive = false,
    onSeek,
    onDeleteMarker,
    snapUs,
  }: {
    cornerLabel: string;
    laneWidthPx: number;
    pxPerSec: number;
    fps: number;
    totalSecs: number;
    playheadUs: number;
    markers?: TimelineMarkerItem[];
    rulerViewportEl?: HTMLElement | null;
    dragActive?: boolean;
    onSeek: (us: number) => void;
    onDeleteMarker?: (markerId: string) => void;
    snapUs?: (rawUs: number, bypassSnap: boolean) => number;
  } = $props();

  let scrubbing = $state(false);
  let hoverUs = $state<number | null>(null);
  let rulerScrollLeft = $state(0);
  let rulerViewportW = $state(1200);

  $effect(() => {
    const el = rulerViewportEl;
    if (!el) return;
    const sync = () => {
      rulerScrollLeft = el.scrollLeft;
      rulerViewportW = Math.max(240, el.clientWidth);
    };
    sync();
    const ro = new ResizeObserver(sync);
    ro.observe(el);
    el.addEventListener('scroll', sync, { passive: true });
    return () => {
      ro.disconnect();
      el.removeEventListener('scroll', sync);
    };
  });

  const frameStepSec = $derived(fps > 0 ? 1 / fps : 1 / 30);
  const majorStepSec = $derived(computeMajorStepSec(frameStepSec, Math.max(1, pxPerSec)));
  const minorStepSec = $derived(majorStepSec / 5);
  const rulerTicks = $derived(
    buildRulerTicks(
      Math.max(1, totalSecs),
      majorStepSec,
      minorStepSec,
      rulerScrollLeft,
      rulerViewportW,
      pxPerSec,
    ),
  );

  function clientXToUs(clientX: number, el: HTMLElement): number {
    const x = Math.max(0, clientX - el.getBoundingClientRect().left);
    return Math.max(0, Math.round((x / Math.max(0.1, pxPerSec)) * 1_000_000));
  }

  function handlePointerDown(e: PointerEvent): void {
    if (e.button !== 0) return;
    if ((e.target as HTMLElement).closest('.tl-marker')) return;
    const el = e.currentTarget as HTMLElement;
    scrubbing = true;
    studioLiveSync.pauseByUser();
    try {
      el.setPointerCapture(e.pointerId);
    } catch {
      // Ignore if pointer capture is unavailable
    }
    const rawUs = clientXToUs(e.clientX, el);
    onSeek(snapUs ? snapUs(rawUs, e.ctrlKey) : rawUs);
  }

  function handlePointerMove(e: PointerEvent): void {
    const el = e.currentTarget as HTMLElement;
    const rawUs = clientXToUs(e.clientX, el);
    hoverUs = rawUs;
    if (scrubbing) {
      onSeek(snapUs ? snapUs(rawUs, e.ctrlKey) : rawUs);
    }
  }

  function handlePointerUp(e: PointerEvent): void {
    if (!scrubbing) return;
    scrubbing = false;
    const el = e.currentTarget as HTMLElement;
    try {
      if (el.hasPointerCapture(e.pointerId)) {
        el.releasePointerCapture(e.pointerId);
      }
    } catch {
      // Ignore
    }
  }
</script>

<div class="tl-ruler-row">
  <div class="tl-ruler-corner">{cornerLabel}</div>
  <div class="tl-ruler-viewport" bind:this={rulerViewportEl}>
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="tl-ruler"
      style="width:{laneWidthPx}px;"
      onpointerdown={handlePointerDown}
      onpointermove={handlePointerMove}
      onpointerup={handlePointerUp}
      onpointercancel={handlePointerUp}
      onpointerleave={() => {
        hoverUs = null;
      }}
    >
      {#each rulerTicks as t (t.sec)}
        <div
          class="tl-tick"
          class:major={t.major}
          style="left:{t.sec * pxPerSec}px;"
        >
          {#if t.major}
            <span>{t.label}</span>
          {/if}
        </div>
      {/each}

      {#each markers as marker (marker.marker_id)}
        <button
          type="button"
          class="tl-marker"
          class:revision={marker.label.includes('Révision · IN') || marker.label.includes('Révision · OUT')}
          style="left:{(marker.time_us / 1_000_000) * pxPerSec}px;"
          use:tooltip={{
            label: marker.label,
            detail: onDeleteMarker ? 'Clic : aller au repère · Clic droit : supprimer' : 'Clic : aller au repère',
          }}
          onclick={(e) => {
            e.stopPropagation();
            onSeek(marker.time_us);
          }}
          oncontextmenu={(e) => {
            if (!onDeleteMarker) return;
            e.preventDefault();
            e.stopPropagation();
            onDeleteMarker(marker.marker_id);
          }}
        >
          ⚑ {marker.label}
        </button>
      {/each}

      {#if hoverUs !== null && !dragActive}
        <span class="tl-ruler-badge" style="left:{(hoverUs / 1_000_000) * pxPerSec}px;">
          {formatRulerLabel(hoverUs / 1_000_000)}
        </span>
      {/if}

      <div class="tl-playhead-cap" style="left:{(playheadUs / 1_000_000) * pxPerSec}px;"></div>
    </div>
  </div>
</div>
