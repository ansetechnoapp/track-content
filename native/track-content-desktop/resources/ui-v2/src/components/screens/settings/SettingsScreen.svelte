<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from '../../../lib/state.svelte';
  import { settingsStore } from '../../../lib/settings.svelte';
  import type { SettingsDashboardTab } from '../../../lib/types';
  import SettingsOverviewTab from './SettingsOverviewTab.svelte';
  import SettingsDriveTab from './SettingsDriveTab.svelte';
  import SettingsAppearanceTab from './SettingsAppearanceTab.svelte';
  import SettingsSystemTab from './SettingsSystemTab.svelte';

  let containerEl = $state<HTMLDivElement | null>(null);
  let width = $state(1100);
  let height = $state(760);

  onMount(() => {
    void settingsStore.loadDriveStatus();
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
  const navWidth = $derived(width >= 1080 ? 224 : 198);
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
  const intervalMin = $derived(
    Math.max(1, Math.round(settingsStore.savedDriveConfig.auto_sync_interval_secs / 60)),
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
          Synchronisation Google Drive, apparence du logiciel, disposition des panneaux et stockage local.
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
            class:ok={settingsStore.driveReady}
            class:warn={!settingsStore.driveReady}
          ></span>
        </div>
        <div class="kpi-value">
          {settingsStore.driveReady ? 'Connecté' : 'À configurer'}
        </div>
        <div class="kpi-sub">
          {settingsStore.driveAccountEmail ??
            (settingsStore.savedDriveConfig.backend === 'desktop_folder'
              ? 'Drive Desktop'
              : 'API Google Drive v3')}
        </div>
      </button>

      <button
        type="button"
        class="kpi-card"
        class:active={settingsStore.activeTab === 'google_drive'}
        onclick={() => settingsStore.setTab('google_drive')}
      >
        <div class="kpi-top">
          <span class="kpi-label">SYNCHRONISATION</span>
          <span
            class="dot"
            class:ok={settingsStore.savedDriveConfig.auto_sync_enabled}
          ></span>
        </div>
        <div class="kpi-value">
          {settingsStore.savedDriveConfig.auto_sync_enabled
            ? `Toutes les ${intervalMin} min`
            : 'Manuelle'}
        </div>
        <div class="kpi-sub">
          {settingsStore.driveProposals.length} proposition(s) Gemini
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
          {app.data?.activeProject?.projectId || 'Sélectionner un projet'}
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
                        class:ok={settingsStore.driveReady}
                        class:warn={!settingsStore.driveReady}
                      ></span>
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
    padding: 20px 24px 32px;
    box-sizing: border-box;
  }
  .settings-inner {
    max-width: 1180px;
    margin: 0 auto;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .settings-header {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 16px;
    flex-wrap: wrap;
  }
  .eyebrow {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.08em;
    color: var(--accent, #3b82f6);
    margin-bottom: 4px;
  }
  .title {
    margin: 0;
    font-size: 22px;
    font-weight: 700;
    line-height: 1.2;
  }
  .subtitle {
    margin: 4px 0 0;
    font-size: 13px;
    color: var(--text-muted, #94a3b8);
  }
  .version-pill {
    padding: 6px 12px;
    border-radius: 999px;
    font-size: 12px;
    border: 1px solid var(--border, rgba(148, 163, 184, 0.2));
    background: var(--surface-2, rgba(15, 23, 42, 0.55));
    white-space: nowrap;
  }
  .kpi-strip {
    display: grid;
    gap: 10px;
  }
  .kpi-card {
    text-align: left;
    padding: 12px 14px;
    border-radius: 10px;
    border: 1px solid var(--border, rgba(148, 163, 184, 0.2));
    background: var(--surface-1, rgba(15, 23, 42, 0.45));
    color: inherit;
    cursor: pointer;
    transition: border-color 120ms ease, background 120ms ease;
    min-width: 0;
  }
  .kpi-card:hover {
    border-color: var(--accent, #3b82f6);
  }
  .kpi-card.active {
    border-color: var(--accent, #3b82f6);
    background: var(--surface-2, rgba(59, 130, 246, 0.1));
  }
  .kpi-top {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 6px;
  }
  .kpi-label {
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.06em;
    color: var(--text-muted, #94a3b8);
  }
  .kpi-value {
    font-size: 14px;
    font-weight: 600;
    margin-bottom: 2px;
  }
  .kpi-sub {
    font-size: 11px;
    color: var(--text-muted, #94a3b8);
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 999px;
    background: #64748b;
    display: inline-block;
    flex-shrink: 0;
  }
  .dot.small {
    width: 6px;
    height: 6px;
  }
  .dot.ok {
    background: #22c55e;
  }
  .dot.warn {
    background: #f59e0b;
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
    color: var(--text-muted, #94a3b8);
    padding: 0 4px;
  }
  .rail-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .rail-item {
    display: flex;
    align-items: stretch;
    gap: 10px;
    padding: 9px 10px 9px 0;
    border: 1px solid transparent;
    border-radius: 8px;
    background: transparent;
    color: inherit;
    text-align: left;
    cursor: pointer;
  }
  .rail-item:hover {
    background: var(--surface-1, rgba(148, 163, 184, 0.08));
  }
  .rail-item.active {
    background: var(--surface-2, rgba(59, 130, 246, 0.12));
    border-color: var(--border, rgba(59, 130, 246, 0.35));
  }
  .rail-bar {
    width: 3px;
    border-radius: 2px;
    background: transparent;
  }
  .rail-item.active .rail-bar {
    background: var(--accent, #3b82f6);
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
    font-size: 13px;
    font-weight: 600;
  }
  .rail-sub {
    font-size: 11px;
    color: var(--text-muted, #94a3b8);
    margin-top: 2px;
  }
  .activity-box {
    margin-top: 8px;
    padding: 10px;
    border-radius: 8px;
    border: 1px solid var(--border, rgba(148, 163, 184, 0.2));
    background: var(--surface-1, rgba(15, 23, 42, 0.35));
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .activity-line {
    font-size: 11px;
    color: var(--text-muted, #94a3b8);
    line-height: 1.35;
  }
  .main-pane {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .compact-tabs {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .seg-btn {
    padding: 7px 12px;
    border-radius: 8px;
    border: 1px solid var(--border, rgba(148, 163, 184, 0.2));
    background: var(--surface-1, rgba(15, 23, 42, 0.45));
    color: inherit;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }
  .seg-btn.active {
    background: var(--accent, #3b82f6);
    border-color: var(--accent, #3b82f6);
    color: #fff;
  }
  .truncate {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
