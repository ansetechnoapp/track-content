<script lang="ts">
  import { audio, formatSeconds } from '../../../lib/audio.svelte';

  const clip = $derived(audio.selectedClip);
  const job = $derived(audio.silenceJob);
  const canApply = $derived(
    job?.status === 'ready' && audio.silenceIncluded.length > 0 && !audio.silenceBusy,
  );

  function toggleRange(index: number, checked: boolean): void {
    const next = checked
      ? [...new Set([...audio.silenceIncluded, index])].sort((a, b) => a - b)
      : audio.silenceIncluded.filter((value) => value !== index);
    void audio.updateSilenceSelection(next);
  }
</script>

<div class="pauses">
  <div class="pause-row">
    <label class="pause-field">
      <span>Seuil (dB)</span>
      <input
        class="text-input"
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
        class="text-input"
        type="number"
        min="0.2"
        max="5"
        step="0.1"
        bind:value={audio.silenceMinimumSeconds}
      />
    </label>
    <label class="pause-field">
      <span>Garder au bord (s)</span>
      <input
        class="text-input"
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
      class="btn xs"
      disabled={!clip || audio.silenceBusy}
      title={clip ? 'Analyser les silences du clip sélectionné' : 'Sélectionne un clip audio'}
      onclick={() => {
        if (clip) void audio.analyzeSilence(clip.clip_id);
      }}
    >{audio.silenceBusy ? 'Analyse…' : 'Analyser les silences'}</button>
    {#if job && (job.status === 'analyzing' || job.status === 'cancelling')}
      <button class="btn xs" onclick={() => void audio.cancelSilence()}>Annuler</button>
    {/if}
  </div>

  {#if job}
    <div class="pause-status">
      <span class:busy={job.status === 'analyzing'}>{job.status}</span>
      <span class="muted">{job.ranges.length} plage(s) · {formatSeconds(job.totalRemovedUs, 2)} s retirées</span>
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
          <div class="muted">Aucun silence ne dépasse ce seuil.</div>
        {/if}
      </div>
      <button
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
      Sélectionne un clip audio puis lance l’analyse (`studio.silence.analyze`).
    </div>
  {/if}
</div>

<style>
  .pauses {
    display: flex;
    flex-direction: column;
    gap: 7px;
    font-size: 11px;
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
  }
  .pause-actions {
    display: flex;
    gap: 5px;
  }
  .pause-status {
    display: flex;
    justify-content: space-between;
    gap: 6px;
    font-size: 10.5px;
  }
  .pause-status .busy {
    color: var(--warning, #e6b34a);
  }
  .pause-error,
  .pause-warn {
    font-size: 10px;
    color: var(--warning, #e6b34a);
    line-height: 1.4;
  }
  .pause-ranges {
    display: flex;
    flex-direction: column;
    gap: 2px;
    max-height: 150px;
    overflow: auto;
  }
  .pause-range {
    display: flex;
    align-items: center;
    gap: 5px;
    font-size: 10.5px;
    padding: 2px 0;
  }
  .pause-range .btn {
    margin-left: auto;
  }
  .pause-empty {
    font-size: 10.5px;
    line-height: 1.45;
  }
</style>
