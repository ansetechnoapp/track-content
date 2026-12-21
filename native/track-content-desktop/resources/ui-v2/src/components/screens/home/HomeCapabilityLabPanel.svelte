<script lang="ts">
  import { untrack } from 'svelte';
  import { app } from '../../../lib/state.svelte';
  import {
    capabilityLab,
    type CapabilityBenchmark,
    type GapStatus,
    type SoftwareGap,
  } from '../../../lib/capabilityLab.svelte';
  import { workspaceHub } from '../../../lib/workspaceHub.svelte';
  import HomeTechWatchTab from './HomeTechWatchTab.svelte';

  const layers = ['rust', 'webgl', 'cli', 'ui', 'audio', 'assets', 'workflow'];
  const statuses: Array<{ value: SoftwareGap['status']; label: string }> = [
    { value: 'open', label: 'Ouvert' },
    { value: 'planned', label: 'Planifié' },
    { value: 'resolved', label: 'Résolu' },
    { value: 'wont_fix', label: 'Non retenu' },
  ];

  let activeTab = $state<'benchmarks' | 'tech_watch'>('benchmarks');
  let newGapOpen = $state(false);
  let title = $state('');
  let layer = $state('workflow');
  let severity = $state('medium');
  let referenceTimecode = $state('');
  let symptom = $state('');
  let proposedSolution = $state('');
  let savingGap = $state(false);

  $effect(() => {
    const channelId = workspaceHub.activeChannel?.channelId;
    if (channelId) {
      untrack(() => {
        void capabilityLab.loadAll().catch(() => undefined);
      });
    }
  });

  async function addGap(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (!title.trim() || !symptom.trim()) return;
    savingGap = true;
    try {
      await capabilityLab.createGap({
        title: title.trim(),
        layer,
        severity,
        reference_timecode: referenceTimecode.trim(),
        evidence_path: '',
        symptom: symptom.trim(),
        proposed_solution: proposedSolution.trim(),
      });
      title = '';
      referenceTimecode = '';
      symptom = '';
      proposedSolution = '';
      newGapOpen = false;
      capabilityLab.notice = 'Manque ajouté au backlog logiciel.';
    } catch (error) {
      app.notify('error', error instanceof Error ? error.message : String(error));
    } finally {
      savingGap = false;
    }
  }

  async function changeGapStatus(gapId: string, status: string): Promise<void> {
    try {
      await capabilityLab.updateGap(gapId, { status });
    } catch (error) {
      app.notify('error', error instanceof Error ? error.message : String(error));
    }
  }

  async function copyBacklog(): Promise<void> {
    try {
      const markdown = await capabilityLab.exportBacklog();
      await navigator.clipboard.writeText(markdown);
      app.notify('success', 'Backlog Markdown copié dans le presse-papiers.');
    } catch (error) {
      app.notify('error', error instanceof Error ? error.message : String(error));
    }
  }

  function openComparison(benchmark: CapabilityBenchmark): void {
    app.openStudioView('reference_comparison');
    app.notify('info', `Ouvre le benchmark « ${benchmark.title} » dans Comparaison.`);
  }
</script>

