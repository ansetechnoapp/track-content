<script lang="ts">
  import { untrack } from 'svelte';
  import { app } from '../../lib/state.svelte';
  import { comparison } from '../../lib/comparison.svelte';
  import { capabilityLab, type CapabilityBenchmark } from '../../lib/capabilityLab.svelte';
  import { workspaceHub } from '../../lib/workspaceHub.svelte';

  const layers = ['rust', 'webgl', 'cli', 'ui', 'audio', 'assets', 'workflow'];
  let benchmarkId = $state('');
  let verdict = $state<'mastered' | 'fragile' | 'missing_gap'>('mastered');
  let scoreVisual = $state('70');
  let scorePacing = $state('70');
  let scoreAudio = $state('70');
  let findings = $state('');
  let reusableAssetRef = $state('');
  let inlineGap = $state(false);
  let gapTitle = $state('');
  let gapLayer = $state('workflow');
  let gapSeverity = $state('medium');
  let referenceTimecode = $state('');
  let evidencePath = $state('');
  let symptom = $state('');
  let proposedSolution = $state('');
  let submitting = $state(false);

  $effect(() => {
    const channelId = workspaceHub.activeChannel?.channelId;
    if (channelId && capabilityLab.drawerOpen) {
      untrack(() => void capabilityLab.loadAll().catch(() => undefined));
    }
  });

  $effect(() => {
    const projectId = app.activeProject.projectId;
    const benchmarks = capabilityLab.benchmarks;
    const stillValid = benchmarks.some((benchmark) => benchmark.benchmarkId === benchmarkId);
    if (!stillValid) {
      const related = projectId
        ? benchmarks.find((benchmark) => benchmark.projectId === projectId)
        : undefined;
      benchmarkId = (related ?? benchmarks[0])?.benchmarkId ?? '';
    }
  });

  function selectedBenchmark(): CapabilityBenchmark | undefined {
    return capabilityLab.benchmarks.find((benchmark) => benchmark.benchmarkId === benchmarkId);
  }

  async function saveVerdict(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (!benchmarkId) return;
    submitting = true;
    try {
      await capabilityLab.evaluateBenchmark(benchmarkId, {
        verdict,
        score_visual: Number(scoreVisual),
        score_pacing: Number(scorePacing),
        score_audio: Number(scoreAudio),
        findings: findings.trim(),
        reusable_asset_ref: reusableAssetRef.trim(),
        ...(inlineGap && verdict !== 'mastered' && gapTitle.trim() && symptom.trim()
          ? {
              gap: {
                title: gapTitle.trim(),
                layer: gapLayer,
                severity: gapSeverity,
                reference_timecode: referenceTimecode.trim(),
                evidence_path: evidencePath.trim(),
                symptom: symptom.trim(),
                proposed_solution: proposedSolution.trim(),
              },
            }
          : {}),
      });
      capabilityLab.notice = 'Verdict du benchmark enregistré.';
      app.notify('success', capabilityLab.notice);
    } catch (error) {
      app.notify('error', error instanceof Error ? error.message : String(error));
    } finally {
      submitting = false;
    }
  }

  async function addSoftwareGap(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (!gapTitle.trim() || !symptom.trim()) return;
    submitting = true;
    try {
      const benchmark = selectedBenchmark();
      await capabilityLab.createGap({
        benchmark_id: benchmark?.benchmarkId,
        video_id: benchmark?.videoId ?? undefined,
        pattern_id: benchmark?.patternId ?? undefined,
        title: gapTitle.trim(),
        layer: gapLayer,
        severity: gapSeverity,
        reference_timecode: referenceTimecode.trim(),
        evidence_path: evidencePath.trim(),
        symptom: symptom.trim(),
        proposed_solution: proposedSolution.trim(),
      });
      gapTitle = '';
      symptom = '';
      proposedSolution = '';
      capabilityLab.notice = 'Manque ajouté au backlog logiciel.';
      app.notify('success', capabilityLab.notice);
    } catch (error) {
      app.notify('error', error instanceof Error ? error.message : String(error));
    } finally {
      submitting = false;
    }
  }

  $effect(() => {
    const folder = comparison.shareReceipt?.folder;
    if (folder && !evidencePath) evidencePath = folder;
  });
</script>

