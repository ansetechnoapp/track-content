<script lang="ts">
  import { studio } from '../../../lib/studio.svelte';
  import {
    normalizeAnimationProperty,
    normalizeKeyframeInterpolation,
  } from '../../../lib/studio/studioHelpers';
  import { motionWorkspace, type EasingPresetId } from '../../../lib/motionWorkspace.svelte';
  import {
    MOTION_ANIM_PROPERTIES,
    clampBezierHandle,
    sampleCubicBezierSpeedProfile,
  } from './motionKeyframeHelpers';

  const PRESETS: Array<{ id: EasingPresetId; label: string }> = [
    { id: 'linear', label: 'Linéaire' },
    { id: 'ease', label: 'Easy Ease' },
    { id: 'ease_out_expo', label: 'Ease Out Expo' },
    { id: 'snap', label: 'Snap' },
    { id: 'overshoot', label: 'Overshoot' },
    { id: 'hold', label: 'Maintien' },
  ];

  const comp = $derived(studio.activeComp);
  const targetId = $derived(motionWorkspace.selectedGroupId ?? studio.selectedClipId);
  const prop = $derived(motionWorkspace.selectedAnimProp);

  const sortedKeys = $derived.by(() => {
    if (!comp || !targetId) return [];
    const norm = normalizeAnimationProperty(prop);
    return (comp.keyframes ?? [])
      .filter((k) => k.clip_id === targetId && normalizeAnimationProperty(k.property) === norm)
      .sort((a, b) => a.frame - b.frame);
  });

  let selectedSegmentFrame = $state<number | null>(null);

  $effect(() => {
    void targetId;
    void prop;
    selectedSegmentFrame = null;
  });

  const activeKey = $derived.by(() => {
    if (sortedKeys.length === 0) return null;
    if (selectedSegmentFrame !== null) {
      const exact = sortedKeys.find((k) => k.frame === selectedSegmentFrame);
      if (exact) return exact;
    }
    return (
      sortedKeys.find((k) => normalizeKeyframeInterpolation(k.interpolation).kind === 'CubicBezier') ??
      sortedKeys[0]
    );
  });

  let dragHandles = $state<[number, number, number, number] | null>(null);

  const activeBezier = $derived.by<[number, number, number, number]>(() => {
    if (dragHandles) return dragHandles;
    if (!activeKey) return [0.42, 0, 0.58, 1];
    const norm = normalizeKeyframeInterpolation(activeKey.interpolation);
    if (norm.kind === 'CubicBezier') {
      return [norm.x1, norm.y1, norm.x2, norm.y2];
    }
    return [0.42, 0, 0.58, 1];
  });

  let svgEl = $state<SVGSVGElement | null>(null);

  function commitBezier(next: [number, number, number, number]): void {
    if (!targetId || !activeKey) return;
    void studio.updateClipExtended(targetId, {
      setKeyframe: {
        property: prop,
        frame: activeKey.frame,
        value: activeKey.value,
        interpolation: 'CubicBezier',
        x1: next[0],
        y1: next[1],
        x2: next[2],
        y2: next[3],
      },
    });
  }

  function updateBezierCoord(index: 0 | 1 | 2 | 3, value: number): void {
    if (!Number.isFinite(value)) return;
    const next: [number, number, number, number] = [...activeBezier];
    next[index] =
      index === 0 || index === 2
        ? Math.max(0, Math.min(1, value))
        : Math.max(-0.5, Math.min(1.5, value));
    commitBezier(next);
  }

  function startHandleDrag(e: PointerEvent, handle: 'p1' | 'p2'): void {
    if (!svgEl || !activeKey || e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();

    const onMove = (ev: PointerEvent) => {
      if (!svgEl) return;
      const rect = svgEl.getBoundingClientRect();
      const svgX = ((ev.clientX - rect.left) / Math.max(1, rect.width)) * 260;
      const svgY = ((ev.clientY - rect.top) / Math.max(1, rect.height)) * 200;
      const normX = (svgX - 30) / 200;
      const normY = (150 - svgY) / 90;
      const clamped = clampBezierHandle(normX, normY, ev.shiftKey);
      const base = dragHandles ?? activeBezier;
      dragHandles =
        handle === 'p1'
          ? [clamped.x, clamped.y, base[2], base[3]]
          : [base[0], base[1], clamped.x, clamped.y];
    };

    const onUp = () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      if (dragHandles) {
        const finalHandles = dragHandles;
        dragHandles = null;
        commitBezier(finalHandles);
      }
    };

    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
  }

  function toSvgX(x: number): number {
    return 30 + x * 200;
  }
  function toSvgY(y: number): number {
    return 150 - y * 90;
  }

  const pathD = $derived(
    `M ${toSvgX(0)} ${toSvgY(0)} C ${toSvgX(activeBezier[0])} ${toSvgY(activeBezier[1])}, ${toSvgX(activeBezier[2])} ${toSvgY(activeBezier[3])}, ${toSvgX(1)} ${toSvgY(1)}`,
  );

  const speedProfile = $derived(
    sampleCubicBezierSpeedProfile(activeBezier[0], activeBezier[1], activeBezier[2], activeBezier[3]),
  );

  const speedLineD = $derived(
    speedProfile.points
      .map((pt, idx) => `${idx === 0 ? 'M' : 'L'} ${toSvgX(pt.x).toFixed(1)} ${toSvgY(pt.speed).toFixed(1)}`)
      .join(' '),
  );

  const speedAreaD = $derived(
    `${speedLineD} L ${toSvgX(1).toFixed(1)} ${toSvgY(0).toFixed(1)} L ${toSvgX(0).toFixed(1)} ${toSvgY(0).toFixed(1)} Z`,
  );
