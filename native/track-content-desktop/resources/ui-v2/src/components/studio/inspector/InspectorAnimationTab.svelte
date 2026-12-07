<script lang="ts">
  import { studio, type KeyframeEntry } from '../../../lib/studio.svelte';
  import {
    normalizeAnimationProperty,
    normalizeKeyframeInterpolation,
  } from '../../../lib/studio/studioHelpers';

  let {
    selectedId,
    selectedTrackLocked,
    playheadInsideClip,
    localTimeUs,
    currentFrame,
    updateExtended,
  }: {
    selectedId: string;
    selectedTrackLocked: boolean;
    playheadInsideClip: boolean;
    localTimeUs: number;
    currentFrame: number;
    updateExtended: (patch: Record<string, unknown>) => void;
  } = $props();

  const comp = $derived(studio.activeComp);

  let animProp = $state<string>('Opacity');

  const ANIM_PROPERTIES = [
    { id: 'PositionX', label: 'Position X', unit: 'px', factor: 1, min: -4000, max: 4000, step: 1 },
    { id: 'PositionY', label: 'Position Y', unit: 'px', factor: 1, min: -4000, max: 4000, step: 1 },
    { id: 'ScaleX', label: 'Échelle X', unit: '×', factor: 1, min: 0, max: 20, step: 0.05 },
    { id: 'ScaleY', label: 'Échelle Y', unit: '×', factor: 1, min: 0, max: 20, step: 0.05 },
    { id: 'RotationDegrees', label: 'Rotation', unit: '°', factor: 1, min: -3600, max: 3600, step: 1 },
    { id: 'Opacity', label: 'Opacité', unit: '%', factor: 100, min: 0, max: 100, step: 1 },
  ] as const;

  const currentAnimMeta = $derived(
    ANIM_PROPERTIES.find((p) => p.id === animProp) ?? ANIM_PROPERTIES[5],
  );
  const clipKeyframesForProp = $derived.by<KeyframeEntry[]>(() => {
    if (!comp?.keyframes || !selectedId) return [];
    const targetProp = normalizeAnimationProperty(animProp);
    return comp.keyframes
      .filter((k) => k.clip_id === selectedId && normalizeAnimationProperty(k.property) === targetProp)
      .sort((a, b) => a.frame - b.frame);
  });
  const exactKeyAtPlayhead = $derived(
    clipKeyframesForProp.find((k) => k.frame === currentFrame) ?? null,
  );
  const evaluatedAnimValue = $derived(
    selectedId ? studio.evaluateProperty(selectedId, animProp, localTimeUs) : 0,
  );

  function interpKind(key: KeyframeEntry | null): 'Hold' | 'Linear' | 'CubicBezier' {
    return normalizeKeyframeInterpolation(key?.interpolation).kind;
  }

  function interpCurve(key: KeyframeEntry | null): { x1: number; y1: number; x2: number; y2: number } {
    const { x1, y1, x2, y2 } = normalizeKeyframeInterpolation(key?.interpolation);
    return { x1, y1, x2, y2 };
  }
</script>

