<script lang="ts">
  import { untrack } from 'svelte';
  import {
    factorySupervisor,
    type DispatchJobRecord,
    type SupervisorMode,
  } from '../../lib/factorySupervisor.svelte';
  import {
    memoryIndex,
    type MemoryCollection,
  } from '../../lib/memoryIndex.svelte';
  import { app } from '../../lib/state.svelte';
  import { workspaceHub } from '../../lib/workspaceHub.svelte';

  let selectedCollection = $state<MemoryCollection | ''>('');
  let includeSuperseded = $state(false);
  let searchQuery = $state('');
  let useVectors = $state(false);
  let searchActive = $state(false);

  const summary = $derived(factorySupervisor.summary);
  const indeterminateJobs = $derived(
    factorySupervisor.jobs.filter((j) => j.status === 'effect_indeterminate'),
  );
  const activeOrWaitingJobs = $derived(
    factorySupervisor.jobs.filter((j) =>
      [
        'running',
        'queued',
        'waiting_resources',
        'waiting_zone_lease',
        'waiting_human',
        'waiting_quota',
        'waiting_account_unlock',
        'failed',
      ].includes(j.status),
    ),
  );

  const activeChannelId = $derived(workspaceHub.activeChannel?.channelId ?? '');

  $effect(() => {
    const chId = activeChannelId;
    const col = selectedCollection;
    const sup = includeSuperseded;
    untrack(() => {
      factorySupervisor.init();
      memoryIndex.init();
      void factorySupervisor.refresh();
      void factorySupervisor.loadJobs(undefined, undefined, 50);
      void memoryIndex.listDocs({
        channelId: chId,
        collection: col,
        includeSuperseded: sup,
        limit: 50,
      });
    });
  });

  async function runMemorySearch(): Promise<void> {
    const q = searchQuery.trim();
    if (!q) {
      searchActive = false;
      await memoryIndex.listDocs({
        channelId: activeChannelId,
        collection: selectedCollection,
        includeSuperseded,
        limit: 50,
      });
      return;
    }
    searchActive = true;
    await memoryIndex.search({
      query: q,
      collections: selectedCollection ? [selectedCollection] : [],
      channelId: activeChannelId || undefined,
      activeProjectId: app.activeProject.projectId || undefined,
      includeSuperseded,
      useVectors,
      limit: 25,
    });
  }

  function statusLabel(status: DispatchJobRecord['status']): string {
    switch (status) {
      case 'running':
        return 'En cours';
      case 'queued':
        return 'En file';
      case 'waiting_human':
        return 'Décision ◆';
      case 'waiting_quota':
        return 'Attente quota';
      case 'waiting_zone_lease':
        return 'Tu édites';
      case 'waiting_resources':
        return 'Ressources';
      case 'waiting_account_unlock':
        return 'PIN verrouillé';
      case 'effect_indeterminate':
        return 'À vérifier';
      case 'failed':
        return 'Échec';
      default:
        return status;
    }
  }

  function modeLabel(mode: SupervisorMode): string {
    if (mode === 'active') return 'Actif';
    if (mode === 'drain') return 'Drain';
    return 'Pause';
  }

  function formatKb(bytes: number): string {
    if (bytes < 1024) return `${bytes} o`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} Ko`;
    return `${(bytes / (1024 * 1024)).toFixed(2)} Mo`;
  }
</script>

<div class="fm-root">
  <!-- Bloc 1 : Superviseur Usine Autonome -->
  <section class="fm-card" aria-label="Superviseur d'usine autonome">
    <header class="fm-head">
      <div>
        <h2 class="fm-title">Superviseur d’Usine Autonome</h2>
        <p class="fm-sub">
          Mode : <strong>{modeLabel(factorySupervisor.mode)}</strong>
          {#if summary}
            · Projets WIP : <strong class="tabular">{summary.activeWipProjects}/{summary.maxWipProjects}</strong>
            · Disque libre :
            <strong class="tabular" class:is-err={summary.diskGuard.blocked}>
              {summary.diskGuard.freeGib.toFixed(1)} Gio
            </strong>
          {/if}
        </p>
      </div>

      <div class="fm-mode-switch" role="group" aria-label="Mode du superviseur">
        {#each (['active', 'drain', 'paused'] as const) as m (m)}
          <button
            type="button"
            class="fm-seg-btn"
            class:active={factorySupervisor.mode === m}
            disabled={factorySupervisor.busy}
            onclick={() => void factorySupervisor.setMode(m)}
          >
            {modeLabel(m)}
          </button>
        {/each}
      </div>
    </header>

    {#if factorySupervisor.graceActive}
      <div class="fm-alert warn" role="status">
        <span>
          Reprise automatique au démarrage dans <strong class="tabular">{factorySupervisor.graceRemainingSec} s</strong>.
        </span>
        <button
          type="button"
          class="btn xs"
          onclick={() => void factorySupervisor.cancelStartupGrace()}
        >
          Annuler et rester en Pause
        </button>
      </div>
    {/if}

    {#if summary?.diskGuard.blocked}
      <div class="fm-alert err" role="alert">
        <span>{summary.diskGuard.messageFr || 'Espace disque insuffisant (< 25 Gio) : nouveaux exports bloqués.'}</span>
      </div>
    {/if}

    {#if indeterminateJobs.length > 0}
      <div class="fm-alert warn" role="alert">
        <div>
          <strong>{indeterminateJobs.length} tâche(s) interrompue(s) avant crash à vérifier</strong>
          <div class="fm-sub">Aucune tâche non idempotente n’est relancée automatiquement.</div>
        </div>
        <div class="fm-inline-actions">
          {#each indeterminateJobs as job (job.jobId)}
            <div class="fm-indet-row">
              <span class="mono">{job.kind} · {job.projectId || 'global'}</span>
              <button type="button" class="btn xs primary" onclick={() => void factorySupervisor.retryJob(job.jobId)}>
                Relancer
              </button>
              <button type="button" class="btn xs" onclick={() => void factorySupervisor.cancelJob(job.jobId)}>
                Annuler
              </button>
            </div>
          {/each}
        </div>
      </div>
    {/if}

    {#if summary && summary.lanes.length > 0}
      <div class="fm-lanes-grid">
        {#each summary.lanes as lane (lane.lane)}
          <div class="fm-lane">
            <div class="fm-lane-top">
              <span class="fm-lane-name">{lane.labelFr}</span>
              <span class="mono fm-lane-cap">{lane.running}/{lane.capacity}</span>
            </div>
            <div class="fm-lane-meta">
              <span>File : {lane.queued}</span>
              <span>Attente : {lane.waiting}</span>
            </div>
          </div>
        {/each}
      </div>
    {/if}

    <div class="fm-jobs-list">
      <div class="fm-row-head">
        <h3>Tâches superviseur ({activeOrWaitingJobs.length})</h3>
        <button
          type="button"
          class="btn xs"
          onclick={() => {
            void factorySupervisor.refresh();
            void factorySupervisor.loadJobs(undefined, undefined, 50);
          }}
        >
          Actualiser
        </button>
      </div>

      {#if activeOrWaitingJobs.length === 0}
        <p class="fm-empty">Aucune tâche autonome active ou en attente.</p>
      {:else}
        {#each activeOrWaitingJobs.slice(0, 12) as job (job.jobId)}
          <article class="fm-job-row">
            <div class="fm-job-main">
              <span class="fm-pill" class:is-running={job.status === 'running'} class:is-err={job.status === 'failed'}>
                {statusLabel(job.status)}
              </span>
              <strong class="fm-job-kind">{job.stepKey || job.kind}</strong>
              {#if job.projectId}
                <span class="mono fm-muted">{job.projectId}</span>
              {/if}
              <span class="fm-muted">Tentative {job.attempt}/{job.maxAttempts}</span>
            </div>
            {#if job.waitReasonFr || job.errorMessage}
              <p class="fm-job-reason">{job.waitReasonFr || job.errorMessage}</p>
            {/if}
            <div class="fm-job-actions">
              {#if job.status === 'failed' || job.status === 'waiting_quota' || job.status === 'waiting_resources'}
                <button type="button" class="btn xs" onclick={() => void factorySupervisor.retryJob(job.jobId)}>
                  Réessayer
                </button>
              {/if}
              <button type="button" class="btn xs" onclick={() => void factorySupervisor.cancelJob(job.jobId)}>
                Annuler
              </button>
            </div>
          </article>
        {/each}
      {/if}
    </div>
  </section>

  <!-- Bloc 2 : Mémoire Hybride (memory_index.db) -->
  <section class="fm-card" aria-label="Mémoire hybride de la chaîne">
    <header class="fm-head">
      <div>
        <h2 class="fm-title">Mémoire Hybride &amp; Anti-Répétition</h2>
        <p class="fm-sub">
          {#if memoryIndex.status}
            <strong class="tabular">{memoryIndex.status.totalDocs}</strong> documents ·
            <strong class="tabular">{memoryIndex.status.totalVectors}</strong> vecteurs ·
            Index : <span class="mono">{formatKb(memoryIndex.status.dbSizeBytes)}</span> ·
            Cloudflare :
            <strong class="tabular">
              {memoryIndex.status.embeddingNeuronsUsedToday.toFixed(1)}/{memoryIndex.status.embeddingNeuronsDailyCap} Neurons/j
            </strong>
          {:else}
            Chargement de l’index `memory_index.db`…
          {/if}
        </p>
      </div>

      <div class="fm-inline-actions">
        <button
          type="button"
          class="btn xs"
          disabled={memoryIndex.busy}
          onclick={() => void memoryIndex.rebuild()}
        >
          Reconstruire l’index
        </button>
        <button
          type="button"
          class="btn xs"
          disabled={memoryIndex.busy}
          title="Vectoriser jusqu'à 24 documents via Cloudflare @cf/baai/bge-m3 (0 €)"
          onclick={() => void memoryIndex.syncEmbeddings(24)}
        >
          Sync vecteurs
        </button>
      </div>
    </header>

    {#if memoryIndex.lastNotice}
      <div class="fm-alert ok">{memoryIndex.lastNotice}</div>
    {/if}
    {#if memoryIndex.lastError}
      <div class="fm-alert err">{memoryIndex.lastError}</div>
    {/if}

    {#if memoryIndex.status}
      <div class="fm-collections">
        <button
          type="button"
          class="fm-chip"
          class:active={selectedCollection === ''}
          onclick={() => (selectedCollection = '')}
        >
          Toutes ({memoryIndex.status.totalDocs})
        </button>
        {#each memoryIndex.status.collections as col (col.collection)}
          <button
            type="button"
            class="fm-chip"
            class:active={selectedCollection === col.collection}
            onclick={() => (selectedCollection = col.collection)}
          >
            {col.labelFr} ({col.activeDocs})
          </button>
        {/each}
      </div>
    {/if}

    <div class="fm-search-bar">
      <input
        type="text"
        class="text-input fm-search-input"
        placeholder="Rechercher médias, épisodes, leçons, motifs ou faits vérifiés…"
        bind:value={searchQuery}
        onkeydown={(e) => {
          if (e.key === 'Enter') void runMemorySearch();
        }}
      />
      <label class="fm-check">
        <input type="checkbox" bind:checked={useVectors} />
        <span>Hybride RRF</span>
      </label>
      <label class="fm-check">
        <input type="checkbox" bind:checked={includeSuperseded} />
        <span>Obsolètes</span>
      </label>
      <button type="button" class="btn xs primary" disabled={memoryIndex.busy} onclick={() => void runMemorySearch()}>
        Chercher
      </button>
    </div>

    <div class="fm-docs-list">
      {#if searchActive}
        <div class="fm-row-head">
          <h3>Résultats ({memoryIndex.searchHits.length}) · mode <span class="mono">{memoryIndex.searchMode}</span></h3>
          <button
            type="button"
            class="btn xs"
            onclick={() => {
              searchQuery = '';
              searchActive = false;
            }}
          >
            Effacer recherche
          </button>
        </div>
        {#if memoryIndex.searchHits.length === 0}
          <p class="fm-empty">Aucun résultat dans la mémoire pour cette requête.</p>
        {:else}
          {#each memoryIndex.searchHits as hit (hit.docId)}
            <article class="fm-doc-row" class:is-superseded={hit.status === 'superseded'}>
              <div class="fm-job-main">
                <span class="fm-pill">{hit.collection}</span>
                <strong>{hit.title}</strong>
                {#if hit.usedRecentlyOnChannel}
                  <span class="fm-pill is-warn">Utilisé &lt; 30 j</span>
                {/if}
                {#if hit.pinned}
                  <span class="fm-pill is-running">Épinglé</span>
                {/if}
              </div>
              <p class="fm-job-reason">{hit.snippet}</p>
              <div class="fm-job-actions">
                <button
                  type="button"
                  class="btn xs"
                  onclick={() => void memoryIndex.setPinned(hit.docId, !hit.pinned)}
                >
                  {hit.pinned ? 'Désépingler' : 'Épingler'}
                </button>
                <button
                  type="button"
                  class="btn xs"
                  onclick={() =>
                    void memoryIndex.setStatus(hit.docId, hit.status === 'active' ? 'superseded' : 'active')}
                >
                  {hit.status === 'active' ? 'Marquer obsolète' : 'Restaurer'}
                </button>
              </div>
            </article>
          {/each}
        {/if}
      {:else if memoryIndex.docs.length === 0}
        <p class="fm-empty">Aucun document indexé sur ce filtre. Clique sur « Reconstruire l’index ».</p>
      {:else}
        {#each memoryIndex.docs.slice(0, 25) as doc (doc.docId)}
          <article class="fm-doc-row" class:is-superseded={doc.status === 'superseded'}>
            <div class="fm-job-main">
              <span class="fm-pill">{doc.collection}</span>
              <strong>{doc.title}</strong>
              {#if doc.pinned}
                <span class="fm-pill is-running">Épinglé</span>
              {/if}
              {#if !doc.commercialSafe}
                <span class="fm-pill is-err">Non commercial</span>
              {/if}
            </div>
            <p class="fm-job-reason">{doc.body.slice(0, 180)}</p>
            <div class="fm-job-actions">
              <button
                type="button"
                class="btn xs"
                onclick={() => void memoryIndex.setPinned(doc.docId, !doc.pinned)}
              >
                {doc.pinned ? 'Désépingler' : 'Épingler'}
              </button>
              <button
                type="button"
                class="btn xs"
                onclick={() =>
                  void memoryIndex.setStatus(doc.docId, doc.status === 'active' ? 'superseded' : 'active')}
              >
                {doc.status === 'active' ? 'Marquer obsolète' : 'Restaurer'}
              </button>
            </div>
          </article>
        {/each}
      {/if}
    </div>
  </section>
</div>

<style>
  .fm-root {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .fm-card {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px;
    border: 1px solid var(--border);
    border-radius: var(--radius-panel);
    background: var(--bg-panel);
  }
  .fm-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
  }
  .fm-title {
    margin: 0;
    font-size: 14px;
    font-weight: 700;
    color: var(--text-primary);
  }
  .fm-sub {
    margin: 3px 0 0;
    font-size: 11.5px;
    color: var(--text-secondary);
  }
  .fm-sub .is-err {
    color: var(--error);
  }
  .fm-mode-switch {
    display: inline-flex;
    gap: 2px;
    padding: 2px;
    border: 1px solid var(--border);
    border-radius: var(--radius-pill);
    background: var(--bg-surface);
  }
  .fm-seg-btn {
    padding: 4px 10px;
    border: none;
    border-radius: var(--radius-pill);
    background: transparent;
    color: var(--text-secondary);
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
  }
  .fm-seg-btn.active {
    background: var(--accent-soft);
    color: var(--accent);
  }
  .fm-alert {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    font-size: 11.5px;
  }
  .fm-alert.warn {
    background: var(--warning-soft);
    border: 1px solid color-mix(in srgb, var(--warning) 40%, transparent);
    color: var(--warning);
  }
  .fm-alert.err {
    background: var(--error-soft);
    border: 1px solid color-mix(in srgb, var(--error) 40%, transparent);
    color: var(--error);
  }
  .fm-alert.ok {
    background: var(--success-soft);
    border: 1px solid color-mix(in srgb, var(--success) 40%, transparent);
    color: var(--success);
  }
  .fm-lanes-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
    gap: 8px;
  }
  .fm-lane {
    padding: 8px 10px;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
  }
  .fm-lane-top {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 11.5px;
    font-weight: 600;
    color: var(--text-primary);
  }
  .fm-lane-cap {
    color: var(--accent);
    font-size: 11px;
  }
  .fm-lane-meta {
    display: flex;
    gap: 10px;
    margin-top: 4px;
    font-size: 10.5px;
    color: var(--text-muted);
  }
  .fm-row-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .fm-row-head h3 {
    margin: 0;
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-muted);
  }
  .fm-jobs-list,
  .fm-docs-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .fm-job-row,
  .fm-doc-row {
    display: flex;
    flex-direction: column;
    gap: 5px;
    padding: 8px 10px;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
  }
  .fm-doc-row.is-superseded {
    opacity: 0.6;
  }
  .fm-job-main {
    display: flex;
    align-items: center;
    gap: 7px;
    flex-wrap: wrap;
    font-size: 12px;
    color: var(--text-primary);
  }
  .fm-job-reason {
    margin: 0;
    font-size: 11px;
    color: var(--text-secondary);
  }
  .fm-job-actions,
  .fm-inline-actions {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }
  .fm-indet-row {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .fm-pill {
    padding: 1px 7px;
    border-radius: var(--radius-pill);
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    font-size: 10px;
    font-weight: 700;
    color: var(--text-secondary);
  }
  .fm-pill.is-running {
    background: var(--success-soft);
    color: var(--success);
  }
  .fm-pill.is-warn {
    background: var(--warning-soft);
    color: var(--warning);
  }
  .fm-pill.is-err {
    background: var(--error-soft);
    color: var(--error);
  }
  .fm-collections {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .fm-chip {
    padding: 4px 10px;
    border: 1px solid var(--border);
    border-radius: var(--radius-pill);
    background: var(--bg-surface);
    color: var(--text-secondary);
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
  }
  .fm-chip.active {
    border-color: var(--accent);
    background: var(--accent-soft);
    color: var(--accent);
  }
  .fm-search-bar {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .fm-search-input {
    flex: 1 1 220px;
    min-width: 180px;
  }
  .fm-check {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11px;
    color: var(--text-secondary);
    cursor: pointer;
  }
  .fm-muted {
    font-size: 10.5px;
    color: var(--text-muted);
  }
  .fm-empty {
    margin: 0;
    padding: 10px;
    border: 1px dashed var(--border-subtle);
    border-radius: var(--radius-sm);
    color: var(--text-muted);
    font-size: 11.5px;
  }
</style>
