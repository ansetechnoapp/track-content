<script lang="ts">
  import Icon from '../../Icon.svelte';
  import { app } from '../../../lib/state.svelte';
  import { studio, type ExtendedComposition } from '../../../lib/studio.svelte';
  import { studioSelectionSync } from '../../../lib/studio/studioSelectionSync.svelte';
  import {
    computeHandleResize,
    computeRotationDegrees,
    computeSnappedPosition,
    hasPositionKeyframes,
    type ClipCanvasBox,
    type LiveTransformDraft,
    type SnapGuideLine,
    type TransformHandleKind,
  } from './previewTransformHelpers';

  let {
    comp,
    stageFrameEl,
    stageScale,
    boxes,
    selectedBox,
    editingTextClipId,
    snapGuidesEnabled = true,
    expandedMode = false,
    occludedBelowZ = null,
    activeDragMode = $bindable(null),
    onDraftChange,
    onSnapGuidesChange,
    onCommitTransform,
    onStartInlineTextEdit,
    onCommitInlineText,
    onCancelInlineText,
  }: {
    comp: ExtendedComposition;
    stageFrameEl: HTMLElement | null;
    stageScale: number;
    boxes: ClipCanvasBox[];
    selectedBox: ClipCanvasBox | null;
    editingTextClipId: string | null;
    snapGuidesEnabled?: boolean;
    expandedMode?: boolean;
    /** Rang de la scène vivante qui reçoit les clics : les calques placés dessous ne les interceptent pas. */
    occludedBelowZ?: number | null;
    activeDragMode?: 'move' | 'resize' | 'rotate' | null;
    onDraftChange: (draft: LiveTransformDraft | null) => void;
    onSnapGuidesChange: (guides: SnapGuideLine[]) => void;
    onCommitTransform: (draft: LiveTransformDraft) => Promise<void>;
    onStartInlineTextEdit: (clipId: string) => void;
    onCommitInlineText: (clipId: string, text: string) => Promise<void>;
    onCancelInlineText: () => void;
  } = $props();

  let boxEl = $state<HTMLDivElement | null>(null);
  let hudText = $state<string>('');
  let inlineDraftText = $state('');
  let inlineFinalized = false;

  const maxBoxZ = $derived(boxes.reduce((max, b) => Math.max(max, b.zIndex), 0));

  const editingTextClip = $derived(
    editingTextClipId
      ? (comp.text_clips.find((t) => t.clip_id === editingTextClipId) ?? null)
      : null,
  );

  const editingTextBox = $derived(
    editingTextClipId ? (boxes.find((b) => b.clipId === editingTextClipId) ?? null) : null,
  );

  $effect(() => {
    if (editingTextClip) {
      inlineDraftText = editingTextClip.text;
      inlineFinalized = false;
    }
  });

  const timelineHoverId = $derived(
    studioSelectionSync.hovered?.origin === 'timeline' ? studioSelectionSync.hovered.clipId : null,
  );

  function hoverFromPreview(clipId: string | null): void {
    studioSelectionSync.setHovered(clipId ? { clipId, subElementId: null, origin: 'preview' } : null);
  }

  /** Un calque qui disparaît sous la souris n'émet pas `pointerleave`. */
  function clearHoverOnRemove(_node: HTMLElement, clipId: string) {
    return {
      destroy() {
        const cur = studioSelectionSync.hovered;
        if (cur?.origin === 'preview' && cur.clipId === clipId) hoverFromPreview(null);
      },
    };
  }

  function focusSelect(node: HTMLTextAreaElement) {
    node.focus();
    node.select();
  }

  function finishInlineEdit(clipId: string, commit: boolean) {
    if (inlineFinalized) return;
    inlineFinalized = true;
    if (commit) {
      void onCommitInlineText(clipId, inlineDraftText);
    } else {
      onCancelInlineText();
    }
  }

  function getVisualScale(): number {
    if (!stageFrameEl) return Math.max(0.01, stageScale);
    const rect = stageFrameEl.getBoundingClientRect();
    return rect.width > 0 ? rect.width / Math.max(1, comp.width) : Math.max(0.01, stageScale);
  }

  function startMoveDrag(e: PointerEvent, box: ClipCanvasBox) {
    if (e.button !== 0 || e.altKey) return;
    e.stopPropagation();
    studio.selectClip(box.clipId);

    const startClientX = e.clientX;
    const startClientY = e.clientY;
    let moved = false;
    let cancelled = false;
    let latestDraft: LiveTransformDraft | null = null;
    const usePercent =
      (box.kind === 'text' || box.kind === 'graphic') && !hasPositionKeyframes(comp, box.clipId);

    const onKeyDown = (ke: KeyboardEvent) => {
      if (ke.key === 'Escape') {
        ke.preventDefault();
        ke.stopPropagation();
        cancelled = true;
        cleanup();
        onDraftChange(null);
        onSnapGuidesChange([]);
      }
    };

    const onPointerMove = (me: PointerEvent) => {
      if (cancelled) return;
      const dxClient = me.clientX - startClientX;
      const dyClient = me.clientY - startClientY;
      if (!moved && Math.hypot(dxClient, dyClient) <= 3) return;

      if (box.locked) {
        if (!moved) {
          moved = true;
          app.notify('info', 'Piste verrouillée : déverrouille-la pour déplacer ce calque.');
        }
        return;
      }

      if (!moved) {
        moved = true;
        activeDragMode = 'move';
        if (studio.playing) studio.pause();
      }

      const vs = getVisualScale();
      let dxComp = dxClient / Math.max(0.01, vs);
      let dyComp = dyClient / Math.max(0.01, vs);
      if (me.shiftKey) {
        if (Math.abs(dxComp) >= Math.abs(dyComp)) dyComp = 0;
        else dxComp = 0;
      }

      const rawCenterX = box.centerX + dxComp;
      const rawCenterY = box.centerY + dyComp;
      const otherBoxes = boxes
        .filter((b) => b.clipId !== box.clipId)
        .map((b) => ({ centerX: b.centerX, centerY: b.centerY, width: b.width, height: b.height }));

      const snapped = computeSnappedPosition({
        rawCenterX,
        rawCenterY,
        boxWidth: box.width,
        boxHeight: box.height,
        compWidth: comp.width,
        compHeight: comp.height,
        otherBoxes,
        enabled: snapGuidesEnabled && !me.ctrlKey && !me.metaKey,
      });

      onSnapGuidesChange(snapped.guides);

      if (usePercent) {
        const xPercent = Math.max(0, Math.min(100, (snapped.centerX / Math.max(1, comp.width)) * 100));
        const yPercent = Math.max(0, Math.min(100, (snapped.centerY / Math.max(1, comp.height)) * 100));
        latestDraft = { clipId: box.clipId, kind: box.kind, xPercent, yPercent };
        hudText = `${Math.round(xPercent)}% · ${Math.round(yPercent)}%`;
      } else {
        const baseX =
          box.kind === 'text' || box.kind === 'graphic'
            ? ((box.xPercent ?? 50) / 100) * comp.width
            : comp.width / 2;
        const baseY =
          box.kind === 'text' || box.kind === 'graphic'
            ? ((box.yPercent ?? 50) / 100) * comp.height
            : comp.height / 2;
        const posX = Math.round(snapped.centerX - baseX);
        const posY = Math.round(snapped.centerY - baseY);
        latestDraft = { clipId: box.clipId, kind: box.kind, posX, posY };
        hudText = `X: ${posX} · Y: ${posY}`;
      }
      onDraftChange(latestDraft);
    };

    const cleanup = () => {
      activeDragMode = null;
      hudText = '';
      window.removeEventListener('pointermove', onPointerMove);
      window.removeEventListener('pointerup', onPointerUp);
      window.removeEventListener('pointercancel', onCancel);
      window.removeEventListener('blur', onCancel);
      window.removeEventListener('keydown', onKeyDown, true);
    };

    const onCancel = () => {
      cancelled = true;
      cleanup();
      onDraftChange(null);
      onSnapGuidesChange([]);
    };

    const onPointerUp = () => {
      cleanup();
      onSnapGuidesChange([]);
      if (!cancelled && moved && !box.locked && latestDraft) {
        void onCommitTransform(latestDraft);
      }
    };

    window.addEventListener('pointermove', onPointerMove);
    window.addEventListener('pointerup', onPointerUp);
    window.addEventListener('pointercancel', onCancel);
    window.addEventListener('blur', onCancel);
    window.addEventListener('keydown', onKeyDown, true);
  }

  function startHandleResize(
    e: PointerEvent,
    box: ClipCanvasBox,
    handle: Exclude<TransformHandleKind, 'rotate'>,
  ) {
    if (e.button !== 0 || box.locked) return;
    e.stopPropagation();
    const targetEl = e.currentTarget as HTMLElement;
    try {
      targetEl.setPointerCapture(e.pointerId);
    } catch {
      // ignore if capture unavailable
    }
    if (studio.playing) studio.pause();

    activeDragMode = 'resize';
    const startClientX = e.clientX;
    const startClientY = e.clientY;
    let cancelled = false;
    let latestDraft: LiveTransformDraft | null = null;
    const isCorner = handle.length === 2;
    const usePercent = (box.kind === 'text' || box.kind === 'graphic') && !hasPositionKeyframes(comp, box.clipId);

    const onKeyDown = (ke: KeyboardEvent) => {
      if (ke.key === 'Escape') {
        ke.preventDefault();
        ke.stopPropagation();
        cancelled = true;
        cleanup();
        onDraftChange(null);
      }
    };

    const onPointerMove = (me: PointerEvent) => {
      if (cancelled) return;
      const vs = getVisualScale();
      const dxComp = (me.clientX - startClientX) / Math.max(0.01, vs);
      const dyComp = (me.clientY - startClientY) / Math.max(0.01, vs);
      const res = computeHandleResize({
        handle,
        dxComp,
        dyComp,
        startScaleX: box.scaleX,
        startScaleY: box.scaleY,
        startPosX: box.posX,
        startPosY: box.posY,
        baseWidth: box.baseWidth,
        baseHeight: box.baseHeight,
        rotationDeg: box.rotationDeg,
        lockAspect: isCorner && !me.shiftKey,
        centered: me.altKey,
      });
      if (usePercent) {
        const nextCenterX = box.centerX + res.shiftCompX;
        const nextCenterY = box.centerY + res.shiftCompY;
        const xPercent = Math.max(0, Math.min(100, (nextCenterX / Math.max(1, comp.width)) * 100));
        const yPercent = Math.max(0, Math.min(100, (nextCenterY / Math.max(1, comp.height)) * 100));
        latestDraft = {
          clipId: box.clipId,
          kind: box.kind,
          scaleX: res.scaleX,
          scaleY: res.scaleY,
          xPercent,
          yPercent,
        };
      } else {
        latestDraft = {
          clipId: box.clipId,
          kind: box.kind,
          scaleX: res.scaleX,
          scaleY: res.scaleY,
          posX: res.posX,
          posY: res.posY,
        };
      }
      hudText = `${Math.round(res.scaleX * 100)}% × ${Math.round(res.scaleY * 100)}%`;
      onDraftChange(latestDraft);
    };

    const cleanup = () => {
      activeDragMode = null;
      hudText = '';
      try {
        targetEl.releasePointerCapture(e.pointerId);
      } catch {
        // ignore
      }
      window.removeEventListener('pointermove', onPointerMove);
      window.removeEventListener('pointerup', onPointerUp);
      window.removeEventListener('pointercancel', onCancel);
      window.removeEventListener('blur', onCancel);
      window.removeEventListener('keydown', onKeyDown, true);
    };

    const onCancel = () => {
      cancelled = true;
      cleanup();
      onDraftChange(null);
    };

    const onPointerUp = () => {
      cleanup();
      if (!cancelled && latestDraft) {
        void onCommitTransform(latestDraft);
      }
    };

    window.addEventListener('pointermove', onPointerMove);
    window.addEventListener('pointerup', onPointerUp);
    window.addEventListener('pointercancel', onCancel);
    window.addEventListener('blur', onCancel);
    window.addEventListener('keydown', onKeyDown, true);
  }

  function startRotateDrag(e: PointerEvent, box: ClipCanvasBox) {
    if (e.button !== 0 || box.locked || !boxEl) return;
    e.stopPropagation();
    const targetEl = e.currentTarget as HTMLElement;
    try {
      targetEl.setPointerCapture(e.pointerId);
    } catch {
      // ignore
    }
    if (studio.playing) studio.pause();

    activeDragMode = 'rotate';
    const rect = boxEl.getBoundingClientRect();
    const centerScreenX = rect.left + rect.width / 2;
    const centerScreenY = rect.top + rect.height / 2;
    const startAngleRad = Math.atan2(e.clientY - centerScreenY, e.clientX - centerScreenX);
    let cancelled = false;
    let latestDraft: LiveTransformDraft | null = null;

    const onKeyDown = (ke: KeyboardEvent) => {
      if (ke.key === 'Escape') {
        ke.preventDefault();
        ke.stopPropagation();
        cancelled = true;
        cleanup();
        onDraftChange(null);
      }
    };

    const onPointerMove = (me: PointerEvent) => {
      if (cancelled) return;
      const rotationDeg = computeRotationDegrees({
        pointerX: me.clientX,
        pointerY: me.clientY,
        centerScreenX,
        centerScreenY,
        startAngleRad,
        startRotationDeg: box.rotationDeg,
        snap15: me.shiftKey,
      });
      latestDraft = { clipId: box.clipId, kind: box.kind, rotationDeg };
      hudText = `${rotationDeg}°`;
      onDraftChange(latestDraft);
    };

    const cleanup = () => {
      activeDragMode = null;
      hudText = '';
      try {
        targetEl.releasePointerCapture(e.pointerId);
      } catch {
        // ignore
      }
      window.removeEventListener('pointermove', onPointerMove);
      window.removeEventListener('pointerup', onPointerUp);
      window.removeEventListener('pointercancel', onCancel);
      window.removeEventListener('blur', onCancel);
      window.removeEventListener('keydown', onKeyDown, true);
    };

    const onCancel = () => {
      cancelled = true;
      cleanup();
      onDraftChange(null);
    };

    const onPointerUp = () => {
      cleanup();
      if (!cancelled && latestDraft) {
        void onCommitTransform(latestDraft);
      }
    };

    window.addEventListener('pointermove', onPointerMove);
    window.addEventListener('pointerup', onPointerUp);
    window.addEventListener('pointercancel', onCancel);
    window.addEventListener('blur', onCancel);
    window.addEventListener('keydown', onKeyDown, true);
  }

  const HANDLES: Array<{ kind: Exclude<TransformHandleKind, 'rotate'>; cls: string }> = [
    { kind: 'nw', cls: 'is-nw' },
    { kind: 'n', cls: 'is-n' },
    { kind: 'ne', cls: 'is-ne' },
    { kind: 'e', cls: 'is-e' },
    { kind: 'se', cls: 'is-se' },
    { kind: 's', cls: 'is-s' },
    { kind: 'sw', cls: 'is-sw' },
    { kind: 'w', cls: 'is-w' },
  ];
