<script lang="ts">
  import ScrubNumber from '../../common/ScrubNumber.svelte';
  import { motionWorkspace } from '../../../lib/motionWorkspace.svelte';
  import type { GraphicClip, VectorRigElement } from '../../../lib/types';
  import {
    convertElementToEditablePath,
    parseEditableSvgPath,
    serializeEditableSvgPath,
    simplifyEditablePathRdp,
  } from './motionVectorHelpers';

  let { selectedGraphic }: { selectedGraphic: GraphicClip } = $props();

  const rig = $derived(selectedGraphic.box_style?.vector_rig ?? null);
  const elements = $derived(rig?.elements ?? []);
  const elIdx = $derived(
    Math.max(0, Math.min(elements.length - 1, motionWorkspace.selectedVectorElementIndex)),
  );
  const activeEl = $derived<VectorRigElement | null>(elements[elIdx] ?? null);

  const COLOR_TOKENS = [
    { id: 'accent', label: 'Accent' },
    { id: 'surface', label: 'Surface' },
    { id: 'text', label: 'Texte' },
    { id: 'none', label: 'Aucun' },
  ] as const;

  function commitRig(nextElements: VectorRigElement[]): void {
    void motionWorkspace.updateGraphic(selectedGraphic.clip_id, {
      vectorRig: { version: 1, elements: nextElements },
    });
  }

  function addPrimitive(kind: 'rect' | 'circle' | 'line' | 'path'): void {
    const base = structuredClone($state.snapshot(elements));
    const el: VectorRigElement =
      kind === 'rect'
        ? { kind: 'rect', x: 15, y: 15, w: 70, h: 70, rx: 6, fill: selectedGraphic.color_hex, stroke: 'text', stroke_width: 2 }
        : kind === 'circle'
          ? { kind: 'circle', cx: 50, cy: 50, r: 35, fill: selectedGraphic.color_hex, stroke: 'text', stroke_width: 2 }
          : kind === 'line'
            ? { kind: 'line', x1: 10, y1: 50, x2: 90, y2: 50, stroke: selectedGraphic.color_hex, stroke_width: 3 }
            : { kind: 'path', d: 'M 15 65 Q 50 15 85 65', view_box: [0, 0, 100, 100], fill: 'none', stroke: selectedGraphic.color_hex, stroke_width: 3, line_cap: 'round', trim_start: 0, trim_end: 1 };
    base.push(el);
    motionWorkspace.selectedVectorElementIndex = base.length - 1;
    commitRig(base);
  }

  function removeElement(index: number): void {
    if (elements.length <= 1) return;
    const base = structuredClone($state.snapshot(elements));
    base.splice(index, 1);
    motionWorkspace.selectedVectorElementIndex = Math.max(0, Math.min(index, base.length - 1));
    commitRig(base);
  }

  function updateColorField(field: 'fill' | 'stroke', value: string | null): void {
    const base = structuredClone($state.snapshot(elements));
    (base[elIdx] as { fill?: string | null; stroke?: string | null })[field] = value || null;
    commitRig(base);
  }

  function isHexColor(v: string | null | undefined): v is string {
    return typeof v === 'string' && /^#[0-9a-fA-F]{6}$/.test(v.trim());
  }

  function setTrimPreset(mode: 'static' | 'intro' | 'outro' | 'wave'): void {
    if (!activeEl || activeEl.kind !== 'path') return;
    const base = structuredClone($state.snapshot(elements));
    const el = base[elIdx];
    if (el.kind !== 'path') return;
    if (mode === 'static') {
      el.trim_start = 0;
      el.trim_end = 1;
    } else if (mode === 'intro') {
      el.trim_start = 0;
      el.trim_end = { from: 0, to: 1, phase: 'intro', easing: 'ease_out' };
    } else if (mode === 'outro') {
      el.trim_start = { from: 0, to: 1, phase: 'outro', easing: 'ease_out' };
      el.trim_end = 1;
    } else {
      el.trim_start = 0;
      el.trim_end = { base: 0.65, amp: 0.3, freq: 1, phase_offset: 0 };
    }
    commitRig(base);
  }
