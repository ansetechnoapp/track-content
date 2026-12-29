<script lang="ts">
  import { app } from '../../../lib/state.svelte';
  import { settingsStore } from '../../../lib/settings.svelte';
  import PlannerReviewPolicyBar from '../../planner/PlannerReviewPolicyBar.svelte';

  const intervalMin = $derived(
    Math.max(1, Math.round(settingsStore.savedDriveConfig.auto_sync_interval_secs / 60)),
  );
  const project = $derived(app.data?.activeProject);
</script>

<div class="overview-grid">
  <div class="panel-card">
    <div class="card-head">
      <div>
        <div class="panel-eyebrow">Autopilote</div>
        <h3 class="panel-title">Cadence de revue agent</h3>
      </div>
    </div>
    <PlannerReviewPolicyBar scope="global" />
  </div>
  <div class="panel-card">
    <div class="card-head">
      <div>
        <div class="panel-eyebrow">Cloud & Gemini</div>
        <h2 class="panel-h2">Pont de montage Gemini</h2>
      </div>
      <span
        class="badge"
        class:ok={settingsStore.driveReady}
        class:warn={!settingsStore.driveReady}
      >
        {settingsStore.driveBusy
          ? 'Actualisation…'
          : settingsStore.driveReady
            ? 'Connecté'
            : 'À configurer'}
      </span>
    </div>

    <div class="kv-list">
      <div class="kv-row">
        <span class="k">Moteur</span>
        <span class="v">
          {settingsStore.savedDriveConfig.backend === 'desktop_folder'
            ? 'Drive Desktop'
            : 'API Google Drive v3'}
        </span>
      </div>
      <div class="kv-row">
        <span class="k">Compte / État</span>
        <span class="v">
          {settingsStore.driveAccountEmail ?? settingsStore.detection.summary}
        </span>
      </div>
      <div class="kv-row">
        <span class="k">Propositions en attente</span>
        <span class="v">{settingsStore.driveProposals.length}</span>
      </div>
      {#if settingsStore.lastAutoSyncSummary}
        <div class="kv-row">
          <span class="k">Dernier résumé</span>
          <span class="v">{settingsStore.lastAutoSyncSummary}</span>
        </div>
      {/if}
    </div>

    <label class="toggle-row">
      <span>Préférence synchro Drive ({intervalMin} min · déclenchement manuel)</span>
      <input
        type="checkbox"
        checked={settingsStore.savedDriveConfig.auto_sync_enabled}
        disabled={settingsStore.driveBusy}
        onchange={(e) =>
          void settingsStore.toggleAutoSync((e.currentTarget as HTMLInputElement).checked)}
      />
    </label>

    <div class="btn-row">
      <button
        type="button"
        class="btn primary"
        onclick={() => settingsStore.setTab('google_drive')}
      >
        Gérer le pont Cloud
      </button>
      <button
        type="button"
        class="btn"
        onclick={() => settingsStore.setTab('connections')}
      >
        Connexions & Clés API
      </button>
      <button
        type="button"
        class="btn"
        disabled={settingsStore.driveBusy}
        onclick={() => void settingsStore.syncNow()}
      >
        Actualiser maintenant
      </button>
      <button
        type="button"
        class="btn"
        disabled={settingsStore.driveBusy}
        onclick={() => void settingsStore.probe()}
      >
        Tester
      </button>
    </div>
  </div>

  <div class="panel-card">
    <div class="card-head">
      <div>
        <div class="panel-eyebrow">Interface</div>
        <h2 class="panel-h2">Apparence & interface</h2>
      </div>
    </div>

    <div class="setting-block">
      <div class="setting-label">Thème</div>
      <div class="seg-group">
        {#each [
          { id: 'light', label: 'Clair' },
          { id: 'dark', label: 'Sombre' },
          { id: 'auto', label: 'Auto' },
        ] as opt}
          <button
            type="button"
            class="seg-item"
            class:active={app.data?.settings.appearance === opt.id}
            onclick={() => {
              void app.setAppearance(opt.id as 'light' | 'dark' | 'auto');
              settingsStore.setSettingsFeedback(`Thème : ${opt.label}`);
            }}
          >
            {opt.label}
          </button>
        {/each}
      </div>
    </div>

    <div class="setting-block">
      <div class="setting-label">Densité</div>
      <div class="seg-group">
        {#each [
          { id: 'standard', label: 'Standard' },
          { id: 'compact', label: 'Compact' },
        ] as opt}
          <button
            type="button"
            class="seg-item"
            class:active={app.data?.settings.density === opt.id}
            onclick={() => {
              void app.setDensity(opt.id as 'standard' | 'compact');
              settingsStore.setSettingsFeedback(`Densité : ${opt.label}`);
            }}
          >
            {opt.label}
          </button>
        {/each}
      </div>
    </div>

    <label class="toggle-row">
      <span>Afficher le panneau commun</span>
      <input
        type="checkbox"
        checked={app.workPanelVisible}
        onchange={() => {
          app.toggleWorkPanel();
          settingsStore.setLayoutFeedback(
            app.workPanelVisible
              ? 'Panneau commun affiché.'
              : 'Panneau commun masqué.',
          );
        }}
      />
    </label>

    <div class="btn-row">
      <button
        type="button"
        class="btn"
        onclick={() => settingsStore.setTab('appearance')}
      >
        Tous les réglages d’interface
      </button>
    </div>
  </div>