<aside class="gap-drawer" aria-label="Verdict de benchmark et manque logiciel">
  <header class="drawer-header">
    <div>
      <div class="eyebrow">COMPARAISON · CAPABILITY LAB</div>
      <h2>Verdict &amp; Manque</h2>
    </div>
    <button class="close" type="button" aria-label="Fermer le tiroir" onclick={() => (capabilityLab.drawerOpen = false)}>×</button>
  </header>

  {#if capabilityLab.error}<p class="error" role="alert">{capabilityLab.error}</p>{/if}
  {#if capabilityLab.notice}<p class="notice" role="status">{capabilityLab.notice}</p>{/if}

  <form class="drawer-section" onsubmit={saveVerdict}>
    <h3>Évaluer un Benchmark</h3>
    <label>Benchmark
      <select bind:value={benchmarkId} disabled={capabilityLab.loading || !capabilityLab.benchmarks.length}>
        {#each capabilityLab.benchmarks as benchmark (benchmark.benchmarkId)}
          <option value={benchmark.benchmarkId}>{benchmark.title}{benchmark.projectId === app.activeProject.projectId ? ' · Projet actif' : ''}</option>
        {/each}
      </select>
    </label>
    {#if selectedBenchmark()}
      <p class="reference">{selectedBenchmark()?.segmentStartSec}s–{selectedBenchmark()?.segmentEndSec}s · {selectedBenchmark()?.targetCapability || 'capacité à préciser'}</p>
    {/if}
    <label>Verdict
      <select bind:value={verdict}>
        <option value="mastered">Maîtrisé</option>
        <option value="fragile">Fragile</option>
        <option value="missing_gap">Manque logiciel</option>
      </select>
    </label>
    <div class="scores">
      <label>Visuel<input type="number" min="0" max="100" step="1" bind:value={scoreVisual} /></label>
      <label>Rythme<input type="number" min="0" max="100" step="1" bind:value={scorePacing} /></label>
      <label>Audio<input type="number" min="0" max="100" step="1" bind:value={scoreAudio} /></label>
    </div>
    <label>Constats<textarea rows="3" maxlength="8000" bind:value={findings}></textarea></label>
    <label>Asset/Template réutilisable<input maxlength="1000" bind:value={reusableAssetRef} /></label>
    {#if verdict !== 'mastered'}
      <label class="inline-gap"><input type="checkbox" bind:checked={inlineGap} /> Créer aussi un manque à partir du verdict</label>
    {/if}
    {#if inlineGap}
      <label>Titre du manque<input maxlength="500" bind:value={gapTitle} required /></label>
      <label>Symptôme observé<textarea rows="2" maxlength="4000" bind:value={symptom} required></textarea></label>
    {/if}
    <button class="action" type="submit" disabled={!benchmarkId || submitting || capabilityLab.busy || workspaceHub.locked}>
      Enregistrer le verdict
    </button>
  </form>

  <form class="drawer-section" onsubmit={addSoftwareGap}>
    <h3>Signaler un manque logiciel</h3>
    <label>Titre<input maxlength="500" bind:value={gapTitle} required /></label>
    <div class="form-pair">
      <label>Couche
        <select bind:value={gapLayer}>
          {#each layers as layer (layer)}<option value={layer}>{layer}</option>{/each}
        </select>
      </label>
      <label>Sévérité
        <select bind:value={gapSeverity}>
          <option value="critical">Critique</option>
          <option value="high">Haute</option>
          <option value="medium">Moyenne</option>
          <option value="low">Basse</option>
        </select>
      </label>
    </div>
    <div class="form-pair">
      <label>Timecode référence<input maxlength="128" bind:value={referenceTimecode} placeholder="00:12" /></label>
      <label>Preuve A/B<input maxlength="2000" bind:value={evidencePath} /></label>
    </div>
    <label>Symptôme observé<textarea rows="2" maxlength="4000" bind:value={symptom} required></textarea></label>
    <label>Piste d'amélioration<textarea rows="2" maxlength="4000" bind:value={proposedSolution}></textarea></label>
    <button class="action secondary" type="submit" disabled={submitting || capabilityLab.busy || workspaceHub.locked}>
      Ajouter au backlog logiciel
    </button>
  </form>
</aside>

<style>
  .gap-drawer { display:flex; flex-direction:column; gap:10px; height:100%; min-height:0; overflow:auto; padding:12px; border:1px solid var(--border-subtle); border-radius:var(--radius-panel); background:var(--bg-panel); }
  .drawer-header { display:flex; align-items:flex-start; justify-content:space-between; gap:8px; }
  .eyebrow { color:var(--text-muted); font-size:9px; font-weight:700; letter-spacing:.08em; }
  h2,h3,p { margin:0; }
  h2 { margin-top:3px; font-size:14px; }
  h3 { font-size:12px; }
  .drawer-section { display:flex; flex-direction:column; gap:8px; padding:10px; border:1px solid var(--border-subtle); border-radius:var(--radius-sm); background:var(--bg-surface); }
  label { display:flex; flex-direction:column; gap:4px; min-width:0; color:var(--text-secondary); font-size:10px; }
  input,select,textarea { width:100%; min-width:0; border:1px solid var(--border); border-radius:var(--radius-sm); padding:6px 7px; background:var(--bg-app); color:var(--text-primary); font:inherit; }
  textarea { resize:vertical; }
  .scores,.form-pair { display:grid; grid-template-columns:repeat(3,minmax(0,1fr)); gap:7px; }
  .form-pair { grid-template-columns:repeat(2,minmax(0,1fr)); }
  .inline-gap { flex-direction:row; align-items:center; }
  .inline-gap input { width:auto; }
  .action { border:1px solid var(--accent-stroke); border-radius:var(--radius-capsule); padding:7px 10px; background:var(--accent-soft); color:var(--accent); font:inherit; font-size:11px; font-weight:700; cursor:pointer; }
  .action.secondary { background:var(--bg-subtle); color:var(--text-primary); }
  .action:disabled { opacity:.5; cursor:not-allowed; }
  .close { border:0; background:transparent; color:var(--text-muted); font-size:20px; cursor:pointer; }
  .reference,.notice { color:var(--text-muted); font-size:10px; }
  .notice { color:var(--success); }
  .error { color:var(--error); font-size:10px; }
  input:focus-visible,select:focus-visible,textarea:focus-visible,button:focus-visible { outline:2px solid var(--accent); outline-offset:2px; }
</style>
