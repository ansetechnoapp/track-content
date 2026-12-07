<script lang="ts">
  import { ACTIVE_RUN_STATUSES, scriptsStore } from '../../../lib/scripts.svelte';

  const run = $derived(scriptsStore.run);
  const isActive = $derived(run ? ACTIVE_RUN_STATUSES.has(run.status) : false);

  const filteredLogs = $derived.by(() => {
    const logs = run?.logs ?? [];
    const q = scriptsStore.logSearch.trim().toLowerCase();
    const list = logs.filter((entry) => {
      if (scriptsStore.logStreamFilter !== 'all' && entry.stream !== scriptsStore.logStreamFilter) {
        return false;
      }
      if (q && !(entry.message ?? '').toLowerCase().includes(q)) {
        return false;
      }
      return true;
    });
    return list.slice(-500);
  });

  function copyText(text: string): void {
    void navigator.clipboard?.writeText(text);
  }

  function copyAllLogs(): void {
    const text = filteredLogs
      .map((l) => `[${l.timestamp ?? ''}] [${l.stream ?? 'stdout'}] ${l.message ?? ''}`)
      .join('\n');
    copyText(text);
  }

  function copyErrorLogs(): void {
    const text = (run?.logs ?? [])
      .filter((l) => l.stream === 'stderr')
      .map((l) => `[${l.timestamp ?? ''}] ${l.message ?? ''}`)
      .join('\n');
    copyText(text);
  }

  let logBox: HTMLDivElement | null = $state(null);

  $effect(() => {
    if (scriptsStore.autoScroll && logBox && filteredLogs.length > 0) {
      logBox.scrollTop = logBox.scrollHeight;
    }
  });
</script>

