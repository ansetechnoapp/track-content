<script lang="ts">
  import Icon from '../Icon.svelte';
  import { studio } from '../../lib/studio.svelte';

  let confirmFullClipRemoval = $state(false);

  const composition = $derived(studio.activeComp);
  const selectedAudioClip = $derived(
    composition?.audio_clips.find((clip) => clip.clip_id === studio.selectedClipId) ?? null,
  );
  const selectedVideoClip = $derived(
    composition?.video_clips.find((clip) => clip.clip_id === studio.selectedClipId) ?? null,
  );
  const selectedAssetId = $derived(selectedAudioClip?.asset_id ?? selectedVideoClip?.asset_id);
  const assetName = $derived(
    composition?.assets.find((asset) => asset.asset_id === selectedAssetId)?.name ??
      'Média source introuvable',
  );
  const mediaLabel = $derived(selectedAudioClip ? 'AUDIO' : 'VIDÉO');
  const sourceMuted = $derived(
    selectedAudioClip
      ? selectedAudioClip.gain <= 0
      : Boolean(composition?.source_audio_muted_clip_ids?.includes(studio.selectedClipId ?? '')),
  );
  const selectedTrackId = $derived(selectedAudioClip?.track_id ?? selectedVideoClip?.track_id);
  const trackMuted = $derived(
    composition?.tracks.find((track) => track.track_id === selectedTrackId)?.muted ?? false,
  );

  const review = $derived(studio.silenceReview?.clipId === studio.selectedClipId
    ? studio.silenceReview
    : null);
  const detectedCount = $derived(review?.ranges.length ?? 0);
  const selectedRanges = $derived(review?.ranges.filter((range) => range.included) ?? []);
  const selectedCount = $derived(selectedRanges.length);
  const selectedDurationUs = $derived(
    selectedRanges.reduce((total, range) => total + range.endUs - range.startUs, 0),
  );
  const fullClipNeedsConfirmation = $derived(
    review?.fullClipRemovalRequiresConfirmation ?? false,
  );
  const applying = $derived(review?.status === 'applying');
  const analyzing = $derived(
    review?.status === 'analyzing' || review?.status === 'cancelling',
  );

  function formatPauseTime(us: number): string {
    const total = Math.max(0, us) / 1_000_000;
    const minutes = Math.floor(total / 60);
    const seconds = (total % 60).toFixed(3).padStart(6, '0');
    return `${String(minutes).padStart(2, '0')}:${seconds}`;
  }

  function formatSeconds(us: number): string {
    return `${(Math.max(0, us) / 1_000_000).toFixed(2)} s`;
  }
</script>

