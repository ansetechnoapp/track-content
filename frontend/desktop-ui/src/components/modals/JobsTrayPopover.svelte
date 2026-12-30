<script lang="ts">
  import Icon from '../Icon.svelte';
  import { factorySupervisor, type SupervisorMode } from '../../lib/factorySupervisor.svelte';
  import { app } from '../../lib/state.svelte';
  import { studio } from '../../lib/studio.svelte';
  import { voiceStudio } from '../../lib/voiceStudio.svelte';
  import { workspaceLeases, type ResourceLease } from '../../lib/workspaceLeases.svelte';

  const ACTIVE_VOICE_STATUSES = ['queued', 'running', 'paused_quota', 'interrupted'];

  const activeLeases = $derived(
    workspaceLeases.leases.filter((lease) => lease.ownerKind !== 'human_ui'),
  );
  const voiceSessions = $derived(
    voiceStudio.sessions.filter((session) => ACTIVE_VOICE_STATUSES.includes(session.status)),
  );
  const openCheckpoints = $derived(workspaceLeases.checkpoints.filter((cp) => !cp.rolledBack));
  const activeProjectId = $derived(app.activeProject.projectId);
  const supervisorJobs = $derived(
    factorySupervisor.jobs.filter((job) =>
      [
        'running',
        'queued',
        'waiting_resources',
        'waiting_zone_lease',
        'waiting_human',
        'waiting_quota',
        'waiting_account_unlock',
        'effect_indeterminate',
        'failed',
      ].includes(job.status),
    ),
  );

  let forcingLeaseId = $state<string | null>(null);
  let rollingBackId = $state<string | null>(null);
  let busy = $state(false);
  let nowMs = $state(Date.now());

  const SCOPE_LABELS: Record<string, string> = {
    timeline_all: 'Timeline',
    timeline_track: 'Piste',
    script: 'Script',
    audio_voice_queue: 'File audio',
    visuals: 'Visuels',
    render: 'Rendu',
    cleanup: 'Nettoyage',
  };

  function scopeLabel(lease: ResourceLease): string {
    return SCOPE_LABELS[lease.scopeKind] ?? lease.scopeKind;
  }

  function projectLabel(projectId: string): string {
    const project = app.activeProjects.find((row) => row.project_id === projectId);
    if (!project) return projectId;
    return `${project.folder_id} · ${project.title}`;
  }

  function elapsed(ms: number, now: number): string {
    const seconds = Math.max(0, Math.round((now - ms) / 1000));
    if (seconds < 60) return `${seconds} s`;
    const minutes = Math.floor(seconds / 60);
    if (minutes < 60) return `${minutes} min`;
    return `${Math.floor(minutes / 60)} h ${minutes % 60} min`;
  }

  function canForceUnlock(lease: ResourceLease, now: number): boolean {
    if (lease.cancelRequested && lease.cancelRequestedAtMs != null && now - lease.cancelRequestedAtMs >= 3_000) {
      return true;
    }
    return now - lease.heartbeatAtMs >= 10_000;
  }

  function progressPercent(lease: ResourceLease): number {
    const total = lease.progressTotal ?? 0;
    if (total <= 0) return 0;
    return Math.min(100, Math.round(((lease.progressCurrent ?? 0) / total) * 100));
  }

  function modeLabel(m: SupervisorMode): string {
    if (m === 'active') return 'Actif';
    if (m === 'drain') return 'Drain';
    return 'Pause';
  }

  function refreshAll(): void {
    void factorySupervisor.refresh();
    void factorySupervisor.loadJobs(undefined, undefined, 40);
    void workspaceLeases.refresh();
    void workspaceLeases.loadCheckpoints(activeProjectId || undefined);
    void voiceStudio.loadSessions();
  }

  function goToProject(projectId: string): void {
    if (projectId && projectId !== activeProjectId) void app.activateProject(projectId);
    workspaceLeases.closeJobsTray();
  }

  function forceUnlock(leaseId: string): void {
    if (forcingLeaseId !== leaseId) {
      forcingLeaseId = leaseId;
      return;
    }
    forcingLeaseId = null;
    void workspaceLeases.forceUnlock(leaseId);
  }

  async function rollback(checkpointId: string): Promise<void> {
    if (rollingBackId !== checkpointId) {
      rollingBackId = checkpointId;
      return;
    }
    rollingBackId = null;
    busy = true;
    try {
      await workspaceLeases.rollbackCheckpoint(checkpointId, activeProjectId || undefined);
      if (activeProjectId) void studio.bootstrap(activeProjectId);
    } finally {
      busy = false;
    }
  }

  $effect(() => {
    if (!workspaceLeases.jobsTrayOpen) return;
    factorySupervisor.init();
    nowMs = Date.now();
    void factorySupervisor.refresh();
    void factorySupervisor.loadJobs(undefined, undefined, 40);
    void workspaceLeases.refresh();
    void workspaceLeases.loadCheckpoints(activeProjectId || undefined);
    void voiceStudio.loadSessions();
    const timer = window.setInterval(() => {
      nowMs = Date.now();
    }, 1000);
    return () => window.clearInterval(timer);
  });