<div class="as-console">
  {#if !run}
    <div class="empty-box">
      Aucune exécution sélectionnée. Lancez un script depuis l’inspecteur ou cliquez sur une ligne
      dans Historique / Exécutions actives.
    </div>
  {:else}
    <div class="panel-card as-con-head">
      <div class="as-con-title-row">
        <strong class="mono">{run.scriptId}</strong>
        <span
          class="badge"
          class:success={run.status === 'completed'}
          class:err={run.status === 'failed' || run.status === 'blocked'}
          class:warn={isActive}
        >
          {run.status}
        </span>
        {#if run.dryRun}
          <span class="badge">DRY-RUN · SIMULATION</span>
        {/if}
        <span class="sec mono">{run.runId} · {run.projectId || 'desktop-global'}</span>
      </div>

      <div class="as-con-actions">
        <button class="btn" onclick={() => void scriptsStore.refreshSelectedRun()}>
          Actualiser
        </button>
        <button class="btn" onclick={() => scriptsStore.relaunchSelectedRun()}>
          Relancer · précontrôler
        </button>
        {#if isActive}
          <button
            class="btn err"
            disabled={scriptsStore.cancelPending}
            onclick={() => void scriptsStore.cancelSelectedRun()}
          >
            {scriptsStore.cancelPending ? 'Annulation…' : 'Annuler'}
          </button>
        {/if}
      </div>

      <div class="as-con-meta sec">
        {#if run.durationMs !== undefined}<span>Durée · {(run.durationMs / 1000).toFixed(2)} s</span>{/if}
        {#if run.createdAt}<span>Créé · {run.createdAt}</span>{/if}
        {#if run.startedAt}<span>Démarré · {run.startedAt}</span>{/if}
        {#if run.finishedAt}<span>Terminé · {run.finishedAt}</span>{/if}
        {#if run.humanApproval}
          <span>
            Approbation · {run.humanApproval.approved ? 'Accordée' : 'Non requise / en attente'}
          </span>
        {/if}
        {#if run.resources}
          <span>
            Ressources · {run.resources.memoryMb ?? 0} Mio · {run.resources.threads ?? 1} thread(s)
          </span>
        {/if}
      </div>

      {#if run.error}
        <div class="as-banner err">{run.error}</div>
      {/if}
    </div>

    {#if run.steps && run.steps.length > 0}
      <details class="panel-card as-steps">
        <summary class="sec">Étapes du workflow · {run.steps.length}</summary>
        <div class="as-steps-list">
          {#each run.steps as step, i (step.id ?? i)}
            <div class="as-step-row">
              <span class="mono">{step.name || step.id || `Étape ${i + 1}`}</span>
              <span class="badge">{step.status || '—'}</span>
              {#if step.durationMs !== undefined}
                <span class="sec">{(step.durationMs / 1000).toFixed(2)} s</span>
              {/if}
            </div>
          {/each}
        </div>
      </details>
    {/if}

    <div class="panel-card as-log-panel">
      <div class="as-log-toolbar">
        <label class="as-check">
          <input
            type="checkbox"
            checked={scriptsStore.autoScroll}
            onchange={(e) =>
              (scriptsStore.autoScroll = (e.currentTarget as HTMLInputElement).checked)}
          />
          <span class="sec">Suivre les nouvelles lignes</span>
        </label>

        <select
          class="as-select"
          value={scriptsStore.logStreamFilter}
          onchange={(e) =>
            (scriptsStore.logStreamFilter = (e.currentTarget as HTMLSelectElement).value)}
        >
          <option value="all">Tous</option>
          <option value="stdout">stdout</option>
          <option value="stderr">stderr</option>
          <option value="system">system</option>
        </select>

        <input
          class="as-input"
          type="text"
          placeholder="Filtrer le journal…"
          value={scriptsStore.logSearch}
          oninput={(e) => (scriptsStore.logSearch = (e.currentTarget as HTMLInputElement).value)}
        />

        <button class="btn" onclick={copyAllLogs}>Copier tout</button>
        <button class="btn" onclick={copyErrorLogs}>Copier erreurs</button>
      </div>

      {#if run.logsTruncated}
        <div class="as-banner warn">Journal tronqué par le moteur (500 dernières lignes affichées).</div>
      {/if}

      <div class="as-log-list" bind:this={logBox}>
        {#if filteredLogs.length === 0}
          <div class="sec">Aucune ligne de journal.</div>
        {:else}
          {#each filteredLogs as entry, idx (idx)}
            <div class="as-log-line" class:stderr={entry.stream === 'stderr'}>
              <span class="sec mono as-log-ts">{entry.timestamp ?? ''}</span>
              <span class="badge as-log-stream">{entry.stream ?? 'stdout'}</span>
              <span class="mono as-log-msg">{entry.message ?? ''}</span>
              <button class="as-copy-btn" onclick={() => copyText(entry.message ?? '')}>Copier</button>
            </div>
          {/each}
        {/if}
      </div>
    </div>

    {#if run.outputs || (run.artifacts && run.artifacts.length > 0)}
      <div class="panel-card as-artifacts">
        <h3>Sorties et artefacts</h3>
        {#if run.artifacts && run.artifacts.length > 0}
          <div class="as-art-list">
            {#each run.artifacts as art (art.path)}
              <div class="as-art-row">
                <span class="mono as-art-path">{art.path}</span>
                {#if art.exists}
                  <button class="btn" onclick={() => void scriptsStore.openArtifact(art.path, false)}>
                    Ouvrir
                  </button>
                  <button class="btn" onclick={() => void scriptsStore.openArtifact(art.path, true)}>
                    Afficher dans le dossier
                  </button>
                {:else}
                  <span class="badge err">introuvable</span>
                {/if}
              </div>
            {/each}
          </div>
        {/if}
        {#if scriptsStore.artifactOpenStatus}
          <div class="sec">{scriptsStore.artifactOpenStatus}</div>
        {/if}
        {#if run.outputs}
          <details>
            <summary class="sec">JSON outputs</summary>
            <pre class="as-pre">{JSON.stringify(run.outputs, null, 2)}</pre>
          </details>
        {/if}
      </div>
    {/if}
  {/if}
</div>

<style>
  .as-console {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .as-con-head,
  .as-steps,
  .as-log-panel,
  .as-artifacts {
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .as-con-title-row,
  .as-con-actions,
  .as-con-meta,
  .as-log-toolbar {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .as-con-meta {
    font-size: 11px;
  }
  .as-check {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .as-input,
  .as-select {
    background: var(--surface-2, #1b1f27);
    color: var(--text, #e6edf3);
    border: 1px solid var(--border, #2b3240);
    border-radius: 6px;
    padding: 5px 8px;
    font-size: 12px;
  }
  .as-input {
    flex: 1;
    min-width: 160px;
  }
  .as-log-list {
    background: rgba(0, 0, 0, 0.3);
    border: 1px solid var(--border, #2b3240);
    border-radius: 6px;
    padding: 8px;
    max-height: 360px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .as-log-line {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    font-size: 11px;
  }
  .as-log-line.stderr .as-log-msg {
    color: #ff7b72;
  }
  .as-log-ts {
    flex-shrink: 0;
    opacity: 0.65;
  }
  .as-log-msg {
    flex: 1;
    word-break: break-word;
    white-space: pre-wrap;
  }
  .as-copy-btn {
    background: transparent;
    border: 1px solid var(--border, #2b3240);
    color: var(--text-muted, #8b949e);
    border-radius: 4px;
    padding: 1px 6px;
    font-size: 10px;
    cursor: pointer;
  }
  .as-art-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .as-art-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .as-art-path {
    flex: 1;
    font-size: 12px;
    word-break: break-all;
  }
  .as-pre {
    background: rgba(0, 0, 0, 0.25);
    border: 1px solid var(--border, #2b3240);
    border-radius: 6px;
    padding: 8px;
    font-size: 11px;
    overflow-x: auto;
    max-height: 220px;
  }
  .as-steps-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-top: 6px;
  }
  .as-step-row {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
  }
  .as-banner {
    padding: 7px 10px;
    border-radius: 6px;
    font-size: 12px;
  }
  .as-banner.err {
    background: rgba(248, 81, 73, 0.14);
    border: 1px solid rgba(248, 81, 73, 0.4);
    color: #ff7b72;
  }
  .as-banner.warn {
    background: rgba(210, 153, 34, 0.14);
    border: 1px solid rgba(210, 153, 34, 0.4);
    color: #e3b341;
  }
</style>
