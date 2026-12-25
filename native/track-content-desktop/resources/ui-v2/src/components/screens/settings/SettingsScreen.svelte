<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from '../../../lib/state.svelte';
  import { settingsStore } from '../../../lib/settings.svelte';
  import { connectionsHub } from '../../../lib/connectionsHub.svelte';
  import type { SettingsDashboardTab } from '../../../lib/types';
  import SettingsOverviewTab from './SettingsOverviewTab.svelte';
  import SettingsConnectionsTab from './SettingsConnectionsTab.svelte';
  import SettingsDriveTab from './SettingsDriveTab.svelte';
  import SettingsAppearanceTab from './SettingsAppearanceTab.svelte';
  import SettingsSystemTab from './SettingsSystemTab.svelte';

  let containerEl = $state<HTMLDivElement | null>(null);
  let width = $state(1100);
  let height = $state(760);
  let driveChecking = $state(true);

  onMount(() => {
    void settingsStore.loadDriveStatus().finally(() => {
      driveChecking = false;
    });
    void connectionsHub.refresh();
    if (!containerEl) return;
    const ro = new ResizeObserver((entries) => {
      for (const entry of entries) {
        width = entry.contentRect.width;
        height = entry.contentRect.height;
      }
    });
    ro.observe(containerEl);
    return () => ro.disconnect();
  });

  const fixedShell = $derived(width >= 860 && height >= 460);
  const navWidth = $derived(width >= 1080 ? 224 : 196);
  const kpiCols = $derived(width >= 820 ? 4 : width >= 480 ? 2 : 1);

  const SECTIONS: Array<{
    id: SettingsDashboardTab;
    label: string;
    subtitle: string;
  }> = [
    {
      id: 'overview',
      label: 'Vue d’ensemble',
      subtitle: 'État du poste & raccourcis',
    },
    {
      id: 'connections',
      label: 'Connexions & Clés API',
      subtitle: 'OAuth navigateur, clés & guides',
    },
    {
      id: 'google_drive',
      label: 'Google Drive & Cloud',
      subtitle: 'Pont Gemini & synchronisation',
    },
    {
      id: 'appearance',
      label: 'Apparence & Espace',
      subtitle: 'Thème, densité & panneaux',
    },
    {
      id: 'system',
      label: 'Stockage & Système',
      subtitle: 'Projet actif, SQLite & version',
    },
  ];

  const themeLabel = $derived(
    app.data?.settings.appearance === 'light'
      ? 'Clair'
      : app.data?.settings.appearance === 'auto'
        ? 'Automatique'
        : 'Sombre',
  );
  const densityLabel = $derived(
    app.data?.settings.density === 'compact' ? 'Compact' : 'Standard',
  );
  const version = $derived(app.data?.app.version ?? '—');
</script>