</script>

<div class="motion-curve-editor">
  <div class="motion-ds-toolbar">
    <div class="motion-ds-actions">
      <span class="motion-ds-title">Graph Editor</span>
      <select
        class="motion-curve-prop-select"
        value={prop}
        onchange={(e) => (motionWorkspace.selectedAnimProp = (e.currentTarget as HTMLSelectElement).value)}
      >
        {#each MOTION_ANIM_PROPERTIES as opt (opt.id)}
          <option value={opt.id}>{opt.label}</option>
        {/each}
      </select>
      {#if sortedKeys.length >= 2}
        <select
          class="motion-curve-prop-select"
          value={activeKey?.frame ?? sortedKeys[0].frame}
          onchange={(e) => (selectedSegmentFrame = Number((e.currentTarget as HTMLSelectElement).value))}
        >
          {#each sortedKeys.slice(0, -1) as k, i (k.frame)}
            <option value={k.frame}>F{k.frame} → F{sortedKeys[i + 1].frame}</option>
          {/each}
        </select>
      {/if}
      <div class="motion-curve-modes">
        <button
          type="button"
          class="motion-mini-btn"
          class:active={motionWorkspace.graphMode === 'curve'}
          onclick={() => (motionWorkspace.graphMode = 'curve')}
        >
          Courbe (Valeur)
        </button>
        <button
          type="button"
          class="motion-mini-btn"
          class:active={motionWorkspace.graphMode === 'speed'}
          onclick={() => (motionWorkspace.graphMode = 'speed')}
        >
          Vitesse (Speed)
        </button>
      </div>
    </div>
    <div class="motion-curve-presets">
      {#each PRESETS as p (p.id)}
        <button
          type="button"
          class="motion-mini-btn"
          disabled={!targetId}
          onclick={() => targetId && motionWorkspace.applyEasingPresetAtPlayhead(targetId, prop, p.id, activeKey?.frame)}
        >
          {p.label}
        </button>
      {/each}
    </div>
  </div>

  <div class="motion-curve-body">
    <svg bind:this={svgEl} viewBox="0 0 260 200" class="motion-curve-svg" aria-label="Graph Editor Bézier">
      <rect x="30" y="60" width="200" height="90" fill="none" stroke="var(--separator)" />
      {#each [0.25, 0.5, 0.75] as g (g)}
        <line x1={toSvgX(g)} y1="60" x2={toSvgX(g)} y2="150" stroke="var(--separator)" stroke-opacity="0.45" />
        <line x1="30" y1={toSvgY(g)} x2="230" y2={toSvgY(g)} stroke="var(--separator)" stroke-opacity="0.45" />
      {/each}

      {#if motionWorkspace.graphMode === 'curve'}
        <line
          x1={toSvgX(0)}
          y1={toSvgY(0)}
          x2={toSvgX(activeBezier[0])}
          y2={toSvgY(activeBezier[1])}
          stroke="var(--accent, #22b8cf)"
          stroke-opacity="0.55"
          stroke-dasharray="3 3"
        />
        <line
          x1={toSvgX(1)}
          y1={toSvgY(1)}
          x2={toSvgX(activeBezier[2])}
          y2={toSvgY(activeBezier[3])}
          stroke="var(--accent, #22b8cf)"
          stroke-opacity="0.55"
          stroke-dasharray="3 3"
        />
        <path d={pathD} fill="none" stroke="var(--accent, #22b8cf)" stroke-width="2.5" />
        <circle
          cx={toSvgX(activeBezier[0])}
          cy={toSvgY(activeBezier[1])}
          r="5.5"
          fill="var(--accent, #22b8cf)"
          class="motion-curve-handle"
          role="slider"
          aria-label="Point de contrôle P1"
          aria-valuenow={Math.round(activeBezier[0] * 100)}
          tabindex="0"
          onpointerdown={(e) => startHandleDrag(e, 'p1')}
        />
        <circle
          cx={toSvgX(activeBezier[2])}
          cy={toSvgY(activeBezier[3])}
          r="5.5"
          fill="var(--accent, #22b8cf)"
          class="motion-curve-handle"
          role="slider"
          aria-label="Point de contrôle P2"
          aria-valuenow={Math.round(activeBezier[2] * 100)}
          tabindex="0"
          onpointerdown={(e) => startHandleDrag(e, 'p2')}
        />
      {:else}
        <path d={speedAreaD} fill="var(--accent-soft, rgba(34,184,207,0.18))" />
        <path d={speedLineD} fill="none" stroke="var(--accent, #22b8cf)" stroke-width="2.2" />
        <text x="226" y="54" text-anchor="end" fill="var(--accent, #22b8cf)" font-size="10" font-weight="600">
          Pic : {speedProfile.peakMultiplier.toFixed(2)}×
        </text>
      {/if}
    </svg>
    <div class="motion-curve-coords">
      <div class="motion-field-row">
        <label class="motion-field">
          <span>x1</span>
          <input type="number" step="0.05" min="0" max="1" disabled={!activeKey} value={activeBezier[0].toFixed(2)} onchange={(e) => updateBezierCoord(0, Number((e.currentTarget as HTMLInputElement).value))} />
        </label>
        <label class="motion-field">
          <span>y1</span>
          <input type="number" step="0.05" min="-0.5" max="1.5" disabled={!activeKey} value={activeBezier[1].toFixed(2)} onchange={(e) => updateBezierCoord(1, Number((e.currentTarget as HTMLInputElement).value))} />
        </label>
      </div>
      <div class="motion-field-row">
        <label class="motion-field">
          <span>x2</span>
          <input type="number" step="0.05" min="0" max="1" disabled={!activeKey} value={activeBezier[2].toFixed(2)} onchange={(e) => updateBezierCoord(2, Number((e.currentTarget as HTMLInputElement).value))} />
        </label>
        <label class="motion-field">
          <span>y2</span>
          <input type="number" step="0.05" min="-0.5" max="1.5" disabled={!activeKey} value={activeBezier[3].toFixed(2)} onchange={(e) => updateBezierCoord(3, Number((e.currentTarget as HTMLInputElement).value))} />
        </label>
      </div>
    </div>
  </div>
</div>
