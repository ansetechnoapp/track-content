<script lang="ts">
  import { app } from '../../../lib/state.svelte';
  import { settingsStore } from '../../../lib/settings.svelte';

  let advancedOpen = $state(false);
  let advancedInitialized = $state(false);

  $effect(() => {
    if (!advancedInitialized) {
      advancedOpen = !settingsStore.driveReady;
      advancedInitialized = true;
    }
  });

  const intervalMin = $derived(
    Math.max(1, Math.min(60, Math.round(settingsStore.driveDraft.auto_sync_interval_secs / 60))),
  );

  function setIntervalMinutes(min: number) {
    const clamped = Math.max(1, Math.min(60, Math.round(min)));
    settingsStore.driveDraft.auto_sync_interval_secs = clamped * 60;
  }

  const SCOPE_TILES: Array<{
    key: 'export_editing_context' | 'export_contact_sheet' | 'include_documents' | 'generate_gemini_index';
    title: string;
    desc: string;
  }> = [
    {
      key: 'export_editing_context',
      title: 'Chronologies & audit de rythme',
      desc: 'Exporte les chronologies et métriques de montage pour Gemini.',
    },
    {
      key: 'export_contact_sheet',
      title: 'Planche-contact du chutier',
      desc: 'Génère un aperçu visuel des médias du projet.',
    },
    {
      key: 'include_documents',
      title: 'Scripts, notes & propositions',
      desc: 'Synchronise docs/ et les propositions Gemini.',
    },
    {
      key: 'generate_gemini_index',
      title: 'Guide _GEMINI_INDEX.md',
      desc: 'Maintient un index structuré à la racine du projet Drive.',
    },
  ];
</script>

