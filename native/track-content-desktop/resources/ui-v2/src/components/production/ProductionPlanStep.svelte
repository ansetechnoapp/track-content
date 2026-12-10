<script lang="ts">
  import { app } from '../../lib/state.svelte';
  import { scriptsStore } from '../../lib/scripts.svelte';
  import { production } from '../../lib/production.svelte';
  import type { PlannedTaskDto, SoundEffectCue } from '../../lib/types';

  const plan = $derived(production.currentPlan);
  const matchesActive = $derived(production.planMatchesActive);
  const hasLocalOps = $derived(
    Boolean(plan?.tasks.some((t) => t.executor === 'local_operation' && t.local_operation)),
  );
  const totalLocalDurationMs = $derived(
    (plan?.tasks ?? []).reduce((acc, t) => acc + (t.duration_ms ?? 0), 0),
  );

  let expandedResults = $state<Record<string, boolean>>({});

  function toggleResult(taskId: string): void {
    expandedResults = { ...expandedResults, [taskId]: !expandedResults[taskId] };
  }

  function formatDurationMs(ms?: number | null): string {
    if (ms == null) return '—';
    if (ms < 1000) return `${ms} ms`;
    return `${(ms / 1000).toFixed(2)} s`;
  }

  function parseSoundEffects(task: PlannedTaskDto): SoundEffectCue | null {
    if (!task.result_json) return null;
    try {
      const parsed = JSON.parse(task.result_json) as { sound_effects?: SoundEffectCue };
      return parsed?.sound_effects ?? null;
    } catch {
      return null;
    }
  }

  async function copyText(text: string, label: string): Promise<void> {
    try {
      await navigator.clipboard.writeText(text);
      production.notice = `${label} copié dans le presse-papiers.`;
    } catch {
      production.error = 'Impossible de copier dans le presse-papiers.';
    }
  }
</script>