<div class="settings-shell" bind:this={containerEl}>
  <div class="settings-inner">
    <header class="settings-header">
      <div>
        <div class="eyebrow">CENTRE DE CONTRÔLE</div>
        <h1 class="title">Paramètres de l’espace de travail</h1>
        <p class="subtitle">
          Connexions &amp; clés API, synchronisation Google Drive, apparence du logiciel, disposition des panneaux et stockage local.
        </p>
      </div>
      <div class="version-pill mono">Desktop v{version}</div>
    </header>

    <section
      class="kpi-strip"
      style={`grid-template-columns: repeat(${kpiCols}, minmax(0, 1fr));`}
    >
      <button
        type="button"
        class="kpi-card"
        class:active={settingsStore.activeTab === 'google_drive'}
        onclick={() => settingsStore.setTab('google_drive')}
      >
        <div class="kpi-top">
          <span class="kpi-label">GOOGLE DRIVE</span>
          <span
            class="dot"
            class:ok={!driveChecking && settingsStore.driveReady}
            class:warn={!driveChecking && !settingsStore.driveReady}
          ></span>
        </div>
        <div class="kpi-value">
          {#if driveChecking}
            Vérification…
          {:else}
            {settingsStore.driveReady ? 'Connecté' : 'À configurer'}
          {/if}
        </div>
        <div class="kpi-sub truncate">
          {settingsStore.driveAccountEmail ??
            (settingsStore.savedDriveConfig.backend === 'desktop_folder'
              ? 'Drive Desktop'
              : 'API Google Drive v3')}
        </div>
      </button>

      <button
        type="button"
        class="kpi-card"
        class:active={settingsStore.activeTab === 'connections'}
        onclick={() => settingsStore.setTab('connections')}
      >
        <div class="kpi-top">
          <span class="kpi-label">CONNEXIONS & CLÉS</span>
          <span
            class="dot"
            class:ok={connectionsHub.configuredCount > 0}
          ></span>
        </div>
        <div class="kpi-value">
          {connectionsHub.configuredCount} / {connectionsHub.totalCount}
        </div>
        <div class="kpi-sub">
          OAuth navigateur, clés & guides ?
        </div>
      </button>

      <button
        type="button"
        class="kpi-card"
        class:active={settingsStore.activeTab === 'appearance'}
        onclick={() => settingsStore.setTab('appearance')}
      >
        <div class="kpi-top">
          <span class="kpi-label">INTERFACE</span>
          <span class="dot ok"></span>
        </div>
        <div class="kpi-value">{themeLabel} · {densityLabel}</div>
        <div class="kpi-sub">
          Panneau {app.workPanelVisible ? (app.workPanelDock === 'bottom' ? 'en bas' : 'à droite') : 'masqué'}
        </div>
      </button>

      <button
        type="button"
        class="kpi-card"
        class:active={settingsStore.activeTab === 'system'}
        onclick={() => settingsStore.setTab('system')}
      >
        <div class="kpi-top">
          <span class="kpi-label">PROJET ACTIF</span>
          <span
            class="dot"
            class:ok={Boolean(app.data?.activeProject?.projectId)}
          ></span>
        </div>
        <div class="kpi-value truncate">
          {app.data?.activeProject?.title || 'Aucun projet'}
        </div>
        <div class="kpi-sub mono truncate">
          {app.data?.activeProject?.folderId ? `Dossier ${app.data.activeProject.folderId}` : 'Sélectionner un projet'}
        </div>
      </button>
    </section>

    {#if fixedShell}
      <div class="body-split">
        <aside class="nav-rail" style={`width: ${navWidth}px;`}>
          <div class="rail-eyebrow">SECTIONS</div>
          <nav class="rail-list">
            {#each SECTIONS as sec}
              <button
                type="button"
                class="rail-item"
                class:active={settingsStore.activeTab === sec.id}
                onclick={() => settingsStore.setTab(sec.id)}
              >
                <span class="rail-bar"></span>
                <div class="rail-text">
                  <div class="rail-title">
                    <span>{sec.label}</span>
                    {#if sec.id === 'google_drive'}
                      <span
                        class="dot small"
                        class:ok={!driveChecking && settingsStore.driveReady}
                        class:warn={!driveChecking && !settingsStore.driveReady}
                      ></span>
                    {:else if sec.id === 'connections'}
                      <span class="rail-count mono">
                        {connectionsHub.configuredCount}/{connectionsHub.totalCount}
                      </span>
                    {/if}
                  </div>
                  <div class="rail-sub">{sec.subtitle}</div>
                </div>
              </button>
            {/each}
          </nav>

          {#if settingsStore.settingsFeedback || settingsStore.layoutFeedback}
            <div class="activity-box">
              <div class="rail-eyebrow">ACTIVITÉ</div>
              {#if settingsStore.settingsFeedback}
                <div class="activity-line">{settingsStore.settingsFeedback}</div>
              {/if}
              {#if settingsStore.layoutFeedback}
                <div class="activity-line">{settingsStore.layoutFeedback}</div>
              {/if}
            </div>
          {/if}
        </aside>

        <main class="main-pane">
          {#if settingsStore.activeTab === 'overview'}
            <SettingsOverviewTab />
          {:else if settingsStore.activeTab === 'connections'}
            <SettingsConnectionsTab />
          {:else if settingsStore.activeTab === 'google_drive'}
            <SettingsDriveTab />
          {:else if settingsStore.activeTab === 'appearance'}
            <SettingsAppearanceTab />
          {:else}
            <SettingsSystemTab />
          {/if}
        </main>
      </div>
    {:else}
      <div class="compact-tabs">
        {#each SECTIONS as sec}
          <button
            type="button"
            class="seg-btn"
            class:active={settingsStore.activeTab === sec.id}
            onclick={() => settingsStore.setTab(sec.id)}
          >
            {sec.label}
          </button>
        {/each}
      </div>
      <main class="main-pane compact">
        {#if settingsStore.activeTab === 'overview'}
          <SettingsOverviewTab />
        {:else if settingsStore.activeTab === 'connections'}
          <SettingsConnectionsTab />
        {:else if settingsStore.activeTab === 'google_drive'}
          <SettingsDriveTab />
        {:else if settingsStore.activeTab === 'appearance'}
          <SettingsAppearanceTab />
        {:else}
          <SettingsSystemTab />
        {/if}
      </main>
    {/if}
  </div>
</div>

<style>
  .settings-shell {
    height: 100%;
    overflow-y: auto;
    padding: 18px 22px 28px;
    box-sizing: border-box;
    font-variant-numeric: tabular-nums;
  }
  .settings-inner {
    max-width: 1140px;
    margin: 0 auto;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .settings-header {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 16px;
    flex-wrap: wrap;
  }
  .eyebrow {
    font-size: 10.5px;
    font-weight: 700;
    letter-spacing: 0.08em;
    color: var(--accent);
    margin-bottom: 3px;
  }
  .title {
    margin: 0;
    font-size: 20px;
    font-weight: 700;
    line-height: 1.2;
  }
  .subtitle {
    margin: 3px 0 0;
    font-size: 12.5px;
    color: var(--text-muted);
  }
  .version-pill {
    padding: 5px 11px;
    border-radius: 999px;
    font-size: 11.5px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    white-space: nowrap;
  }
  .kpi-strip {
    display: grid;
    gap: 8px;
  }
  .kpi-card {
    text-align: left;
    padding: 9px 12px;
    border-radius: var(--radius-panel);
    border: 1px solid var(--border-subtle);
    background: var(--bg-panel);
    color: inherit;
    cursor: pointer;
    transition: border-color 120ms ease, background 120ms ease;
    min-width: 0;
  }
  .kpi-card:hover {
    border-color: var(--border-strong);
    background: var(--bg-surface);
  }
  .kpi-card.active {
    border-color: var(--accent-stroke);
    background: var(--accent-soft);
  }
  .kpi-top {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 4px;
  }
  .kpi-label {
    font-size: 9.5px;
    font-weight: 700;
    letter-spacing: 0.06em;
    color: var(--text-muted);
  }
  .kpi-value {
    font-size: 13px;
    font-weight: 600;
    margin-bottom: 1px;
  }
  .kpi-sub {
    font-size: 11px;
    color: var(--text-muted);
  }
  .dot {
    width: 7px;
    height: 7px;
    border-radius: 999px;
    background: var(--text-muted);
    display: inline-block;
    flex-shrink: 0;
  }
  .dot.small {
    width: 6px;
    height: 6px;
  }
  .dot.ok {
    background: var(--success);
  }
  .dot.warn {
    background: var(--warning);
  }
  .body-split {
    display: flex;
    gap: 18px;
    align-items: flex-start;
  }
  .nav-rail {
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    gap: 12px;
    position: sticky;
    top: 0;
  }
  .rail-eyebrow {
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.08em;
    color: var(--text-muted);
    padding: 0 4px;
  }
  .rail-list {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .rail-item {
    display: flex;
    align-items: stretch;
    gap: 10px;
    padding: 8px 10px 8px 0;
    border: 1px solid transparent;
    border-radius: 8px;
    background: transparent;
    color: inherit;
    text-align: left;
    cursor: pointer;
  }
  .rail-item:hover {
    background: var(--bg-surface-hover);
  }
  .rail-item.active {
    background: var(--bg-selection);
    border-color: var(--accent-stroke);
  }
  .rail-bar {
    width: 3px;
    border-radius: 2px;
    background: transparent;
  }
  .rail-item.active .rail-bar {
    background: var(--accent);
  }
  .rail-text {
    flex: 1;
    min-width: 0;
  }
  .rail-title {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    font-size: 12.5px;
    font-weight: 600;
  }
  .rail-sub {
    font-size: 11px;
    color: var(--text-muted);
    margin-top: 2px;
  }
  .activity-box {
    margin-top: 8px;
    padding: 10px;
    border-radius: 8px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .activity-line {
    font-size: 11px;
    color: var(--text-muted);
    line-height: 1.35;
  }
  .main-pane {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .compact-tabs {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .rail-count {
    font-size: 10.5px;
    font-weight: 600;
    color: var(--text-muted);
  }
  .truncate {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
