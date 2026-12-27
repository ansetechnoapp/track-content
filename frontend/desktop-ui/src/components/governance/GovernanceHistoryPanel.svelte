<script lang="ts">
  import {
    autopilot,
    type AutopilotStage,
    type DecisionKind,
    type HumanDecisionCard,
  } from '../../lib/autopilot.svelte';
  import { app } from '../../lib/state.svelte';

  let { compact = false }: { compact?: boolean } = $props();

  const KIND_LABELS: Record<DecisionKind, string> = {
    choice: 'Choix',
    review_segment: 'Revue',
    provide_asset: 'Apport',
    unlock_gate: 'Déblocage',
  };

  const STAGE_LABELS: Record<AutopilotStage, string> = {
    ideation: 'Idéation',
    script: 'Script',
    audio: 'Audio',
    visuals: 'Visuels',
    assembly: 'Montage',
    benchmark_audit: 'Audit',
    delivery: 'Livraison',
  };

  let query = $state('');
  let statusFilter = $state<'all' | 'resolved' | 'dismissed'>('all');
  let stageFilter = $state<'all' | AutopilotStage>('all');

  const filteredHistory = $derived.by(() => {
    const q = query.trim().toLowerCase();
    return autopilot.scopedHistoryDecisions.filter((card) => {
      if (statusFilter !== 'all' && card.status !== statusFilter) return false;
      if (stageFilter !== 'all' && card.stage !== stageFilter) return false;
      if (!q) return true;
      const haystack = [
        card.title,
        card.prompt,
        card.responseText,
        card.requestedByAgent,
      ]
        .join(' ')
        .toLowerCase();
      return haystack.includes(q);
    });
  });

  function decisionOutcome(card: HumanDecisionCard): string {
    if (card.selectedOptionId) {
      const opt = card.options.find((o) => o.id === card.selectedOptionId);
      if (opt) return opt.label;
    }
    return card.responseText || card.providedPath || '—';
  }

  function projectTitleFor(projectId: string): string {
    if (!projectId) return '';
    return app.activeProjects.find((p) => p.project_id === projectId)?.title ?? projectId;
  }

  function formatDate(ms: number | null): string {
    if (!ms) return '—';
    return new Intl.DateTimeFormat('fr-FR', {
      dateStyle: 'short',
      timeStyle: 'short',
    }).format(ms);
  }

  function hasContext(card: HumanDecisionCard): boolean {
    return (
      Boolean(card.targetStudioView) ||
      Boolean(card.targetScreen) ||
      card.targetTimecodeSec !== null
    );
  }
</script>

<div class="gov-card" class:gov-compact={compact}>
  <div class="gov-filter-bar">
    <input
      type="search"
      class="gov-input"
      style="max-width: 280px;"
      bind:value={query}
      placeholder="Rechercher dans l'historique…"
    />

    <select class="gov-select" style="max-width: 160px;" bind:value={statusFilter}>
      <option value="all">Toutes</option>
      <option value="resolved">Résolues</option>
      <option value="dismissed">Ignorées</option>
    </select>

    <select class="gov-select" style="max-width: 180px;" bind:value={stageFilter}>
      <option value="all">Toutes phases</option>
      {#each Object.entries(STAGE_LABELS) as [id, label] (id)}
        <option value={id}>{label}</option>
      {/each}
    </select>
  </div>

  {#if filteredHistory.length === 0}
    <div class="gov-muted">Aucune décision enregistrée pour ces critères.</div>
  {:else}
    <div class="gov-list-rows">
      {#each filteredHistory as card (card.decisionId)}
        <div class="gov-list-row" style="align-items: flex-start;">
          <div style="display: flex; flex-direction: column; gap: 4px;">
            <div class="gov-row-inline" style="flex-wrap: wrap;">
              <span class="gov-badge" class:ok={card.status === 'resolved'}>
                {card.status === 'resolved' ? 'Résolue' : 'Ignorée'}
              </span>
              <span class="gov-badge">{KIND_LABELS[card.kind]}</span>
              <span class="gov-badge">{STAGE_LABELS[card.stage]}</span>
              {#if autopilot.scopeMode === 'channel' && card.projectId}
                <span class="gov-badge">{projectTitleFor(card.projectId)}</span>
              {/if}
              <span class="gov-muted">
                {formatDate(card.resolvedAtMs ?? card.updatedAtMs)}
              </span>
            </div>

            <div>
              <strong>{card.title}</strong> — {decisionOutcome(card)}
            </div>

            {#if card.rememberedDirective}
              <div class="gov-row-inline">
                <span class="gov-badge accent">Directive mémorisée</span>
                <span class="gov-muted">{card.rememberedDirective}</span>
              </div>
            {/if}
          </div>

          {#if hasContext(card)}
            <button
              type="button"
              class="btn ghost sm"
              onclick={() => autopilot.openDecisionContext(card)}
            >
              Voir contexte
            </button>
          {/if}
        </div>
      {/each}
    </div>
  {/if}
</div>