</div>

<div class="panel-card">
  <div class="card-head">
    <div>
      <div class="panel-eyebrow">Poste local</div>
      <h2 class="panel-h2">Projet actif & environnement local</h2>
    </div>
    <button
      type="button"
      class="btn"
      onclick={() => settingsStore.setTab('system')}
    >
      Détails système
    </button>
  </div>

  <div class="project-row">
    <div class="project-title">{project?.title || 'Aucun projet actif'}</div>
    <div class="pills">
      {#if project?.projectId}
        <button
          type="button"
          class="pill mono"
          title="Copier projectId"
          onclick={() => void settingsStore.copyText('projectId', project.projectId)}
        >
          projectId: {project.projectId}
        </button>
      {/if}
      {#if project?.draftId}
        <button
          type="button"
          class="pill mono"
          title="Copier draftId CapCut"
          onclick={() => void settingsStore.copyText('draftId', project.draftId)}
        >
          draftId: {project.draftId}
        </button>
      {/if}
    </div>
  </div>

  <div class="data-dir-row">
    <span class="k">Données locales :</span>
    <span class="mono path">{app.data?.app.dataDir ?? '—'}</span>
    <button type="button" class="btn" onclick={() => app.openDataDir()}>
      Ouvrir le dossier
    </button>
  </div>
</div>

<style>
  .overview-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
    gap: 14px;
  }
  .card-head {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 12px;
    margin-bottom: 12px;
  }
  .badge {
    font-size: 11px;
    font-weight: 600;
    padding: 3px 9px;
    border-radius: 999px;
    background: var(--bg-surface);
    color: var(--text-secondary);
  }
  .badge.ok {
    background: var(--success-soft);
    color: var(--success);
  }
  .badge.warn {
    background: var(--warning-soft);
    color: var(--warning);
  }
  .kv-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-bottom: 12px;
  }
  .kv-row {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    font-size: 12px;
  }
  .k {
    color: var(--text-muted);
  }
  .v {
    text-align: right;
    word-break: break-word;
  }
  .toggle-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    padding: 8px 0;
    font-size: 13px;
    cursor: pointer;
    border-top: 1px solid var(--separator);
  }
  .btn-row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 10px;
  }
  .setting-block {
    margin-bottom: 10px;
  }
  .setting-label {
    font-size: 12px;
    color: var(--text-muted);
    margin-bottom: 6px;
  }
  .seg-group {
    display: inline-flex;
    border: 1px solid var(--separator);
    border-radius: 8px;
    overflow: hidden;
  }
  .seg-item {
    padding: 6px 12px;
    font-size: 12px;
    background: transparent;
    color: inherit;
    border: none;
    cursor: pointer;
  }
  .seg-item.active {
    background: var(--accent);
    color: var(--accent-fg);
  }
  .project-row {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-bottom: 12px;
  }
  .project-title {
    font-size: 15px;
    font-weight: 600;
  }
  .pills {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .pill {
    font-size: 11px;
    padding: 4px 10px;
    border-radius: 999px;
    border: 1px solid var(--separator);
    background: var(--bg-surface);
    color: inherit;
    cursor: pointer;
  }
  .pill:hover {
    border-color: var(--accent);
  }
  .data-dir-row {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
    font-size: 12px;
    padding-top: 10px;
    border-top: 1px solid var(--separator);
  }
  .path {
    flex: 1;
    min-width: 180px;
    word-break: break-all;
  }
</style>
