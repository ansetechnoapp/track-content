<script lang="ts">
  import Icon from '../Icon.svelte';
  import { app } from '../../lib/state.svelte';
  import { studio } from '../../lib/studio.svelte';
  import { studioX7, type IntelliSearchHit } from '../../lib/studio/studioX7.svelte';
  import { rpc } from '../../lib/ipc';
  import { scriptsStore } from '../../lib/scripts.svelte';
  import { settingsStore } from '../../lib/settings.svelte';
  import { SCREEN_META, STUDIO_VIEWS, STUDIO_VIEW_PHASES } from '../../lib/catalog';
  import type { ScreenId } from '../../lib/types';

  interface RegistryDescriptor {
    id: string;
    title: string;
    surface?: string;
    summary?: string;
    command_template?: string;
    example_invocation?: string;
    studio_views?: string[];
    live_action?: string | null;
  }

  interface SearchHit {
    descriptor: RegistryDescriptor;
    executable_now?: boolean;
    unmet_preconditions?: string[];
  }

  interface SuggestEntry {
    command_id: string;
    title: string;
    surface?: string;
    reasons?: string[];
    command_template?: string;
  }

  interface RegistryEntry {
    id: string;
    title: string;
    surface?: string;
    reason?: string;
    summary?: string;
    command_template?: string;
    example_invocation?: string;
    executable_now?: boolean;
    blocked_reason?: string;
    studio_views?: string[];
    live_action?: string | null;
  }

  interface PaletteItem {
    id: string;
    category: string;
    label: string;
    detail: string;
    icon: string;
    shortcut?: string;
    badge?: string;
    ready?: boolean;
    keepOpen?: boolean;
    keywords: string;
    run: () => void;
  }

  let query = $state('');
  let intelliHits = $state<IntelliSearchHit[]>([]);
  let intelliSeq = 0;
  let selectedIndex = $state(0);
  let inputEl = $state<HTMLInputElement | null>(null);
  let listEl = $state<HTMLDivElement | null>(null);
  let registrySuggestions = $state<RegistryEntry[]>([]);
  let registryResults = $state<RegistryEntry[]>([]);
  let copiedNotice = $state('');
  let suggestSeq = 0;
  let searchSeq = 0;
  let copiedTimer: ReturnType<typeof setTimeout> | null = null;

  function normalizeText(value: string): string {
    return value
      .normalize('NFD')
      .replace(/[\u0300-\u036f]/g, '')
      .toLowerCase();
  }

  const SCREEN_ORDER: ScreenId[] = [
    'editing_studio',
    'home',
    'planner_canvas',
    'governance',
    'skills_hub',
    'projects',
    'agent_scripts',
    'production',
    'motion',
    'browser',
    'hyperframes_studio',
    'settings',
  ];

  const allItems = $derived.by<PaletteItem[]>(() => {
    const items: PaletteItem[] = [];

    for (const view of STUDIO_VIEWS) {
      const phase = STUDIO_VIEW_PHASES.find((p) => p.viewIds.includes(view.id));
      items.push({
        id: `studio:${view.id}`,
        category: 'Vues du Studio',
        label: view.label,
        detail: phase ? `Phase ${phase.label}` : 'Studio de montage',
        icon: view.icon || 'timeline',
        keywords: `studio vue ${view.id} ${view.label} ${phase?.label ?? ''}`,
        run: () => {
          app.openStudioView(view.id);
        },
      });
    }

    for (const screenId of SCREEN_ORDER) {
      const meta = SCREEN_META[screenId];
      if (!meta) continue;
      items.push({
        id: `screen:${screenId}`,
        category: 'Écrans',
        label: meta.label,
        detail: `Écran ${meta.label}`,
        icon: meta.icon || 'layout',
        keywords:
          screenId === 'governance'
            ? `ecran screen ${screenId} ${meta.label} gouvernance decisions arbitrer autopilote directives cadence`
            : screenId === 'skills_hub'
              ? `ecran screen ${screenId} ${meta.label} skills hub agentskills skill.md cascade budget regles`
              : screenId === 'production'
              ? `ecran screen ${screenId} ${meta.label} veille radar createurs outlier concurrents nouvelle production`
              : `ecran screen ${screenId} ${meta.label}`,
        run: () => {
          app.openScreen(screenId);
        },
      });
    }

    for (const proj of app.activeProjects) {
      items.push({
        id: `project:${proj.project_id}`,
        category: 'Projets actifs',
        label: proj.title || proj.project_id,
        detail: proj.project_id,
        icon: 'folder',
        keywords: `projet project ${proj.project_id} ${proj.title}`,
        run: () => {
          void app.activateProject(proj.project_id);
        },
      });
    }

    const pref = app.data?.settings.appearance ?? 'dark';
    const currentTheme =
      pref === 'auto'
        ? typeof window !== 'undefined' && window.matchMedia('(prefers-color-scheme: dark)').matches
          ? 'dark'
          : 'light'
        : pref;
    items.push(
      {
        id: 'action:new-project',
        category: 'Actions',
        label: 'Nouveau projet complet…',
        detail: 'Ouvrir l’assistant de création de projet',
        icon: 'plus',
        keywords: 'nouveau projet creer create modal',
        run: () => app.openCreateModal(),
      },
      {
        id: 'action:toggle-work-panel',
        category: 'Actions',
        label: 'Afficher / Masquer le panneau partagé',
        detail: 'Basculer le panneau latéral / inférieur',
        icon: 'layout',
        shortcut: 'Ctrl+J',
        keywords: 'panneau partage work panel dock copilote',
        run: () => app.toggleWorkPanel(),
      },
      {
        id: 'action:pick-media',
        category: 'Actions',
        label: 'Ouvrir la visionneuse média (choisir un fichier…)',
        detail: 'Inspecter une vidéo, image ou audio dans le panneau',
        icon: 'media',
        keywords: 'media visionneuse fichier viewer video image audio',
        run: () => {
          void app.pickAndOpenMediaInWorkPanel();
        },
      },
      {
        id: 'action:drive-sync',
        category: 'Actions',
        label: 'Synchroniser Google Drive maintenant',
        detail: 'Lancer une synchronisation des projets Drive',
        icon: 'cloud',
        keywords: 'google drive sync synchroniser cloud',
        run: () => {
          void app.driveSync();
        },
      },
      {
        id: 'action:toggle-theme',
        category: 'Actions',
        label: 'Basculer thème Clair / Sombre',
        detail: `Thème actuel : ${currentTheme === 'light' ? 'Clair' : 'Sombre'}`,
        icon: 'sparkles',
        keywords: 'theme clair sombre light dark apparence',
        run: () => {
          void app.setAppearance(currentTheme === 'light' ? 'dark' : 'light');
        },
      },
      {
        id: 'action:agent-health',
        category: 'Actions',
        label: 'Ouvrir Santé Agent-First (Paramètres)',
        detail: 'Diagnostics live desktop.inspect & état runtime',
        icon: 'terminal',
        keywords: 'sante agent first diagnostics inspect parametres systeme',
        run: () => {
          settingsStore.setTab('system');
          app.openScreen('settings');
        },
      },
    );

    return items;
  });

  function surfaceBadge(surface?: string): string {
    switch (surface) {
      case 'cli':
        return 'CLI';
      case 'live':
        return 'Live';
      case 'script':
        return 'Script';
      case 'skill':
        return 'Skill';
      default:
        return 'SSOT';
    }
  }

  function resolveCatalogScript(id: string, commandTemplate?: string) {
    return (
      scriptsStore.catalog.find(
        (s) =>
          s.id === id ||
          id.endsWith(`.${s.id}`) ||
          (commandTemplate ? commandTemplate.includes(s.id) : false),
      ) ?? null
    );
  }

  function toRegistryPaletteItem(entry: RegistryEntry, isSuggestion: boolean): PaletteItem {
    const cmdText = entry.example_invocation || entry.command_template || entry.id;
    const isBlocked = entry.executable_now === false;
    const detail = isBlocked
      ? entry.blocked_reason || entry.reason || 'Précondition non satisfaite'
      : entry.reason || entry.summary || cmdText;
    const matchedScript =
      entry.surface === 'script' ? resolveCatalogScript(entry.id, entry.command_template) : null;
    return {
      id: `${isSuggestion ? 'suggest' : 'registry'}:${entry.id}`,
      category: isSuggestion ? 'Suggestions Agent' : 'Registre Agent',
      label: entry.title,
      detail,
      icon: entry.surface === 'script' ? 'terminal' : entry.surface === 'live' ? 'sparkles' : 'command',
      badge: surfaceBadge(entry.surface),
      ready: entry.executable_now,
      keepOpen:
        !matchedScript &&
        !(
          entry.surface === 'live' &&
          entry.live_action === 'studio_reveal' &&
          entry.studio_views?.length === 1
        ),
      keywords: `${entry.id} ${entry.title} ${cmdText}`,
      run: () => {
        if (matchedScript) {
          app.openScreen('agent_scripts');
          scriptsStore.selectScript(matchedScript.id);
          return;
        }
        if (
          entry.surface === 'live' &&
          entry.live_action === 'studio_reveal' &&
          entry.studio_views?.length === 1
        ) {
          app.openStudioView(entry.studio_views[0] as Parameters<typeof app.openStudioView>[0]);
          return;
        }
        void navigator.clipboard?.writeText(cmdText);
        copiedNotice = `Copié : ${cmdText}`;
        if (copiedTimer) clearTimeout(copiedTimer);
        copiedTimer = setTimeout(() => {
          copiedNotice = '';
        }, 1500);
      },
    };
  }

  const filteredItems = $derived.by(() => {
    const raw = query.trim();
    const q = normalizeText(raw);
    if (!q) {
      const suggested = registrySuggestions.map((e) => toRegistryPaletteItem(e, true));
      return [...suggested, ...allItems];
    }
    const terms = q.split(/\s+/).filter(Boolean);
    const local = allItems.filter((item) => {
      const haystack = normalizeText(
        `${item.label} ${item.category} ${item.detail} ${item.keywords}`,
      );
      return terms.every((t) => haystack.includes(t));
    });
    if (raw.length >= 2 && registryResults.length > 0) {
      return [...local, ...registryResults.map((e) => toRegistryPaletteItem(e, false))];
    }
    return local;
  });

  $effect(() => {
    if (app.commandPaletteOpen) {
      query = '';
      selectedIndex = 0;
      registryResults = [];
      copiedNotice = '';
      const seq = ++suggestSeq;
      void rpc<{ suggestions?: SuggestEntry[] }>('agent.registry.suggest', { limit: 5 })
        .then((res) => {
          if (seq === suggestSeq) {
            registrySuggestions = Array.isArray(res?.suggestions)
              ? res.suggestions.map((s) => ({
                  id: s.command_id,
                  title: s.title,
                  surface: s.surface,
                  reason: s.reasons?.[0],
                  command_template: s.command_template,
                }))
              : [];
          }
        })
        .catch(() => {
          if (seq === suggestSeq) registrySuggestions = [];
        });
      queueMicrotask(() => {
        inputEl?.focus();
      });
    }
  });

  $effect(() => {
    if (!app.commandPaletteOpen) return;
    const raw = query.trim();
    if (raw.length < 2) {
      intelliHits = [];
      return;
    }
    const seq = ++intelliSeq;
    const timer = setTimeout(() => {
      void studioX7.intelliSearch(raw, 8).then((hits) => {
        if (seq === intelliSeq) intelliHits = hits;
      });
    }, 180);
    return () => clearTimeout(timer);
  });

  $effect(() => {
    if (!app.commandPaletteOpen) return;
    const raw = query.trim();
    if (raw.length < 2) {
      registryResults = [];
      return;
    }
    const seq = ++searchSeq;
    const timer = setTimeout(() => {
      void rpc<{ results?: SearchHit[] }>('agent.registry.search', { query: raw, limit: 8 })
        .then((res) => {
          if (seq === searchSeq) {
            registryResults = Array.isArray(res?.results)
              ? res.results.map((hit) => ({
                  id: hit.descriptor.id,
                  title: hit.descriptor.title,
                  surface: hit.descriptor.surface,
                  summary: hit.descriptor.summary,
                  command_template: hit.descriptor.command_template,
                  example_invocation: hit.descriptor.example_invocation,
                  studio_views: hit.descriptor.studio_views,
                  live_action: hit.descriptor.live_action,
                  executable_now: hit.executable_now,
                  blocked_reason: hit.unmet_preconditions?.length
                    ? `Préconditions manquantes : ${hit.unmet_preconditions.join(', ')}`
                    : undefined,
                }))
              : [];
          }
        })
        .catch(() => {
          if (seq === searchSeq) registryResults = [];
        });
    }, 140);
    return () => clearTimeout(timer);
  });

  $effect(() => {
    if (selectedIndex >= filteredItems.length) {
      selectedIndex = Math.max(0, filteredItems.length - 1);
    }
  });

  function scrollSelectedIntoView(): void {
    queueMicrotask(() => {
      const el = listEl?.querySelector<HTMLElement>(`[data-palette-idx="${selectedIndex}"]`);
      el?.scrollIntoView({ block: 'nearest' });
    });
  }

  function executeItem(item: PaletteItem | undefined): void {
    if (!item) return;
    if (!item.keepOpen) {
      app.closeCommandPalette();
    }
    item.run();
  }

  function handleInputKeydown(event: KeyboardEvent): void {
    if (event.key === 'ArrowDown') {
      event.preventDefault();
      if (filteredItems.length > 0) {
        selectedIndex = (selectedIndex + 1) % filteredItems.length;
        scrollSelectedIntoView();
      }
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      if (filteredItems.length > 0) {
        selectedIndex = (selectedIndex - 1 + filteredItems.length) % filteredItems.length;
        scrollSelectedIntoView();
      }
    } else if (event.key === 'Enter') {
      event.preventDefault();
      executeItem(filteredItems[selectedIndex]);
    } else if (event.key === 'Escape') {
      event.preventDefault();
      app.closeCommandPalette();
    }
  }
