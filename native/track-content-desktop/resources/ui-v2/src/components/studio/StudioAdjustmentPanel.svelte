<script lang="ts">
  import { studio } from '../../lib/studio.svelte';
  import { studioX5 } from '../../lib/studio/studioX5.svelte';
  import type { ColorGradeSpec } from '../../lib/studio/visualFxWebgl2';

  const LUT_BUTTONS: Array<{ slug: string; label: string }> = [
    { slug: 'doc_neutral', label: 'Doc Neutre' },
    { slug: 'warm_cinema', label: 'Cinéma Chaud' },
    { slug: 'cold_tech', label: 'Tech Froid' },
    { slug: 'noir_contrast', label: 'Noir Contraste' },
    { slug: 'teal_orange', label: 'Teal & Orange' },
    { slug: 'vintage_press', label: 'Presse Archive' },
    { slug: 'clean_bright', label: 'Lumineux Propre' },
    { slug: 'bw_archive', label: 'N&B Archive' },
  ];

  let selectedLut = $state<string | null>(null);
  let exposure = $state(0);
  let contrast = $state(0);
  let saturation = $state(0);
  let temperature = $state(0);
  let vignette = $state(0);
  let intensity = $state(1);
  let layerName = $state('Calque Cinéma');

  $effect(() => {
    const compId = studio.activeComp?.composition_id;
    if (compId) void studioX5.listAdjustmentLayers();
  });

  function currentGrade(): ColorGradeSpec {
    return {
      lut_preset: selectedLut,
      exposure,
      contrast,
      saturation,
      temperature,
      vignette,
      intensity,
    };
  }

  async function applyLut(slug: string) {
    selectedLut = slug;
    await studioX5.applyGrade({ lut_preset: slug, intensity });
  }

  async function applyCustom() {
    await studioX5.applyGrade(currentGrade());
  }

  async function resetGrade() {
    selectedLut = null;
    exposure = 0;
    contrast = 0;
    saturation = 0;
    temperature = 0;
    vignette = 0;
    intensity = 1;
    if (studio.selectedClipId) {
      await studioX5.clearGrade(studio.selectedClipId);
    }
  }

  async function addGlobalLayer() {
    const trimmed = layerName.trim() || 'Calque Global';
    await studioX5.createAdjustmentLayer(trimmed, currentGrade());
  }
</script>

<div class="adj-panel">
  {#if studioX5.lastError}
    <div class="adj-error">{studioX5.lastError}</div>
  {/if}
  <section class="adj-section">
    <h4 class="adj-title">LUTs Cinéma (1-clic)</h4>
    <div class="lut-grid">
      {#each LUT_BUTTONS as lut}
        <button
          type="button"
          class="lut-btn"
          class:active={selectedLut === lut.slug}
          disabled={studioX5.busy}
          onclick={() => applyLut(lut.slug)}
        >
          {lut.label}
        </button>
      {/each}
    </div>
  </section>

  <section class="adj-section">
    <h4 class="adj-title">Réglages Couleur</h4>
    <label class="slider-row">
      <span>Exposition ({exposure.toFixed(2)})</span>
      <input type="range" min="-1" max="1" step="0.05" bind:value={exposure} />
    </label>
    <label class="slider-row">
      <span>Contraste ({contrast.toFixed(2)})</span>
      <input type="range" min="-1" max="1" step="0.05" bind:value={contrast} />
    </label>
    <label class="slider-row">
      <span>Saturation ({saturation.toFixed(2)})</span>
      <input type="range" min="-1" max="1" step="0.05" bind:value={saturation} />
    </label>
    <label class="slider-row">
      <span>Température ({temperature.toFixed(2)})</span>
      <input type="range" min="-1" max="1" step="0.05" bind:value={temperature} />
    </label>
    <label class="slider-row">
      <span>Vignette ({vignette.toFixed(2)})</span>
      <input type="range" min="0" max="1" step="0.05" bind:value={vignette} />
    </label>
    <label class="slider-row">
      <span>Intensité ({intensity.toFixed(2)})</span>
      <input type="range" min="0" max="1" step="0.05" bind:value={intensity} />
    </label>
    <div class="adj-actions">
      <button type="button" class="btn-primary" disabled={studioX5.busy} onclick={applyCustom}>
        Appliquer au clip
      </button>
      <button type="button" class="btn-ghost" disabled={studioX5.busy} onclick={resetGrade}>
        Réinitialiser
      </button>
    </div>
  </section>

  <section class="adj-section">
    <h4 class="adj-title">Calques d'ajustement globaux</h4>
    <div class="layer-create">
      <input type="text" class="layer-input" bind:value={layerName} placeholder="Nom du calque" />
      <button type="button" class="btn-primary" disabled={studioX5.busy} onclick={addGlobalLayer}>
        + Calque global (5 s)
      </button>
    </div>
    {#if studioX5.adjustmentLayers.length > 0}
      <ul class="layer-list">
        {#each studioX5.adjustmentLayers as layer}
          <li class="layer-item">
            <span class="layer-name">{layer.name}</span>
            <button
              type="button"
              class="btn-ghost"
              onclick={() => studioX5.deleteAdjustmentLayer(layer.layer_id)}
            >
              Supprimer
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </section>
</div>

<style>
  .adj-panel {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 12px;
    color: var(--text-primary);
  }
  .adj-error {
    padding: 6px 8px;
    border-radius: 6px;
    border: 1px solid color-mix(in srgb, var(--error) 45%, transparent);
    background: color-mix(in srgb, var(--error) 12%, transparent);
    color: var(--error);
    font-size: 11px;
  }
  .adj-section {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px;
    border: 1px solid var(--border-subtle);
    border-radius: 8px;
    background: var(--bg-surface);
  }
  .adj-title {
    margin: 0;
    font-size: 12px;
    font-weight: 600;
    color: var(--text-secondary);
  }
  .lut-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 6px;
  }
  .lut-btn {
    padding: 6px 8px;
    font-size: 11px;
    border-radius: 6px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-elevated);
    color: var(--text-primary);
    cursor: pointer;
    text-align: left;
  }
  .lut-btn.active {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 18%, transparent);
  }
  .slider-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    font-size: 11px;
    color: var(--text-secondary);
  }
  .slider-row input {
    width: 110px;
    accent-color: var(--accent);
  }
  .adj-actions,
  .layer-create {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .layer-input {
    flex: 1;
    padding: 5px 8px;
    border-radius: 6px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-elevated);
    color: var(--text-primary);
    font-size: 12px;
  }
  .btn-primary {
    padding: 6px 10px;
    border-radius: 6px;
    border: none;
    background: var(--accent);
    color: var(--accent-fg);
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
  }
  .btn-ghost {
    padding: 5px 8px;
    border-radius: 6px;
    border: 1px solid var(--border-subtle);
    background: transparent;
    color: var(--text-secondary);
    font-size: 11px;
    cursor: pointer;
  }
  .layer-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .layer-item {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 4px 6px;
    border-radius: 6px;
    background: var(--bg-elevated);
    font-size: 11px;
  }
</style>
