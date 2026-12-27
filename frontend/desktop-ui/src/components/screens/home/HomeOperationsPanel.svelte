<script lang="ts">
  import { app } from '../../../lib/state.svelte';
  import { homeStore } from '../../../lib/home.svelte';
  import type {
    HomeArtifactDetail,
    HomeOperationDetail,
    HomePlanSummary,
    HomeScriptRun,
    HomeUnifiedHistoryRow,
  } from '../../../lib/types';

  const summary = $derived(app.homeSummary);
  const projectId = $derived(app.activeProject.projectId);

  const allRows = $derived.by<HomeUnifiedHistoryRow[]>(() => {
    const rows: HomeUnifiedHistoryRow[] = [];
    for (const plan of summary?.planRuns ?? []) {
      rows.push({
        source: 'plan',
        key: `plan:${plan.run_id}`,
        recordId: plan.run_id,
        title: `${plan.title} · ${plan.recipe}`,
        detail: `Plan natif · ${plan.run_id}`,
        status: plan.status,
        timestampMs: plan.updated_at_ms ?? plan.created_at_ms ?? 0,
        raw: plan,
      });
    }
    for (const script of summary?.scriptRuns ?? []) {
      const id = script.runId ?? script.scriptId ?? '';
      const ts = script.startedAt ? Date.parse(script.startedAt) || 0 : 0;
      rows.push({
        source: 'script',
        key: `script:${id}`,
        recordId: id,
        title: script.scriptId ?? 'Script agent',
        detail: `Script agent · ${id}`,
        status: script.status ?? 'unknown',
        timestampMs: ts,
        raw: script,
      });
    }
    for (const op of summary?.operations ?? []) {
      const ts = op.created_at_ms ?? (op.updated_at ? Date.parse(op.updated_at) || 0 : 0);
      rows.push({
        source: 'operation',
        key: `operation:${op.operation_id}`,
        recordId: op.operation_id,
        title: op.tool_id,
        detail: op.summary || `Opération · ${op.operation_id}`,
        status: op.status,
        timestampMs: ts,
        raw: op,
      });
    }
    for (const art of summary?.artifacts ?? []) {
      rows.push({
        source: 'artifact',
        key: `artifact:${art.artifact_id}`,
        recordId: art.artifact_id,
        title: art.label || art.artifact_id,
        detail: `${art.kind ?? 'artefact'} · ${art.mime_type ?? ''}`.trim(),
        status: 'ready',
        timestampMs: art.created_at_ms ?? 0,
        raw: art,
      });
    }
    rows.sort((a, b) => b.timestampMs - a.timestampMs);
    return rows;
  });

  const availableStatuses = $derived.by(() => {
    const set = new Set<string>();
    for (const row of allRows) {
      if (row.status) set.add(row.status);
    }
    return Array.from(set).sort();
  });

  const filteredRows = $derived.by(() => {
    const q = homeStore.operationsSearch.trim().toLowerCase();
    return allRows.filter((row) => {
      if (homeStore.operationsSource !== 'all' && row.source !== homeStore.operationsSource) {
        return false;
      }
      if (homeStore.operationsStatus !== 'all' && row.status !== homeStore.operationsStatus) {
        return false;
      }
      if (!q) return true;
      return (
        row.title.toLowerCase().includes(q) ||
        row.detail.toLowerCase().includes(q) ||
        row.recordId.toLowerCase().includes(q) ||
        row.status.toLowerCase().includes(q)
      );
    });
  });

  const selectedRow = $derived(
    filteredRows.find((r) => r.key === homeStore.operationsSelection) ?? filteredRows[0] ?? null,
  );

  function sourceBadge(source: HomeUnifiedHistoryRow['source']): string {
    switch (source) {
      case 'plan':
        return 'Plan natif';
      case 'script':
        return 'Script agent';
      case 'operation':
        return 'Opération';
      case 'artifact':
        return 'Artefact';
    }
  }

  function selectRow(row: HomeUnifiedHistoryRow): void {
    homeStore.operationsSelection = row.key;
    homeStore.clearPreview();
  }
</script>

