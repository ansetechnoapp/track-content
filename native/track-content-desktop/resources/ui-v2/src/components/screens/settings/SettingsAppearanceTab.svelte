<script lang="ts">
  import { app } from '../../../lib/state.svelte';
  import { settingsStore } from '../../../lib/settings.svelte';
  import type { Appearance } from '../../../lib/types';

  const THEMES: Array<{
    id: Appearance;
    label: string;
    desc: string;
    bg: string;
    card: string;
    accent: string;
  }> = [
    {
      id: 'light',
      label: 'Clair',
      desc: 'Surface lumineuse pour un environnement éclairé.',
      bg: '#f8fafc',
      card: '#ffffff',
      accent: '#2563eb',
    },
    {
      id: 'dark',
      label: 'Sombre',
      desc: 'Contraste studio optimisé pour le montage.',
      bg: '#0b1220',
      card: '#162033',
      accent: '#3b82f6',
    },
    {
      id: 'auto',
      label: 'Automatique',
      desc: 'Suit le thème Windows du système.',
      bg: 'linear-gradient(135deg, #f8fafc 50%, #0b1220 50%)',
      card: '#334155',
      accent: '#3b82f6',
    },
  ];
</script>

<div class="panel-card">
  <div class="panel-eyebrow">Thème</div>
  <h2 class="panel-h2">Thème visuel</h2>
  <p class="muted">
    Thème Windows détecté : {settingsStore.systemDarkDetected ? 'Sombre' : 'Clair'}
  </p>

  <div class="theme-grid">
    {#each THEMES as theme}
      <button
        type="button"
        class="theme-card"
        class:active={app.data?.settings.appearance === theme.id}
        onclick={() => {
          void app.setAppearance(theme.id);
          settingsStore.setSettingsFeedback(`Thème : ${theme.label}`);
        }}
      >
        <div class="preview-box" style={`background: ${theme.bg};`}>
          <div class="preview-bar" style={`background: ${theme.card};`}>
            <span class="preview-dot" style={`background: ${theme.accent};`}></span>
            <span class="preview-line"></span>
          </div>
          <div class="preview-body" style={`background: ${theme.card};`}></div>
        </div>
        <div class="theme-title">{theme.label}</div>
        <div class="theme-desc">{theme.desc}</div>
      </button>
    {/each}
  </div>
</div>

<div class="panel-card">
  <div class="panel-eyebrow">Espace de travail</div>
  <h2 class="panel-h2">Densité, navigateur & panneaux</h2>

  <div class="divider-row">
    <div>
      <div class="row-title">Densité de l’interface</div>
      <div class="row-sub">Ajuste les espacements des listes et barres d’outils.</div>
    </div>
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

  <div class="divider-row">
    <div>
      <div class="row-title">Navigateur intégré</div>
      <div class="row-sub">Restaure les onglets ouverts au démarrage de l’application.</div>
    </div>
    <label class="toggle-inline">
      <input
        type="checkbox"
        checked={app.data?.settings.browserRestoreTabs ?? true}
        onchange={(e) => {
          const val = (e.currentTarget as HTMLInputElement).checked;
          void app.setBrowserRestoreTabs(val);
          settingsStore.setSettingsFeedback(
            val
              ? 'Restauration des onglets activée.'
              : 'Restauration des onglets désactivée.',
          );
        }}
      />
      <span>Restaurer les onglets du Navigateur</span>
    </label>
  </div>

  <div class="divider-row">
    <div>
      <div class="row-title">Disposition des panneaux</div>
      <div class="row-sub">Visibilité et ancrage du panneau commun.</div>
    </div>
    <div class="panel-controls">
      <label class="toggle-inline">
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
        <span>Panneau commun visible</span>
      </label>

      <div class="seg-group">
        <button
          type="button"
          class="seg-item"
          class:active={app.workPanelDock === 'right'}
          onclick={() => {
            app.workPanelDock = 'right';
            settingsStore.setLayoutFeedback('Panneau commun ancré à droite.');
          }}
        >
          À droite
        </button>
        <button
          type="button"
          class="seg-item"
          class:active={app.workPanelDock === 'bottom'}
          onclick={() => {
            app.workPanelDock = 'bottom';
            settingsStore.setLayoutFeedback('Panneau commun ancré en bas.');
          }}
        >
          En bas
        </button>
      </div>

      <button
        type="button"
        class="btn"
        onclick={() => {
          app.resetLayout();
          settingsStore.setLayoutFeedback('Disposition réinitialisée.');
        }}
      >
        Réinitialiser la disposition
      </button>
    </div>
  </div>
</div>

<style>
  .muted {
    font-size: 12px;
    color: var(--text-muted, #94a3b8);
    margin: 4px 0 12px;
  }
  .theme-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(160px, 1fr));
    gap: 10px;
  }
  .theme-card {
    text-align: left;
    padding: 10px;
    border-radius: 10px;
    border: 1px solid var(--border, rgba(148, 163, 184, 0.22));
    background: var(--surface-2, rgba(15, 23, 42, 0.35));
    color: inherit;
    cursor: pointer;
  }
  .theme-card.active {
    border-color: var(--accent, #3b82f6);
    box-shadow: 0 0 0 1px var(--accent, #3b82f6);
  }
  .preview-box {
    height: 64px;
    border-radius: 6px;
    padding: 8px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-bottom: 8px;
    border: 1px solid rgba(148, 163, 184, 0.25);
  }
  .preview-bar {
    height: 14px;
    border-radius: 4px;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 6px;
  }
  .preview-dot {
    width: 6px;
    height: 6px;
    border-radius: 999px;
  }
  .preview-line {
    flex: 1;
    height: 4px;
    border-radius: 2px;
    background: rgba(148, 163, 184, 0.35);
  }
  .preview-body {
    flex: 1;
    border-radius: 4px;
    opacity: 0.85;
  }
  .theme-title {
    font-size: 13px;
    font-weight: 600;
  }
  .theme-desc {
    font-size: 11px;
    color: var(--text-muted, #94a3b8);
    margin-top: 2px;
  }
  .divider-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 14px;
    padding: 12px 0;
    border-top: 1px solid var(--border, rgba(148, 163, 184, 0.14));
    flex-wrap: wrap;
  }
  .row-title {
    font-size: 13px;
    font-weight: 600;
  }
  .row-sub {
    font-size: 11px;
    color: var(--text-muted, #94a3b8);
  }
  .seg-group {
    display: inline-flex;
    border: 1px solid var(--border, rgba(148, 163, 184, 0.25));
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
    background: var(--accent, #3b82f6);
    color: #fff;
  }
  .toggle-inline {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    cursor: pointer;
  }
  .panel-controls {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
</style>
