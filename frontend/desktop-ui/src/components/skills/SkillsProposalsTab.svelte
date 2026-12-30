<script lang="ts">
  import { untrack } from 'svelte';
  import { bridge } from '../../lib/ipc';
  import { app } from '../../lib/state.svelte';
  import { workspaceHub } from '../../lib/workspaceHub.svelte';

  interface SkillProposalItem {
    proposalId: string;
    title: string;
    targetLevel: 'global' | 'niche' | 'project';
    targetSection: string;
    targetSkillId: string;
    rationale: string;
    proposedDiffMd: string;
    evidenceRefs: string[];
    sourceOrigin: string;
    status: 'pending' | 'approved' | 'rejected' | 'applied';
    reviewerNote: string;
    updatedAtMs: number;
  }

  interface SkillTelemetry {
    sampledActions: number;
    resolveCalls: number;
    skillShowCalls: number;
    craftRenderCalls: number;
    craftRenderFailures: number;
    craftRenderSuccessRatePct: number;
    overallSuccessRatePct: number;
    shadowingWarnings: string[];
  }

  let proposals = $state<SkillProposalItem[]>([]);
  let telemetry = $state<SkillTelemetry | null>(null);
  let statusFilter = $state<'pending' | 'approved' | 'rejected' | 'applied' | 'all'>('pending');
  let loading = $state(false);
  let busyId = $state<string | null>(null);

  async function refresh(): Promise<void> {
    loading = true;
    try {
      const channelId = workspaceHub.activeChannel?.channelId;
      const params = channelId ? { channelId, status: statusFilter } : { status: statusFilter };
      const [listRes, telRes] = await Promise.all([
        bridge.call<{ proposals: SkillProposalItem[] }>('capability_lab.skill_proposals.list', params),
        bridge.call<SkillTelemetry>('capability_lab.skill_telemetry', { limit: 100 }).catch(() => null),
      ]);
      proposals = listRes.proposals ?? [];
      telemetry = telRes;
    } catch (error) {
      app.notify('error', `Impossible de charger les propositions IA : ${String(error)}`);
    } finally {
      loading = false;
    }
  }

  async function decide(proposalId: string, status: 'approved' | 'rejected' | 'applied'): Promise<void> {
    busyId = proposalId;
    try {
      const channelId = workspaceHub.activeChannel?.channelId;
      await bridge.call('capability_lab.skill_proposals.decide', {
        ...(channelId ? { channelId } : {}),
        proposalId,
        status,
      });
      app.notify('success', `Proposition marquée : ${status}`);
      await refresh();
    } catch (error) {
      app.notify('error', `Action impossible : ${String(error)}`);
    } finally {
      busyId = null;
    }
  }

  $effect(() => {
    void workspaceHub.activeChannel?.channelId;
    untrack(() => {
      void refresh();
    });
  });
</script>

