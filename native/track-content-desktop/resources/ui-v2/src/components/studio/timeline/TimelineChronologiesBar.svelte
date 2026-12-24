<script lang="ts">
  import Icon from '../../Icon.svelte';
  import { openMenuPosition, type CtxMenuState } from './timelineHelpers';
  import { studio, type ExtendedComposition } from '../../../lib/studio.svelte';
  import { tooltip } from '../../../lib/tooltip';

  let {
    comp,
    ctxMenu = $bindable(),
    summary,
  }: {
    comp: ExtendedComposition | null;
    ctxMenu: CtxMenuState;
    summary?: string;
  } = $props();

  interface TabSnapshot {
    id: string;
    left: number;
    right: number;
    midX: number;
  }

  interface ChronoDragState {
    compositionId: string;
    startIndex: number;
    startX: number;
    startY: number;
    currentX: number;
    active: boolean;
    startScrollLeft: number;
    barLeft: number;
    barRight: number;
    snapshots: TabSnapshot[];
    slot: number;
  }

  let barEl = $state<HTMLDivElement | null>(null);
  let drag = $state<ChronoDragState | null>(null);
  let suppressClickId = $state<string | null>(null);

  const DRAG_THRESHOLD_PX = 5;

  function computeSlot(snapshots: TabSnapshot[], adjustedX: number): number {
    for (let i = 0; i < snapshots.length; i += 1) {
      if (adjustedX < snapshots[i].midX) return i;
    }
    return snapshots.length;
  }

  function targetIndexFromDrag(d: ChronoDragState): number {
    const idx = d.slot > d.startIndex ? d.slot - 1 : d.slot;
    return Math.max(0, Math.min(d.snapshots.length - 1, idx));
  }

  function dragTranslateX(d: ChronoDragState): number {
    if (!d.active || d.snapshots.length === 0) return 0;
    const scrollDelta = (barEl?.scrollLeft ?? 0) - d.startScrollLeft;
    const raw = d.currentX - d.startX + scrollDelta;
    const currentSnap = d.snapshots[d.startIndex];
    const firstSnap = d.snapshots[0];
    const lastSnap = d.snapshots[d.snapshots.length - 1];
    if (!currentSnap || !firstSnap || !lastSnap) return raw;
    const minDx = firstSnap.left - currentSnap.left - 8;
    const maxDx = lastSnap.right - currentSnap.right + 8;
    return Math.max(minDx, Math.min(maxDx, raw));
  }

  function startTabPointerDown(e: PointerEvent, compositionId: string, index: number): void {
    if (e.button !== 0 || studio.compositions.length <= 1 || studio.saving) return;
    drag = {
      compositionId,
      startIndex: index,
      startX: e.clientX,
      startY: e.clientY,
      currentX: e.clientX,
      active: false,
      startScrollLeft: barEl?.scrollLeft ?? 0,
      barLeft: 0,
      barRight: 0,
      snapshots: [],
      slot: index,
    };
  }

  function onWinPointerMove(e: PointerEvent): void {
    if (!drag) return;
    if (!drag.active) {
      if (Math.hypot(e.clientX - drag.startX, e.clientY - drag.startY) < DRAG_THRESHOLD_PX) return;
      if (!barEl) return;
      const barRect = barEl.getBoundingClientRect();
      const tabEls = Array.from(barEl.querySelectorAll<HTMLElement>('[data-chrono-id]'));
      const snapshots: TabSnapshot[] = tabEls.map((el) => {
        const r = el.getBoundingClientRect();
        return {
          id: el.dataset.chronoId ?? '',
          left: r.left,
          right: r.right,
          midX: r.left + r.width / 2,
        };
      });
      if (snapshots.length <= 1) {
        drag = null;
        return;
      }
      ctxMenu = null;
      suppressClickId = drag.compositionId;
      drag = {
        ...drag,
        active: true,
        currentX: e.clientX,
        startScrollLeft: barEl.scrollLeft,
        barLeft: barRect.left,
        barRight: barRect.right,
        snapshots,
        slot: drag.startIndex,
      };
    }

    if (barEl) {
      if (e.clientX < drag.barLeft + 24) {
        barEl.scrollLeft = Math.max(0, barEl.scrollLeft - 12);
      } else if (e.clientX > drag.barRight - 24) {
        barEl.scrollLeft += 12;
      }
    }

    const scrollDelta = (barEl?.scrollLeft ?? 0) - drag.startScrollLeft;
    const adjustedX = e.clientX + scrollDelta;
    const nextSlot = computeSlot(drag.snapshots, adjustedX);
    drag = {
      ...drag,
      currentX: e.clientX,
      slot: nextSlot,
    };
  }

  function finishTabDrag(commit: boolean): void {
    if (!drag) return;
    const current = drag;
    drag = null;
    if (suppressClickId) {
      const clearId = suppressClickId;
      setTimeout(() => {
        if (suppressClickId === clearId) suppressClickId = null;
      }, 0);
    }
    if (!commit || !current.active) return;

    const targetIndex = targetIndexFromDrag(current);
    if (targetIndex === current.startIndex) return;

    const order = studio.compositions.map((c) => c.composition_id);
    if (current.startIndex < 0 || current.startIndex >= order.length) return;
    const [moved] = order.splice(current.startIndex, 1);
    if (!moved) return;
    order.splice(targetIndex, 0, moved);
    void studio.reorderChronologies(order);
  }