{#if plan}
  <div class="prod-step">
    <div class="panel-card">
      <div class="panel-eyebrow">ÉTAPE 03 · EXÉCUTION DU PLAN</div>
      <h2 class="panel-h2">Plan de production</h2>
      <div class="prod-meta-line mono">
        {plan.recipe_id} · recette v{plan.recipe_version} · {plan.approach} · {plan.media_mode} · {plan.tasks.length} tâches
      </div>

      {#if !matchesActive}
        <div class="prod-readonly-banner">
          Lecture seule : ce plan n’est pas lié au projectId actif.
        </div>
      {/if}

      <div class="prod-actions-bar">
        <span class="prod-state-pill">État : <strong>{plan.status}</strong></span>
        <button class="btn" onclick={() => production.setStage(3)}>Revue humaine</button>
        <button class="btn" disabled={production.busy} onclick={() => void production.reloadRun()}>
          Recharger le plan
        </button>
        <button
          class="btn primary"
          disabled={!matchesActive || !hasLocalOps || production.workerActive}
          onclick={() => void production.startChecks()}
        >
          {production.workerActive ? 'Contrôles en cours…' : 'Exécuter / reprendre les contrôles locaux'}
        </button>
        <button
          class="btn"
          onclick={() => void copyText(JSON.stringify(plan, null, 2), 'Plan JSON')}
        >
          Copier le plan JSON
        </button>
        <button class="btn" onclick={() => scriptsStore.openForActiveProject()}>
          Ouvrir Scripts agents
        </button>
        <button
          class="btn primary"
          disabled={!matchesActive}
          onclick={() => app.openStudioView('montage_video')}
        >
          Ouvrir dans le Studio
        </button>
      </div>
    </div>

    <div class="panel-card">
      <div class="panel-eyebrow">DÉPENDANCES ET ÉTAT DES ÉTAPES</div>
      <div class="prod-tasks-list">
        {#each plan.tasks as task (task.id)}
          <div class="prod-task-card">
            <div class="prod-task-head">
              <div class="prod-task-title">
                <span class="mono prod-seq">{String(task.sequence).padStart(2, '0')}</span>
                <strong>{task.title}</strong>
              </div>
              <span class="prod-task-status mono">{task.status}</span>
            </div>

            <div class="prod-task-meta mono">
              {task.id} · {task.executor}
            </div>

            <div class="prod-task-details">
              <div>
                {task.depends_on.length === 0
                  ? 'Étape initiale du graphe'
                  : `Dépend de : ${task.depends_on.join(', ')}`}
              </div>
              {#if task.locks.length > 0}
                <div>Verrous : {task.locks.join(', ')}</div>
              {/if}
              {#if task.estimated_ram_mb != null || task.estimated_cpu_threads != null}
                <div>
                  Budget estimé : {task.estimated_ram_mb ?? '—'} Mio · {task.estimated_cpu_threads ?? '—'} thread(s)
                </div>
              {/if}
              {#if task.duration_ms != null}
                <div>Durée : {formatDurationMs(task.duration_ms)}</div>
              {/if}
              {#if task.local_operation}
                <div>Contrôle local : {task.local_operation}</div>
              {/if}
              {#if task.error}
                <div class="prod-task-error">{task.error}</div>
              {/if}
            </div>

            {#if task.result_json}
              {@const sfx = parseSoundEffects(task)}
              <div class="prod-result-box">
                <div class="prod-result-head">
                  <button class="btn-link" onclick={() => toggleResult(task.id)}>
                    {expandedResults[task.id] ? '▾' : '▸'} Résultat enregistré — {task.title}
                  </button>
                  <button
                    class="btn small"
                    onclick={() => void copyText(task.result_json ?? '', 'Résultat JSON')}
                  >
                    Copier le résultat
                  </button>
                </div>

                {#if expandedResults[task.id]}
                  <pre class="prod-json-pre">{task.result_json}</pre>

                  {#if sfx}
                    <div class="prod-sfx-box">
                      <div class="prod-sfx-head">
                        <strong>Repères d’effets sonores · {sfx.cue_count ?? sfx.segments?.length ?? 0}</strong>
                        {#if sfx.keywords?.length}
                          <button
                            class="btn small"
                            onclick={() => void copyText((sfx.keywords ?? []).join(', '), 'Mots-clés')}
                          >
                            Copier les mots-clés
                          </button>
                        {/if}
                      </div>
                      {#if sfx.segments?.length}
                        <ul class="prod-sfx-list">
                          {#each sfx.segments as seg}
                            <li>
                              <span class="mono">
                                {seg.scene_id ?? 'scène'} ({formatDurationMs(seg.start_ms)} → {formatDurationMs(seg.end_ms)})
                              </span>
                              {#if seg.keywords?.length}
                                — {seg.keywords.join(', ')}
                              {/if}
                              {#if seg.note}
                                · {seg.note}
                              {/if}
                            </li>
                          {/each}
                        </ul>
                      {/if}
                    </div>
                  {/if}
                {/if}
              </div>
            {/if}
          </div>
        {/each}
      </div>

      <div class="prod-plan-summary">
        <div>Durée cumulée mesurée : <strong>{formatDurationMs(totalLocalDurationMs)}</strong></div>
        <div class="prod-muted">
          Les budgets RAM/CPU affichés sont des estimations indicatives de planification.
        </div>
      </div>

      <div class="prod-plan-foot mono">Identifiant : {plan.run_id}</div>
    </div>
  </div>
{/if}

<style>
  .prod-step {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .prod-meta-line {
    font-size: 12px;
    color: var(--text-muted);
    margin: 4px 0 12px;
  }
  .prod-readonly-banner {
    margin-bottom: 12px;
    padding: 9px 12px;
    border-radius: 8px;
    background: color-mix(in srgb, var(--warning) 16%, transparent);
    border: 1px solid color-mix(in srgb, var(--warning) 45%, transparent);
    color: var(--warning);
    font-size: 12.5px;
  }
  .prod-actions-bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .prod-state-pill {
    font-size: 12.5px;
    padding: 5px 10px;
    border-radius: 999px;
    background: var(--bg-surface);
    border: 1px solid var(--separator);
  }
  .prod-tasks-list {
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin-top: 10px;
  }
  .prod-task-card {
    padding: 10px 12px;
    border-radius: 8px;
    background: var(--bg-surface);
    border: 1px solid var(--separator);
  }
  .prod-task-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
  }
  .prod-task-title {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
  }
  .prod-seq {
    color: var(--text-muted);
  }
  .prod-task-status {
    font-size: 11.5px;
    padding: 2px 7px;
    border-radius: 6px;
    border: 1px solid var(--separator);
  }
  .prod-task-meta {
    margin-top: 4px;
    font-size: 11.5px;
    color: var(--text-muted);
  }
  .prod-task-details {
    margin-top: 8px;
    font-size: 12px;
    color: var(--text-muted);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .prod-task-error {
    color: var(--error);
    margin-top: 4px;
  }
  .prod-result-box {
    margin-top: 10px;
    padding-top: 8px;
    border-top: 1px solid var(--separator);
  }
  .prod-result-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
  }
  .btn-link {
    background: none;
    border: none;
    color: var(--text-primary);
    font: inherit;
    font-size: 12.5px;
    font-weight: 600;
    cursor: pointer;
    padding: 0;
  }
  .prod-json-pre {
    margin: 8px 0 0;
    padding: 10px;
    border-radius: 6px;
    background: var(--bg-app);
    border: 1px solid var(--separator);
    font-size: 11.5px;
    overflow-x: auto;
    max-height: 280px;
  }
  .prod-sfx-box {
    margin-top: 8px;
    padding: 8px 10px;
    border-radius: 6px;
    background: var(--bg-app);
    border: 1px solid var(--separator);
  }
  .prod-sfx-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    font-size: 12px;
  }
  .prod-sfx-list {
    margin: 6px 0 0;
    padding-left: 16px;
    font-size: 12px;
  }
  .prod-plan-summary {
    margin-top: 14px;
    padding-top: 10px;
    border-top: 1px solid var(--separator);
    font-size: 12.5px;
  }
  .prod-muted {
    color: var(--text-muted);
    font-size: 12px;
    margin-top: 2px;
  }
  .prod-plan-foot {
    margin-top: 10px;
    font-size: 11.5px;
    color: var(--text-muted);
  }
</style>