</script>

<section class="motion-card">
  <div class="motion-card-title">Apparence vectorielle</div>
  <label class="motion-field">
    <span>Libellé</span>
    <input
      type="text"
      value={selectedGraphic.label}
      onchange={(e) =>
        motionWorkspace.updateGraphic(selectedGraphic.clip_id, {
          label: (e.currentTarget as HTMLInputElement).value,
        })}
    />
  </label>

  <div class="vec-grid3">
    <label class="motion-field">
      <span>Teinte</span>
      <input
        type="color"
        value={selectedGraphic.color_hex}
        onchange={(e) =>
          motionWorkspace.updateGraphic(selectedGraphic.clip_id, {
            colorHex: (e.currentTarget as HTMLInputElement).value,
          })}
      />
    </label>
    <ScrubNumber
      label="L"
      unit="%"
      min={1}
      max={100}
      step={1}
      value={selectedGraphic.box_style?.width_percent ?? 28}
      defaultValue={28}
      onchange={(v) =>
        motionWorkspace.updateGraphic(selectedGraphic.clip_id, {
          boxStyle: { widthPercent: v },
        })}
    />
    <ScrubNumber
      label="H"
      unit="%"
      min={1}
      max={100}
      step={1}
      value={selectedGraphic.box_style?.height_percent ?? 28}
      defaultValue={28}
      onchange={(v) =>
        motionWorkspace.updateGraphic(selectedGraphic.clip_id, {
          boxStyle: { heightPercent: v },
        })}
    />
  </div>

  <div class="vec-sublabel">Éléments du tracé ({elements.length})</div>
  <div class="motion-field-row" style="flex-wrap:wrap;">
    {#each elements as el, i (i)}
      <div class="motion-el-chip" style="display:inline-flex;align-items:center;gap:2px;">
        <button
          type="button"
          class="motion-mini-btn"
          class:active={elIdx === i}
          onclick={() => (motionWorkspace.selectedVectorElementIndex = i)}
        >
          #{i + 1} {el.kind}
        </button>
        {#if elements.length > 1}
          <button
            type="button"
            class="motion-mini-btn"
            title="Supprimer l’élément"
            onclick={() => removeElement(i)}
          >
            ×
          </button>
        {/if}
      </div>
    {/each}
  </div>
  <div class="motion-field-row" style="flex-wrap:wrap;">
    <button type="button" class="motion-mini-btn" onclick={() => addPrimitive('rect')}>+ Rect</button>
    <button type="button" class="motion-mini-btn" onclick={() => addPrimitive('circle')}>+ Cercle</button>
    <button type="button" class="motion-mini-btn" onclick={() => addPrimitive('line')}>+ Ligne</button>
    <button type="button" class="motion-mini-btn" onclick={() => addPrimitive('path')}>+ Tracé</button>
  </div>

  {#if activeEl}
    <div class="vec-sublabel">Surface &amp; Contour</div>
    <div class="motion-field-row" style="flex-wrap:wrap;">
      {#if 'fill' in activeEl}
        <label class="motion-field" style="flex:1 1 100%;">
          <span>Fond</span>
          <div style="display:flex;gap:4px;align-items:center;">
            <input
              type="color"
              value={isHexColor(activeEl.fill) ? activeEl.fill : '#22b8cf'}
              onchange={(e) => updateColorField('fill', (e.currentTarget as HTMLInputElement).value)}
            />
            <input
              type="text"
              value={activeEl.fill ?? 'none'}
              onchange={(e) => updateColorField('fill', (e.currentTarget as HTMLInputElement).value)}
            />
          </div>
          <div style="display:flex;gap:3px;flex-wrap:wrap;margin-top:3px;">
            {#each COLOR_TOKENS as tk (tk.id)}
              <button
                type="button"
                class="motion-mini-btn"
                class:active={(activeEl.fill ?? 'none') === tk.id}
                onclick={() => updateColorField('fill', tk.id)}
              >
                {tk.label}
              </button>
            {/each}
          </div>
        </label>
      {/if}
      {#if 'stroke' in activeEl}
        <label class="motion-field" style="flex:1 1 100%;">
          <span>Contour</span>
          <div style="display:flex;gap:4px;align-items:center;">
            <input
              type="color"
              value={isHexColor(activeEl.stroke) ? activeEl.stroke : '#ffffff'}
              onchange={(e) => updateColorField('stroke', (e.currentTarget as HTMLInputElement).value)}
            />
            <input
              type="text"
              value={activeEl.stroke ?? 'none'}
              onchange={(e) => updateColorField('stroke', (e.currentTarget as HTMLInputElement).value)}
            />
          </div>
          <div style="display:flex;gap:3px;flex-wrap:wrap;margin-top:3px;">
            {#each COLOR_TOKENS as tk (tk.id)}
              <button
                type="button"
                class="motion-mini-btn"
                class:active={(activeEl.stroke ?? 'none') === tk.id}
                onclick={() => updateColorField('stroke', tk.id)}
              >
                {tk.label}
              </button>
            {/each}
          </div>
        </label>
      {/if}
    </div>

    <div class="vec-grid2">
      {#if 'stroke_width' in activeEl}
        <ScrubNumber
          label="Épaiss."
          unit="px"
          min={0}
          max={32}
          step={0.5}
          precision={1}
          value={activeEl.stroke_width ?? 2}
          defaultValue={2}
          onchange={(v) => {
            const base = structuredClone($state.snapshot(elements));
            (base[elIdx] as { stroke_width?: number }).stroke_width = v;
            commitRig(base);
          }}
        />
      {/if}
      {#if activeEl.kind === 'rect'}
        <ScrubNumber
          label="Arrondi"
          unit="px"
          min={0}
          max={50}
          step={1}
          value={activeEl.rx ?? 0}
          defaultValue={6}
          onchange={(v) => {
            const base = structuredClone($state.snapshot(elements));
            const el = base[elIdx];
            if (el.kind === 'rect') {
              el.rx = v;
              commitRig(base);
            }
          }}
        />
      {/if}
      {#if 'alpha' in activeEl && (typeof activeEl.alpha === 'number' || activeEl.alpha === undefined)}
        <ScrubNumber
          label="Opacité"
          unit="%"
          min={0}
          max={100}
          step={2}
          value={Math.round((activeEl.alpha ?? 1) * 100)}
          defaultValue={100}
          onchange={(v) => {
            const base = structuredClone($state.snapshot(elements));
            (base[elIdx] as { alpha?: number }).alpha = Math.max(0, Math.min(1, v / 100));
            commitRig(base);
          }}
        />
      {/if}
    </div>

    {#if activeEl.kind === 'path'}
      <label class="motion-field" style="margin-top:4px;">
        <span>Extrémité du tracé</span>
        <select
          value={activeEl.line_cap ?? 'round'}
          onchange={(e) => {
            const base = structuredClone($state.snapshot(elements));
            const el = base[elIdx];
            if (el.kind === 'path') {
              el.line_cap = (e.currentTarget as HTMLSelectElement).value as 'round' | 'butt' | 'square';
              commitRig(base);
            }
          }}
        >
          <option value="round">Arrondi</option>
          <option value="butt">Plat</option>
          <option value="square">Carré</option>
        </select>
      </label>

      <div class="vec-sublabel">Animation du tracé</div>
      <div class="motion-field-row" style="flex-wrap:wrap;">
        <button type="button" class="motion-mini-btn" onclick={() => setTrimPreset('static')}>Statique</button>
        <button type="button" class="motion-mini-btn" onclick={() => setTrimPreset('intro')}>Intro 0→1</button>
        <button type="button" class="motion-mini-btn" onclick={() => setTrimPreset('outro')}>Outro 1→0</button>
        <button type="button" class="motion-mini-btn" onclick={() => setTrimPreset('wave')}>Onde</button>
      </div>
      {#if typeof activeEl.trim_start === 'number' && typeof activeEl.trim_end === 'number'}
        <div class="vec-grid2">
          <ScrubNumber
            label="Début"
            unit="%"
            min={0}
            max={100}
            step={2}
            value={Math.round(activeEl.trim_start * 100)}
            defaultValue={0}
            onchange={(v) => {
              const base = structuredClone($state.snapshot(elements));
              const el = base[elIdx];
              if (el.kind === 'path') {
                el.trim_start = Math.max(0, Math.min(1, v / 100));
                commitRig(base);
              }
            }}
          />
          <ScrubNumber
            label="Fin"
            unit="%"
            min={0}
            max={100}
            step={2}
            value={Math.round(activeEl.trim_end * 100)}
            defaultValue={100}
            onchange={(v) => {
              const base = structuredClone($state.snapshot(elements));
              const el = base[elIdx];
              if (el.kind === 'path') {
                el.trim_end = Math.max(0, Math.min(1, v / 100));
                commitRig(base);
              }
            }}
          />
        </div>
      {:else if (typeof activeEl.trim_start === 'object' && activeEl.trim_start !== null && 'from' in activeEl.trim_start) || (typeof activeEl.trim_end === 'object' && activeEl.trim_end !== null && 'from' in activeEl.trim_end)}
        {@const rangeObj = (typeof activeEl.trim_end === 'object' && activeEl.trim_end !== null && 'from' in activeEl.trim_end) ? activeEl.trim_end : (activeEl.trim_start as { from: number; to: number; phase: string; easing?: string })}
        <label class="motion-field">
          <span>Courbe</span>
          <select
            value={rangeObj.easing ?? 'ease_out'}
            onchange={(e) => {
              const base = structuredClone($state.snapshot(elements));
              const el = base[elIdx];
              if (el.kind === 'path') {
                const easing = (e.currentTarget as HTMLSelectElement).value as 'linear' | 'ease_out' | 'snappy' | 'spring';
                if (typeof el.trim_end === 'object' && el.trim_end !== null && 'from' in el.trim_end) {
                  el.trim_end.easing = easing;
                }
                if (typeof el.trim_start === 'object' && el.trim_start !== null && 'from' in el.trim_start) {
                  el.trim_start.easing = easing;
                }
                commitRig(base);
              }
            }}
          >
            <option value="linear">Linéaire</option>
            <option value="ease_out">Fluide</option>
            <option value="snappy">Nerveux</option>
            <option value="spring">Ressort</option>
          </select>
        </label>
      {/if}
      <div class="motion-field-row" style="margin-top:4px;">
        <button
          type="button"
          class="motion-mini-btn"
          onclick={() => {
            const base = structuredClone($state.snapshot(elements));
            const el = base[elIdx];
            if (el.kind === 'path') {
              const parsed = parseEditableSvgPath(el.d, el.view_box ?? [0, 0, 100, 100]);
              el.d = serializeEditableSvgPath(simplifyEditablePathRdp(parsed, 1.6));
              commitRig(base);
            }
          }}
        >
          Simplifier (RDP)
        </button>
        <button
          type="button"
          class="motion-mini-btn"
          onclick={() => (motionWorkspace.activeTool = 'node')}
        >
          Éditer nœuds (Alt+2)
        </button>
      </div>
    {:else if activeEl.kind === 'rect' || activeEl.kind === 'circle' || activeEl.kind === 'line'}
      <button
        type="button"
        class="motion-mini-btn"
        style="margin-top:4px;"
        onclick={() => {
          const base = structuredClone($state.snapshot(elements));
          base[elIdx] = convertElementToEditablePath(base[elIdx]);
          commitRig(base);
        }}
      >
        Convertir en tracé éditable
      </button>
    {/if}
  {/if}
</section>

<style>
  .vec-sublabel {
    font-size: 9.5px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-muted);
    margin-top: 6px;
    padding-top: 5px;
    border-top: 1px solid var(--separator);
  }
  .vec-grid2 {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 5px;
    margin-top: 4px;
  }
  .vec-grid3 {
    display: grid;
    grid-template-columns: auto 1fr 1fr;
    gap: 5px;
    align-items: end;
    margin-top: 4px;
  }
</style>