<section class="silence-panel">
  <div class="flat-section-title silence-title">PAUSES DU CLIP</div>
  <div class="silence-media">{mediaLabel} · {assetName}</div>

  <div class="silence-settings">
    <label>
      <span>Seuil (dB)</span>
      <input
        class="text-input mono"
        type="number"
        min="-60"
        max="-6"
        step="0.5"
        value={studio.silenceThresholdDb}
        disabled={studio.silenceBusy}
        onchange={(event) => (studio.silenceThresholdDb = Number(event.currentTarget.value))}
      />
    </label>
    <label>
      <span>Durée min. (s)</span>
      <input
        class="text-input mono"
        type="number"
        min="0.20"
        max="5"
        step="0.05"
        value={studio.silenceMinSec}
        disabled={studio.silenceBusy}
        onchange={(event) => (studio.silenceMinSec = Number(event.currentTarget.value))}
      />
    </label>
    <label>
      <span>Garder au bord (s)</span>
      <input
        class="text-input mono"
        type="number"
        min="0"
        max="0.5"
        step="0.01"
        value={studio.silencePaddingSec}
        disabled={studio.silenceBusy}
        onchange={(event) => (studio.silencePaddingSec = Number(event.currentTarget.value))}
      />
    </label>
  </div>

  <div class="silence-explanation">
    <p>Détecte le niveau du fichier source avant le gain et la sourdine. Seule la première piste audio de la source est analysée.</p>
    <p>C’est une détection de niveau sonore : les mots parlés comme « euh » ne sont pas des silences.</p>
    {#if sourceMuted || trackMuted}
      <p class="silence-muted-warning">Le son est muet dans le montage; l’analyse porte quand même sur le fichier source.</p>
    {/if}
  </div>

  <div class="silence-actions">
    {#if analyzing}
      <span class="silence-progress" role="status">
        <span class="silence-spinner"></span>
        Analyse en cours…
      </span>
      <button class="btn xs" onclick={() => void studio.cancelSilenceAnalysis()}>Annuler</button>
    {:else if applying}
      <span class="silence-progress" role="status">
        <span class="silence-spinner"></span>
        Application des coupes…
      </span>
    {:else}
      <button
        class="btn sm primary"
        disabled={studio.silenceBusy}
        onclick={() => {
          confirmFullClipRemoval = false;
          void studio.analyzeClipSilences();
        }}
      >
        Analyser les pauses
      </button>
    {/if}
  </div>

  {#if studio.silenceError}
    <div class="silence-error" role="alert">{studio.silenceError}</div>
  {/if}

  {#if review?.status === 'applied'}
    <div class="silence-success" role="status">Les coupes ont été appliquées. Ctrl+Z restaure la timeline.</div>
  {/if}

  {#if review && review.status === 'ready'}
    <div class="silence-summary">
      {detectedCount} plages détectées · {formatSeconds(review.totalRemovedUs)} au total ·
      {formatSeconds(selectedDurationUs)} sélectionnées
    </div>
    <div class="silence-bulk-actions">
      <button
        class="btn xs"
        disabled={studio.silenceBusy || selectedCount === detectedCount}
        onclick={() => studio.setAllSilencesIncluded(true)}
      >Tout cocher</button>
      <button
        class="btn xs"
        disabled={studio.silenceBusy || selectedCount === 0}
        onclick={() => studio.setAllSilencesIncluded(false)}
      >Tout décocher</button>
    </div>

    {#if review.blockers.length > 0}
      <div class="silence-blockers" role="status">
        {#each review.blockers as blocker (blocker)}
          <div>{blocker}</div>
        {/each}
      </div>
    {/if}

    {#if fullClipNeedsConfirmation}
      <label class="silence-confirm">
        <input type="checkbox" bind:checked={confirmFullClipRemoval} />
        Confirmer le retrait complet du clip
      </label>
    {/if}

    {#if review.ranges.length === 0}
      <div class="silence-empty">Aucune plage de silence à retirer.</div>
    {:else}
      <div class="silence-range-list" aria-label="Plages de silence détectées">
        {#each review.ranges as range, index (`${range.startUs}-${range.endUs}`)}
          <div class="silence-range" class:excluded={!range.included}>
            <label>
              <input
                type="checkbox"
                checked={range.included}
                disabled={studio.silenceBusy}
                onchange={(event) =>
                  studio.setSilenceRangeIncluded(index, event.currentTarget.checked)}
              />
            </label>
            <button
              class="silence-timecode mono"
              title="Placer la tête de lecture au début de la plage"
              onclick={() => studio.seek(range.startUs)}
            >
              {formatPauseTime(range.startUs)} – {formatPauseTime(range.endUs)}
            </button>
            <span class="silence-duration mono">{formatSeconds(range.endUs - range.startUs)}</span>
          </div>
        {/each}
      </div>
    {/if}

    <button
      class="btn sm primary silence-apply"
      disabled={
        studio.silenceBusy ||
        selectedCount === 0 ||
        review.blockers.length > 0 ||
        (fullClipNeedsConfirmation && !confirmFullClipRemoval)
      }
      onclick={() => void studio.applyClipSilences(confirmFullClipRemoval)}
    >
      Appliquer {selectedCount} coupes
    </button>
  {/if}
</section>

<style>
  .silence-panel {
    display: flex;
    flex-direction: column;
    gap: 7px;
    padding: 8px;
    margin-top: 12px;
    border-radius: 8px;
    background: color-mix(in srgb, var(--bg-surface) 82%, transparent);
  }
  .silence-title { margin: 0; color: var(--accent); }
  .silence-media, .silence-explanation { color: var(--text-secondary); font-size: 10.5px; line-height: 1.4; }
  .silence-explanation p { margin: 0; }
  .silence-muted-warning { color: var(--warning, #ffbf69); }
  .silence-settings { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 5px; }
  .silence-settings label { display: flex; flex-direction: column; gap: 3px; min-width: 0; }
  .silence-settings label span { color: var(--text-secondary); font-size: 10px; }
  .silence-settings input { width: 100%; min-width: 0; height: 24px; padding: 2px 4px; font-size: 11px; }
  .silence-actions, .silence-bulk-actions { display: flex; align-items: center; gap: 6px; }
  .silence-progress { display: inline-flex; align-items: center; gap: 6px; color: var(--text-secondary); font-size: 11px; }
  .silence-spinner {
    width: 12px;
    height: 12px;
    border: 2px solid color-mix(in srgb, var(--accent) 25%, transparent);
    border-top-color: var(--accent);
    border-radius: 50%;
    animation: silence-spin 700ms linear infinite;
  }
  .silence-summary { color: var(--text-secondary); font-size: 10.5px; line-height: 1.4; }
  .silence-blockers, .silence-error { color: var(--warning, #ffbf69); font-size: 10.5px; line-height: 1.4; }
  .silence-error { color: var(--danger, #ff7676); }
  .silence-success { color: var(--accent); font-size: 10.5px; }
  .silence-confirm { display: flex; align-items: center; gap: 6px; font-size: 10.5px; }
  .silence-range-list { max-height: 180px; overflow: auto; display: flex; flex-direction: column; gap: 2px; }
  .silence-range { display: grid; grid-template-columns: 16px minmax(0, 1fr) auto; align-items: center; gap: 5px; min-height: 26px; }
  .silence-range.excluded { opacity: 0.55; }
  .silence-timecode { padding: 3px 4px; border: 0; border-radius: 4px; background: transparent; color: var(--text-primary); font-size: 10px; text-align: left; cursor: pointer; }
  .silence-timecode:hover { background: var(--bg-hover); color: var(--accent); }
  .silence-duration { color: var(--text-secondary); font-size: 10px; white-space: nowrap; }
  .silence-empty { color: var(--text-secondary); font-size: 11px; }
  .silence-apply { width: 100%; }
  @keyframes silence-spin { to { transform: rotate(360deg); } }
</style>
