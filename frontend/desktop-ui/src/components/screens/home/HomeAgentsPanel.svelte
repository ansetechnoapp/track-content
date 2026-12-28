<script lang="ts">
  import { activePlanner } from '../../../lib/activePlanner.svelte';
  import { app } from '../../../lib/state.svelte';
  import { homeStore } from '../../../lib/home.svelte';
  import type { HomeDashboardPlan, HomePlanSummary, HomeScriptRun, HomeIssueItem } from '../../../lib/types';

  const summary = $derived(app.homeSummary);
  const projectKind = $derived(summary?.projectContext?.projectKind ?? (app.activeProject.projectId ? 'active' : 'none'));
  const hasActiveProject = $derived(projectKind === 'active' || projectKind === 'fixture');
  const plan = $derived<HomeDashboardPlan | null>(summary?.dashboardPlan ?? null);
  const recentPlans = $derived<HomePlanSummary[]>(summary?.recentPlanRuns ?? []);
  const scriptRuns = $derived<HomeScriptRun[]>(summary?.scriptRuns ?? []);
  const activeScriptsCount = $derived(summary?.counts.activeScripts ?? 0);
  const issues = $derived<HomeIssueItem[]>(summary?.issues ?? []);

  const planProgressPct = $derived(
    plan && plan.total > 0 ? Math.round((plan.completed / plan.total) * 100) : 0,
  );

  const visibleTasks = $derived.by(() => {
    if (!plan?.tasks) return [];
    const unfinished = plan.tasks.filter((t) => t.status !== 'completed');
    return (unfinished.length > 0 ? unfinished : plan.tasks).slice(0, 4);
  });

  function statusTone(status: string): string {
    if (status === 'completed') return 'ok';
    if (status === 'running' || status === 'in_progress' || status === 'queued') return 'accent';
    if (status === 'failed' || status === 'blocked' || status === 'needs_attention') return 'err';
    if (status === 'awaiting_review') return 'warn';
    return 'muted';
  }

  function openPlan(runId: string): void {
    homeStore.operationsSelection = `plan:${runId}`;
    activePlanner.setWorkspaceMode('plan');
    app.openScreen('planner_canvas');
  }

  function openScriptDetails(runId?: string): void {
    if (runId) {
      homeStore.operationsSelection = `script:${runId}`;
    }
    app.openScreen('agent_scripts');
  }

  function focusAllResults(): void {
    void app.refreshHomeSummary();
    homeStore.focusZone = 'operations';
  }
</script>

<section class="home-panel">
  <div class="home-subblock">
    <div class="panel-eyebrow">PLANIFICATION</div>
    <h2 class="panel-h2">Plan et tâches</h2>

    {#if !hasActiveProject}
      <div class="empty-box">
        <p>Choisis un projet actif pour afficher son plan et ses tâches.</p>
        <button class="btn" onclick={() => app.openScreen('import')}>Ouvrir les projets ›</button>
      </div>
    {:else if plan}
      <div class="home-plan-summary">
        <div class="home-plan-title">{plan.title} · {plan.recipe} · {plan.status}</div>
        <div class="home-plan-meta">{plan.runId} · {plan.total} tâche(s)</div>
      </div>

      <div class="home-progress-wrap">
        <div class="home-progress-bar">
          <div class="home-progress-fill" style="width:{planProgressPct}%"></div>
        </div>
        <div class="home-progress-counts">
          <span>{plan.completed} terminée(s)</span>
          <span>{plan.running} active(s)</span>
          <span>{plan.awaitingReview} à valider</span>
          <span>{plan.needsAttention} à reprendre</span>
          <span>{plan.waiting} en attente</span>
        </div>
      </div>

      {#if plan.running > 0}
        <div class="home-status-banner">Contrôles locaux en cours…</div>
      {/if}

      <div class="home-task-list">
        {#each visibleTasks as task (task.task_id)}
          <div class="home-task-row">
            <span class="home-task-title">{task.title}</span>
            <span class="badge {statusTone(task.status)}">{task.status}</span>
          </div>
        {/each}
      </div>

      <div class="home-subblock-actions">
        <button class="btn" onclick={() => openPlan(plan.runId)}>Ouvrir ce plan ›</button>
      </div>
    {:else if recentPlans.length > 0}
      <div class="empty-box">
        <p>Le détail des tâches n’a pas pu être chargé.</p>
        <button class="btn" onclick={() => openPlan(recentPlans[0].run_id)}>Ouvrir le dernier plan ›</button>
      </div>
    {:else}
      <div class="empty-box">Aucun plan enregistré pour ce projet.</div>
    {/if}
  </div>

  <div class="home-subblock">
    <div class="panel-eyebrow">ACTIVITÉ LOCALE</div>
    <h2 class="panel-h2">Exécutions récentes</h2>
    <div class="home-sub-meta">
      {scriptRuns.length} exécution(s) de scripts · {activeScriptsCount} active(s)
    </div>

    {#if recentPlans.length > 0}
      <div class="home-mini-list">
        {#each recentPlans.slice(0, 3) as run (run.run_id)}
          <div class="home-mini-row">
            <div class="home-mini-main">
              <span class="home-mini-title">{run.title}</span>
              <span class="badge {statusTone(run.status)}">{run.status}</span>
            </div>
            <button class="btn sm" onclick={() => openPlan(run.run_id)}>Ouvrir</button>
          </div>
        {/each}
      </div>
    {/if}

    {#if summary?.scriptBridgeAvailable === false}
      <div class="home-warn-box">Pont de scripts agents indisponible.</div>
    {:else if scriptRuns.length === 0}
      <div class="empty-box">Aucune exécution de script enregistrée.</div>
    {:else}
      <div class="home-mini-list">
        {#each scriptRuns.slice(0, 3) as run (run.runId ?? run.scriptId)}
          <div class="home-mini-row">
            <div class="home-mini-main">
              <span class="home-mini-title">{run.scriptId ?? 'script'}</span>
              <span class="badge {statusTone(run.status ?? '')}">{run.status ?? '—'}</span>
            </div>
            <button class="btn sm" onclick={() => openScriptDetails(run.runId)}>Détails</button>
          </div>
        {/each}
      </div>
    {/if}
  </div>

  <div class="home-subblock">
    <div class="panel-eyebrow">À REPRENDRE · {issues.length}</div>
    <h2 class="panel-h2">Échecs et validations à reprendre</h2>

    {#if issues.length === 0}
      <div class="empty-box centered">
        Aucun échec non résolu. Les anciennes tentatives restent dans l’historique.
      </div>
    {:else}
      <div class="home-issues-scroll">
        {#each issues as issue (issue.kind + ':' + issue.id)}
          <div class="home-issue-row">
            <span class="home-issue-dot">●</span>
            <span class="home-issue-label" title={issue.label}>{issue.label}</span>
          </div>
        {/each}
      </div>
    {/if}

    <div class="home-subblock-actions">
      <button class="btn" onclick={focusAllResults}>Consulter tous les résultats ›</button>
    </div>
  </div>
</section>
