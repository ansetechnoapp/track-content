<script lang="ts">
  import { untrack } from 'svelte';
  import Icon from './Icon.svelte';
  import { activePlanner } from '../lib/activePlanner.svelte';
  import { app } from '../lib/state.svelte';
  import { workspaceHub } from '../lib/workspaceHub.svelte';
  import { PHASE_ORDER, phaseMeta } from './planner/plannerCanvasLayout';

  let expanded = $state(false);

  const plan = $derived(activePlanner.plan);
  const activeStep = $derived(activePlanner.activeStep);
  const isPlanCompleted = $derived(
    Boolean(plan) &&
      (plan!.status === 'completed' ||
        (activePlanner.totalCount > 0 && activePlanner.completedCount >= activePlanner.totalCount)),
  );
  const isWaitingHuman = $derived(
    Boolean(plan) &&
      (activePlanner.waitingHumanCount > 0 ||
        plan!.status === 'waiting_human' ||
        (activePlanner.summary?.pendingHumanCount ?? 0) > 0),
  );
  const statusTone = $derived(
    !plan
      ? 'idle'
      : isWaitingHuman
        ? 'waiting'
        : isPlanCompleted
          ? 'completed'
          : 'active',
  );
  const subLabel = $derived.by(() => {
    if (activeStep) return activeStep.title;
    if (!plan) return 'Géré automatiquement par l’agent.';
    if (isPlanCompleted) return 'Toutes les étapes sont traitées.';
    if (isWaitingHuman) return 'Revue humaine requise ◆';
    if (plan.status === 'paused' || plan.status === 'blocked') {
      return 'Plan en pause — action requise';
    }
    return 'Chargement de l’étape…';
  });
  const groups = $derived(
    PHASE_ORDER.map((phase) => ({
      phase,
      label: phaseMeta(phase).label,
      steps: activePlanner.steps
        .filter((step) => step.phase === phase)
        .sort((left, right) => left.orderIndex - right.orderIndex),
    })).filter((group) => group.steps.length > 0),
  );

  function glyph(status: string): string {
    if (status === 'done' || status === 'skipped') return '✓';
    if (status === 'active') return '◉';
    if (status === 'waiting_human') return '◆';
    if (status === 'blocked') return '✕';
    return '○';
  }

  function tone(status: string): string {
    if (status === 'done' || status === 'skipped') return 'done';
    if (status === 'active') return 'active';
    if (status === 'waiting_human') return 'waiting';
    if (status === 'blocked') return 'blocked';
    return 'pending';
  }

  function openCanvas(): void {
    app.openScreen('planner_canvas');
  }

  $effect(() => {
    const projectId = app.activeProject.projectId;
    const channelId = workspaceHub.activeChannel?.channelId ?? '';
    void projectId;
    void channelId;
    untrack(() => {
      void activePlanner
        .loadForContext(projectId || undefined, { quiet: true })
        .catch(() => undefined);
    });
  });
</script>

