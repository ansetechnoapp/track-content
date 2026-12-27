<script lang="ts">
  import PlannerReviewPolicyBar from '../planner/PlannerReviewPolicyBar.svelte';
  import { app } from '../../lib/state.svelte';
  import type { WorkspaceAutonomyMode } from '../../lib/types';
  import { workspaceHub } from '../../lib/workspaceHub.svelte';
  import { workspaceLeases } from '../../lib/workspaceLeases.svelte';

  let { compact = false }: { compact?: boolean } = $props();

  const AUTONOMY_MODES: { id: WorkspaceAutonomyMode; label: string; desc: string }[] = [
    {
      id: 'autopilot',
      label: 'Autopilote',
      desc: 'Avance librement entre les portes humaines.',
    },
    {
      id: 'guided',
      label: 'Guidé',
      desc: 'Sollicite plus facilement votre avis sur les choix créatifs.',
    },
    {
      id: 'review_all',
      label: 'Tout valider',
      desc: 'Exige une confirmation humaine à chaque jalon.',
    },
  ];

  let newDirective = $state('');
  let savingPrefs = $state(false);

  const account = $derived(workspaceHub.activeAccount);
  const prefs = $derived(account?.collabPreferences);
  const agentLeases = $derived(
    workspaceLeases.leases.filter((l) => l.ownerKind !== 'human_ui'),
  );

  async function updatePrefs(
    patch: Partial<{
      autonomyMode: WorkspaceAutonomyMode;
      autoOpenReviewTimecode: boolean;
      agentDirectives: string[];
    }>,
  ): Promise<void> {
    if (!account || workspaceHub.locked || savingPrefs) return;
    savingPrefs = true;
    try {
      const base = $state.snapshot(account.collabPreferences);
      await workspaceHub.updateAccount(account.accountId, {
        collabPreferences: {
          ...base,
          ...patch,
        },
      });
    } finally {
      savingPrefs = false;
    }
  }

  async function addDirective(): Promise<void> {
    const trimmed = newDirective.trim();
    if (!trimmed || !prefs) return;
    const next = [...prefs.agentDirectives, trimmed];
    newDirective = '';
    await updatePrefs({ agentDirectives: next });
  }

  async function removeDirective(index: number): Promise<void> {
    if (!prefs) return;
    const next = prefs.agentDirectives.filter((_, idx) => idx !== index);
    await updatePrefs({ agentDirectives: next });
  }
</script>

<div class="gov-rules-grid" class:gov-compact={compact}>
  <section class="gov-card">
    <h2 class="gov-card-title">Cadence de revue humaine</h2>
    {#if workspaceHub.activeChannel?.channelId}
      <PlannerReviewPolicyBar
        scope="channel"
        channelId={workspaceHub.activeChannel.channelId}
      />
    {/if}
    {#if app.activeProject.projectId}
      <div class="gov-muted">Surcharge pour le projet actif</div>
      <PlannerReviewPolicyBar
        scope="project"
        channelId={workspaceHub.activeChannel?.channelId ?? ''}
        projectId={app.activeProject.projectId}
      />
    {/if}
  </section>

  <section class="gov-card">
    <div class="gov-row-inline" style="justify-content: space-between;">
      <h2 class="gov-card-title">Mode d'autonomie & Verrou compte</h2>
      {#if account}
        <span class="gov-badge">{account.displayName} (@{account.handle})</span>
      {/if}
    </div>

    {#if account && prefs}
      <div class="gov-seg-row" role="group" aria-label="Mode d'autonomie">
        {#each AUTONOMY_MODES as mode (mode.id)}
          <button
            type="button"
            class="gov-seg-card"
            class:active={prefs.autonomyMode === mode.id}
            disabled={workspaceHub.locked || savingPrefs}
            onclick={() => void updatePrefs({ autonomyMode: mode.id })}
          >
            <strong>{mode.label}</strong>
            <span class="gov-muted">{mode.desc}</span>
          </button>
        {/each}
      </div>

      <label class="gov-check-row">
        <input
          type="checkbox"
          checked={prefs.autoOpenReviewTimecode}
          disabled={workspaceHub.locked || savingPrefs}
          onchange={(e) =>
            void updatePrefs({
              autoOpenReviewTimecode: (e.currentTarget as HTMLInputElement).checked,
            })}
        />
        <span>Ouvrir automatiquement le timecode lors d'une revue</span>
      </label>
    {/if}

    <div>
      <button
        type="button"
        class="btn sm"
        onclick={() => workspaceHub.openModal('account')}
      >
        Gérer comptes, PIN & ADN…
      </button>
    </div>
  </section>

  <section class="gov-card">
    <h2 class="gov-card-title">Directives mémorisées pour vos agents</h2>
    {#if prefs && prefs.agentDirectives.length > 0}
      <div class="gov-list-rows">
        {#each prefs.agentDirectives as directive, idx (`${idx}-${directive}`)}
          <div class="gov-list-row">
            <span>{directive}</span>
            <button
              type="button"
              class="btn ghost sm"
              aria-label="Retirer la directive"
              disabled={workspaceHub.locked || savingPrefs}
              onclick={() => void removeDirective(idx)}
            >
              ×
            </button>
          </div>
        {/each}
      </div>
    {:else}
      <div class="gov-muted">Aucune directive mémorisée pour ce compte.</div>
    {/if}

    <div class="gov-row-inline">
      <input
        type="text"
        class="gov-input"
        bind:value={newDirective}
        disabled={workspaceHub.locked || savingPrefs}
        placeholder="Nouvelle directive éditoriale ou technique…"
        onkeydown={(e) => {
          if (e.key === 'Enter') {
            e.preventDefault();
            void addDirective();
          }
        }}
      />
      <button
        type="button"
        class="btn sm"
        disabled={workspaceHub.locked || savingPrefs || !newDirective.trim()}
        onclick={() => void addDirective()}
      >
        + Ajouter une directive
      </button>
    </div>
  </section>

  <section class="gov-card">
    <h2 class="gov-card-title">Baux agents & Zones verrouillées en direct</h2>
    {#if agentLeases.length > 0}
      <div class="gov-list-rows">
        {#each agentLeases as lease (lease.leaseId)}
          <div class="gov-list-row">
            <div>
              <strong>{lease.ownerId}</strong> ·
              <span class="gov-badge">{lease.scopeKind}</span>
              <div class="gov-muted">{lease.taskSummary || lease.projectId}</div>
            </div>
            <div class="gov-row-inline">
              <button
                type="button"
                class="btn sm"
                disabled={workspaceHub.locked}
                onclick={() => void workspaceLeases.requestCancel(lease.leaseId)}
              >
                Demander pause
              </button>
              <button
                type="button"
                class="btn ghost sm"
                disabled={workspaceHub.locked}
                onclick={() => void workspaceLeases.forceUnlock(lease.leaseId)}
              >
                Forcer déblocage
              </button>
            </div>
          </div>
        {/each}
      </div>
    {:else}
      <div class="gov-muted">Aucune zone actuellement verrouillée par un agent.</div>
    {/if}
  </section>
</div>
