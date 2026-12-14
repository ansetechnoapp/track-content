<script lang="ts">
  import { onMount } from 'svelte';
  import { voiceStudio } from '../../../lib/voiceStudio.svelte';
  import type { VoiceCleanupReport } from '../../../lib/voiceStudioTypes';

  let mode = $state<'manual' | 'auto'>('manual');
  let retentionDays = $state(30);
  let maxTakesPerProject = $state(0);
  let protectPinned = $state(true);
  let protectInserted = $state(true);
  let busy = $state<string | null>(null);
  let notice = $state<string | null>(null);
  let confirmCleanup = $state(false);
  let report = $state<VoiceCleanupReport | null>(voiceStudio.lastCleanupReport);

  let dirty = $state(false);
  const stats = $derived(voiceStudio.storageStats);
  const eligibleCount = $derived(report?.dryRun ? report.eligibleSessionIds.length : 0);

  $effect(() => {
    if (dirty) return;
    const policy = voiceStudio.retentionPolicy;
    if (!policy) return;
    mode = policy.mode === 'auto' ? 'auto' : 'manual';
    retentionDays = policy.retentionDays || 30;
    maxTakesPerProject = policy.maxTakesPerProject || 0;
    protectPinned = policy.protectPinned;
    protectInserted = policy.protectInserted;
  });

  onMount(() => {
    void voiceStudio.loadRetention();
    void voiceStudio.refreshStatus();
  });

  function mega(bytes: number): string {
    return `${(bytes / (1024 * 1024)).toFixed(1)} Mo`;
  }

  async function save() {
    busy = 'save';
    notice = null;
    try {
      await voiceStudio.saveRetentionPolicy({
        mode,
        retentionDays,
        maxTakesPerProject,
        protectPinned,
        protectInserted,
      });
      dirty = false;
      notice =
        mode === 'auto'
          ? `Politique enregistrée : nettoyage auto tous les ${retentionDays} jours.`
          : 'Politique enregistrée : aucune suppression automatique.';
    } catch (error) {
      notice = error instanceof Error ? error.message : String(error);
    } finally {
      busy = null;
    }
  }

  async function simulate() {
    busy = 'dry';
    notice = null;
    try {
      report = await voiceStudio.runRetentionCleanup(false);
      notice = `${report.eligibleSessionIds.length} prise(s) éligible(s) · ${mega(
        report.estimatedReclaimBytes,
      )} libérables.`;
    } catch (error) {
      notice = error instanceof Error ? error.message : String(error);
    } finally {
      busy = null;
    }
  }

  async function cleanup() {
    busy = 'apply';
    notice = null;
    try {
      const applied = await voiceStudio.runRetentionCleanup(true);
      report = applied;
      notice = `${applied.deletedSessionIds.length} prise(s) supprimée(s) · ${mega(
        applied.reclaimedBytes,
      )} libérés.`;
      confirmCleanup = false;
    } catch (error) {
      notice = error instanceof Error ? error.message : String(error);
    } finally {
      busy = null;
    }
  }
</script>