<div class="sapt">
  <div class="sapt-head-row">
    <button
      type="button"
      class="sapt-head"
      title={plan ? `${plan.title} · ouvrir la Toile` : 'Aucun plan actif · ouvrir la Toile'}
      onclick={openCanvas}
    >
      <span class="sapt-dot {statusTone}"></span>
      <span class="sapt-label">
        {plan ? `Plan actif · ${activePlanner.completedCount}/${activePlanner.totalCount}` : 'Plan prêt'}
      </span>
      {#if activePlanner.projectSkills.length > 0}
        <span class="sapt-pill" title="{activePlanner.projectSkills.length} skill(s) projet actif(s)">+{activePlanner.projectSkills.length}P</span>
      {/if}
    </button>
    <button
      type="button"
      class="sapt-mini"
      title={expanded ? 'Replier les étapes' : 'Déplier les étapes'}
      aria-expanded={expanded}
      onclick={() => (expanded = !expanded)}
    >
      <Icon name={expanded ? 'chevronDown' : 'chevronRight'} size={11} />
    </button>
    <button type="button" class="sapt-mini" title="Ouvrir la Toile de planification" onclick={openCanvas}>
      <Icon name="node" size={11} />
    </button>
  </div>

  <div class="sapt-sub" title={subLabel}>{subLabel}</div>

  <div class="sapt-bar" aria-hidden="true">
    <div
      class="sapt-bar-fill"
      class:waiting={statusTone === 'waiting'}
      style="width:{Math.min(100, Math.max(0, activePlanner.progressPct))}%"
    ></div>
  </div>

  {#if expanded}
    <div class="sapt-list">
      {#each groups as group (group.phase)}
        <div class="sapt-phase">{group.label}</div>
        {#each group.steps as step (step.stepId)}
          <button
            type="button"
            class="sapt-row tone-{tone(step.status)}"
            title={step.title}
            onclick={() => activePlanner.focusStepOnCanvas(step.stepId)}
          >
            <span class="sapt-glyph">{glyph(step.status)}</span>
            <span class="sapt-num">{String(step.orderIndex).padStart(2, '0')}</span>
            <span class="sapt-title">{step.title}</span>
            {#if activePlanner.hasRevisionsForStep(step.stepId)}
              <span class="sapt-rev" title="Étape affinée ou rouverte">↺</span>
            {/if}
          </button>
        {/each}
      {/each}
      {#if groups.length === 0}
        <div class="sapt-empty">Aucune étape à afficher.</div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .sapt {
    margin: 4px 0 6px;
    padding: 6px 7px 7px;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-capsule);
    background: var(--bg-surface);
    min-width: 0;
  }
  .sapt-head-row { display: flex; align-items: center; gap: 2px; min-width: 0; }
  .sapt-head {
    flex: 1;
    min-width: 0;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    border: 0;
    background: transparent;
    color: var(--text-primary);
    font: inherit;
    font-size: 10.5px;
    font-weight: 600;
    padding: 0;
    cursor: pointer;
    text-align: left;
  }
  .sapt-head:hover .sapt-label { color: var(--accent); }
  .sapt-label { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sapt-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    flex: none;
    background: var(--text-muted);
  }
  .sapt-dot.active { background: var(--accent); animation: sapt-pulse 1.8s ease-in-out infinite; }
  .sapt-dot.waiting { background: var(--warning); animation: sapt-pulse 2.2s ease-in-out infinite; }
  .sapt-dot.completed { background: var(--success); }
  .sapt-dot.idle { background: var(--text-muted); opacity: 0.7; }
  .sapt-mini {
    width: 18px;
    height: 18px;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-muted);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 0;
    cursor: pointer;
    flex: none;
  }
  .sapt-mini:hover { background: var(--bg-surface-hover); color: var(--text-primary); }
  .sapt-sub {
    margin-top: 3px;
    font-size: 9.5px;
    color: var(--text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .sapt-bar {
    margin-top: 5px;
    height: 3px;
    border-radius: var(--radius-pill);
    background: var(--bg-subtle);
    overflow: hidden;
  }
  .sapt-bar-fill { height: 100%; background: var(--accent); transition: width 320ms var(--ease-smooth); }
  .sapt-bar-fill.waiting { background: var(--warning); }
  .sapt-list {
    margin-top: 6px;
    max-height: 220px;
    overflow-y: auto;
    overflow-x: hidden;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .sapt-phase {
    margin-top: 4px;
    font-size: 8.5px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-muted);
  }
  .sapt-row {
    display: flex;
    align-items: center;
    gap: 4px;
    width: 100%;
    min-width: 0;
    padding: 2px 3px;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-secondary);
    font: inherit;
    font-size: 10px;
    text-align: left;
    cursor: pointer;
  }
  .sapt-row:hover { background: var(--bg-surface-hover); color: var(--text-primary); }
  .sapt-glyph { width: 11px; flex: none; text-align: center; color: var(--text-muted); }
  .sapt-row.tone-done .sapt-glyph { color: var(--success); }
  .sapt-row.tone-active .sapt-glyph { color: var(--accent); animation: sapt-pulse 1.8s ease-in-out infinite; }
  .sapt-row.tone-waiting .sapt-glyph { color: var(--warning); }
  .sapt-row.tone-blocked .sapt-glyph { color: var(--error); }
  .sapt-num { font-family: var(--font-mono); font-size: 8.5px; color: var(--text-muted); flex: none; }
  .sapt-title { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sapt-empty { font-size: 9.5px; color: var(--text-muted); padding: 3px; }
  .sapt-pill {
    margin-left: auto;
    flex: none;
    padding: 0 5px;
    border-radius: var(--radius-pill);
    background: var(--accent-soft);
    color: var(--accent);
    font-size: 8.5px;
    font-weight: 700;
    line-height: 14px;
  }
  .sapt-rev {
    flex: none;
    font-size: 9.5px;
    color: var(--warning);
  }

  @keyframes sapt-pulse { 50% { opacity: 0.45; } }
  @media (prefers-reduced-motion: reduce) {
    .sapt-dot.active, .sapt-dot.waiting, .sapt-row.tone-active .sapt-glyph { animation: none; }
    .sapt-bar-fill { transition: none; }
  }
</style>
