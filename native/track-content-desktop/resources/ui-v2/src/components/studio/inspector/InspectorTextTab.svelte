<script lang="ts">
  import { studio, type TextTreatmentEntry } from '../../../lib/studio.svelte';

  let {
    selectedId,
    selectedTrackLocked,
    updateClip,
    updateExtended,
  }: {
    selectedId: string;
    selectedTrackLocked: boolean;
    updateClip: (patch: Record<string, unknown>) => void;
    updateExtended: (patch: Record<string, unknown>) => void;
  } = $props();

  const comp = $derived(studio.activeComp);
  const selectedText = $derived(comp?.text_clips.find((c) => c.clip_id === selectedId) ?? null);
  const selectedTreatment = $derived.by<TextTreatmentEntry | null>(() => {
    if (!comp?.text_audio?.treatments || !selectedId) return null;
    return comp.text_audio.treatments.find((t) => t.clip_id === selectedId) ?? null;
  });

  let textSubTab = $state<'basic' | 'style'>('basic');

  const FONT_CHOICES = ['Système', 'Inter', 'Segoe UI', 'Montserrat', 'Roboto', 'Oswald', 'Consolas'];

  /** 10 préréglages `Aa` de `text_inspector.rs::TEXT_STYLE_PRESETS`. */
  const TEXT_STYLE_PRESETS = [
    { id: 'none', name: 'Aucun', bg: '#1b1e22', fg: '#a0a9b2', colorHex: '#FFFFFF', bold: true, outline: null, shadow: null, background: null, frame: null },
    { id: 'clean-white', name: 'Blanc net', bg: '#1b1e22', fg: '#ffffff', colorHex: '#FFFFFF', bold: true, outline: null, shadow: { colorHex: '#000000', blurPx: 4, offsetXPx: 2, offsetYPx: 2 }, background: null, frame: null },
    { id: 'yellow-outline', name: 'Jaune contour', bg: '#1b1e22', fg: '#ffe42d', colorHex: '#FFE42D', bold: true, outline: { colorHex: '#000000', widthPx: 3.5 }, shadow: { colorHex: '#000000', blurPx: 6, offsetXPx: 2, offsetYPx: 2 }, background: null, frame: null },
    { id: 'cyan-halo', name: 'Cyan halo', bg: '#1b1e22', fg: '#ffffff', colorHex: '#FFFFFF', bold: true, outline: { colorHex: '#08C2CD', widthPx: 2 }, shadow: { colorHex: '#08C2CD', blurPx: 10, offsetXPx: 0, offsetYPx: 0 }, background: null, frame: null },
    { id: 'yellow-pill', name: 'Cartouche jaune', bg: '#f5d420', fg: '#111315', colorHex: '#111315', bold: true, outline: null, shadow: null, background: { colorHex: '#F5D420', paddingXPx: 16, paddingYPx: 8, radiusPx: 8 }, frame: null },
    { id: 'white-pill', name: 'Cartouche blanc', bg: '#ffffff', fg: '#14161a', colorHex: '#14161A', bold: true, outline: null, shadow: null, background: { colorHex: '#FFFFFF', paddingXPx: 16, paddingYPx: 8, radiusPx: 8 }, frame: null },
    { id: 'violet-badge', name: 'Badge violet', bg: '#7036e8', fg: '#ffffff', colorHex: '#FFFFFF', bold: true, outline: null, shadow: null, background: { colorHex: '#7036E8', paddingXPx: 16, paddingYPx: 8, radiusPx: 8 }, frame: null },
    { id: 'dark-mint', name: 'Menthe sombre', bg: '#12161a', fg: '#50e6af', colorHex: '#50E6AF', bold: true, outline: null, shadow: null, background: { colorHex: '#12161A', paddingXPx: 14, paddingYPx: 8, radiusPx: 6 }, frame: { colorHex: '#227858', widthPx: 1.5, paddingPx: 14, radiusPx: 6 } },
    { id: 'red-alert', name: 'Alerte rouge', bg: '#dc3a3a', fg: '#ffffff', colorHex: '#FFFFFF', bold: true, outline: null, shadow: null, background: { colorHex: '#DC3A3A', paddingXPx: 16, paddingYPx: 8, radiusPx: 8 }, frame: null },
    { id: 'amber-title', name: 'Titre ambre', bg: '#1b1e22', fg: '#ffa230', colorHex: '#FFA230', bold: true, outline: { colorHex: '#101418', widthPx: 3 }, shadow: { colorHex: '#000000', blurPx: 8, offsetXPx: 2, offsetYPx: 2 }, background: null, frame: null },
  ] as const;

  function updateTreatment(patch: Record<string, unknown>): void {
    updateExtended({ textTreatment: patch });
  }

  function applyTextStylePreset(preset: (typeof TEXT_STYLE_PRESETS)[number]): void {
    if (!selectedId) return;
    updateClip({ colorHex: preset.colorHex, bold: preset.bold });
    if (preset.id === 'none') {
      updateTreatment({ remove: true });
    } else {
      updateTreatment({
        fontWeight: preset.bold ? 700 : 400,
        outline: preset.outline,
        shadow: preset.shadow,
        background: preset.background,
        frame: preset.frame,
      });
    }
  }