<div class="vr-root">
  <section class="vr-kpis">
    <div>
      <span class="ca-eyebrow">PRISES</span>
      <strong>{stats?.totalSessions ?? 0}</strong>
    </div>
    <div>
      <span class="ca-eyebrow">NON INSÉRÉES</span>
      <strong>{stats?.uninsertedSessions ?? 0}</strong>
    </div>
    <div>
      <span class="ca-eyebrow">ÉPINGLÉES ★</span>
      <strong>{stats?.pinnedSessions ?? 0}</strong>
    </div>
    <div>
      <span class="ca-eyebrow">ESPACE</span>
      <strong>{mega(stats?.totalDiskBytes ?? 0)}</strong>
    </div>
    <div>
      <span class="ca-eyebrow">CACHE APERÇUS</span>
      <strong>{mega(stats?.previewCacheBytes ?? 0)}</strong>
    </div>
  </section>

  <div class="vr-modes">
    <label class="vr-choice" class:active={mode === 'manual'}>
      <input type="radio" bind:group={mode} value="manual" onchange={() => (dirty = true)} />
      <span>
        Manuel uniquement
        <em>Recommandé — aucune suppression automatique (Dry-Run évalue uniquement un nettoyage manuel ponctuel)</em>
      </span>
    </label>
    <label class="vr-choice" class:active={mode === 'auto'}>
      <input type="radio" bind:group={mode} value="auto" onchange={() => (dirty = true)} />
      <span>
        Nettoyage automatique périodique
        <em>Au plus une fois toutes les 6 heures</em>
      </span>
    </label>
  </div>

  {#if mode === 'auto'}
    <div class="vr-row">
      <label>
        <span>Période</span>
        <select bind:value={retentionDays} onchange={() => (dirty = true)}>
          <option value={7}>7 jours</option>
          <option value={14}>14 jours</option>
          <option value={30}>30 jours</option>
          <option value={60}>60 jours</option>
          <option value={90}>90 jours</option>
        </select>
      </label>
      <label>
        <span>Plafond par projet</span>
        <select bind:value={maxTakesPerProject} onchange={() => (dirty = true)}>
          <option value={0}>Illimité</option>
          <option value={10}>10 prises</option>
          <option value={25}>25 prises</option>
          <option value={50}>50 prises</option>
        </select>
      </label>
      <label class="ca-check">
        <input type="checkbox" bind:checked={protectPinned} onchange={() => (dirty = true)} />
        Protéger les prises épinglées ★
      </label>
      <label class="ca-check">
        <input type="checkbox" bind:checked={protectInserted} onchange={() => (dirty = true)} />
        Protéger les prises déjà insérées
      </label>
    </div>
  {/if}

  <div class="vr-actions">
    <button type="button" class="vr-primary" disabled={busy === 'save'} onclick={save}>
      Enregistrer la politique
    </button>
    <button type="button" disabled={busy === 'dry'} onclick={simulate}>Simuler (Dry-Run)</button>
    {#if confirmCleanup}
      <span class="vr-confirm">
        Supprimer {eligibleCount} prise(s) éligible(s) ? Les clips déjà sur la timeline restent intacts.
        <button type="button" class="vr-danger" disabled={busy === 'apply'} onclick={cleanup}>
          Confirmer
        </button>
        <button type="button" onclick={() => (confirmCleanup = false)}>Annuler</button>
      </span>
    {:else}
      <button
        type="button"
        class="vr-danger"
        disabled={eligibleCount === 0 || busy === 'apply'}
        onclick={() => (confirmCleanup = true)}
      >
        Nettoyer maintenant
      </button>
    {/if}
  </div>

  {#if report && report.dryRun}
    <p class="vr-report">
      {report.eligibleSessionIds.length} prise(s) éligible(s) · {mega(report.estimatedReclaimBytes)}
      libérables · {report.skippedActiveIds.length} active(s) ignorée(s)
    </p>
  {/if}
  {#if notice}<p class="vr-notice">{notice}</p>{/if}
</div>

<style>
  .vr-root {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 10px;
    color: var(--text-primary);
    font-size: 0.8rem;
  }
  .vr-kpis {
    display: flex;
    flex-wrap: wrap;
    gap: 16px;
  }
  .vr-kpis div {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .vr-kpis strong {
    font-size: 1rem;
    font-variant-numeric: tabular-nums;
  }
  .vr-modes {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .vr-choice {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    padding: 8px 10px;
    border: 1px solid var(--separator);
    border-radius: var(--radius-sm);
    background: var(--bg-panel);
    cursor: pointer;
  }
  .vr-choice.active {
    border-color: var(--accent);
    background: var(--bg-surface-hover);
  }
  .vr-choice span {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .vr-choice em {
    color: var(--text-muted);
    font-style: normal;
    font-size: 0.72rem;
  }
  .vr-row {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 12px;
  }
  .vr-row label {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 0.75rem;
    color: var(--text-secondary);
  }
  .vr-row select {
    background: var(--bg-panel);
    color: var(--text-primary);
    border: 1px solid var(--separator);
    border-radius: var(--radius-sm);
    padding: 4px 8px;
    font-size: 0.78rem;
  }
  .vr-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .vr-actions button {
    border: 1px solid var(--separator);
    background: var(--bg-panel);
    color: var(--text-primary);
    border-radius: var(--radius-sm);
    padding: 5px 12px;
    font-size: 0.78rem;
    cursor: pointer;
  }
  .vr-actions button.vr-primary {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--bg-surface);
  }
  .vr-actions button.vr-danger {
    border-color: var(--error);
    color: var(--error);
  }
  .vr-actions button:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  .vr-confirm {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    color: var(--warning);
    font-size: 0.76rem;
  }
  .vr-report {
    margin: 0;
    color: var(--text-secondary);
    font-size: 0.76rem;
  }
  .vr-notice {
    margin: 0;
    color: var(--accent);
    font-size: 0.76rem;
  }
</style>