<section class="capability-panel" aria-labelledby="capability-panel-title">
  <header class="panel-heading">
    <div>
      <div class="eyebrow">BANC DE TEST · {capabilityLab.summary?.channelName || workspaceHub.activeChannel?.name || 'Niche active'}</div>
      <h2 id="capability-panel-title">Capability Lab &amp; Manques Logiciel</h2>
    </div>
    <button class="btn small" disabled={capabilityLab.loading} onclick={() => void capabilityLab.loadAll().catch(() => undefined)}>
      {capabilityLab.loading ? 'Actualisation…' : 'Actualiser'}
    </button>
  </header>

  {#if capabilityLab.error}
    <p class="panel-error" role="alert">{capabilityLab.error}</p>
  {/if}
  {#if capabilityLab.notice}
    <p class="panel-notice" role="status">{capabilityLab.notice}</p>
  {/if}

  <div class="lab-subtabs" role="tablist" aria-label="Sections Capability Lab">
    <button
      type="button"
      class="lab-subtab"
      class:active={activeTab === 'benchmarks'}
      onclick={() => (activeTab = 'benchmarks')}
    >
      Benchmarks &amp; Manques
    </button>
    <button
      type="button"
      class="lab-subtab"
      class:active={activeTab === 'tech_watch'}
      onclick={() => (activeTab = 'tech_watch')}
    >
      Veille Tech
      {#if (capabilityLab.summary?.newTechWatchCount ?? 0) > 0}
        <span class="tw-badge">{capabilityLab.summary?.newTechWatchCount}</span>
      {/if}
    </button>
  </div>

  {#if activeTab === 'tech_watch'}
    <HomeTechWatchTab />
  {:else}
  <div class="lab-kpis">
    <article><span>Blueprints</span><strong>{capabilityLab.summary?.blueprintCount ?? 0}</strong></article>
    <article><span>Maîtrisés</span><strong>{capabilityLab.summary?.masteredCount ?? 0}</strong></article>
    <article><span>Fragiles</span><strong>{capabilityLab.summary?.fragileCount ?? 0}</strong></article>
    <article class:critical={(capabilityLab.summary?.criticalGapCount ?? 0) > 0}>
      <span>Manques ouverts</span>
      <strong>{capabilityLab.summary?.openGapCount ?? 0}</strong>
      {#if (capabilityLab.summary?.criticalGapCount ?? 0) > 0}
        <small>{capabilityLab.summary?.criticalGapCount} critique(s)</small>
      {/if}
    </article>
  </div>

  <div class="lab-actions">
    <label>Statut
      <select bind:value={capabilityLab.filterGapStatus}>
        <option value="open">Ouverts</option>
        <option value="planned">Planifiés</option>
        <option value="resolved">Résolus</option>
        <option value="all">Tous</option>
      </select>
    </label>
    <label>Couche
      <select bind:value={capabilityLab.filterGapLayer}>
        <option value="">Toutes</option>
        {#each layers as item (item)}<option value={item}>{item}</option>{/each}
      </select>
    </label>
    <button class="btn primary" onclick={() => void copyBacklog()}>Copier le backlog Markdown</button>
    <button class="btn" aria-expanded={newGapOpen} onclick={() => (newGapOpen = !newGapOpen)}>
      {newGapOpen ? 'Annuler' : '+ Nouveau manque logiciel'}
    </button>
  </div>

  {#if newGapOpen}
    <form class="new-gap" onsubmit={addGap}>
      <label>Titre<input maxlength="500" bind:value={title} required /></label>
      <label>Couche
        <select bind:value={layer}>
          {#each layers as item (item)}<option value={item}>{item}</option>{/each}
        </select>
      </label>
      <label>Sévérité
        <select bind:value={severity}>
          <option value="critical">Critique</option>
          <option value="high">Haute</option>
          <option value="medium">Moyenne</option>
          <option value="low">Basse</option>
        </select>
      </label>
      <label>Timecode référence<input maxlength="128" bind:value={referenceTimecode} placeholder="00:12" /></label>
      <label class="wide">Symptôme observé<textarea rows="2" maxlength="4000" bind:value={symptom} required></textarea></label>
      <label class="wide">Piste d'amélioration<textarea rows="2" maxlength="4000" bind:value={proposedSolution}></textarea></label>
      <button class="btn primary" type="submit" disabled={savingGap || capabilityLab.busy || workspaceHub.locked}>
        {savingGap ? 'Ajout…' : 'Ajouter au backlog logiciel'}
      </button>
    </form>
  {/if}

  <div class="lab-columns">
    <section class="lab-list">
      <h3>Benchmarks récents</h3>
      {#if capabilityLab.benchmarks.length}
        {#each capabilityLab.benchmarks.slice(0, 6) as benchmark (benchmark.benchmarkId)}
          <article class="benchmark-row">
            <div class="row-main">
              <strong>{benchmark.title}</strong>
              <span>{benchmark.segmentStartSec}s–{benchmark.segmentEndSec}s · {benchmark.targetCapability || 'capacité à préciser'}</span>
            </div>
            <div class="row-meta">
              <span class="verdict" class:mastered={benchmark.verdict === 'mastered'} class:fragile={benchmark.verdict === 'fragile'} class:missing={benchmark.verdict === 'missing_gap'}>
                {benchmark.verdict === 'mastered' ? 'Maîtrisé' : benchmark.verdict === 'fragile' ? 'Fragile' : benchmark.verdict === 'missing_gap' ? 'Manque' : 'En attente'}
              </span>
              <span>Score {benchmark.scoreOverall ?? '—'}</span>
              <button class="btn small" onclick={() => openComparison(benchmark)}>Ouvrir Comparaison</button>
            </div>
          </article>
        {/each}
      {:else}
        <p class="empty">Aucun benchmark dans cette niche.</p>
      {/if}
    </section>

    <section class="lab-list">
      <h3>Manques logiciel</h3>
      {#if capabilityLab.filteredGaps.length}
        {#each capabilityLab.filteredGaps as gap (gap.gapId)}
          <article class="gap-row" class:critical={gap.severity === 'critical'}>
            <div class="row-main">
              <strong>{gap.title}</strong>
              <span>{gap.layer} · {gap.referenceTimecode || 'timecode non renseigné'} · {gap.proposedSolution || gap.symptom}</span>
            </div>
            <div class="row-meta">
              <span class:critical-text={gap.severity === 'critical'}>{gap.severity}</span>
              <select aria-label={`Statut de ${gap.title}`} value={gap.status} disabled={workspaceHub.locked || capabilityLab.busy} onchange={(event) => void changeGapStatus(gap.gapId, event.currentTarget.value)}>
                {#each statuses as status (status.value)}<option value={status.value}>{status.label}</option>{/each}
              </select>
            </div>
          </article>
        {/each}
      {:else}
        <p class="empty">Aucun manque ne correspond aux filtres.</p>
      {/if}
    </section>
  </div>
  {/if}
</section>

<style>
  .capability-panel { display:flex; flex-direction:column; gap:12px; margin-top:12px; padding:14px; border:1px solid var(--border-subtle); border-radius:var(--radius-panel); background:var(--bg-panel); box-shadow:var(--shadow-island); }
  .panel-heading,.lab-actions,.row-meta { display:flex; align-items:center; gap:8px; flex-wrap:wrap; }
  .panel-heading { justify-content:space-between; }
  .eyebrow { color:var(--text-muted); font-size:10px; font-weight:700; letter-spacing:.08em; }
  h2,h3,p { margin:0; }
  h2 { margin-top:3px; font-size:15px; }
  h3 { margin-bottom:8px; font-size:12px; }
  .lab-subtabs { display:flex; align-items:center; gap:6px; border-bottom:1px solid var(--border-subtle); padding-bottom:8px; }
  .lab-subtab { display:inline-flex; align-items:center; gap:6px; padding:5px 10px; border:1px solid var(--border-subtle); border-radius:var(--radius-sm); background:var(--bg-surface); color:var(--text-secondary); font-size:12px; cursor:pointer; }
  .lab-subtab.active { border-color:var(--accent); color:var(--text-primary); font-weight:600; }
  .tw-badge { display:inline-flex; align-items:center; justify-content:center; min-width:18px; height:18px; padding:0 5px; border-radius:var(--radius-pill); background:var(--accent); color:var(--bg-app); font-size:10px; font-weight:700; }
  .lab-kpis { display:grid; grid-template-columns:repeat(4,minmax(0,1fr)); gap:8px; }
  .lab-kpis article,.lab-list { min-width:0; padding:10px; border:1px solid var(--border-subtle); border-radius:var(--radius-sm); background:var(--bg-surface); }
  .lab-kpis article { display:flex; flex-direction:column; gap:4px; color:var(--text-secondary); font-size:11px; }
  .lab-kpis strong { color:var(--text-primary); font-size:20px; font-variant-numeric:tabular-nums; }
  .lab-kpis .critical { border-color:var(--error); }
  .lab-kpis .critical strong,.lab-kpis small,.critical-text { color:var(--error); }
  .lab-actions label,.new-gap label { display:flex; flex-direction:column; gap:4px; color:var(--text-secondary); font-size:10px; }
  select,input,textarea { min-width:0; border:1px solid var(--border); border-radius:var(--radius-sm); padding:6px 8px; background:var(--bg-app); color:var(--text-primary); font:inherit; }
  .new-gap { display:grid; grid-template-columns:repeat(4,minmax(0,1fr)); gap:8px; padding:10px; border:1px solid var(--border-subtle); border-radius:var(--radius-sm); background:var(--bg-surface); }
  .new-gap .wide { grid-column:span 2; }
  .lab-columns { display:grid; grid-template-columns:repeat(2,minmax(0,1fr)); gap:10px; }
  .lab-list { display:flex; flex-direction:column; gap:7px; }
  .benchmark-row,.gap-row { display:flex; align-items:center; justify-content:space-between; gap:10px; padding:8px; border-radius:var(--radius-sm); background:var(--bg-panel); }
  .gap-row.critical { box-shadow:inset 2px 0 var(--error); }
  .row-main { display:flex; flex-direction:column; gap:3px; min-width:0; }
  .row-main strong { overflow:hidden; text-overflow:ellipsis; white-space:nowrap; font-size:11px; }
  .row-main span,.row-meta { color:var(--text-muted); font-size:10px; }
  .row-meta { justify-content:flex-end; flex-shrink:0; }
  .verdict { padding:2px 6px; border-radius:var(--radius-pill); background:var(--bg-subtle); color:var(--text-secondary); }
  .verdict.mastered { background:var(--success-soft); color:var(--success); }
  .verdict.fragile { background:var(--warning-soft); color:var(--warning); }
  .verdict.missing { background:var(--error-soft); color:var(--error); }
  .empty,.panel-notice { color:var(--text-muted); font-size:11px; }
  .panel-notice { color:var(--success); }
  .panel-error { color:var(--error); font-size:11px; }
  button:disabled,select:disabled { opacity:.55; cursor:not-allowed; }
  @media (max-width:1000px) { .lab-columns { grid-template-columns:1fr; } }
  @media (max-width:650px) { .lab-kpis { grid-template-columns:repeat(2,minmax(0,1fr)); } .new-gap { grid-template-columns:repeat(2,minmax(0,1fr)); } .new-gap .wide { grid-column:span 2; } .benchmark-row,.gap-row { align-items:flex-start; flex-direction:column; } .row-meta { justify-content:flex-start; } }
</style>
