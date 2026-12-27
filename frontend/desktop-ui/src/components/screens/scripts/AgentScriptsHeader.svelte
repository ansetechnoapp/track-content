<script lang="ts">
  import { scriptsStore } from '../../../lib/scripts.svelte';
  import type { AgentScriptsScope, RuntimeToolStatus } from '../../../lib/types';

  interface Props {
    compact: boolean;
  }

  let { compact }: Props = $props();

  const totalActions = $derived(
    scriptsStore.catalog.filter((s) => !s.executionDisabledReason).length,
  );
  const totalCatalog = $derived(scriptsStore.catalog.length);
  const workflowsCount = $derived(
    scriptsStore.catalog.filter((s) => s.type === 'workflow').length,
  );
  const templatesCount = $derived(
    scriptsStore.catalog.filter((s) => s.type === 'template').length,
  );
  const activeCount = $derived(scriptsStore.activeRuns.length);

  function plural(n: number, singular: string, pluralForm = `${singular}s`): string {
    return `${n} ${n <= 1 ? singular : pluralForm}`;
  }

  const scopeLabel = $derived(
    scriptsStore.scope === 'active_project'
      ? `Projet · ${scriptsStore.activeProjectId}`
      : scriptsStore.scope === 'desktop_global'
        ? 'Bureau · Desktop global'
        : 'Tous les projets',
  );

  function readNum(obj: Record<string, unknown> | null | undefined, keys: string[]): number {
    if (!obj) return 0;
    for (const key of keys) {
      const val = obj[key];
      if (typeof val === 'number' && Number.isFinite(val)) return val;
    }
    return 0;
  }

  const schedRaw = $derived((scriptsStore.scheduler ?? null) as Record<string, unknown> | null);
  const schedRam = $derived((schedRaw?.ram ?? null) as Record<string, unknown> | null);
  const schedCpu = $derived((schedRaw?.cpu ?? null) as Record<string, unknown> | null);

  const ramTotalMb = $derived(
    readNum(schedRaw, ['ramTotalMb', 'ram_total_mb', 'totalRamMb', 'systemRamTotalMb']) ||
      readNum(schedRam, ['totalMb', 'total_mb', 'total']),
  );
  const ramAvailMb = $derived(
    readNum(schedRaw, ['ramAvailableMb', 'ram_available_mb', 'availableRamMb', 'freeRamMb', 'ramFreeMb']) ||
      readNum(schedRam, ['availableMb', 'available_mb', 'freeMb', 'free_mb', 'free']),
  );
  const ramUsedMb = $derived(
    readNum(schedRaw, ['ramUsedMb', 'ram_used_mb', 'usedRamMb', 'reservedRamMb']) ||
      readNum(schedRam, ['usedMb', 'used_mb', 'used']) ||
      (ramTotalMb > ramAvailMb ? ramTotalMb - ramAvailMb : 0),
  );
  const ramPct = $derived(ramTotalMb > 0 ? Math.min(100, Math.round((ramUsedMb / ramTotalMb) * 100)) : 0);

  const cpuUsed = $derived(
    readNum(schedRaw, ['cpuThreadsUsed', 'cpu_threads_used', 'reservedCpuThreads', 'cpuUsed']) ||
      readNum(schedCpu, ['used', 'reserved', 'threadsUsed']),
  );
  const cpuLimit = $derived(
    readNum(schedRaw, ['cpuThreadsLimit', 'cpu_threads_limit', 'maxCpuThreads', 'cpuLimit', 'cpuThreads']) ||
      readNum(schedCpu, ['limit', 'max', 'threadsLimit', 'total']),
  );
  const cpuPct = $derived(cpuLimit > 0 ? Math.min(100, Math.round((cpuUsed / cpuLimit) * 100)) : 0);
  const activeLocks = $derived(
    (scriptsStore.scheduler?.activeLocks ??
      (Array.isArray(schedRaw?.active_locks) ? (schedRaw.active_locks as string[]) : [])) as string[],
  );

  const RUNTIME_ITEMS = [
    { key: 'runtime.node-version', label: 'Node.js' },
    { key: 'runtime.python-version', label: 'Python' },
    { key: 'video.ffmpeg-version', label: 'FFmpeg' },
    { key: 'video.tools-check', label: 'Outils vidéo' },
  ];

  function getRuntimeStatus(key: string): RuntimeToolStatus | null {
    const rt = scriptsStore.diagnostics?.runtimes;
    if (!rt) return null;
    if (Array.isArray(rt)) {
      return rt.find((item) => item.id === key) ?? null;
    }
    return rt[key] ?? null;
  }

  function formatGio(mb: number): string {
    return `${(mb / 1024).toFixed(1)} Gio`;
  }
