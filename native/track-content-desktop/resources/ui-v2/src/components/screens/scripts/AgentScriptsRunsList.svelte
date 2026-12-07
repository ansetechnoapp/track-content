<script lang="ts">
  import { ACTIVE_RUN_STATUSES, scriptsStore } from '../../../lib/scripts.svelte';

  interface Props {
    activeOnly: boolean;
  }

  let { activeOnly }: Props = $props();

  const STATUS_OPTIONS = [
    'all',
    'queued',
    'running',
    'completed',
    'failed',
    'blocked',
    'interrupted',
    'blocked_dependency',
    'cancelled',
  ];

  const runs = $derived.by(() => {
    const q = scriptsStore.historySearch.trim().toLowerCase();
    return scriptsStore.history.filter((r) => {
      if (activeOnly && !ACTIVE_RUN_STATUSES.has(r.status)) return false;
      if (!activeOnly && scriptsStore.historyStatusFilter !== 'all' && r.status !== scriptsStore.historyStatusFilter) {
        return false;
      }
      if (q) {
        const hay = `${r.createdAt ?? ''} ${r.scriptId} ${r.status} ${r.projectId ?? ''} ${r.runId}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });
  });

  function formatDate(iso?: string): string {
    if (!iso) return '—';
    return iso.replace('T', ' ').slice(0, 19);
  }
</script>

<div class="as-runs">
  <div class="as-runs-toolbar">
    <input
      class="as-input"
      type="text"
      placeholder="Date, action, état, projet ou runId…"
      value={scriptsStore.historySearch}
      oninput={(e) => (scriptsStore.historySearch = (e.currentTarget as HTMLInputElement).value)}
    />

    {#if !activeOnly}
      <select
        class="as-select"
        value={scriptsStore.historyStatusFilter}
        onchange={(e) =>
          (scriptsStore.historyStatusFilter = (e.currentTarget as HTMLSelectElement).value)}
      >
        {#each STATUS_OPTIONS as st (st)}
          <option value={st}>{st === 'all' ? 'Tous les états' : st}</option>
        {/each}
      </select>
    {/if}

    <button class="btn" onclick={() => void scriptsStore.refreshRuns()}>
      Actualiser l’historique
    </button>
  </div>

  <div class="sec as-scope-hint">
    Portée actuelle : <strong>{scriptsStore.scope}</strong>
    {#if scriptsStore.scope === 'active_project'}
      ({scriptsStore.activeProjectId})
    {/if}
  </div>

  {#if runs.length === 0}
    <div class="empty-box">
      {activeOnly
        ? 'Aucune exécution active en cours.'
        : 'Aucune exécution enregistrée pour cette portée et ces filtres.'}
    </div>
  {:else}
    <div class="as-runs-list">
      {#each runs as run (run.runId)}
        <button class="as-run-row panel-card" onclick={() => void scriptsStore.selectRun(run)}>
          <div class="as-run-main">
            <span class="sec mono">{formatDate(run.createdAt)}</span>
            <span
              class="badge"
              class:success={run.status === 'completed'}
              class:err={run.status === 'failed' || run.status === 'blocked'}
              class:warn={ACTIVE_RUN_STATUSES.has(run.status)}
            >
              {run.status}
            </span>
            <strong class="mono">{run.scriptId}</strong>
            {#if run.dryRun}<span class="badge">DRY-RUN</span>{/if}
          </div>
          <div class="sec mono as-run-sub">
            {run.projectId || 'desktop-global'} · {run.runId}
          </div>
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .as-runs {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .as-runs-toolbar {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .as-input,
  .as-select {
    background: var(--surface-2, #1b1f27);
    color: var(--text, #e6edf3);
    border: 1px solid var(--border, #2b3240);
    border-radius: 6px;
    padding: 6px 8px;
    font-size: 12px;
  }
  .as-input {
    flex: 1;
    min-width: 180px;
  }
  .as-scope-hint {
    font-size: 11px;
  }
  .as-runs-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .as-run-row {
    text-align: left;
    padding: 8px 10px;
    cursor: pointer;
    display: flex;
    flex-direction: column;
    gap: 4px;
    width: 100%;
  }
  .as-run-row:hover {
    border-color: var(--accent, #58a6ff);
  }
  .as-run-main {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .as-run-sub {
    font-size: 11px;
  }
</style>
