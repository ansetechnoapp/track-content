<script lang="ts">
  import { app } from '../../../lib/state.svelte';
  import { settingsStore } from '../../../lib/settings.svelte';
  import { ACTIVITY_BAR_POSITIONS } from '../../../lib/activityBar';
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
    {#each THEMES as theme (theme.id)}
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
  <div class="panel-eyebrow">Navigation latérale</div>
  <h2 class="panel-h2">Barre d’activité</h2>
  <p class="muted">
    Choisis où ancrer les icônes de tiroirs (Studio, Projets, Agents, Espaces, Activité) · clic droit sur la barre pour personnaliser.
  </p>

  <div class="ab-pos-grid">
    {#each ACTIVITY_BAR_POSITIONS as pos (pos.id)}
      <button
        type="button"
        class="theme-card"
        class:active={app.activityBarPosition === pos.id}
        onclick={() => {
          app.setActivityBarPosition(pos.id);
          settingsStore.setLayoutFeedback(`Barre d’activité : ${pos.label}.`);
        }}
      >
        <div class="ab-mini-layout is-{pos.id}" aria-hidden="true">
          {#if pos.id === 'side'}
            <div class="ab-mini-rail">
              <span></span><span></span><span></span>
            </div>
            <div class="ab-mini-sidebar"></div>
            <div class="ab-mini-canvas"></div>
          {:else if pos.id === 'bottom'}
            <div class="ab-mini-sidebar has-bar">
              <div class="ab-mini-sb-fill"></div>
              <div class="ab-mini-hbar"><span></span><span></span><span></span></div>
            </div>
            <div class="ab-mini-canvas"></div>
          {:else if pos.id === 'top'}
            <div class="ab-mini-sidebar has-bar">
              <div class="ab-mini-hbar"><span></span><span></span><span></span></div>
              <div class="ab-mini-sb-fill"></div>
            </div>
            <div class="ab-mini-canvas"></div>
          {:else}
            <div class="ab-mini-sidebar"></div>
            <div class="ab-mini-canvas"></div>
          {/if}
        </div>
        <div class="theme-title">{pos.label}</div>
        <div class="theme-desc">{pos.desc}</div>
      </button>
    {/each}
  </div>

  <div class="divider-row" style="margin-top: 12px;">
    <div>
      <div class="row-title">Badges sur la barre d’activité</div>
      <div class="row-sub">Affiche les compteurs Copilote, statuts de rendu et alertes Drive sur les icônes.</div>
    </div>
    <div class="panel-controls">
      <label class="toggle-inline">
        <input
          type="checkbox"
          checked={app.activityBarShowBadges}
          onchange={(e) => {
            const checked = (e.currentTarget as HTMLInputElement).checked;
            app.setActivityBarShowBadges(checked);
            settingsStore.setLayoutFeedback(
              checked ? 'Badges de la barre d’activité activés.' : 'Badges de la barre d’activité masqués.',
            );
          }}
        />
        <span>Afficher les badges</span>
      </label>

      <button
        type="button"
        class="btn sm"
        onclick={() => {
          app.resetActivityBar();
          settingsStore.setLayoutFeedback('Barre d’activité réinitialisée.');
        }}
      >
        Rétablir par défaut
      </button>
    </div>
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
      ] as opt (opt.id)}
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
            app.persistLayout();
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
            app.persistLayout();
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
          void app.resetLayout();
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
  .ab-pos-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(155px, 1fr));
    gap: 10px;
  }
  .theme-card {
    text-align: left;
    padding: 10px;
    border-radius: 10px;
    border: 1px solid var(--border, rgba(148, 163, 184, 0.22));
    background: var(--bg-surface, rgba(15, 23, 42, 0.35));
    color: inherit;
    cursor: pointer;
    transition: border-color 120ms ease, box-shadow 120ms ease;
  }
  .theme-card.active {
    border-color: var(--accent, #22b8cf);
    box-shadow: 0 0 0 1px var(--accent, #22b8cf);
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
  .ab-mini-layout {
    height: 60px;
    border-radius: 6px;
    padding: 6px;
    margin-bottom: 8px;
    background: var(--bg-app);
    border: 1px solid var(--border-subtle, rgba(148, 163, 184, 0.2));
    display: flex;
    gap: 4px;
  }
  .ab-mini-rail {
    width: 11px;
    border-radius: 3px;
    background: var(--accent-soft);
    border: 1px solid var(--accent-stroke, var(--accent));
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
    padding: 4px 0;
  }
  .ab-mini-rail span {
    width: 5px;
    height: 5px;
    border-radius: 2px;
    background: var(--accent);
  }
  .ab-mini-sidebar {
    width: 34%;
    border-radius: 3px;
    background: var(--bg-panel);
    border: 1px solid var(--border-subtle, rgba(148, 163, 184, 0.16));
    overflow: hidden;
  }
  .ab-mini-sidebar.has-bar {
    display: flex;
    flex-direction: column;
  }
  .ab-mini-sb-fill {
    flex: 1;
  }
  .ab-mini-hbar {
    height: 11px;
    background: var(--accent-soft);
    border-top: 1px solid var(--accent-stroke, var(--accent));
    border-bottom: 1px solid var(--accent-stroke, var(--accent));
    display: flex;
    align-items: center;
    justify-content: space-around;
    padding: 0 3px;
  }
  .ab-mini-hbar span {
    width: 5px;
    height: 5px;
    border-radius: 2px;
    background: var(--accent);
  }
  .ab-mini-canvas {
    flex: 1;
    border-radius: 3px;
    background: var(--bg-panel);
    opacity: 0.72;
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
    background: var(--accent, #22b8cf);
    color: var(--accent-fg, #fff);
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