</script>

<svelte:window
  onpointermove={onWinPointerMove}
  onpointerup={() => finishTabDrag(true)}
  onpointercancel={() => finishTabDrag(false)}
  onblur={() => finishTabDrag(false)}
  onkeydown={(e) => {
    if (e.key === 'Escape' && drag?.active) {
      finishTabDrag(false);
    }
  }}
/>

  <!-- Barre des chronologies (parité chronology_tabs.rs) -->
  {#if studio.compositions.length >= 1}
    {@const activeTargetIndex = drag?.active ? targetIndexFromDrag(drag) : -1}
    {@const hasMoveTarget = Boolean(drag?.active && activeTargetIndex !== drag.startIndex)}
    <div class="tl-chronologies" class:is-dragging={Boolean(drag?.active)} bind:this={barEl}>
      {#each studio.compositions as c, idx (c.composition_id)}
        {@const isActive = c.composition_id === comp?.composition_id}
        {@const isDragged = Boolean(drag?.active && drag.compositionId === c.composition_id)}
        {@const isDropBefore = Boolean(
          hasMoveTarget && drag && drag.slot < drag.snapshots.length && idx === drag.slot,
        )}
        {@const isDropAfter = Boolean(
          hasMoveTarget &&
            drag &&
            drag.slot === drag.snapshots.length &&
            idx === drag.snapshots.length - 1,
        )}
        <button
          class="tl-chrono-tab"
          class:active={isActive}
          class:is-dragging={isDragged}
          class:drop-before={isDropBefore}
          class:drop-after={isDropAfter}
          data-chrono-id={c.composition_id}
          style={isDragged && drag ? `transform: translateX(${dragTranslateX(drag)}px);` : undefined}
          title={c.name}
          onpointerdown={(e) => startTabPointerDown(e, c.composition_id, idx)}
          onclick={() => {
            if (suppressClickId === c.composition_id) {
              suppressClickId = null;
              return;
            }
            studio.selectComposition(c.composition_id);
          }}
          oncontextmenu={(e) => {
            e.preventDefault();
            e.stopPropagation();
            const pos = openMenuPosition(e.clientX, e.clientY);
            ctxMenu = { kind: 'chrono', x: pos.left, y: pos.top, compositionId: c.composition_id, index: idx };
          }}
        >
          {#if idx === 0}
            <span class="tl-chrono-pin" class:active={isActive} aria-hidden="true"><Icon name="pin" size={11} /></span>
          {:else if isActive}
            <span class="tl-chrono-dot" aria-hidden="true"></span>
          {/if}
          <span class="tl-chrono-name">{c.name}</span>
          {#if isActive}
            <span
              role="button"
              tabindex="0"
              use:tooltip={{ label: 'Actions de cette chronologie', detail: 'Renommer, dupliquer, épingler ou supprimer' }}
              onpointerdown={(e) => e.stopPropagation()}
              onclick={(e) => {
                e.stopPropagation();
                const pos = openMenuPosition(e.clientX, e.clientY);
                ctxMenu = { kind: 'chrono', x: pos.left, y: pos.top, compositionId: c.composition_id, index: idx };
              }}
              onkeydown={(e) => {
                if (e.key === 'Enter') {
                  e.stopPropagation();
                  ctxMenu = { kind: 'chrono', x: 140, y: 360, compositionId: c.composition_id, index: idx };
                }
              }}
              style="font-size:13px; line-height:1; opacity:0.8;"
            >
              ≡
            </span>
          {/if}
        </button>
      {/each}
      <button
        type="button"
        class="tl-chrono-add"
        aria-label="Nouvelle chronologie"
        use:tooltip={{ label: 'Nouvelle chronologie', detail: 'Créer une chronologie vide 16:9' }}
        onclick={() => void studio.createComposition()}
      >
        <Icon name="plus" size={12} />
      </button>
      {#if summary}
        <span class="tl-chrono-summary">{summary}</span>
      {/if}
    </div>
  {/if}
