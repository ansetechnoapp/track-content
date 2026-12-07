<script lang="ts">
  import { bridge } from '../../../lib/ipc';
  import { studio } from '../../../lib/studio.svelte';
  import type { RhythmToolChoice } from '../../../lib/rhythmTypes';
  import type { Composition } from '../../../lib/types';

  let activeTool = $state<RhythmToolChoice>('broll');
  let recapModalOpen = $state(false);
  let notice = $state('');
  let error = $state('');
  let sequencerLayout = $state('full_bleed');
  let sequencerCadenceSeconds = $state(0.5);

  const imageAssetIds = $derived(
    (studio.activeComp?.assets ?? [])
      .filter((asset) => asset.kind === 'image')
      .map((asset) => asset.asset_id),
  );

  const tabs: Array<{ id: RhythmToolChoice; label: string }> = [
    { id: 'broll', label: 'Habillage B-roll' },
    { id: 'recap', label: 'Teaser / Récapitulatif' },
    { id: 'sequencer', label: 'Séquenceur d\'images' },
  ];

  function selectTool(tool: RhythmToolChoice): void {
    activeTool = tool;
    recapModalOpen = tool === 'recap';
  }

  async function configureBroll(): Promise<void> {
    error = '';
    notice = '';
    if (!studio.activeCompId) {
      error = 'Charge une composition pour préparer le B-roll.';
      return;
    }
    try {
      await bridge.call('studio.rhythm.broll.discover', {
        compositionId: studio.activeCompId,
        startUs: studio.playheadUs,
        endUs: studio.playheadUs + 30_000_000,
      });
      notice = 'Analyse B-roll disponible.';
    } catch (cause) {
      error = cause instanceof Error ? cause.message : String(cause);
    }
  }

  async function createSequencer(): Promise<void> {
    error = '';
    notice = '';
    if (!studio.activeCompId) {
      error = 'Charge une composition pour créer un séquenceur.';
      return;
    }
    if (imageAssetIds.length === 0) {
      error = 'Aucune image importée dans cette composition.';
      return;
    }
    try {
      const response = await bridge.call<{ composition: unknown }>('studio.rhythm.sequencer.create', {
        compositionId: studio.activeCompId,
        assetIds: imageAssetIds,
        layout: sequencerLayout,
        cadenceUs: Math.round(sequencerCadenceSeconds * 1_000_000),
      });
      if (response && typeof response === 'object' && 'composition' in response) {
        studio.replaceComposition(response.composition as Composition);
      }
      notice = 'Séquenceur d’images créé.';
    } catch (cause) {
      error = cause instanceof Error ? cause.message : String(cause);
    }
  }
</script>

<div class="rhythm-panel">
  <div class="rhythm-tabs">
    {#each tabs as tab (tab.id)}
      <button
        class="rhythm-tab"
        class:active={activeTool === tab.id}
        onclick={() => selectTool(tab.id)}
      >{tab.label}</button>
    {/each}
  </div>

  {#if activeTool === 'broll'}
    <section class="rhythm-card">
      <div class="panel-eyebrow">HABILLAGE B-ROLL</div>
      <p>Remplis une plage avec des plans de couverture et prévisualise leur répartition sur la timeline.</p>
      <button class="btn primary" onclick={() => void configureBroll()}>
        Configurer l’habillage B-roll
      </button>
    </section>
  {:else if activeTool === 'recap'}
    <section class="rhythm-card">
      <div class="panel-eyebrow">TEASER / RÉCAPITULATIF</div>
      <p>Configure et insère un teaser ou récapitulatif animé.</p>
      <button class="btn primary" onclick={() => recapModalOpen = true}>
        Ouvrir le configurateur de teaser
      </button>
    </section>
  {:else}
    <section class="rhythm-card">
      <div class="panel-eyebrow">SÉQUENCEUR D’IMAGES</div>
      <p>Crée une séquence animée depuis les images du montage.</p>
      <label class="rhythm-field">
        Mise en page
        <select bind:value={sequencerLayout}>
          <option value="full_bleed">Plein écran</option>
          <option value="detail_pair">Hero + Détails</option>
          <option value="collage_three">Mosaïque 3</option>
          <option value="split_compare">Split A/B</option>
          <option value="filmstrip">Pellicule</option>
          <option value="annotated_card">Carte annotée</option>
          <option value="timeline_axis">Chronologie</option>
        </select>
      </label>
      <label class="rhythm-field">
        Cadence par image
        <input type="range" min="0.25" max="3" step="0.25" bind:value={sequencerCadenceSeconds} />
        <span>{sequencerCadenceSeconds.toFixed(2)} s</span>
      </label>
      <button class="btn primary" onclick={() => void createSequencer()}>
        Créer le séquenceur d’images ({imageAssetIds.length})
      </button>
    </section>
  {/if}

  {#if notice}<div class="rhythm-notice">{notice}</div>{/if}
  {#if error}<div class="rhythm-error">{error}</div>{/if}
</div>

<style>
  .rhythm-panel { height: 100%; min-height: 0; padding: 10px; }
  .rhythm-tabs { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 4px; margin-bottom: 10px; }
  .rhythm-tab { min-height: 32px; border: 0; border-radius: 7px; background: var(--bg-elevated); color: var(--text-secondary); font-size: 11px; }
  .rhythm-tab.active { color: var(--text-primary); background: var(--bg-hover); box-shadow: inset 0 -2px var(--accent); }
  .rhythm-card { border-radius: 10px; background: var(--bg-elevated); padding: 14px; }
  .rhythm-card p { color: var(--text-secondary); font-size: 12px; line-height: 1.45; }
  .rhythm-field { display: grid; gap: 5px; margin: 8px 0; color: var(--text-secondary); font-size: 11px; }
  .rhythm-field select { min-height: 32px; border: 1px solid var(--border); border-radius: 7px; background: var(--bg-app); color: var(--text-primary); }
  .rhythm-notice { margin-top: 8px; color: var(--status-success); font-size: 12px; }
  .rhythm-error { margin-top: 8px; color: var(--status-error); font-size: 12px; }
</style>
