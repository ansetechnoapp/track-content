<script lang="ts">
  import { app } from '../../lib/state.svelte';
  import { scriptsStore } from '../../lib/scripts.svelte';
  import { production } from '../../lib/production.svelte';
  import type { PlannedTaskDto } from '../../lib/types';

  const plan = $derived(production.currentPlan);
  const matchesActive = $derived(production.planMatchesActive);
  const reviewTasks = $derived(
    (plan?.tasks ?? []).filter((t) => t.executor === 'human_review'),
  );

  function depsCompleted(task: PlannedTaskDto): boolean {
    if (!plan) return false;
    return task.depends_on.every((depId) => {
      const dep = plan.tasks.find((t) => t.id === depId);
      return dep?.status === 'completed';
    });
  }
</script>

{#if plan}
  <div class="prod-step">
    <div class="panel-card">
      <div class="panel-eyebrow">ATELIER NATIF · 04 · REVUE</div>
      <h2 class="panel-h2">Revue humaine</h2>
      <p class="prod-help">
        Valide ou refuse les étapes soumises à décision humaine pour ce RunPlan.
      </p>

      <div class="prod-recap-grid">
        <div>
          <div class="panel-eyebrow">PLAN LIÉ</div>
          <div class="prod-recap-val">{plan.recipe_id}</div>
        </div>
        <div>
          <div class="panel-eyebrow">ÉTAT</div>
          <div class="prod-recap-val">{plan.status}</div>
        </div>
        <div>
          <div class="panel-eyebrow">IDENTIFIANT</div>
          <div class="prod-recap-val mono">{plan.run_id}</div>
        </div>
      </div>

      {#if !matchesActive}
        <div class="prod-readonly-banner">
          Lecture seule : ce plan n’est pas lié au projectId actif.
        </div>
      {/if}
    </div>

    {#if reviewTasks.length === 0}
      <div class="panel-card">
        <p class="prod-help">Aucune revue humaine dans cette recette.</p>
      </div>
    {:else}
      {#each reviewTasks as task (task.id)}
        <div class="panel-card">
          <div class="prod-task-head">
            <div>
              <div class="panel-eyebrow">DÉCISION ATTENDUE</div>
              <h3 class="panel-h3">{task.title}</h3>
            </div>
            <span class="prod-task-status mono">{task.status}</span>
          </div>

          {#if !depsCompleted(task)}
            <p class="prod-help">La revue attend la fin de toutes ses dépendances.</p>
          {:else if task.status === 'awaiting_review'}
            <label class="prod-field-label" for={`review-note-${task.id}`}>
              Note de revue (obligatoire en cas de refus)
            </label>
            <textarea
              id={`review-note-${task.id}`}
              class="prod-textarea"
              rows={3}
              placeholder="Ajoute un commentaire ou la raison du refus…"
              value={production.reviewNotes[task.id] ?? ''}
              oninput={(e) =>
                production.setReviewNote(task.id, (e.currentTarget as HTMLTextAreaElement).value)}
            ></textarea>

            <div class="prod-review-actions">
              <button
                class="btn primary"
                disabled={!matchesActive || production.busy}
                onclick={() => void production.decideReview(task.id, true)}
              >
                Approuver le plan
              </button>
              <button
                class="btn danger"
                disabled={!matchesActive || production.busy}
                onclick={() => void production.decideReview(task.id, false)}
              >
                Refuser cette version
              </button>
            </div>
          {:else}
            <p class="prod-help">La décision enregistrée est visible dans l’état du plan.</p>
          {/if}
        </div>
      {/each}
    {/if}

    <div style="display:flex; gap:8px; flex-wrap:wrap;">
      <button class="btn" onclick={() => production.setStage(2)}>← Retour au plan</button>
      <button class="btn" onclick={() => scriptsStore.openForActiveProject()}>
        Poursuivre dans Scripts agents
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
{/if}

<style>
  .prod-step {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .prod-help {
    margin: 6px 0 0;
    font-size: 12.5px;
    color: var(--text-muted);
  }
  .prod-recap-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
    margin-top: 12px;
  }
  .prod-recap-val {
    margin-top: 4px;
    font-size: 12.5px;
    font-weight: 500;
  }
  .prod-readonly-banner {
    margin-top: 12px;
    padding: 9px 12px;
    border-radius: 8px;
    background: color-mix(in srgb, var(--warning) 16%, transparent);
    border: 1px solid color-mix(in srgb, var(--warning) 45%, transparent);
    color: var(--warning);
    font-size: 12.5px;
  }
  .prod-task-head {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 12px;
  }
  .panel-h3 {
    margin: 4px 0 0;
    font-size: 15px;
  }
  .prod-task-status {
    font-size: 11.5px;
    padding: 2px 7px;
    border-radius: 6px;
    border: 1px solid var(--separator);
  }
  .prod-field-label {
    display: block;
    margin-top: 12px;
    margin-bottom: 6px;
    font-size: 11.5px;
    color: var(--text-muted);
  }
  .prod-textarea {
    width: 100%;
    box-sizing: border-box;
    background: var(--bg-surface);
    color: var(--text-primary);
    border: 1px solid var(--separator);
    border-radius: 8px;
    padding: 8px 10px;
    font: inherit;
    font-size: 13px;
  }
  .prod-review-actions {
    display: flex;
    gap: 8px;
    margin-top: 10px;
  }
  @media (max-width: 780px) {
    .prod-recap-grid {
      grid-template-columns: 1fr;
    }
  }
</style>