<section class="sp-root">
  {#if telemetry}
    <div class="sp-telemetry">
      <article><span>Actions analysées</span><strong>{telemetry.sampledActions}</strong></article>
      <article><span>Appels agent resolve</span><strong>{telemetry.resolveCalls}</strong></article>
      <article><span>Rendus LiveScene</span><strong>{telemetry.craftRenderCalls} ({telemetry.craftRenderSuccessRatePct}%)</strong></article>
      <article><span>Succès global</span><strong>{telemetry.overallSuccessRatePct}%</strong></article>
    </div>
    {#if telemetry.shadowingWarnings.length > 0}
      <div class="sp-warnings" role="status">
        {#each telemetry.shadowingWarnings as warning (warning)}
          <p>{warning}</p>
        {/each}
      </div>
    {/if}
  {/if}

  <div class="sp-toolbar">
    <div class="sp-filters">
      {#each ['pending', 'approved', 'applied', 'rejected', 'all'] as st (st)}
        <button
          type="button"
          class="sp-pill"
          class:active={statusFilter === st}
          onclick={() => {
            statusFilter = st as typeof statusFilter;
            void refresh();
          }}
        >
          {st === 'pending' ? 'En attente' : st === 'approved' ? 'Approuvées' : st === 'applied' ? 'Appliquées' : st === 'rejected' ? 'Rejetées' : 'Toutes'}
        </button>
      {/each}
    </div>
    <button type="button" class="btn" disabled={loading} onclick={() => void refresh()}>
      {loading ? 'Actualisation…' : 'Actualiser'}
    </button>
  </div>

  {#if proposals.length === 0}
    <p class="sp-empty">
      Aucune proposition d'évolution de skill dans ce filtre (règle 90/10 : les agents proposent ici avant toute retouche durable).
    </p>
  {:else}
    <div class="sp-list">
      {#each proposals as item (item.proposalId)}
        <article class="sp-card">
          <header class="sp-head">
            <strong>{item.title}</strong>
            <div class="sp-badges">
              <span class="sp-badge">{item.targetLevel}</span>
              <span class="sp-badge">{item.targetSection}{item.targetSkillId ? ` · ${item.targetSkillId}` : ''}</span>
              <span class="sp-badge">{item.sourceOrigin}</span>
            </div>
          </header>
          <p class="sp-rationale">{item.rationale}</p>
          <pre class="sp-diff">{item.proposedDiffMd}</pre>
          <footer class="sp-actions">
            {#if item.status === 'pending'}
              <button
                type="button"
                class="btn primary"
                disabled={busyId === item.proposalId || workspaceHub.locked}
                onclick={() => void decide(item.proposalId, 'approved')}
              >
                Approuver
              </button>
              <button
                type="button"
                class="btn"
                disabled={busyId === item.proposalId || workspaceHub.locked}
                onclick={() => void decide(item.proposalId, 'rejected')}
              >
                Rejeter
              </button>
            {:else if item.status === 'approved'}
              <button
                type="button"
                class="btn primary"
                disabled={busyId === item.proposalId || workspaceHub.locked}
                onclick={() => void decide(item.proposalId, 'applied')}
              >
                Marquer appliquée
              </button>
            {/if}
            <span class="sp-status">{item.status}</span>
          </footer>
        </article>
      {/each}
    </div>
  {/if}
</section>

<style>
  .sp-root { display:flex; flex-direction:column; gap:12px; }
  .sp-telemetry { display:grid; grid-template-columns:repeat(4,minmax(0,1fr)); gap:8px; }
  .sp-telemetry article { padding:10px; border:1px solid var(--border-subtle); border-radius:var(--radius-sm); background:var(--bg-surface); display:flex; flex-direction:column; gap:4px; font-size:11px; color:var(--text-secondary); }
  .sp-telemetry strong { font-size:16px; color:var(--text-primary); font-variant-numeric:tabular-nums; }
  .sp-warnings { padding:8px 10px; border:1px solid var(--warning); border-radius:var(--radius-sm); background:var(--warning-soft); color:var(--warning); font-size:11px; }
  .sp-warnings p { margin:0; }
  .sp-toolbar,.sp-filters,.sp-head,.sp-badges,.sp-actions { display:flex; align-items:center; gap:8px; flex-wrap:wrap; }
  .sp-toolbar,.sp-head { justify-content:space-between; }
  .sp-pill { padding:4px 10px; border:1px solid var(--border-subtle); border-radius:var(--radius-pill); background:var(--bg-surface); color:var(--text-secondary); font-size:11px; cursor:pointer; }
  .sp-pill.active { border-color:var(--accent); color:var(--text-primary); font-weight:600; }
  .sp-list { display:flex; flex-direction:column; gap:10px; }
  .sp-card { padding:12px; border:1px solid var(--border-subtle); border-radius:var(--radius-sm); background:var(--bg-surface); display:flex; flex-direction:column; gap:8px; }
  .sp-badge { padding:2px 7px; border-radius:var(--radius-pill); background:var(--bg-panel); color:var(--text-secondary); font-size:10px; }
  .sp-rationale,.sp-empty,.sp-status { margin:0; font-size:12px; color:var(--text-secondary); }
  .sp-diff { margin:0; padding:8px 10px; border-radius:var(--radius-sm); background:var(--bg-app); color:var(--text-primary); font-size:11px; overflow-x:auto; white-space:pre-wrap; }
  .sp-status { margin-left:auto; text-transform:uppercase; font-size:10px; font-weight:700; color:var(--text-muted); }
  @media (max-width:860px) { .sp-telemetry { grid-template-columns:repeat(2,minmax(0,1fr)); } }
</style>