<div class="flat-section-title first" style="color:var(--accent);">ANIMATION &amp; IMAGES-CLÉS</div>
<div class="flat-row">
  <span class="k">Propriété</span>
  <select class="text-select" style="height:24px;" bind:value={animProp}>
    {#each ANIM_PROPERTIES as prop (prop.id)}
      <option value={prop.id}>{prop.label}</option>
    {/each}
  </select>
</div>

{#if !playheadInsideClip}
  <div class="insp-hint">Place le curseur dans le clip sélectionné pour poser une clé.</div>
{:else}
  {@const shownVal = Number((evaluatedAnimValue * currentAnimMeta.factor).toFixed(2))}
  <div class="flat-row">
    <span class="k">Valeur ({currentAnimMeta.unit})</span>
    <div style="display:flex; gap:4px; align-items:center;">
      <input
        class="text-input mono"
        style="height:24px; width:74px;"
        type="number"
        step={currentAnimMeta.step}
        min={currentAnimMeta.min}
        max={currentAnimMeta.max}
        value={shownVal}
        disabled={selectedTrackLocked}
        onchange={(e) => {
          const raw = Number(e.currentTarget.value);
          updateExtended({
            setKeyframe: {
              property: animProp,
              frame: currentFrame,
              value: raw / currentAnimMeta.factor,
              interpolation: interpKind(exactKeyAtPlayhead),
            ...interpCurve(exactKeyAtPlayhead),
            },
          });
        }}
      />
      <button
        class="btn xs"
        class:primary={Boolean(exactKeyAtPlayhead)}
        disabled={selectedTrackLocked}
        title={exactKeyAtPlayhead ? `Supprimer la clé de l’image ${currentFrame}` : `Créer une clé à l’image ${currentFrame}`}
        onclick={() => {
          if (exactKeyAtPlayhead) {
            updateExtended({ removeKeyframe: { property: animProp, frame: currentFrame } });
          } else {
            updateExtended({
              setKeyframe: {
                property: animProp,
                frame: currentFrame,
                value: evaluatedAnimValue,
                interpolation: 'Linear',
              },
            });
          }
        }}
      >
        {exactKeyAtPlayhead ? '◆ Suppr.' : '◇ Clé'}
      </button>
    </div>
  </div>
  <div class="insp-hint">
    Image {currentFrame} · {clipKeyframesForProp.length} clé(s) pour {currentAnimMeta.label}
  </div>

  {#if exactKeyAtPlayhead}
    {@const currentInterp = interpKind(exactKeyAtPlayhead)}
    {@const curve = interpCurve(exactKeyAtPlayhead)}
    <div class="flat-row">
      <span class="k">Interpolation</span>
      <select
        class="text-select"
        style="height:24px;"
        value={currentInterp}
        disabled={selectedTrackLocked}
        onchange={(e) => {
          const nextInterp = e.currentTarget.value;
          updateExtended({
            setKeyframe: {
              property: animProp,
              frame: currentFrame,
              value: exactKeyAtPlayhead.value,
              interpolation: nextInterp,
              ...curve,
            },
          });
        }}
      >
        <option value="Hold">Maintien</option>
        <option value="Linear">Linéaire</option>
        <option value="CubicBezier">Bézier cubique</option>
      </select>
    </div>
    {#if currentInterp === 'CubicBezier'}
      <div class="flat-row">
        <span class="k">P1 (x1 / y1)</span>
        <div style="display:flex; gap:4px;">
          <input
            class="text-input mono"
            style="height:22px; width:56px;"
            type="number"
            step="0.05"
            min="0"
            max="1"
            value={curve.x1}
            onchange={(e) =>
              updateExtended({
                setKeyframe: {
                  property: animProp,
                  frame: currentFrame,
                  value: exactKeyAtPlayhead.value,
                  interpolation: 'CubicBezier',
                  ...curve,
                  x1: Number(e.currentTarget.value),
                },
              })}
          />
          <input
            class="text-input mono"
            style="height:22px; width:56px;"
            type="number"
            step="0.05"
            min="-4"
            max="4"
            value={curve.y1}
            onchange={(e) =>
              updateExtended({
                setKeyframe: {
                  property: animProp,
                  frame: currentFrame,
                  value: exactKeyAtPlayhead.value,
                  interpolation: 'CubicBezier',
                  ...curve,
                  y1: Number(e.currentTarget.value),
                },
              })}
          />
        </div>
      </div>
      <div class="flat-row">
        <span class="k">P2 (x2 / y2)</span>
        <div style="display:flex; gap:4px;">
          <input
            class="text-input mono"
            style="height:22px; width:56px;"
            type="number"
            step="0.05"
            min="0"
            max="1"
            value={curve.x2}
            onchange={(e) =>
              updateExtended({
                setKeyframe: {
                  property: animProp,
                  frame: currentFrame,
                  value: exactKeyAtPlayhead.value,
                  interpolation: 'CubicBezier',
                  ...curve,
                  x2: Number(e.currentTarget.value),
                },
              })}
          />
          <input
            class="text-input mono"
            style="height:22px; width:56px;"
            type="number"
            step="0.05"
            min="-4"
            max="4"
            value={curve.y2}
            onchange={(e) =>
              updateExtended({
                setKeyframe: {
                  property: animProp,
                  frame: currentFrame,
                  value: exactKeyAtPlayhead.value,
                  interpolation: 'CubicBezier',
                  ...curve,
                  y2: Number(e.currentTarget.value),
                },
              })}
          />
        </div>
      </div>
    {/if}
  {/if}
{/if}

<style>
  .insp-hint {
    font-size: 10.5px;
    color: var(--text-muted);
    padding: 2px 0 4px;
  }
</style>