</script>

{#if app.commandPaletteOpen}
  <div
    class="palette-scrim"
    role="presentation"
    onclick={(e) => {
      if (e.target === e.currentTarget) app.closeCommandPalette();
    }}
  >
    <div
      class="palette-dialog"
      role="dialog"
      aria-modal="true"
      aria-label="Palette de commandes"
    >
      <div class="palette-header">
        <Icon name="search" size={16} />
        <input
          bind:this={inputEl}
          bind:value={query}
          type="text"
          class="palette-input"
          placeholder="Rechercher un écran, une vue Studio, un projet ou une action…"
          aria-label="Rechercher dans la palette de commandes"
          onkeydown={handleInputKeydown}
        />
        <button
          type="button"
          class="palette-close"
          aria-label="Fermer la palette"
          onclick={() => app.closeCommandPalette()}
        >
          <Icon name="close" size={14} />
        </button>
      </div>

      <div class="palette-list" bind:this={listEl} role="listbox">
      {#if intelliHits.length > 0}
        <div class="palette-group-label">IntelliSearch · Projets &amp; Médias</div>
        {#each intelliHits as hit}
          <button
            type="button"
            class="palette-item"
            onclick={async () => {
              app.closeCommandPalette();
              if (hit.projectId) await app.activateProject(hit.projectId);
              app.openScreen(hit.screen as ScreenId);
              if (hit.studioView) app.openStudioView(hit.studioView);
              if (hit.timeUs != null) studio.seek(hit.timeUs);
            }}
          >
            <span class="palette-item-title">{hit.title}</span>
            <span class="palette-item-meta">{hit.sourceKind} · {hit.snippet}</span>
          </button>
        {/each}
      {/if}
        {#if filteredItems.length === 0}
          <div class="palette-empty">
            Aucun résultat pour « {query} ».
          </div>
        {:else}
          {#each filteredItems as item, idx (item.id)}
            <button
              type="button"
              role="option"
              aria-selected={idx === selectedIndex}
              data-palette-idx={idx}
              class="palette-row"
              class:selected={idx === selectedIndex}
              onmouseenter={() => {
                selectedIndex = idx;
              }}
              onclick={() => executeItem(item)}
            >
              <span class="palette-icon">
                <Icon name={item.icon} size={15} />
              </span>
              <span class="palette-main">
                <span class="palette-label">{item.label}</span>
                <span class="palette-detail">{item.detail}</span>
              </span>
              <span class="palette-meta">
                {#if item.badge}
                  <span class="palette-cat">{item.badge}</span>
                {/if}
                {#if item.ready !== undefined}
                  <span class="palette-cat">{item.ready ? 'Prêt' : 'Bloqué'}</span>
                {/if}
                <span class="palette-cat">{item.category}</span>
                {#if item.shortcut}
                  <kbd class="palette-kbd">{item.shortcut}</kbd>
                {/if}
              </span>
            </button>
          {/each}
        {/if}
      </div>

      <div class="palette-footer">
        {#if copiedNotice}
          <span>{copiedNotice}</span>
        {:else}
          <span><kbd>↑↓</kbd> Naviguer</span>
          <span><kbd>Entrée</kbd> Exécuter</span>
          <span><kbd>Échap</kbd> Fermer</span>
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .palette-scrim {
    position: fixed;
    inset: 0;
    z-index: 1200;
    background: color-mix(in srgb, var(--bg-panel) 45%, rgba(0, 0, 0, 0.55));
    display: flex;
    align-items: flex-start;
    justify-content: center;
    padding-top: min(14vh, 110px);
  }

  .palette-dialog {
    width: min(640px, 92vw);
    max-height: min(520px, 74vh);
    display: flex;
    flex-direction: column;
    background: var(--bg-panel);
    color: var(--text-primary);
    border: 1px solid var(--separator);
    border-radius: 12px;
    box-shadow: var(--shadow-floating);
    overflow: hidden;
  }

  .palette-header {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 14px;
    border-bottom: 1px solid var(--separator);
    background: var(--bg-surface);
    color: var(--text-secondary);
  }

  .palette-input {
    flex: 1;
    min-width: 0;
    border: none;
    background: transparent;
    color: var(--text-primary);
    font-size: 14px;
    outline: none;
  }

  .palette-input::placeholder {
    color: var(--text-muted);
  }

  .palette-close {
    width: 26px;
    height: 26px;
    border: 1px solid var(--separator);
    border-radius: 6px;
    background: var(--bg-panel);
    color: var(--text-secondary);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }

  .palette-close:hover {
    background: var(--bg-surface-hover);
    color: var(--text-primary);
  }

  .palette-list {
    flex: 1;
    overflow-y: auto;
    padding: 6px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .palette-empty {
    padding: 28px 16px;
    text-align: center;
    color: var(--text-muted);
    font-size: 13px;
  }

  .palette-row {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    border: 1px solid transparent;
    border-radius: 8px;
    background: transparent;
    color: var(--text-primary);
    text-align: left;
    cursor: pointer;
  }

  .palette-row:hover,
  .palette-row.selected {
    background: var(--bg-selection);
    border-color: var(--separator);
  }

  .palette-row.selected .palette-icon {
    color: var(--accent);
  }

  .palette-icon {
    width: 24px;
    height: 24px;
    border-radius: 6px;
    background: var(--bg-surface);
    color: var(--text-secondary);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .palette-main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .palette-label {
    font-size: 13px;
    font-weight: 550;
    color: var(--text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .palette-detail {
    font-size: 11px;
    color: var(--text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .palette-meta {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
  }

  .palette-cat {
    font-size: 10.5px;
    color: var(--text-secondary);
    background: var(--bg-surface);
    border: 1px solid var(--separator);
    border-radius: 999px;
    padding: 2px 7px;
  }

  .palette-kbd,
  .palette-footer kbd {
    font-family: inherit;
    font-size: 10.5px;
    color: var(--text-secondary);
    background: var(--bg-surface);
    border: 1px solid var(--separator);
    border-radius: 4px;
    padding: 1px 5px;
  }

  .palette-footer {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 8px 14px;
    border-top: 1px solid var(--separator);
    background: var(--bg-surface);
    font-size: 11px;
    color: var(--text-muted);
  }
</style>
