<script lang="ts">
  import { onMount } from 'svelte';
  import { audio } from '../../../lib/audio.svelte';

  const RUN_STATUS: Record<string, string> = {
    queued: 'En file',
    running: 'En cours',
    completed: 'Terminé',
    failed: 'Échoué',
    cancelled: 'Annulé',
  };

  function statusLabel(status: string | null | undefined): string {
    if (!status) return '—';
    return RUN_STATUS[status] ?? status;
  }

  onMount(() => {
    if (!audio.audacity) void audio.audacityRefresh();
  });

  const linked = $derived(audio.audacity);
  const projectTitle = $derived(linked?.projectTitle ?? '');
  const validation = $derived(audio.audacityValidation);
  const writeReady = $derived(audio.audacitySaveConfirmed && !audio.audacityBusy);

  function runRead(scriptId: string): void {
    void audio.audacityRun(scriptId, false);
  }
</script>

<div class="aud-tab">
  <div class="aud-head">
    <span class="aud-title">Liaison Audacity</span>
    <span class="aud-project mono">{projectTitle || 'projet actif'}</span>
    <button
      class="btn xs"
      disabled={audio.audacityBusy}
      onclick={() => void audio.audacityRefresh()}
      title="Relit la liaison persistée et l’historique des runs Audacity"
    >Actualiser</button>
  </div>

  <div class="aud-link" class:linked={!!linked?.linkedPath}>
    {#if linked?.linkedPath}
      <div class="mono aud-path">{linked.linkedPath}</div>
      <div class="aud-meta muted">
        {linked.linkedTitle ?? '—'} · {linked.linkedVersion ?? '—'}
        {#if linked.linkedTrackName}· piste {linked.linkedTrackName}{/if}
      </div>
    {:else}
      <div class="muted">Aucune liaison `.aup3` persistée pour ce projet.</div>
    {/if}
  </div>

  <label class="aud-field">
    <span>Fichier .aup3 du projet</span>
    <div class="aud-row">
      <input
        class="text-input mono"
        placeholder="Chemin absolu du projet Audacity"
        bind:value={audio.audacityPath}
      />
      <button class="btn xs" disabled={audio.audacityBusy} onclick={() => void audio.audacityValidate()}>
        Valider
      </button>
    </div>
  </label>

  {#if validation}
    <div class="aud-verify" class:ok={validation.valid}>
      {validation.valid
        ? `Nom vérifié : ${validation.fileTitle}`
        : validation.error ?? 'Le nom du fichier ne correspond pas au titre du projet.'}
    </div>
  {/if}

  <div class="aud-grid">
    <label class="aud-field">
      <span>Version du projet</span>
      <select class="text-input" bind:value={audio.audacityVersion}>
        <option value="3.7.x">3.7.x</option>
        <option value="4.x">4.x</option>
      </select>
    </label>
    <label class="aud-field">
      <span>Remplacer la liaison existante</span>
      <select class="text-input" bind:value={audio.audacityReplaceExisting}>
        <option value={false}>Non</option>
        <option value={true}>Oui</option>
      </select>
    </label>
    <label class="aud-field">
      <span>Piste cible · identifiant</span>
      <input class="text-input mono" placeholder="trackId de audacity.project-info" bind:value={audio.audacityTrackId} />
    </label>
    <label class="aud-field">
      <span>Piste cible · nom</span>
      <input class="text-input" placeholder="Nom exact de la piste" bind:value={audio.audacityTrackName} />
    </label>
  </div>

  <div class="aud-actions">
    <button class="btn xs" disabled={audio.audacityBusy} onclick={() => runRead('audacity.link-status')}>
      Relire la liaison
    </button>
    <button class="btn xs" disabled={audio.audacityBusy} onclick={() => runRead('audacity.project-info')}>
      Inspecter les pistes
    </button>
    <button class="btn xs" disabled={audio.audacityBusy} onclick={() => runRead('audacity.link-preflight')}>
      Précontrôler la liaison
    </button>
    <button
      class="btn xs"
      disabled={audio.audacityBusy}
      onclick={() => void audio.audacityPlan('audacity.link-save')}
    >
      Projeter l’écriture
    </button>
  </div>

  <label class="aud-check">
    <input type="checkbox" bind:checked={audio.audacitySaveConfirmed} />
    Je confirme l’écriture dans le projet Audacity lié (action de type write).
  </label>

  <div class="aud-actions">
    <button
      class="btn xs primary"
      disabled={!writeReady || !audio.audacityTrackId.trim()}
      onclick={() => void audio.audacityRun('audacity.link-save', true)}
    >
      Enregistrer la liaison
    </button>
    <button
      class="btn xs"
      disabled={!writeReady || !audio.audacityRunId.trim()}
      onclick={() => void audio.audacityRun('audacity.run-files', true)}
    >
      Écrire les prises du run
    </button>
  </div>

  <label class="aud-field">
    <span>Run à écrire (`audacity.run-files`)</span>
    <input class="text-input mono" placeholder="runId des prises approuvées" bind:value={audio.audacityRunId} />
  </label>

  {#if audio.audacityError}
    <div class="aud-error">{audio.audacityError}</div>
  {/if}

  {#if audio.audacityLastRun}
    <div class="aud-run mono">
      {audio.audacityLastRun.scriptId ?? 'run'} · {statusLabel(audio.audacityLastRun.status)}
      {#if audio.audacityLastRun.runId}· {audio.audacityLastRun.runId}{/if}
    </div>
  {/if}

  {#if audio.audacityPreview}
    <details class="aud-plan">
      <summary>Précontrôle (aucune exécution)</summary>
      <pre class="mono">{JSON.stringify(audio.audacityPreview, null, 2)}</pre>
    </details>
  {/if}

  {#if linked?.runs?.length}
    <div class="aud-runs">
      <div class="aud-runs-head muted">Derniers runs Audacity</div>
      {#each linked.runs as run (run.runId ?? run.scriptId)}
        <div class="aud-run mono">
          <span>{run.scriptId ?? '—'}</span>
          <span class:ok={run.status === 'completed'} class:bad={run.status === 'failed'}>
            {statusLabel(run.status)}
          </span>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .aud-tab {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 9px;
    font-size: 11.5px;
  }
  .aud-head {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .aud-title {
    font-weight: 700;
    letter-spacing: 0.03em;
  }
  .aud-project {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text-muted);
    font-size: 10.5px;
  }
  .aud-link {
    border: 1px solid var(--border-subtle, rgba(255, 255, 255, 0.12));
    border-radius: 6px;
    padding: 6px 8px;
    font-size: 10.5px;
    line-height: 1.5;
  }
  .aud-link.linked {
    border-color: var(--success, #62c08a);
  }
  .aud-path {
    word-break: break-all;
    font-size: 10.5px;
  }
  .aud-meta {
    font-size: 10px;
  }
  .aud-field {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 10.5px;
    min-width: 0;
  }
  .aud-row {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .aud-row .text-input {
    flex: 1 1 auto;
    min-width: 0;
  }
  .aud-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 7px;
  }
  .aud-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }
  .aud-check {
    display: flex;
    gap: 6px;
    align-items: flex-start;
    font-size: 10.5px;
  }
  .aud-verify {
    font-size: 10.5px;
    color: var(--warning, #e6b34a);
    border: 1px solid currentColor;
    border-radius: 6px;
    padding: 5px 7px;
  }
  .aud-verify.ok {
    color: var(--success, #62c08a);
  }
  .aud-error {
    font-size: 10.5px;
    color: var(--danger, #e2685f);
    border: 1px solid currentColor;
    border-radius: 6px;
    padding: 5px 7px;
    white-space: pre-wrap;
  }
  .aud-run {
    display: flex;
    justify-content: space-between;
    gap: 8px;
    font-size: 10px;
  }
  .aud-run .ok {
    color: var(--success, #62c08a);
  }
  .aud-run .bad {
    color: var(--danger, #e2685f);
  }
  .aud-plan pre {
    max-height: 220px;
    overflow: auto;
    font-size: 10px;
    background: var(--bg-app);
    border-radius: 6px;
    padding: 8px;
    margin: 4px 0 0;
  }
  .aud-runs-head {
    font-size: 10px;
    margin-bottom: 3px;
  }
</style>