<section class="home-panel home-operations-panel">
  <div class="home-subblock-head">
    <div>
      <div class="panel-eyebrow">JOURNAL UNIFIÉ</div>
      <h2 class="panel-h2">Opérations et résultats</h2>
    </div>
    <button class="btn sm" onclick={() => void app.refreshHomeSummary()}>Actualiser</button>
  </div>

  <div class="home-scope-box">
    <strong>Portée des données :</strong>
    {#if projectId}
      <span>Projet actif <code>{projectId}</code></span>
    {:else}
      <span>Aucun projet actif sélectionné</span>
    {/if}
  </div>

  <div class="home-filters-bar">
    <input
      class="input"
      type="text"
      placeholder="projet, recette, script ou identifiant…"
      bind:value={homeStore.operationsSearch}
    />
    <select class="select" bind:value={homeStore.operationsSource}>
      <option value="all">Tout</option>
      <option value="plan">Plans natifs</option>
      <option value="script">Scripts agents</option>
      <option value="operation">Opérations</option>
      <option value="artifact">Artefacts</option>
    </select>
    <select class="select" bind:value={homeStore.operationsStatus}>
      <option value="all">Tous</option>
      {#each availableStatuses as st (st)}
        <option value={st}>{st}</option>
      {/each}
    </select>
  </div>

  <div class="home-sub-meta">
    {filteredRows.length} entrée(s) affichée(s) · {summary?.planRuns?.length ?? 0} plan(s) natif(s) · {summary?.scriptRuns?.length ?? 0} script(s) dans le périmètre actif
  </div>

  <div class="home-split-master-detail">
    <div class="home-journal-col">
      <div class="panel-eyebrow">JOURNAL</div>
      {#if filteredRows.length === 0}
        <div class="empty-box">Aucune entrée ne correspond aux filtres.</div>
      {:else}
        <div class="home-journal-list">
          {#each filteredRows as row (row.key)}
            <button
              class="home-journal-item"
              class:selected={selectedRow?.key === row.key}
              onclick={() => selectRow(row)}
            >
              <div class="home-mini-main">
                <span class="badge">{sourceBadge(row.source)}</span>
                <span class="badge">{row.status}</span>
              </div>
              <div class="home-journal-title">{row.title}</div>
              <div class="home-journal-detail">{row.detail}</div>
            </button>
          {/each}
        </div>
      {/if}
    </div>

    <div class="home-inspector-col">
      <div class="panel-eyebrow">INSPECTEUR</div>
      {#if !selectedRow}
        <div class="empty-box">Sélectionne une entrée du journal pour inspecter ses détails.</div>
      {:else if selectedRow.source === 'plan'}
        {@const plan = selectedRow.raw as HomePlanSummary}
        <div class="home-inspector-body">
          <h3 class="home-h3">{plan.title}</h3>
          <div class="home-sub-meta">{plan.run_id} · {plan.recipe} · {plan.status}</div>
          <button class="btn primary" onclick={() => app.openScreen('production')}>Ouvrir le plan</button>
        </div>
      {:else if selectedRow.source === 'script'}
        {@const script = selectedRow.raw as HomeScriptRun}
        <div class="home-inspector-body">
          <h3 class="home-h3">{script.scriptId ?? 'Script agent'}</h3>
          <div class="home-sub-meta">{script.runId ?? ''} · {script.status ?? ''}</div>
          {#if script.error}
            <div class="home-err-box">{script.error}</div>
          {/if}
          {#if script.outputs}
            <pre class="home-pre">{JSON.stringify(script.outputs, null, 2)}</pre>
          {/if}
          {#if script.logs && script.logs.length > 0}
            <div class="home-inline-row">
              <button
                class="btn sm"
                onclick={() => void homeStore.copyText(script.logs!.slice(-100).join('\n'))}
              >
                Copier les journaux
              </button>
              <button class="btn sm" onclick={() => app.openScreen('agent_scripts')}>
                Ouvrir dans Scripts agents
              </button>
            </div>
            <pre class="home-pre">{script.logs.slice(-100).join('\n')}</pre>
          {:else}
            <button class="btn sm" onclick={() => app.openScreen('agent_scripts')}>
              Ouvrir dans Scripts agents
            </button>
          {/if}
        </div>
      {:else if selectedRow.source === 'operation'}
        {@const op = selectedRow.raw as HomeOperationDetail}
        <div class="home-inspector-body">
          <h3 class="home-h3">{op.tool_id}</h3>
          <div class="home-sub-meta">
            {op.operation_id} · {op.status}
            {#if op.draft_id} · draftId {op.draft_id}{/if}
            {#if op.duration_ms != null} · {op.duration_ms} ms{/if}
          </div>
          {#if op.error}
            <div class="home-err-box">{op.error}</div>
          {/if}
          {#if op.outputs}
            <button class="btn sm" onclick={() => void homeStore.copyText(JSON.stringify(op.outputs, null, 2))}>
              Copier les sorties JSON
            </button>
            <pre class="home-pre">{JSON.stringify(op.outputs, null, 2)}</pre>
          {/if}
          {#if op.inputs || op.settings}
            <details class="home-details">
              <summary>Entrées et réglages</summary>
              <pre class="home-pre">{JSON.stringify({ inputs: op.inputs, settings: op.settings }, null, 2)}</pre>
            </details>
          {/if}
        </div>
      {:else if selectedRow.source === 'artifact'}
        {@const art = selectedRow.raw as HomeArtifactDetail}
        <div class="home-inspector-body">
          <h3 class="home-h3">{art.label || art.artifact_id}</h3>
          <div class="home-sub-meta">
            {art.kind ?? 'artefact'} · {art.mime_type ?? '—'}
          </div>
          {#if art.sha256}
            <div class="home-sub-meta">SHA-256 : <code>{art.sha256}</code></div>
          {/if}
          {#if art.storage_ref}
            <div class="home-sub-meta"><code>{art.storage_ref}</code></div>
            <div class="home-inline-row" style="flex-wrap:wrap;">
              <button class="btn sm" onclick={() => void homeStore.copyText(art.storage_ref!)}>
                Copier la référence
              </button>
              <button class="btn sm" onclick={() => void homeStore.exportArtifact(art.storage_ref!, art.label)}>
                Enregistrer une copie…
              </button>
              <button class="btn sm" onclick={() => void homeStore.openArtifact(art.storage_ref!, false)}>
                Ouvrir
              </button>
              <button class="btn sm" onclick={() => void homeStore.openArtifact(art.storage_ref!, true)}>
                Afficher le dossier
              </button>
              <button
                class="btn sm primary"
                onclick={() => void homeStore.loadArtifactPreview(art.storage_ref!, art.mime_type, art.label)}
              >
                Aperçu intégré
              </button>
            </div>
          {/if}
          {#if art.prompt}
            <div class="home-sub-meta"><strong>Prompt enregistré :</strong> {art.prompt}</div>
          {/if}
        </div>
      {/if}
    </div>
  </div>

  {#if homeStore.previewError}
    <div class="home-err-box">{homeStore.previewError}</div>
  {/if}
  {#if homeStore.previewState}
    <div class="home-preview-box">
      <div class="home-subblock-head">
        <strong>Aperçu : {homeStore.previewState.label ?? 'Artefact'}</strong>
        <button class="btn sm" onclick={() => homeStore.clearPreview()}>Fermer</button>
      </div>
      {#if homeStore.previewState.kind === 'text'}
        <pre class="home-pre">{homeStore.previewState.text}</pre>
      {:else if homeStore.previewState.kind === 'image' && homeStore.previewState.mediaUrl}
        <img class="home-preview-media" src={homeStore.previewState.mediaUrl} alt={homeStore.previewState.label ?? 'Aperçu'} />
      {:else if homeStore.previewState.kind === 'video' && homeStore.previewState.mediaUrl}
        <!-- svelte-ignore a11y_media_has_caption -->
        <video class="home-preview-media" controls src={homeStore.previewState.mediaUrl}></video>
      {:else if homeStore.previewState.kind === 'audio' && homeStore.previewState.mediaUrl}
        <audio controls src={homeStore.previewState.mediaUrl}></audio>
      {/if}
    </div>
  {/if}
</section>
