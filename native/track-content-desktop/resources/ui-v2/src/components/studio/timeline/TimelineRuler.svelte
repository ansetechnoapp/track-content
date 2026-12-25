<script lang="ts">
  import { formatRulerLabel, openMenuPosition, type CtxMenuState } from './timelineHelpers';
  import { studio, type ExtendedComposition } from '../../../lib/studio.svelte';

  let {
    comp,
    visibleTrackCount,
    totalTrackCount = visibleTrackCount,
    hiddenEmptyTrackCount = 0,
    onRevealEmptyTracks,
    laneWidthPx,
    pxPerSec,
    rulerViewportEl = $bindable(),
    scrubbingPlayhead = $bindable(),
    suppressRulerClick = $bindable(),
    workHandleDrag = $bindable(),
    workTranslateDrag = $bindable(),
    ctxMenu = $bindable(),
    rulerHover = $bindable(),
    displayedWorkArea,
    rulerTicks,
    seekFromPointer,
    updateRulerHover,
    clientXToUs,
    dragActive = false,
  }: {
    comp: ExtendedComposition;
    visibleTrackCount: number;
    totalTrackCount?: number;
    hiddenEmptyTrackCount?: number;
    onRevealEmptyTracks?: () => void;
    laneWidthPx: number;
    pxPerSec: number;
    rulerViewportEl: HTMLElement | null;
    scrubbingPlayhead: boolean;
    suppressRulerClick: boolean;
    workHandleDrag: 'in' | 'out' | null;
    workTranslateDrag: {
      startClientX: number;
      origInUs: number;
      origOutUs: number;
      previewInUs: number;
      previewOutUs: number;
    } | null;
    ctxMenu: CtxMenuState;
    rulerHover: { us: number; x: number; top: number; height: number } | null;
    displayedWorkArea: { inUs: number | null; outUs: number | null };
    rulerTicks: { sec: number; major: boolean; label: string }[];
    seekFromPointer: (event: MouseEvent) => void;
    updateRulerHover: (event: PointerEvent) => void;
    clientXToUs: (clientX: number, containerEl: HTMLElement) => number;
    dragActive?: boolean;
  } = $props();
</script>

    <!-- Règle graduée MM:SS + WorkArea avec poignées `{` / `}` + Marqueurs + Playhead -->
    <div class="tl-ruler-row">
      <div class="tl-ruler-corner">
        <span>Pistes ({visibleTrackCount}{totalTrackCount > visibleTrackCount ? `/${totalTrackCount}` : ''})</span>
        {#if hiddenEmptyTrackCount > 0 && onRevealEmptyTracks}
          <button
            type="button"
            class="tl-empty-tracks-chip"
            title="Cliquer pour réafficher les pistes vides masquées"
            onclick={(e) => {
              e.stopPropagation();
              onRevealEmptyTracks();
            }}
          >
            +{hiddenEmptyTrackCount}
          </button>
        {/if}
      </div>
      <div class="tl-ruler-viewport" bind:this={rulerViewportEl}>
        <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
        <div
          class="tl-ruler"
          style="width:{laneWidthPx}px;"
          onclick={(e) => {
            if (suppressRulerClick) {
              suppressRulerClick = false;
              return;
            }
            seekFromPointer(e);
          }}
          onpointermove={updateRulerHover}
          onpointerleave={() => (rulerHover = null)}
          onpointerdown={(e) => {
            if (e.button === 0 && !workHandleDrag && !workTranslateDrag) {
              scrubbingPlayhead = true;
              studio.seek(clientXToUs(e.clientX, e.currentTarget as HTMLElement));
            }
          }}
          oncontextmenu={(e) => {
            e.preventDefault();
            e.stopPropagation();
            const el = e.currentTarget as HTMLElement;
            const timeUs = clientXToUs(e.clientX, el);
            const near = (comp?.timeline_markers ?? []).find(
              (m) => Math.abs(m.time_us - timeUs) <= (7 / pxPerSec) * 1_000_000,
            );
            const pos = openMenuPosition(e.clientX, e.clientY);
            ctxMenu = {
              kind: 'ruler',
              x: pos.left,
              y: pos.top,
              timeUs,
              markerId: near?.marker_id ?? null,
            };
          }}
        >
          {#if displayedWorkArea.inUs !== null && displayedWorkArea.outUs !== null && displayedWorkArea.outUs > displayedWorkArea.inUs}
            {@const leftPx = (displayedWorkArea.inUs / 1_000_000) * pxPerSec}
            {@const widthPx = ((displayedWorkArea.outUs - displayedWorkArea.inUs) / 1_000_000) * pxPerSec}
            <!-- Bande traduisible (`WORK_AREA_DRAG_ID`) : glisser déplace la zone à durée constante -->
            <div
              class="tl-work-band tl-work-band-drag"
              style="left:{leftPx}px; width:{widthPx}px;"
              title="Glisser pour déplacer la zone In/Out à durée constante"
              role="button"
              tabindex="-1"
              onpointerdown={(e) => {
                if (e.button !== 0) return;
                e.stopPropagation();
                suppressRulerClick = true;
                const { inUs, outUs } = studio.workArea;
                if (inUs === null || outUs === null) return;
                workTranslateDrag = {
                  startClientX: e.clientX,
                  origInUs: inUs,
                  origOutUs: outUs,
                  previewInUs: inUs,
                  previewOutUs: outUs,
                };
              }}
            ></div>
            <!-- Poignées `{` et `}` de `work_area.rs::paint_ruler` -->
            <span
              class="tl-work-brace"
              style="left:{leftPx}px;"
              title="Déplacer le point d’entrée In"
              onpointerdown={(e) => {
                e.stopPropagation();
                suppressRulerClick = true;
                workHandleDrag = 'in';
              }}
            >
              &#123;
            </span>
            <span
              class="tl-work-brace"
              style="left:{leftPx + widthPx}px;"
              title="Déplacer le point de sortie Out"
              onpointerdown={(e) => {
                e.stopPropagation();
                suppressRulerClick = true;
                workHandleDrag = 'out';
              }}
            >
              &#125;
            </span>
          {/if}

          {#each rulerTicks as tick (tick.sec)}
            <span
              class="tl-tick"
              class:major={tick.major}
              style="left:{tick.sec * pxPerSec}px;"
            >
              {tick.label}
            </span>
          {/each}

          {#each comp.timeline_markers as marker (marker.marker_id)}
            {@const isRevision = marker.label.includes('Révision · IN') || marker.label.includes('Révision · OUT')}
            <button
              type="button"
              class="tl-marker"
              class:revision={isRevision}
              style="left:{(marker.time_us / 1_000_000) * pxPerSec}px;"
              title={`${marker.label} — Clic : aller au repère · Clic droit : supprimer`}
              onclick={(e) => {
                e.stopPropagation();
                studio.seek(marker.time_us);
              }}
              oncontextmenu={(e) => {
                e.preventDefault();
                e.stopPropagation();
                void studio.deleteMarker(marker.marker_id);
              }}
            >
              ⚑ {marker.label}
            </button>
          {/each}

          {#if rulerHover && !dragActive}
            <span
              class="tl-ruler-badge"
              style="left:{(rulerHover.us / 1_000_000) * pxPerSec}px;"
            >
              {formatRulerLabel(rulerHover.us / 1_000_000)}
            </span>
          {/if}

          <div
            class="tl-playhead-cap"
            style="left:{(studio.playheadUs / 1_000_000) * pxPerSec}px;"
          ></div>
        </div>
      </div>
    </div>