</script>

{#each boxes as box (box.clipId)}
  {#if occludedBelowZ === null || box.zIndex > occludedBelowZ}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div
    class="stage-hit-box"
    class:is-hovered-from-timeline={timelineHoverId === box.clipId}
    data-hit-clip-id={box.clipId}
    use:clearHoverOnRemove={box.clipId}
    onpointerenter={() => hoverFromPreview(box.clipId)}
    onpointerleave={() => hoverFromPreview(null)}
    style="
      left:{(box.centerX / Math.max(1, comp.width)) * 100}%;
      top:{(box.centerY / Math.max(1, comp.height)) * 100}%;
      width:{(box.width / Math.max(1, comp.width)) * 100}%;
      height:{(box.height / Math.max(1, comp.height)) * 100}%;
      z-index:{20 + box.zIndex};
      transform: translate(-50%, -50%) rotate({box.rotationDeg}deg);
    "
    onclick={(e) => e.stopPropagation()}
    onpointerdown={(e) => startMoveDrag(e, box)}
    ondblclick={(e) => {
      e.stopPropagation();
      if (box.kind === 'text' && !box.locked) {
        onStartInlineTextEdit(box.clipId);
      } else if (!expandedMode) {
        studio.expandedPreviewOpen = true;
      }
    }}
  ></div>
  {:else if timelineHoverId === box.clipId}
    <div
      class="stage-hover-outline is-hovered-from-timeline"
      style="
        left:{(box.centerX / Math.max(1, comp.width)) * 100}%;
        top:{(box.centerY / Math.max(1, comp.height)) * 100}%;
        width:{(box.width / Math.max(1, comp.width)) * 100}%;
        height:{(box.height / Math.max(1, comp.height)) * 100}%;
        z-index:{20 + box.zIndex};
        transform: translate(-50%, -50%) rotate({box.rotationDeg}deg);
      "
    ></div>
  {/if}
{/each}

{#if selectedBox && editingTextClipId !== selectedBox.clipId}
  <div
    bind:this={boxEl}
    class="stage-transform-box"
    class:is-locked={selectedBox.locked}
    class:is-compact-box={selectedBox.width * stageScale < 56 || selectedBox.height * stageScale < 56}
    style="
      left:{(selectedBox.centerX / Math.max(1, comp.width)) * 100}%;
      top:{(selectedBox.centerY / Math.max(1, comp.height)) * 100}%;
      width:{(selectedBox.width / Math.max(1, comp.width)) * 100}%;
      height:{(selectedBox.height / Math.max(1, comp.height)) * 100}%;
      z-index:{Math.max(50, 25 + maxBoxZ)};
      transform: translate(-50%, -50%) rotate({selectedBox.rotationDeg}deg);
    "
  >
    {#if selectedBox.locked}
      <div class="stage-transform-hud is-locked">
        <Icon name="lock" size={10} />
        <span>Verrouillé</span>
      </div>
    {:else if activeDragMode && hudText}
      <div class="stage-transform-hud mono">{hudText}</div>
    {/if}

    {#if !selectedBox.locked}
      <div class="stage-rotate-stem"></div>
      <button
        type="button"
        class="stage-rotate-handle"
        aria-label="Pivoter le calque"
        title="Glisser pour pivoter (Maj : pas de 15°)"
        onclick={(e) => e.stopPropagation()}
        onpointerdown={(e) => startRotateDrag(e, selectedBox)}
      >
        <Icon name="rotateCw" size={10} />
      </button>

      {#each HANDLES as h (h.kind)}
        <button
          type="button"
          class="stage-handle {h.cls}"
          aria-label="Redimensionner le calque"
          title="Glisser pour redimensionner (Maj : libre · Alt : depuis le centre)"
          onclick={(e) => e.stopPropagation()}
          onpointerdown={(e) => startHandleResize(e, selectedBox, h.kind)}
        ></button>
      {/each}
    {/if}
  </div>
{/if}

{#if editingTextClip}
  {@const editLeft = editingTextBox ? (editingTextBox.centerX / Math.max(1, comp.width)) * 100 : editingTextClip.x_percent}
  {@const editTop = editingTextBox ? (editingTextBox.centerY / Math.max(1, comp.height)) * 100 : editingTextClip.y_percent}
  {@const editRot = editingTextBox?.rotationDeg ?? 0}
  <textarea
    class="stage-inline-text-editor"
    aria-label="Éditer le texte"
    use:focusSelect
    bind:value={inlineDraftText}
    style="
      left:{editLeft}%;
      top:{editTop}%;
      color:{editingTextClip.color_hex};
      font-size:{Math.max(12, Math.round(editingTextClip.font_size_px * stageScale))}px;
      font-weight:{editingTextClip.bold ? 800 : 500};
      text-align:{editingTextClip.alignment || 'center'};
      z-index:{Math.max(70, 30 + maxBoxZ)};
      transform: translate(-50%, -50%) rotate({editRot}deg);
    "
    onpointerdown={(e) => e.stopPropagation()}
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        finishInlineEdit(editingTextClip.clip_id, false);
      } else if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
        e.preventDefault();
        e.stopPropagation();
        finishInlineEdit(editingTextClip.clip_id, true);
      }
    }}
    onblur={() => finishInlineEdit(editingTextClip.clip_id, true)}
  ></textarea>
{/if}

<style>
  .stage-hover-outline { position: absolute; pointer-events: none; }
  .is-hovered-from-timeline { outline: 1.5px dashed var(--accent); outline-offset: -1px; }
</style>
