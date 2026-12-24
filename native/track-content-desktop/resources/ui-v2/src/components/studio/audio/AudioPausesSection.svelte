<script lang="ts">
  import { audio, formatSeconds } from '../../../lib/audio.svelte';

  const clip = $derived(audio.selectedClip);
  const job = $derived(audio.silenceJob);
  const canApply = $derived(
    job?.status === 'ready' && audio.silenceIncluded.length > 0 && !audio.silenceBusy,
  );

  const thresholdPct = $derived(
    Math.max(0, Math.min(100, ((audio.silenceThresholdDb + 60) / 54) * 100)),
  );

  const STATUS_LABELS: Record<string, string> = {
    analyzing: 'Analyse en cours…',
    ready: 'Analyse prête',
    cancelling: 'Annulation…',
    applied: 'Silences coupés',
    failed: 'Échec',
    cancelled: 'Annulé',
  };

  function statusLabel(raw: string): string {
    return STATUS_LABELS[raw] ?? raw;
  }

  function toggleRange(index: number, checked: boolean): void {
    const next = checked
      ? [...new Set([...audio.silenceIncluded, index])].sort((a, b) => a - b)
      : audio.silenceIncluded.filter((value) => value !== index);
    void audio.updateSilenceSelection(next);
  }
</script>

<div class="pauses">
  <div class="pause-gauge" title="Repère visuel du seuil de détection des silences">
    <div class="pause-gauge-head">
      <span class="muted">Seuil de coupe</span>
      <span class="mono pause-gauge-val">{audio.silenceThresholdDb} dB</span>
    </div>
    <div class="pause-gauge-track">
      <div class="pause-gauge-fill" style={`width:${thresholdPct}%`}></div>
      <div class="pause-gauge-marker" style={`left:${thresholdPct}%`}></div>
    </div>
    <div class="pause-gauge-scale mono muted">
      <span>−60 dB</span>
      <span>−35 dB</span>
      <span>−6 dB</span>
    </div>
  </div>

  <div class="pause-row">
    <label class="pause-field">
      <span>Seuil (dB)</span>
      <input
        class="text-input mono"
        type="number"
        min="-60"
        max="-6"
        step="1"
        bind:value={audio.silenceThresholdDb}
      />
    </label>
    <label class="pause-field">
      <span>Durée min. (s)</span>
      <input
        class="text-input mono"
        type="number"
        min="0.2"
        max="5"
        step="0.1"
        bind:value={audio.silenceMinimumSeconds}
      />
    </label>
    <label class="pause-field">
      <span>Marge bord (s)</span>
      <input
        class="text-input mono"
        type="number"
        min="0"
        max="0.5"
        step="0.01"
        bind:value={audio.silenceEdgePaddingSeconds}
      />
    </label>
  </div>

  <div class="pause-actions">
    <button
      type="button"
      class="btn xs"
      class:primary={Boolean(clip) && !job}
      disabled={!clip || audio.silenceBusy}
      title={clip ? 'Analyser les silences du clip sélectionné' : 'Sélectionne un clip audio'}
      onclick={() => {
        if (clip) void audio.analyzeSilence(clip.clip_id);
      }}
    >{audio.silenceBusy ? 'Analyse…' : 'Analyser les silences'}</button>
    {#if job && (job.status === 'analyzing' || job.status === 'cancelling')}
      <button type="button" class="btn xs" onclick={() => void audio.cancelSilence()}>Annuler</button>
    {/if}
  </div>

  {#if job}
    <div class="pause-status">
      <span class="badge" class:warn={job.status === 'analyzing'} class:success={job.status === 'ready'}>
        {statusLabel(job.status)}
      </span>
      <span class="muted mono">
        {job.ranges.length} {job.ranges.length <= 1 ? 'plage' : 'plages'} · −{formatSeconds(job.totalRemovedUs, 2)} s
      </span>
    </div>
    {#if job.error}
      <div class="pause-error">{job.error}</div>
    {/if}
    {#if job.blockers?.length}
      <div class="pause-error">{job.blockers.join(' · ')}</div>
    {/if}
    {#if job.status === 'ready'}
      <div class="pause-ranges">
        {#each job.ranges as range, index (index)}
          <label class="pause-range">
            <input
              type="checkbox"
              checked={audio.silenceIncluded.includes(index)}
              onchange={(event) => toggleRange(index, event.currentTarget.checked)}
            />
            <span class="mono">
              {formatSeconds(range.startUs, 2)}–{formatSeconds(range.endUs, 2)} s
            </span>
            <button
              type="button"
              class="btn xs"
              title="Placer la tête de lecture au début de cette plage"
              onclick={(event) => {
                event.preventDefault();
                event.stopPropagation();
                audio.seek(range.startUs);
              }}
            >Sauter</button>
          </label>
        {/each}
        {#if job.ranges.length === 0}
          <div class="muted pause-empty">Aucun silence ne dépasse {audio.silenceThresholdDb} dB.</div>
        {/if}
      </div>
      <button
        type="button"
        class="btn xs primary"
        disabled={!canApply}
        onclick={() =>
          void audio.applySilence(Boolean(job.fullClipRemovalRequiresConfirmation))}
      >Couper les silences sélectionnés</button>
      {#if job.fullClipRemovalRequiresConfirmation}
        <div class="pause-warn">
          Cette sélection retirerait toute la durée du clip : la confirmation explicite est
          demandée et appliquée ici.
        </div>
      {/if}
    {/if}
  {:else}
    <div class="muted pause-empty">
      Sélectionne un clip audio sur la timeline pour détecter et raccourcir les silences longs.
    </div>
  {/if}
</div>

<style>
  .pauses {
    display: flex;
    flex-direction: column;
    gap: 8px;
    font-size: 11px;
    font-variant-numeric: tabular-nums;
  }
  .pause-gauge {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 7px 8px;
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
  }
  .pause-gauge-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 10px;
  }
  .pause-gauge-val {
    color: var(--accent);
    font-weight: 700;
  }
  .pause-gauge-track {
    position: relative;
    height: 6px;
    border-radius: 99px;
    background: var(--bg-app);
    overflow: hidden;
  }
  .pause-gauge-fill {
    height: 100%;
    background: linear-gradient(90deg, var(--accent-soft), var(--warning-soft));
  }
  .pause-gauge-marker {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 2px;
    background: var(--accent);
    transform: translateX(-50%);
  }
  .pause-gauge-scale {
    display: flex;
    justify-content: space-between;
    font-size: 8.5px;
  }
  .pause-row {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 5px;
  }
  .pause-field {
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 10px;
    color: var(--text-muted);
  }
  .pause-actions {
    display: flex;
    gap: 5px;
  }
  .pause-status {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    font-size: 10.5px;
  }
  .pause-error,
  .pause-warn {
    font-size: 10px;
    color: var(--warning);
    line-height: 1.4;
  }
  .pause-ranges {
    display: flex;
    flex-direction: column;
    gap: 3px;
    max-height: 150px;
    overflow: auto;
  }
  .pause-range {
    display: flex;
    align-items: center;
    gap: 5px;
    font-size: 10.5px;
    padding: 3px 5px;
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
  }
  .pause-range .btn {
    margin-left: auto;
  }
  .pause-empty {
    font-size: 10.5px;
    line-height: 1.45;
  }
</style>