</script>

{#if workspaceLeases.jobsTrayOpen}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="tray-backdrop" role="presentation" onclick={() => workspaceLeases.closeJobsTray()}>
    <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
    <div
      class="jobs-tray"
      role="dialog"
      aria-label="Centre de tâches et agents"
      tabindex="-1"
      onclick={(event) => event.stopPropagation()}
    >
      <header class="tray-head">
        <div class="tray-title">
          <Icon name="layers" size={14} />
          <span>Centre de tâches &amp; Agents</span>
        </div>
        <div class="tray-head-actions">
          <button type="button" class="tray-btn" onclick={refreshAll}>Actualiser</button>
          <button
            type="button"
            class="tray-btn icon"
            aria-label="Fermer"
            onclick={() => workspaceLeases.closeJobsTray()}
          >
            <Icon name="close" size={12} />
          </button>
        </div>
      </header>

      <div class="tray-body">
        <section class="tray-section">
          <h3>Usine autonome &amp; Superviseur</h3>
          <article class="lease-card">
            <div class="lease-meta">
              <span class="lease-owner">Mode : {modeLabel(factorySupervisor.mode)}</span>
              {#if factorySupervisor.summary}
                <span class="lease-scope">
                  WIP {factorySupervisor.summary.activeWipProjects}/{factorySupervisor.summary.maxWipProjects}
                </span>
                <span class="lease-age">
                  {factorySupervisor.summary.diskGuard.freeGib.toFixed(0)} Gio libres
                </span>
              {/if}
            </div>
            {#if factorySupervisor.diskBlocked}
              <p class="lease-task tray-err">
                {factorySupervisor.summary?.diskGuard.messageFr || 'Espace disque < 25 Gio : pause sécurité.'}
              </p>
            {/if}
            <div class="lease-actions">
              {#each (['active', 'drain', 'paused'] as const) as m (m)}
                <button
                  type="button"
                  class="tray-btn"
                  class:warn={m === 'drain' && factorySupervisor.mode === 'drain'}
                  disabled={factorySupervisor.busy || factorySupervisor.mode === m}
                  onclick={() => void factorySupervisor.setMode(m)}
                >
                  {modeLabel(m)}
                </button>
              {/each}
              <button
                type="button"
                class="tray-btn ghost"
                onclick={() => {
                  workspaceLeases.closeJobsTray();
                  app.openScreen('governance');
                }}
              >
                Ouvrir Mission Control ›
              </button>
            </div>
          </article>

          {#each supervisorJobs.slice(0, 6) as job (job.jobId)}
            <article class="lease-card">
              <div class="lease-meta">
                <span class="lease-owner">{job.stepKey || job.kind}</span>
                <span class="lease-scope">{job.status}</span>
                {#if job.projectId}
                  <span class="lease-age">{job.projectId}</span>
                {/if}
              </div>
              {#if job.waitReasonFr || job.errorMessage}
                <p class="lease-task">{job.waitReasonFr || job.errorMessage}</p>
              {/if}
              <div class="lease-actions">
                {#if job.status === 'effect_indeterminate' || job.status === 'failed'}
                  <button type="button" class="tray-btn" onclick={() => void factorySupervisor.retryJob(job.jobId)}>
                    Relancer
                  </button>
                {/if}
                <button type="button" class="tray-btn danger" onclick={() => void factorySupervisor.cancelJob(job.jobId)}>
                  Annuler
                </button>
              </div>
            </article>
          {/each}
        </section>

        <section class="tray-section">
          <h3>Zones &amp; agents actifs</h3>
          {#if activeLeases.length === 0}
            <p class="tray-empty">Aucun agent ni tâche de fond en cours.</p>
          {:else}
            {#each activeLeases as lease (lease.leaseId)}
              <article class="lease-card">
                <div class="lease-top">
                  <button
                    type="button"
                    class="lease-project"
                    title={projectLabel(lease.projectId)}
                    onclick={() => goToProject(lease.projectId)}
                  >
                    {projectLabel(lease.projectId)}
                  </button>
                  {#if lease.projectId !== activeProjectId}
                    <button
                      type="button"
                      class="tray-btn ghost"
                      onclick={() => goToProject(lease.projectId)}
                    >
                      Aller au projet
                    </button>
                  {/if}
                </div>
                <div class="lease-meta">
                  <span class="lease-owner">{lease.ownerLabel}</span>
                  <span class="lease-scope">{scopeLabel(lease)}</span>
                  <span class="lease-age">{elapsed(lease.acquiredAtMs, nowMs)}</span>
                </div>
                {#if lease.taskSummary}
                  <p class="lease-task">{lease.taskSummary}</p>
                {/if}
                {#if (lease.progressTotal ?? 0) > 0}
                  <div class="lease-progress" aria-label="Progression">
                    <span style={`width:${progressPercent(lease)}%`}></span>
                  </div>
                  <span class="lease-count">
                    {lease.progressCurrent ?? 0} / {lease.progressTotal}
                  </span>
                {/if}
                <div class="lease-actions">
                  <button
                    type="button"
                    class="tray-btn warn"
                    disabled={lease.cancelRequested}
                    onclick={() => void workspaceLeases.requestCancel(lease.leaseId)}
                  >
                    {lease.cancelRequested ? 'Pause demandée…' : 'Reprendre la main'}
                  </button>
                  {#if canForceUnlock(lease, nowMs)}
                    <button
                      type="button"
                      class="tray-btn danger"
                      class:pending={forcingLeaseId === lease.leaseId}
                      onclick={() => forceUnlock(lease.leaseId)}
                    >
                      {forcingLeaseId === lease.leaseId ? 'Confirmer le forçage' : 'Forcer'}
                    </button>
                  {/if}
                </div>
              </article>
            {/each}
          {/if}
        </section>

        <section class="tray-section">
          <h3>Files vocales actives</h3>
          {#if voiceSessions.length === 0}
            <p class="tray-empty">Aucune file vocale en cours.</p>
          {:else}
            {#each voiceSessions as session (session.sessionId)}
              <article class="lease-card">
                <div class="lease-meta">
                  <span class="lease-owner">{session.displayLabel || session.voiceId}</span>
                  <span class="lease-scope">{session.status}</span>
                </div>
                <span class="lease-count">
                  {session.completedChunks} / {session.totalChunks} segments
                </span>
                <div class="lease-actions">
                  {#if session.status !== 'running'}
                    <button
                      type="button"
                      class="tray-btn"
                      onclick={() => void voiceStudio.resumeSession(session.sessionId)}
                    >
                      Reprendre
                    </button>
                  {/if}
                  <button
                    type="button"
                    class="tray-btn danger"
                    onclick={() => void voiceStudio.cancelTarget(session.sessionId)}
                  >
                    Annuler
                  </button>
                </div>
              </article>
            {/each}
          {/if}
        </section>

        <section class="tray-section">
          <h3>Derniers lots agent annulables</h3>
          {#if openCheckpoints.length === 0}
            <p class="tray-empty">Aucun lot agent récent sur ce projet.</p>
          {:else}
            {#each openCheckpoints as checkpoint (checkpoint.checkpointId)}
              <article class="lease-card">
                <div class="lease-meta">
                  <span class="lease-owner">{checkpoint.ownerLabel}</span>
                  <span class="lease-scope">
                    r{checkpoint.beforeRevision} → r{checkpoint.afterRevision}
                  </span>
                  <span class="lease-age">{elapsed(checkpoint.createdAtMs, nowMs)}</span>
                </div>
                <p class="lease-task">{checkpoint.taskSummary}</p>
                <div class="lease-actions">
                  <button
                    type="button"
                    class="tray-btn danger"
                    class:pending={rollingBackId === checkpoint.checkpointId}
                    disabled={busy}
                    onclick={() => void rollback(checkpoint.checkpointId)}
                  >
                    {rollingBackId === checkpoint.checkpointId
                      ? 'Confirmer l’annulation'
                      : 'Annuler ce lot'}
                  </button>
                </div>
              </article>
            {/each}
          {/if}
        </section>
      </div>
    </div>
  </div>
{/if}

<style>
  .tray-backdrop {
    position: fixed;
    inset: 0;
    z-index: 160;
    background: transparent;
  }
  .jobs-tray {
    position: fixed;
    top: calc(var(--titlebar-h) + 6px);
    right: var(--outer-pad-x);
    width: 396px;
    max-height: calc(100vh - var(--titlebar-h) - 24px);
    display: flex;
    flex-direction: column;
    border: 1px solid var(--border);
    border-radius: var(--radius-panel);
    background: var(--bg-panel);
    box-shadow: var(--shadow-popup);
    color: var(--text-primary);
    font-family: var(--font-ui);
    font-size: 11.5px;
    overflow: hidden;
  }
  .tray-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 9px 10px;
    border-bottom: 1px solid var(--border-subtle);
    background: var(--bg-titlebar);
  }
  .tray-title {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font-weight: 700;
    font-size: 11.5px;
    color: var(--text-primary);
  }
  .tray-head-actions {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .tray-body {
    overflow-y: auto;
    padding: 6px 10px 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .tray-section h3 {
    margin: 8px 0 6px;
    font-size: 9.5px;
    font-weight: 700;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--text-muted);
  }
  .tray-empty {
    margin: 0 0 4px;
    padding: 8px;
    border: 1px dashed var(--border-subtle);
    border-radius: var(--radius-sm);
    color: var(--text-muted);
    font-size: 11px;
  }
  .tray-err {
    color: var(--error);
  }
  .lease-card {
    display: flex;
    flex-direction: column;
    gap: 5px;
    padding: 8px;
    margin-bottom: 6px;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
  }
  .lease-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
  }
  .lease-project {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    text-align: left;
    border: none;
    background: transparent;
    color: var(--text-primary);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
  .lease-project:hover {
    color: var(--accent);
  }
  .lease-meta {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
    color: var(--text-secondary);
    font-size: 10.5px;
  }
  .lease-owner {
    color: var(--text-primary);
    font-weight: 600;
  }
  .lease-scope {
    padding: 1px 6px;
    border-radius: var(--radius-pill);
    background: var(--accent-soft);
    color: var(--accent);
    font-size: 9.5px;
    font-weight: 700;
  }
  .lease-age {
    margin-left: auto;
    color: var(--text-muted);
  }
  .lease-task {
    margin: 0;
    color: var(--text-secondary);
    font-size: 10.5px;
  }
  .lease-progress {
    height: 4px;
    border-radius: var(--radius-pill);
    background: var(--bg-hover);
    overflow: hidden;
  }
  .lease-progress span {
    display: block;
    height: 100%;
    background: var(--accent);
    transition: width 160ms var(--ease-smooth);
  }
  .lease-count {
    color: var(--text-muted);
    font-size: 10px;
    font-variant-numeric: tabular-nums;
  }
  .lease-actions {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .tray-btn {
    padding: 4px 9px;
    border: 1px solid var(--border);
    border-radius: var(--radius-pill);
    background: var(--bg-pill);
    font: inherit;
    font-size: 10.5px;
    color: var(--text-primary);
    cursor: pointer;
  }
  .tray-btn:hover {
    border-color: var(--accent);
    color: var(--accent);
  }
  .tray-btn.icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 3px 6px;
  }
  .tray-btn.ghost {
    padding: 2px 7px;
    font-size: 9.5px;
  }
  .tray-btn.warn {
    border-color: var(--warning);
    color: var(--warning);
  }
  .tray-btn.danger {
    border-color: var(--error);
    color: var(--error);
  }
  .tray-btn.danger.pending {
    background: var(--error-soft);
  }
  .tray-btn:disabled {
    opacity: 0.55;
    cursor: default;
  }
</style>
