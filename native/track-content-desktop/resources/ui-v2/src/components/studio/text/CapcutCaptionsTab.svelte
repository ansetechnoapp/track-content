<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from '../../../lib/state.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { textAudio } from '../../../lib/textAudio.svelte';

  const status = $derived(textAudio.capcut);
  const linked = $derived(Boolean(status?.linkedDraftId && status.available));
  const segments = $derived(status?.segments ?? []);
  const coveredSeconds = $derived(
    segments.reduce((max, segment) => Math.max(max, segment.startSeconds + segment.durationSeconds), 0),
  );

  onMount(() => {
    void textAudio.refreshCapcut();
  });

  function formatTime(seconds: number): string {
    const centi = Math.round(Math.max(0, seconds) * 100);
    const minutes = Math.floor(centi / 6000);
    const secs = Math.floor((centi % 6000) / 100);
    return `${String(minutes).padStart(2, '0')}:${String(secs).padStart(2, '0')}.${String(centi % 100).padStart(2, '0')}`;
  }

  function blocked(action: string): void {
    app.notify('info', `« ${action} » reste piloté par le runtime d’agents : ${status?.notice ?? ''}`);
  }
</script>

<div class="cap-wrap">
  <div class="panel-eyebrow">Sous-titres &amp; Légendes (CapCut)</div>
  <p class="cap-lead muted">
    Précontrôle, conversion sécurisée et import direct comme clips de texte éditables.
  </p>
  <button class="btn sm" onclick={() => blocked('Templates et transitions CapCut…')}>
    Templates et transitions CapCut…
  </button>

  <div class="cap-card">
    <strong>Projet CapCut lié</strong>
    <div class="cap-line mono">projectId : {status ? app.activeProject.projectId || '—' : '—'}</div>
    <div class="cap-line mono">draftId : {status?.linkedDraftId ?? '—'}</div>
    <div class="cap-line">Titre Studio : {app.activeProject.title || '—'}</div>
    <div class="cap-line">Titre CapCut : {status?.linkedCapcutTitle ?? '—'}</div>
    {#if !linked}
      <div class="cap-warn">La liaison CapCut exacte et le titre identique sont requis.</div>
    {/if}
  </div>

  <div class="cap-actions">
    <button class="btn sm" disabled={!linked} onclick={() => blocked('Actualiser le précontrôle')}>
      Actualiser le précontrôle
    </button>
    <button
      class="btn sm"
      disabled={!linked}
      title="Précontrôle, conversion sécurisée, puis import dans une piste texte dédiée."
      onclick={() => blocked('Migration complète')}
    >
      Migration complète
    </button>
  </div>

  {#if textAudio.capcutLoading}
    <div class="cap-line muted">Lecture du statut…</div>
  {:else if status}
    <div class="cap-card">
      <div class="cap-line">
        {segments.length} légende(s) · durée couverte {coveredSeconds.toFixed(2)} s
      </div>
      {#if segments.length === 0}
        <div class="cap-line muted">Aucun segment texte dans la composition active.</div>
      {:else}
        <div class="cap-segments">
          {#each segments as segment, index (segment.clipId)}
            <div class="cap-segment">
              <span class="mono">
                {String(index + 1).padStart(2, '0')} · {formatTime(segment.startSeconds)} · {segment.durationSeconds.toFixed(2)} s
              </span>
              <span>{segment.text}</span>
            </div>
          {/each}
        </div>
      {/if}
      <button class="btn sm" disabled={!linked || segments.length === 0} onclick={() => blocked('Importer dans la timeline')}>
        Importer dans la timeline
      </button>
      <button class="btn sm" disabled={!linked} onclick={() => blocked('Convertir dans CapCut')}>
        Convertir dans CapCut
      </button>
      <button class="btn sm" disabled={!linked} onclick={() => blocked('Confirmer la conversion CapCut')}>
        Confirmer la conversion CapCut
      </button>
    </div>
    <div class="cap-card">
      <strong>Rapport de conversion</strong>
      <div class="cap-line muted">Aucun rapport : la conversion n’est pas raccordée au pont UI v2.</div>
      <details class="cap-details">
        <summary>Reçu du précontrôle JSON</summary>
        <pre class="mono cap-json">{JSON.stringify(status, null, 2)}</pre>
      </details>
    </div>
    <div class="cap-notice">{status.notice}</div>
  {:else}
    <div class="cap-line muted">
      Lance le précontrôle pour détecter les légendes Pro, leurs timecodes et la présence
      éventuelle d’une piste convertie.
    </div>
  {/if}

  <button class="btn sm" onclick={() => void textAudio.refreshCapcut()}>
    Actualiser le statut
  </button>
</div>

<style>
  .cap-wrap {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px;
    font-size: 12px;
  }
  .cap-lead {
    margin: 0;
    font-size: 11.5px;
  }
  .cap-card {
    display: flex;
    flex-direction: column;
    gap: 5px;
    padding: 9px;
    border: 1px solid var(--border-subtle, rgba(255, 255, 255, 0.1));
    border-radius: 8px;
    background: var(--bg-panel-raised, rgba(255, 255, 255, 0.03));
  }
  .cap-line {
    font-size: 11.5px;
  }
  .cap-warn {
    color: var(--warning, #e6b34a);
    font-size: 11.5px;
  }
  .cap-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .cap-segments {
    display: flex;
    flex-direction: column;
    gap: 4px;
    max-height: 210px;
    overflow: auto;
  }
  .cap-segment {
    display: flex;
    gap: 8px;
    font-size: 11.5px;
    border: 1px solid var(--border-subtle, rgba(255, 255, 255, 0.08));
    border-radius: 6px;
    padding: 4px 6px;
  }
  .cap-json {
    max-height: 180px;
    overflow: auto;
    margin: 0;
    font-size: 11px;
    white-space: pre-wrap;
  }
  .cap-notice {
    font-size: 11px;
    color: var(--text-secondary);
    border-left: 2px solid var(--accent, #6aa8ff);
    padding-left: 8px;
  }
</style>
