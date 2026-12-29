<script lang="ts">
  import { studio } from '../../../lib/studio.svelte';
  import { motionWorkspace } from '../../../lib/motionWorkspace.svelte';
  import { isEditableKeyboardTarget, isImeComposing } from '../../../lib/keyboardTarget';
  import type { Composition, VectorRigSpec } from '../../../lib/types';
  import {
    buildDragShapeSpec,
    buildNormalizedPathClipFromCanvasPoints,
    convertElementToEditablePath,
    parseEditableSvgPath,
    serializeEditableSvgPath,
    type EditableNode,
    type Vec2,
  } from './motionVectorHelpers';

  let {
    comp,
    stageFrameEl,
    activeTool,
  }: {
    comp: Composition;
    stageFrameEl: HTMLElement | null;
    activeTool: string;
  } = $props();

  let dragStart = $state<Vec2 | null>(null);
  let dragEnd = $state<Vec2 | null>(null);
  let dragShift = $state(false);
  let dragAlt = $state(false);

  let penNodes = $state<EditableNode[]>([]);
  let hoverPt = $state<Vec2 | null>(null);
  let selectedNodeIdx = $state<number | null>(null);

  function toCanvasPct(e: PointerEvent): Vec2 {
    if (!stageFrameEl) return { x: 50, y: 50 };
    const r = stageFrameEl.getBoundingClientRect();
    return {
      x: Math.max(0, Math.min(100, ((e.clientX - r.left) / Math.max(1, r.width)) * 100)),
      y: Math.max(0, Math.min(100, ((e.clientY - r.top) / Math.max(1, r.height)) * 100)),
    };
  }

  const selectedGraphic = $derived(
    comp.graphic_clips.find((g) => g.clip_id === studio.selectedClipId) ?? null,
  );
  const activeRig = $derived<VectorRigSpec | null>(
    motionWorkspace.liveVectorRigOverride &&
      motionWorkspace.liveVectorRigOverride.clipId === selectedGraphic?.clip_id
      ? motionWorkspace.liveVectorRigOverride.rig
      : (selectedGraphic?.box_style?.vector_rig ?? null),
  );
  const safeElIdx = $derived(
    activeRig && activeRig.elements.length > 0
      ? Math.max(0, Math.min(activeRig.elements.length - 1, motionWorkspace.selectedVectorElementIndex))
      : 0,
  );
  const activeElement = $derived(activeRig?.elements?.[safeElIdx] ?? null);

  const clipBox = $derived.by(() => {
    if (!selectedGraphic) return { l: 36, t: 36, w: 28, h: 28 };
    const w = selectedGraphic.box_style?.width_percent ?? 28;
    const h = selectedGraphic.box_style?.height_percent ?? 28;
    return {
      l: selectedGraphic.x_percent - w * 0.5,
      t: selectedGraphic.y_percent - h * 0.5,
      w,
      h,
    };
  });

  const editablePath = $derived.by(() => {
    if (!activeElement || activeElement.kind !== 'path') return null;
    return parseEditableSvgPath(activeElement.d, activeElement.view_box ?? [0, 0, 100, 100]);
  });

  function vbToCanvas(pt: Vec2): Vec2 {
    const vb = editablePath?.viewBox ?? [0, 0, 100, 100];
    return {
      x: clipBox.l + ((pt.x - vb[0]) / Math.max(1, vb[2])) * clipBox.w,
      y: clipBox.t + ((pt.y - vb[1]) / Math.max(1, vb[3])) * clipBox.h,
    };
  }

  function canvasToVb(pt: Vec2): Vec2 {
    const vb = editablePath?.viewBox ?? [0, 0, 100, 100];
    return {
      x: vb[0] + ((pt.x - clipBox.l) / Math.max(1, clipBox.w)) * vb[2],
      y: vb[1] + ((pt.y - clipBox.t) / Math.max(1, clipBox.h)) * vb[3],
    };
  }

  function commitPen(closed: boolean): void {
    if (penNodes.length < 2) {
      penNodes = [];
      return;
    }
    const built = buildNormalizedPathClipFromCanvasPoints(
      penNodes,
      closed,
      motionWorkspace.shapeFillColor,
      closed ? motionWorkspace.shapeFillColor : 'none',
      motionWorkspace.shapeStrokeWidth,
    );
    penNodes = [];
    void motionWorkspace.createDrawnPath(built);
  }

  function handleOverlayPointerDown(e: PointerEvent): void {
    if (e.button !== 0 || e.altKey) return;
    e.stopPropagation();
    const pt = toCanvasPct(e);

    if (activeTool === 'shape') {
      dragStart = pt;
      dragEnd = pt;
      dragShift = e.shiftKey;
      dragAlt = e.altKey;
      const onMove = (ev: PointerEvent) => {
        dragEnd = toCanvasPct(ev);
        dragShift = ev.shiftKey;
        dragAlt = ev.altKey;
      };
      const onUp = () => {
        window.removeEventListener('pointermove', onMove);
        window.removeEventListener('pointerup', onUp);
        if (dragStart && dragEnd) {
          const dist = Math.hypot(dragEnd.x - dragStart.x, dragEnd.y - dragStart.y);
          if (dist > 1.5) {
            const spec = buildDragShapeSpec(motionWorkspace.shapePreset, dragStart, dragEnd, {
              shiftKey: dragShift,
              altKey: dragAlt,
              aspectRatio: comp.width / Math.max(1, comp.height),
              colorHex: motionWorkspace.shapeFillColor,
              strokeColor: motionWorkspace.shapeStrokeColor,
              strokeWidth: motionWorkspace.shapeStrokeWidth,
            });
            void motionWorkspace.createDrawnShape({
              xPercent: spec.xPercent,
              yPercent: spec.yPercent,
              label: spec.label,
              boxStyle: spec.boxStyle,
              keepTool: false,
            });
          } else {
            void motionWorkspace.createShapeAt(dragStart.x, dragStart.y, motionWorkspace.shapePreset, dragShift);
          }
        }
        dragStart = null;
        dragEnd = null;
      };
      window.addEventListener('pointermove', onMove);
      window.addEventListener('pointerup', onUp);
      return;
    }

    if (activeTool === 'pen') {
      if (penNodes.length >= 2) {
        const first = penNodes[0];
        if (Math.hypot(pt.x - first.x, pt.y - first.y) < 1.8) {
          commitPen(true);
          return;
        }
      }
      const newNode: EditableNode = { x: pt.x, y: pt.y, inHandle: null, outHandle: null };
      penNodes = [...penNodes, newNode];
      const idx = penNodes.length - 1;

      const onMove = (ev: PointerEvent) => {
        const cur = toCanvasPct(ev);
        if (Math.hypot(cur.x - pt.x, cur.y - pt.y) > 0.6) {
          const next = [...penNodes];
          next[idx] = {
            x: pt.x,
            y: pt.y,
            outHandle: cur,
            inHandle: { x: 2 * pt.x - cur.x, y: 2 * pt.y - cur.y },
          };
          penNodes = next;
        }
      };
      const onUp = () => {
        window.removeEventListener('pointermove', onMove);
        window.removeEventListener('pointerup', onUp);
      };
      window.addEventListener('pointermove', onMove);
      window.addEventListener('pointerup', onUp);
    }
  }

  function startNodeDrag(
    e: PointerEvent,
    idx: number,
    part: 'anchor' | 'in' | 'out',
  ): void {
    if (!selectedGraphic || !activeRig || !editablePath || e.button !== 0) return;
    e.stopPropagation();
    selectedNodeIdx = idx;

    const onMove = (ev: PointerEvent) => {
      if (!selectedGraphic || !activeRig || !editablePath) return;
      const vbPt = canvasToVb(toCanvasPct(ev));
      const nodes = editablePath.nodes.map((n) => ({
        ...n,
        inHandle: n.inHandle ? { ...n.inHandle } : null,
        outHandle: n.outHandle ? { ...n.outHandle } : null,
      }));
      const node = nodes[idx];
      if (!node) return;
      if (part === 'anchor') {
        const dx = vbPt.x - node.x;
        const dy = vbPt.y - node.y;
        node.x = vbPt.x;
        node.y = vbPt.y;
        if (node.inHandle) {
          node.inHandle.x += dx;
          node.inHandle.y += dy;
        }
        if (node.outHandle) {
          node.outHandle.x += dx;
          node.outHandle.y += dy;
        }
      } else if (part === 'in') {
        node.inHandle = vbPt;
        if (!ev.altKey && node.outHandle) {
          node.outHandle = { x: 2 * node.x - vbPt.x, y: 2 * node.y - vbPt.y };
        }
      } else {
        node.outHandle = vbPt;
        if (!ev.altKey && node.inHandle) {
          node.inHandle = { x: 2 * node.x - vbPt.x, y: 2 * node.y - vbPt.y };
        }
      }
      const nextRig = structuredClone($state.snapshot(activeRig));
      const targetEl = nextRig.elements[safeElIdx];
      if (targetEl?.kind === 'path') {
        targetEl.d = serializeEditableSvgPath({ ...editablePath, nodes });
        motionWorkspace.liveVectorRigOverride = { clipId: selectedGraphic.clip_id, rig: nextRig };
      }
    };

    const onUp = () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      const ov = motionWorkspace.liveVectorRigOverride;
      motionWorkspace.liveVectorRigOverride = null;
      if (ov && selectedGraphic && ov.clipId === selectedGraphic.clip_id) {
        void motionWorkspace.updateGraphic(selectedGraphic.clip_id, { vectorRig: ov.rig });
      }
    };

    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
  }

  function handleKeyDown(e: KeyboardEvent): void {
    if (isEditableKeyboardTarget(e.target) || isImeComposing(e)) return;
    if (activeTool === 'pen' && penNodes.length > 0) {
      if (e.key === 'Enter') {
        e.preventDefault();
        commitPen(false);
      } else if (e.key === 'Backspace') {
        e.preventDefault();
        penNodes = penNodes.slice(0, -1);
      } else if (e.key === 'Escape') {
        e.preventDefault();
        penNodes = [];
      }
    } else if (
      activeTool === 'node' &&
      (e.key === 'Delete' || e.key === 'Backspace') &&
      selectedNodeIdx !== null &&
      selectedGraphic &&
      activeRig &&
      editablePath &&
      editablePath.nodes.length >= 3
    ) {
      e.preventDefault();
      const nodes = editablePath.nodes.filter((_, i) => i !== selectedNodeIdx);
      const nextRig = structuredClone($state.snapshot(activeRig));
      const targetEl = nextRig.elements[safeElIdx];
      if (targetEl?.kind === 'path') {
        targetEl.d = serializeEditableSvgPath({ ...editablePath, nodes });
        selectedNodeIdx = null;
        void motionWorkspace.updateGraphic(selectedGraphic.clip_id, { vectorRig: nextRig });
      }
    }
  }

  function toggleNodeSmooth(e: MouseEvent, idx: number): void {
    e.stopPropagation();
    if (!selectedGraphic || !activeRig || !editablePath) return;
    const nodes = editablePath.nodes.map((n) => ({
      ...n,
      inHandle: n.inHandle ? { ...n.inHandle } : null,
      outHandle: n.outHandle ? { ...n.outHandle } : null,
    }));
    const node = nodes[idx];
    if (!node) return;
    if (node.inHandle || node.outHandle) {
      node.inHandle = null;
      node.outHandle = null;
    } else {
      const prev = nodes[(idx - 1 + nodes.length) % nodes.length];
      const next = nodes[(idx + 1) % nodes.length];
      const tx = (next.x - prev.x) * 0.25;
      const ty = (next.y - prev.y) * 0.25;
      node.inHandle = { x: node.x - tx, y: node.y - ty };
      node.outHandle = { x: node.x + tx, y: node.y + ty };
    }
    const nextRig = structuredClone($state.snapshot(activeRig));
    const targetEl = nextRig.elements[safeElIdx];
    if (targetEl?.kind === 'path') {
      targetEl.d = serializeEditableSvgPath({ ...editablePath, nodes });
      void motionWorkspace.updateGraphic(selectedGraphic.clip_id, { vectorRig: nextRig });
    }
  }