{#if settingsStore.driveJobLabel}
  <div class="job-banner">
    <span class="spinner"></span>
    <span>{settingsStore.driveJobLabel}</span>
  </div>
{/if}

{#if settingsStore.driveFeedback}
  <div
    class="feedback-banner"
    class:ok={settingsStore.driveFeedback.ok}
    class:err={!settingsStore.driveFeedback.ok}
  >
    {settingsStore.driveFeedback.text}
  </div>
{/if}

<div class="panel-card">
  <div class="card-head">
    <div>
      <div class="panel-eyebrow">Authentification</div>
      <h2 class="panel-h2">Compte Google Drive (Pont Gemini)</h2>
    </div>
    <span
      class="badge"
      class:ok={settingsStore.detection.api_v3_token_present}
      class:warn={!settingsStore.detection.api_v3_token_present}
    >
      {settingsStore.detection.api_v3_token_present ? 'Connecté' : 'Non connecté'}
    </span>
  </div>

  {#if settingsStore.detection.api_v3_token_present}
    <p class="muted">
      {settingsStore.driveAccountEmail
        ? `Compte connecté : ${settingsStore.driveAccountEmail}`
        : settingsStore.detection.summary}
    </p>
    <div class="btn-row">
      <button
        type="button"
        class="btn primary"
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
      <button
        type="button"
        class="btn"
        disabled={settingsStore.driveBusy}
        onclick={() => void settingsStore.openOnDrive()}
      >
        Ouvrir sur Drive
      </button>
      <button
        type="button"
        class="btn"
        disabled={settingsStore.driveBusy}
        onclick={() => void settingsStore.disconnectOAuth()}
      >
        Déconnecter
      </button>
    </div>
  {:else}
    <p class="muted">
      Connectez votre compte Google Drive en 2 étapes pour échanger vos chronologies et propositions avec Gemini.
    </p>
    <div class="btn-row">
      <button
        type="button"
        class="btn"
        disabled={settingsStore.driveBusy}
        onclick={() => void settingsStore.importOAuthJson()}
      >
        1. Importer client_secret_*.json…
      </button>
      <button
        type="button"
        class="btn primary"
        disabled={settingsStore.driveBusy}
        onclick={() => void settingsStore.connectOAuth()}
      >
        2. Connecter mon compte Google
      </button>
      <button
        type="button"
        class="btn"
        disabled={settingsStore.driveBusy}
        onclick={() => void settingsStore.openOnDrive()}
      >
        Ouvrir sur Drive
      </button>
    </div>
  {/if}
</div>

<div class="panel-card">
  <div class="card-head">
    <div>
      <div class="panel-eyebrow">Synchronisation</div>
      <h2 class="panel-h2">Cadence & contexte de montage</h2>
    </div>
    <span class="badge">{settingsStore.activeScopeCount} / 4 actifs</span>
  </div>

  <div class="setting-row">
    <label class="toggle-inline">
      <input
        type="checkbox"
        bind:checked={settingsStore.driveDraft.auto_sync_enabled}
        disabled={settingsStore.driveBusy}
      />
      <span>Préférence de synchro auto (synchronisation projet manuelle · Actualiser maintenant)</span>
    </label>
    <button
      type="button"
      class="btn"
      disabled={settingsStore.driveBusy}
      onclick={() => void settingsStore.syncNow()}
    >
      Actualiser maintenant
    </button>
  </div>

  <div class="cadence-row">
    <span class="k">Cadence :</span>
    <div class="preset-group">
      {#each [5, 10, 15] as mins}
        <button
          type="button"
          class="btn"
          class:primary={intervalMin === mins}
          onclick={() => setIntervalMinutes(mins)}
        >
          {mins} min
        </button>
      {/each}
    </div>
    <input
      class="text-input mono"
      style="width: 80px;"
      type="number"
      min="1"
      max="60"
      value={intervalMin}
      oninput={(e) =>
        setIntervalMinutes(Number((e.currentTarget as HTMLInputElement).value) || 5)}
    />
    <span class="muted">min (1–60)</span>
  </div>

  <div class="scope-grid">
    {#each SCOPE_TILES as tile}
      <label class="scope-tile" class:active={settingsStore.driveDraft.scope[tile.key]}>
        <div class="scope-head">
          <span class="scope-title">{tile.title}</span>
          <input
            type="checkbox"
            bind:checked={settingsStore.driveDraft.scope[tile.key]}
          />
        </div>
        <div class="scope-desc">{tile.desc}</div>
      </label>
    {/each}
  </div>

  <label class="toggle-row">
    <span>Convertir les Google Docs de docs/ en Markdown (.md)</span>
    <input
      type="checkbox"
      bind:checked={settingsStore.driveDraft.api_v3_convert_google_docs}
    />
  </label>
</div>

{#if app.data?.activeProject?.projectId}
  <div class="panel-card">
    <div class="card-head">
      <div>
        <div class="panel-eyebrow">Propositions IA</div>
        <h2 class="panel-h2">Propositions Gemini reçues</h2>
      </div>
      <span class="badge" class:ok={settingsStore.driveProposals.length > 0}>
        {settingsStore.driveProposals.length > 0
          ? `${settingsStore.driveProposals.length} prête(s)`
          : 'Aucune'}
      </span>
    </div>

    {#if settingsStore.driveProposals.length === 0}
      <p class="muted">
        Aucune proposition Gemini détectée dans le dossier du projet actif.
      </p>
    {:else}
      <div class="proposal-list">
        {#each settingsStore.driveProposals as prop}
          <div class="proposal-item">
            <div class="proposal-info">
              <div class="proposal-title">{prop.title || prop.file_name}</div>
              <div class="proposal-sub mono">{prop.relative_path}</div>
              {#if prop.summary}
                <div class="proposal-desc">{prop.summary}</div>
              {/if}
              {#if prop.imported_composition_name}
                <div class="proposal-target">
                  Chronologie : {prop.imported_composition_name}
                </div>
              {/if}
            </div>
            <button
              type="button"
              class="btn"
              class:primary={!prop.already_imported}
              disabled={settingsStore.driveBusy}
              onclick={() => void settingsStore.importProposal(prop.file_name)}
            >
              {prop.already_imported ? 'Réimporter' : 'Importer en chronologie'}
            </button>
          </div>
        {/each}
      </div>
    {/if}
  </div>
{/if}

<div class="panel-card">
  <button
    type="button"
    class="accordion-head"
    onclick={() => (advancedOpen = !advancedOpen)}
  >
    <span>Configuration avancée (Google Cloud, OAuth & Secours)</span>
    <span>{advancedOpen ? '▾' : '▸'}</span>
  </button>

  {#if advancedOpen}
    <div class="advanced-body">
      <div class="setting-row">
        <div class="setting-k">Moteur principal</div>
        <div class="preset-group">
          <button
            type="button"
            class="btn"
            class:primary={settingsStore.driveDraft.backend === 'api_v3'}
            onclick={() => (settingsStore.driveDraft.backend = 'api_v3')}
          >
            API Google Drive v3
          </button>
          <button
            type="button"
            class="btn"
            class:primary={settingsStore.driveDraft.backend === 'desktop_folder'}
            onclick={() => (settingsStore.driveDraft.backend = 'desktop_folder')}
          >
            Drive Desktop
          </button>
        </div>
      </div>

      <div class="setting-row">
        <div class="setting-k">OAuth Client ID</div>
        <input
          class="text-input mono"
          bind:value={settingsStore.driveDraft.api_v3_client_id}
          placeholder="xxxx.apps.googleusercontent.com"
        />
      </div>

      <div class="setting-row">
        <div class="setting-k">Client Secret (coffre Windows)</div>
        <input
          class="text-input mono"
          type="password"
          bind:value={settingsStore.clientSecretDraft}
          placeholder={settingsStore.detection.api_v3_client_secret_present
            ? 'Secret enregistré (saisir pour remplacer)'
            : 'Optionnel'}
        />
      </div>

      <div class="setting-row">
        <div class="setting-k">Dossier racine Drive (ID)</div>
        <input
          class="text-input mono"
          bind:value={settingsStore.driveDraft.api_v3_root_folder_id}
          placeholder="ID de dossier Google Drive (optionnel)"
        />
      </div>

      <label class="toggle-row">
        <span>Secours automatique vers Drive Desktop</span>
        <input
          type="checkbox"
          bind:checked={settingsStore.driveDraft.fallback_to_desktop}
        />
      </label>

      <div class="setting-row">
        <div class="setting-k">Dossier Drive Desktop</div>
        <div class="path-picker">
          <input
            class="text-input mono"
            bind:value={settingsStore.driveDraft.desktop_root_path}
            placeholder="G:\\Mon Drive\\TrackContent"
          />
          <button
            type="button"
            class="btn"
            onclick={() => void settingsStore.pickRootFolder()}
          >
            Parcourir…
          </button>
          <button
            type="button"
            class="btn"
            onclick={() => void settingsStore.loadDriveStatus()}
          >
            Détecter
          </button>
        </div>
      </div>

      {#if settingsStore.detection.suggested_root && settingsStore.detection.suggested_root !== settingsStore.driveDraft.desktop_root_path}
        <div class="suggested-row">
          <span class="muted">Dossier détecté :</span>
          <button
            type="button"
            class="btn"
            onclick={() => {
              if (settingsStore.detection.suggested_root) {
                settingsStore.driveDraft.desktop_root_path =
                  settingsStore.detection.suggested_root;
              }
            }}
          >
            Utiliser {settingsStore.detection.suggested_root}
          </button>
        </div>
      {/if}
    </div>
  {/if}
</div>

<div class="save-bar" class:dirty={settingsStore.hasUnsavedDriveChanges}>
  <span class="save-status">
    {settingsStore.hasUnsavedDriveChanges
      ? 'Modifications non enregistrées'
      : 'Réglages enregistrés'}
  </span>
  <div class="btn-row" style="margin-top:0;">
    {#if settingsStore.hasUnsavedDriveChanges}
      <button
        type="button"
        class="btn"
        disabled={settingsStore.driveBusy}
        onclick={() => settingsStore.revertDriveDraft()}
      >
        Annuler
      </button>
      <button
        type="button"
        class="btn primary"
        disabled={settingsStore.driveBusy}
        onclick={() => void settingsStore.saveDriveConfig()}
      >
        Enregistrer les réglages
      </button>
    {:else}
      <button
        type="button"
        class="btn"
        disabled={settingsStore.driveBusy}
        onclick={() => void settingsStore.saveDriveConfig()}
      >
        Enregistrer la configuration
      </button>
    {/if}
  </div>
</div>

<style>
  .job-banner,
  .feedback-banner {
    padding: 10px 14px;
    border-radius: 8px;
    font-size: 12px;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .job-banner {
    background: var(--accent-soft);
    border: 1px solid var(--accent-stroke);
  }
  .feedback-banner.ok {
    background: var(--success-soft);
    border: 1px solid color-mix(in srgb, var(--success) 40%, transparent);
    color: var(--success);
  }
  .feedback-banner.err {
    background: var(--error-soft);
    border: 1px solid color-mix(in srgb, var(--error) 40%, transparent);
    color: var(--error);
  }
  .spinner {
    width: 12px;
    height: 12px;
    border: 2px solid currentColor;
    border-right-color: transparent;
    border-radius: 999px;
    animation: spin 0.8s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .card-head {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 12px;
    margin-bottom: 10px;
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
  .muted {
    font-size: 12px;
    color: var(--text-muted);
    margin: 0 0 10px;
  }
  .btn-row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 8px;
  }
  .toggle-inline {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    cursor: pointer;
  }
  .cadence-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    margin: 10px 0 14px;
  }
  .preset-group {
    display: flex;
    gap: 6px;
  }
  .scope-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
    gap: 10px;
    margin-bottom: 12px;
  }
  .scope-tile {
    padding: 10px 12px;
    border-radius: 8px;
    border: 1px solid var(--separator);
    background: var(--bg-surface);
    cursor: pointer;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .scope-tile.active {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .scope-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
  }
  .scope-title {
    font-size: 13px;
    font-weight: 600;
  }
  .scope-desc {
    font-size: 11px;
    color: var(--text-muted);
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
  .proposal-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .proposal-item {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    border-radius: 8px;
    border: 1px solid var(--separator);
    flex-wrap: wrap;
  }
  .proposal-title {
    font-size: 13px;
    font-weight: 600;
  }
  .proposal-sub,
  .proposal-desc,
  .proposal-target {
    font-size: 11px;
    color: var(--text-muted);
  }
  .accordion-head {
    width: 100%;
    display: flex;
    justify-content: space-between;
    align-items: center;
    background: transparent;
    border: none;
    color: inherit;
    font-size: 14px;
    font-weight: 600;
    cursor: pointer;
    padding: 0;
  }
  .advanced-body {
    margin-top: 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .path-picker {
    display: flex;
    gap: 6px;
    flex: 1;
    min-width: 240px;
  }
  .path-picker .text-input {
    flex: 1;
  }
  .suggested-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .save-bar {
    position: sticky;
    bottom: 0;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    padding: 10px 14px;
    border-radius: 10px;
    border: 1px solid var(--separator);
    background: color-mix(in srgb, var(--bg-panel) 94%, transparent);
    backdrop-filter: blur(8px);
    flex-wrap: wrap;
  }
  .save-bar.dirty {
    border-color: var(--warning);
  }
  .save-status {
    font-size: 12px;
    font-weight: 600;
  }
</style>
