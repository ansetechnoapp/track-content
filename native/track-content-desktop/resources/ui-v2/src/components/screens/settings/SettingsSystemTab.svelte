<script lang="ts">
  import { app } from '../../../lib/state.svelte';
  import { settingsStore } from '../../../lib/settings.svelte';

  const project = $derived(app.data?.activeProject);
  const dataDir = $derived(app.data?.app.dataDir ?? '');
  const version = $derived(app.data?.app.version ?? '—');
</script>

<div class="panel-card">
  <div class="panel-eyebrow">Projet</div>
  <h2 class="panel-h2">Projet actif</h2>

  <div class="project-title">{project?.title || 'Aucun projet actif'}</div>

  <div class="id-list">
    <div class="id-row">
      <span class="k">projectId</span>
      <span class="v mono">{project?.projectId || '—'}</span>
      {#if project?.projectId}
        <button
          type="button"
          class="btn"
          onclick={() => void settingsStore.copyText('projectId', project.projectId)}
        >
          Copier
        </button>
      {/if}
    </div>
    <div class="id-row">
      <span class="k">draftId CapCut</span>
      <span class="v mono">{project?.draftId || '—'}</span>
      {#if project?.draftId}
        <button
          type="button"
          class="btn"
          onclick={() => void settingsStore.copyText('draftId CapCut', project.draftId)}
        >
          Copier
        </button>
      {/if}
    </div>
  </div>
</div>

<div class="panel-card">
  <div class="panel-eyebrow">Système</div>
  <h2 class="panel-h2">Stockage local & à propos</h2>

  <div class="id-list">
    <div class="id-row">
      <span class="k">Dossier des données locales</span>
      <span class="v mono">{dataDir || '—'}</span>
      <div class="btn-row" style="margin-top:0;">
        {#if dataDir}
          <button
            type="button"
            class="btn"
            onclick={() => void settingsStore.copyText('Chemin des données locales', dataDir)}
          >
            Copier le chemin
          </button>
        {/if}
        <button type="button" class="btn" onclick={() => app.openDataDir()}>
          Ouvrir dans l’Explorateur
        </button>
      </div>
    </div>

    <div class="id-row">
      <span class="k">Version de l’application</span>
      <span class="v mono">Track Content Desktop · v{version}</span>
    </div>
    <div class="id-row">
      <span class="k">Mode UI</span>
      <span class="v mono">v2 (WebView2 + Svelte 5)</span>
    </div>
    <div class="id-row">
      <span class="k">Sauvegarde egui</span>
      <span class="v mono">
        {app.data?.app.backupBranch ?? '—'} ({app.data?.app.backupCommit ?? '—'})
      </span>
    </div>
  </div>
</div>

<style>
  .project-title {
    font-size: 15px;
    font-weight: 600;
    margin-bottom: 10px;
  }
  .id-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .id-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 8px 0;
    border-top: 1px solid var(--border, rgba(148, 163, 184, 0.14));
    flex-wrap: wrap;
    font-size: 12px;
  }
  .k {
    color: var(--text-muted, #94a3b8);
    min-width: 160px;
  }
  .v {
    flex: 1;
    word-break: break-all;
  }
  .btn-row {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
</style>