</script>

<header class="as-header">
  <div class="as-header-top">
    <div class="as-title-block">
      <div class="panel-eyebrow">Automatisation</div>
      <h1 class="page-title">Scripts agents</h1>
      <p class="page-sub">
        {compact
          ? 'Catalogue · exécutions · scheduler'
          : 'Catalogue local · exécutions · console · scheduler partagé'}
      </p>
    </div>

    <div class="as-header-actions">
      <label class="as-scope-wrap">
        <span class="sec">Portée</span>
        <select
          class="as-select"
          value={scriptsStore.scope}
          onchange={(e) =>
            scriptsStore.setScope((e.currentTarget as HTMLSelectElement).value as AgentScriptsScope)}
        >
          <option value="active_project">Projet actif</option>
          <option value="desktop_global">Bureau · Desktop global</option>
          <option value="all_projects">Tous les projets</option>
        </select>
      </label>

      <button
        type="button"
        class="btn sm"
        disabled={scriptsStore.catalogLoading || scriptsStore.historyLoading}
        onclick={() => void scriptsStore.refreshAll()}
      >
        Actualiser
      </button>

      <button
        type="button"
        class="btn sm primary"
        disabled={scriptsStore.diagnosticsLoading}
        onclick={() => void scriptsStore.runDiagnostics()}
      >
        {#if scriptsStore.diagnosticsLoading}
          Diagnostic…
        {:else}
          {compact ? 'Diagnostiquer' : 'Diagnostiquer l’environnement'}
        {/if}
      </button>
    </div>
  </div>

  {#if scriptsStore.catalogLoading || scriptsStore.historyLoading}
    <div class="as-banner info">Actualisation du registre local…</div>
  {/if}
  {#if scriptsStore.requestError}
    <div class="as-banner err" role="alert">{scriptsStore.requestError}</div>
  {/if}
  {#if scriptsStore.notice}
    <div class="as-banner notice">{scriptsStore.notice}</div>
  {/if}

  {#if !compact}
    <div class="as-kpi-grid">
      <div class="panel-card as-kpi">
        <div class="as-kpi-label">ACTIONS ACTIVÉES</div>
        <div class="as-kpi-val">{plural(totalActions, 'action')}</div>
        <div class="sec">{totalCatalog} au total</div>
      </div>
      <div class="panel-card as-kpi">
        <div class="as-kpi-label">WORKFLOWS &amp; MODÈLES</div>
        <div class="as-kpi-val">{plural(workflowsCount, 'workflow')}</div>
        <div class="sec">{plural(templatesCount, 'modèle consultatif', 'modèles consultatifs')}</div>
      </div>
      <div class="panel-card as-kpi">
        <div class="as-kpi-label">EXÉCUTIONS ACTIVES</div>
        <div class="as-kpi-val">{plural(activeCount, 'active')}</div>
        <div class="sec">{scopeLabel}</div>
      </div>
      <div class="panel-card as-kpi">
        <div class="as-kpi-label">BUDGET PARTAGÉ</div>
        {#if scriptsStore.scheduler}
          <div class="as-kpi-val">{formatGio(ramAvailMb)} libres</div>
          <div class="sec">CPU · {cpuUsed} / {plural(cpuLimit, 'thread')}</div>
        {:else}
          <div class="as-kpi-val">En attente</div>
          <div class="sec">Scheduler</div>
        {/if}
      </div>
    </div>
  {:else}
    <div class="as-compact-summary panel-card">
      <span><strong>{totalActions}</strong>/{totalCatalog} actions</span>
      <span>·</span>
      <span><strong>{workflowsCount}</strong> workflows / {templatesCount} modèles</span>
      <span>·</span>
      <span><strong>{activeCount}</strong> {activeCount <= 1 ? 'active' : 'actives'}</span>
      <span>·</span>
      <span>
        {#if scriptsStore.scheduler}
          RAM {formatGio(ramAvailMb)} · CPU {cpuUsed}/{cpuLimit}
        {:else}
          Budget en attente
        {/if}
      </span>
    </div>
  {/if}

  <div class="as-runtime-bar panel-card">
    <div class="as-runtimes">
      <span class="as-runtime-prefix">RUNTIMES</span>
      {#each RUNTIME_ITEMS as rt (rt.key)}
        {@const status = getRuntimeStatus(rt.key)}
        <span
          class="as-rt-pill"
          class:ok={status?.available === true}
          class:bad={status?.available === false}
          title={status?.error || status?.version || 'Non vérifié'}
        >
          {#if status?.available === true}
            ✓ {rt.label}{status.version ? ` (${status.version})` : ''}
          {:else if status?.available === false}
            ! {rt.label} · {status.error ? status.error : 'Indisponible'}
          {:else}
            ? {rt.label}
          {/if}
        </span>
      {/each}
    </div>

    <div class="as-scheduler-live">
      <span class="sec">
        {#if activeLocks.length === 0}
          Scheduler · libre
        {:else}
          Verrous · {activeLocks.join(', ')}
        {/if}
      </span>
      {#if scriptsStore.scheduler}
        <div class="as-gauge">
          <span class="sec mono">RAM {formatGio(ramUsedMb)} / {formatGio(ramTotalMb)}</span>
          <div class="as-bar"><div class="as-bar-fill" style={`width:${ramPct}%`}></div></div>
        </div>
        <div class="as-gauge">
          <span class="sec mono">CPU {cpuUsed}/{cpuLimit}</span>
          <div class="as-bar"><div class="as-bar-fill" style={`width:${cpuPct}%`}></div></div>
        </div>
      {/if}
    </div>
  </div>
</header>

<style>
  .as-header {
    display: flex;
    flex-direction: column;
    gap: 10px;
    font-variant-numeric: tabular-nums;
  }
  .as-header-top {
    display: flex;
    justify-content: space-between;
    align-items: flex-end;
    gap: 12px;
    flex-wrap: wrap;
  }
  .as-header-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .as-scope-wrap {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
  }
  .as-select {
    background: var(--bg-panel);
    color: var(--text-primary);
    border: 1px solid var(--border-subtle);
    border-radius: 6px;
    padding: 4px 8px;
    font-size: 12px;
  }
  .as-banner {
    padding: 7px 10px;
    border-radius: 7px;
    font-size: 12px;
    color: var(--text-primary);
  }
  .as-banner.info {
    background: var(--accent-soft);
    border: 1px solid var(--accent-stroke);
  }
  .as-banner.err {
    background: var(--error-soft);
    border: 1px solid color-mix(in srgb, var(--error) 45%, transparent);
    color: var(--error);
  }
  .as-banner.notice {
    background: var(--success-soft);
    border: 1px solid color-mix(in srgb, var(--success) 40%, transparent);
  }
  .as-kpi-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 10px;
  }
  .as-kpi {
    padding: 10px 12px;
    border: 1px solid var(--border-subtle);
  }
  .as-kpi-label {
    font-size: 10px;
    letter-spacing: 0.06em;
    color: var(--text-muted);
    margin-bottom: 4px;
  }
  .as-kpi-val {
    font-size: 15px;
    font-weight: 700;
    color: var(--text-primary);
  }
  .as-compact-summary {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    padding: 8px 10px;
    font-size: 12px;
    border: 1px solid var(--border-subtle);
  }
  .as-runtime-bar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
    padding: 8px 12px;
    border: 1px solid var(--border-subtle);
  }
  .as-runtimes {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }
  .as-runtime-prefix {
    font-size: 10px;
    letter-spacing: 0.06em;
    font-weight: 700;
    color: var(--text-muted);
    margin-right: 2px;
  }
  .as-rt-pill {
    font-size: 11px;
    padding: 2px 8px;
    border-radius: 999px;
    background: var(--bg-surface);
    color: var(--text-secondary);
    border: 1px solid var(--border-subtle);
  }
  .as-rt-pill.ok {
    border-color: color-mix(in srgb, var(--success) 45%, transparent);
    color: var(--success);
  }
  .as-rt-pill.bad {
    border-color: color-mix(in srgb, var(--error) 45%, transparent);
    color: var(--error);
  }
  .as-scheduler-live {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
    font-size: 11.5px;
  }
  .as-gauge {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .as-bar {
    width: 64px;
    height: 6px;
    border-radius: 999px;
    background: var(--bg-surface-hover);
    overflow: hidden;
  }
  .as-bar-fill {
    height: 100%;
    background: var(--accent);
  }
</style>