</script>

<svelte:window onkeydown={handleKeyDown} />

<!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
<div
  class="motion-vector-overlay"
  onclick={(e) => e.stopPropagation()}
  ondblclick={(e) => e.stopPropagation()}
  onpointerdown={handleOverlayPointerDown}
  onpointermove={(e) => {
    if (activeTool === 'pen') hoverPt = toCanvasPct(e);
  }}
>
  <svg viewBox="0 0 100 100" preserveAspectRatio="none" class="motion-vector-overlay-svg">
    {#if activeTool === 'shape' && dragStart && dragEnd}
      {@const spec = buildDragShapeSpec(motionWorkspace.shapePreset, dragStart, dragEnd, {
        shiftKey: dragShift,
        altKey: dragAlt,
        aspectRatio: comp.width / Math.max(1, comp.height),
        colorHex: motionWorkspace.shapeFillColor,
        strokeColor: motionWorkspace.shapeStrokeColor,
        strokeWidth: motionWorkspace.shapeStrokeWidth,
      })}
      {@const l = spec.xPercent - spec.widthPercent * 0.5}
      {@const t = spec.yPercent - spec.heightPercent * 0.5}
      {#if motionWorkspace.shapePreset === 'circle'}
        <ellipse cx={spec.xPercent} cy={spec.yPercent} rx={spec.widthPercent * 0.5} ry={spec.heightPercent * 0.5} fill="rgba(34,184,207,0.14)" stroke="#22b8cf" stroke-width="0.4" stroke-dasharray="1 1" />
      {:else if motionWorkspace.shapePreset === 'line'}
        <line x1={dragStart.x} y1={dragStart.y} x2={dragEnd.x} y2={dragEnd.y} stroke="#22b8cf" stroke-width="0.5" stroke-dasharray="1 1" />
      {:else}
        <rect x={l} y={t} width={spec.widthPercent} height={spec.heightPercent} fill="rgba(34,184,207,0.14)" stroke="#22b8cf" stroke-width="0.4" stroke-dasharray="1 1" />
      {/if}
    {/if}

    {#if activeTool === 'pen' && penNodes.length > 0}
      {@const d = serializeEditableSvgPath({ nodes: penNodes, closed: false, viewBox: [0, 0, 100, 100] })}
      <path {d} fill="none" stroke="#22b8cf" stroke-width="0.45" />
      {#if hoverPt}
        {@const last = penNodes[penNodes.length - 1]}
        <line x1={last.x} y1={last.y} x2={hoverPt.x} y2={hoverPt.y} stroke="#22b8cf" stroke-width="0.3" stroke-dasharray="0.8 0.8" />
      {/if}
      {#each penNodes as n, idx (idx)}
        {#if n.inHandle}
          <line x1={n.x} y1={n.y} x2={n.inHandle.x} y2={n.inHandle.y} stroke="#22b8cf" stroke-width="0.25" />
          <circle cx={n.inHandle.x} cy={n.inHandle.y} r="0.6" fill="#22b8cf" />
        {/if}
        {#if n.outHandle}
          <line x1={n.x} y1={n.y} x2={n.outHandle.x} y2={n.outHandle.y} stroke="#22b8cf" stroke-width="0.25" />
          <circle cx={n.outHandle.x} cy={n.outHandle.y} r="0.6" fill="#22b8cf" />
        {/if}
        <rect x={n.x - 0.8} y={n.y - 0.8} width="1.6" height="1.6" fill={idx === 0 ? '#f59e0b' : '#ffffff'} stroke="#22b8cf" stroke-width="0.3" />
      {/each}
    {/if}

    {#if activeTool === 'node' && editablePath}
      {@const guideD = serializeEditableSvgPath({
        ...editablePath,
        nodes: editablePath.nodes.map((n) => ({
          ...vbToCanvas(n),
          inHandle: n.inHandle ? vbToCanvas(n.inHandle) : null,
          outHandle: n.outHandle ? vbToCanvas(n.outHandle) : null,
        })),
      })}
      <path d={guideD} fill="none" stroke="rgba(34,184,207,0.55)" stroke-width="0.3" stroke-dasharray="0.9 0.9" />
      {#each editablePath.nodes as n, idx (idx)}
        {@const c = vbToCanvas(n)}
        {#if n.inHandle}
          {@const hi = vbToCanvas(n.inHandle)}
          <line x1={c.x} y1={c.y} x2={hi.x} y2={hi.y} stroke="#22b8cf" stroke-width="0.25" />
          <circle cx={hi.x} cy={hi.y} r="0.7" fill="#22b8cf" class="motion-node-handle" onpointerdown={(e) => startNodeDrag(e, idx, 'in')} />
        {/if}
        {#if n.outHandle}
          {@const ho = vbToCanvas(n.outHandle)}
          <line x1={c.x} y1={c.y} x2={ho.x} y2={ho.y} stroke="#22b8cf" stroke-width="0.25" />
          <circle cx={ho.x} cy={ho.y} r="0.7" fill="#22b8cf" class="motion-node-handle" onpointerdown={(e) => startNodeDrag(e, idx, 'out')} />
        {/if}
        <rect
          x={c.x - 0.85}
          y={c.y - 0.85}
          width="1.7"
          height="1.7"
          fill={selectedNodeIdx === idx ? '#f59e0b' : '#ffffff'}
          stroke="#22b8cf"
          stroke-width="0.3"
          class="motion-node-anchor"
          onpointerdown={(e) => startNodeDrag(e, idx, 'anchor')}
          ondblclick={(e) => toggleNodeSmooth(e, idx)}
        />
      {/each}
    {/if}
  </svg>

  {#if activeTool === 'shape' && dragStart && dragEnd}
    {@const spec = buildDragShapeSpec(motionWorkspace.shapePreset, dragStart, dragEnd, {
      shiftKey: dragShift,
      altKey: dragAlt,
      aspectRatio: comp.width / Math.max(1, comp.height),
      colorHex: motionWorkspace.shapeFillColor,
      strokeColor: motionWorkspace.shapeStrokeColor,
      strokeWidth: motionWorkspace.shapeStrokeWidth,
    })}
    <div class="motion-drag-dims">{spec.widthPercent.toFixed(0)}% × {spec.heightPercent.toFixed(0)}%</div>
  {/if}

  {#if activeTool === 'pen' && penNodes.length > 0}
    <div class="motion-pen-bar">
      <button type="button" class="motion-mini-btn" onclick={() => commitPen(false)}>Terminer (Entrée)</button>
      <button type="button" class="motion-mini-btn" onclick={() => commitPen(true)}>Fermer</button>
      <button type="button" class="motion-mini-btn" onclick={() => (penNodes = [])}>Annuler (Échap)</button>
    </div>
  {/if}

  {#if activeTool === 'node' && selectedGraphic && activeRig && activeElement && activeElement.kind !== 'path'}
    <div class="motion-pen-bar">
      <button
        type="button"
        class="motion-mini-btn active"
        onclick={() => {
          const nextRig = structuredClone($state.snapshot(activeRig));
          nextRig.elements[safeElIdx] = convertElementToEditablePath(nextRig.elements[safeElIdx]);
          void motionWorkspace.updateGraphic(selectedGraphic.clip_id, { vectorRig: nextRig });
        }}
      >
        Convertir en tracé éditable
      </button>
    </div>
  {/if}
</div>