</script>

{#if selectedText}
  <div class="seg-group" style="width:100%;">
    <button
      class="seg-btn"
      style="flex:1;"
      class:active={textSubTab === 'basic'}
      onclick={() => (textSubTab = 'basic')}
    >
      Basique
    </button>
    <button
      class="seg-btn"
      style="flex:1;"
      class:active={textSubTab === 'style'}
      onclick={() => (textSubTab = 'style')}
    >
      Style &amp; Cadre
    </button>
  </div>

  {#if textSubTab === 'basic'}
    <textarea
      class="text-area"
      rows="2"
      disabled={selectedTrackLocked}
      placeholder="Saisis le texte à afficher…"
      value={selectedText.text}
      onchange={(e) => updateClip({ text: e.currentTarget.value })}
    ></textarea>

    <div class="flat-row">
      <span class="k">Police</span>
      <select
        class="text-select"
        style="height:24px;"
        disabled={selectedTrackLocked}
        value={selectedTreatment?.font_family || 'Système'}
        onchange={(e) => updateTreatment({ fontFamily: e.currentTarget.value })}
      >
        {#each FONT_CHOICES as font (font)}
          <option value={font}>{font}</option>
        {/each}
      </select>
    </div>

    <div class="flat-row">
      <span class="k">Taille (px)</span>
      <input
        class="text-input mono"
        style="height:24px;"
        type="number"
        min="8"
        max="512"
        disabled={selectedTrackLocked}
        value={selectedText.font_size_px}
        onchange={(e) => updateClip({ fontSizePx: Number(e.currentTarget.value) })}
      />
    </div>

    <div class="flat-row">
      <span class="k">Style &amp; Rôle</span>
      <div style="display:flex; gap:4px; align-items:center;">
        <button
          class="seg-btn"
          class:active={selectedText.bold}
          disabled={selectedTrackLocked}
          title="Gras"
          onclick={() => {
            const nextBold = !selectedText.bold;
            updateClip({ bold: nextBold });
            updateTreatment({ fontWeight: nextBold ? 700 : 400 });
          }}
        >
          <strong>B</strong>
        </button>
        <select
          class="text-select"
          style="height:24px; flex:1;"
          disabled={selectedTrackLocked}
          value={String(selectedTreatment?.role ?? 'Graphic').toLowerCase()}
          onchange={(e) => updateTreatment({ role: e.currentTarget.value })}
        >
          <option value="graphic">Graphique</option>
          <option value="subtitle">Sous-titre</option>
          <option value="narration">Narration</option>
        </select>
      </div>
    </div>

    <div class="flat-row">
      <span class="k">Couleur</span>
      <div style="display:flex; gap:6px; align-items:center;">
        <input
          type="color"
          disabled={selectedTrackLocked}
          value={selectedText.color_hex}
          onchange={(e) => updateClip({ colorHex: e.currentTarget.value })}
        />
        <span class="mono muted" style="font-size:11px;">{selectedText.color_hex}</span>
      </div>
    </div>

    <div class="flat-row">
      <span class="k">Alignement</span>
      <div class="seg-group">
        {#each [
          ['left', 'Gauche'],
          ['center', 'Centre'],
          ['right', 'Droite'],
        ] as [alignVal, alignLabel]}
          <button
            class="seg-btn"
            class:active={String(selectedText.alignment).toLowerCase() === alignVal}
            disabled={selectedTrackLocked}
            onclick={() => updateExtended({ alignment: alignVal })}
          >
            {alignLabel}
          </button>
        {/each}
      </div>
    </div>

    <div class="flat-section-title">Préréglages de style</div>
    <div class="aa-preset-grid">
      {#each TEXT_STYLE_PRESETS as preset (preset.id)}
        <button
          type="button"
          class="aa-tile"
          style="background:{preset.bg}; color:{preset.fg};"
          title={preset.name}
          disabled={selectedTrackLocked}
          onclick={() => applyTextStylePreset(preset)}
        >
          {preset.id === 'none' ? '∅' : 'Aa'}
        </button>
      {/each}
    </div>

    <div class="flat-section-title" style="color:var(--accent);">POSITION &amp; TIMING</div>
    <div class="flat-row">
      <span class="k">Position X / Y (%)</span>
      <div style="display:flex; gap:4px;">
        <input
          class="text-input mono"
          style="height:24px; width:64px;"
          type="number"
          min="0"
          max="100"
          step="0.5"
          disabled={selectedTrackLocked}
          value={selectedText.x_percent}
          onchange={(e) => updateClip({ xPercent: Number(e.currentTarget.value) })}
        />
        <input
          class="text-input mono"
          style="height:24px; width:64px;"
          type="number"
          min="0"
          max="100"
          step="0.5"
          disabled={selectedTrackLocked}
          value={selectedText.y_percent}
          onchange={(e) => updateClip({ yPercent: Number(e.currentTarget.value) })}
        />
      </div>
    </div>
    <div class="flat-row">
      <span class="k">Début / Durée (s)</span>
      <div style="display:flex; gap:4px;">
        <input
          class="text-input mono"
          style="height:24px; width:64px;"
          type="number"
          min="0"
          step="0.1"
          disabled={selectedTrackLocked}
          value={(selectedText.start_us / 1_000_000).toFixed(2)}
          onchange={(e) =>
            updateClip({ startUs: Math.max(0, Math.round(Number(e.currentTarget.value) * 1_000_000)) })}
        />
        <input
          class="text-input mono"
          style="height:24px; width:64px;"
          type="number"
          min="0.1"
          step="0.1"
          disabled={selectedTrackLocked}
          value={(selectedText.duration_us / 1_000_000).toFixed(2)}
          onchange={(e) =>
            updateClip({ durationUs: Math.max(100_000, Math.round(Number(e.currentTarget.value) * 1_000_000)) })}
        />
      </div>
    </div>
  {:else}
    <!-- Sous-onglet Style & Cadre -->
    <div class="flat-section-title first">Retour à la ligne</div>
    <div class="flat-row">
      <span class="k">Largeur max (%)</span>
      <input
        class="text-input mono"
        style="height:24px;"
        type="number"
        min="20"
        max="100"
        disabled={selectedTrackLocked}
        value={selectedTreatment?.max_width_percent ?? 86}
        onchange={(e) => updateTreatment({ maxWidthPercent: Number(e.currentTarget.value) })}
      />
    </div>
    <label class="insp-check">
      <input
        type="checkbox"
        checked={selectedTreatment?.wrap ?? true}
        disabled={selectedTrackLocked}
        onchange={(e) => updateTreatment({ wrap: e.currentTarget.checked })}
      />
      <span>Retours à la ligne automatiques</span>
    </label>

    <div class="flat-section-title">Contour</div>
    <label class="insp-check">
      <input
        type="checkbox"
        checked={Boolean(selectedTreatment?.outline)}
        disabled={selectedTrackLocked}
        onchange={(e) =>
          updateTreatment({
            outline: e.currentTarget.checked ? { colorHex: '#000000', widthPx: 2.0 } : null,
          })}
      />
      <span>Activer le contour</span>
    </label>

    <div class="flat-section-title">Ombre portée</div>
    <label class="insp-check">
      <input
        type="checkbox"
        checked={Boolean(selectedTreatment?.shadow)}
        disabled={selectedTrackLocked}
        onchange={(e) =>
          updateTreatment({
            shadow: e.currentTarget.checked
              ? { colorHex: '#000000', blurPx: 4.0, offsetXPx: 2.0, offsetYPx: 2.0 }
              : null,
          })}
      />
      <span>Activer l’ombre portée</span>
    </label>

    <div class="flat-section-title">Fond (pilule)</div>
    <label class="insp-check">
      <input
        type="checkbox"
        checked={Boolean(selectedTreatment?.background)}
        disabled={selectedTrackLocked}
        onchange={(e) =>
          updateTreatment({
            background: e.currentTarget.checked
              ? { colorHex: '#1B1E22', paddingXPx: 16.0, paddingYPx: 8.0, radiusPx: 8.0 }
              : null,
          })}
      />
      <span>Activer le fond pilule</span>
    </label>

    <div class="flat-section-title">Cadre</div>
    <label class="insp-check">
      <input
        type="checkbox"
        checked={Boolean(selectedTreatment?.frame)}
        disabled={selectedTrackLocked}
        onchange={(e) =>
          updateTreatment({
            frame: e.currentTarget.checked
              ? { colorHex: '#FFFFFF', widthPx: 2.0, paddingPx: 18.0, radiusPx: 10.0 }
              : null,
          })}
      />
      <span>Activer le cadre</span>
    </label>
  {/if}
{/if}

<style>
  .insp-check {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    color: var(--text-primary);
    cursor: pointer;
    padding: 2px 0;
  }
  .aa-preset-grid {
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    gap: 5px;
  }
  .aa-tile {
    height: 36px;
    border-radius: 6px;
    border: 1px solid var(--separator);
    font-size: 13px;
    font-weight: 800;
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    transition: transform 100ms ease, box-shadow 100ms ease;
  }
  .aa-tile:hover:not(:disabled) {
    box-shadow: 0 0 0 1.5px var(--accent);
    transform: translateY(-1px);
  }
</style>
