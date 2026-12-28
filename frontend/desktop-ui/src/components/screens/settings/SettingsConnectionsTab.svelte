<script lang="ts">
  import { onMount, tick } from 'svelte';
  import {
    connectionsHub,
    type ConnectionCategoryId,
    type ConnectionServiceStatus,
  } from '../../../lib/connectionsHub.svelte';
  import ConnectionServiceCard from './ConnectionServiceCard.svelte';
  import ConnectionGuidePopover from './ConnectionGuidePopover.svelte';
  import LocalAgentSubscriptionsCard from './LocalAgentSubscriptionsCard.svelte';

  type FilterMode = 'all' | 'oauth' | 'api_key' | 'connected';

  const GROUP_ORDER: Array<{ id: ConnectionCategoryId; label: string; desc: string }> = [
    {
      id: 'google_youtube',
      label: 'Comptes Google & YouTube',
      desc: 'OAuth navigateur & session intégrée CEF',
    },
    {
      id: 'ai_media',
      label: 'IA Voix, Sous-titres & Visuels',
      desc: 'Moteurs 0 € partagés entre Voix, Légendes & Frame Studio',
    },
    {
      id: 'vault_backup',
      label: 'Coffre Cloud & Sauvegardes',
      desc: 'Packs privés, assets réutilisables & sauvegardes SQLite',
    },
    {
      id: 'free_media',
      label: 'Médias & B-roll libres',
      desc: 'Banques photos et vidéos pour le montage',
    },
  ];

  let filter = $state<FilterMode>('all');
  let expandedId = $state<string | null>(null);
  let focusClearTimer: ReturnType<typeof setTimeout> | null = null;

  onMount(() => {
    void connectionsHub.refresh();
    return () => {
      if (focusClearTimer) clearTimeout(focusClearTimer);
    };
  });

  $effect(() => {
    const id = connectionsHub.focusServiceId;
    const services = connectionsHub.status?.services;
    if (!id || !services?.some((s) => s.id === id)) return;
    filter = 'all';
    expandedId = id;
    void tick().then(() =>
      document.getElementById(`conn-card-${id}`)?.scrollIntoView({
        block: 'center',
        behavior: 'smooth',
      }),
    );
    if (focusClearTimer) clearTimeout(focusClearTimer);
    focusClearTimer = setTimeout(() => connectionsHub.setFocusService(null), 4000);
  });

  function toggleExpand(serviceId: string) {
    expandedId = expandedId === serviceId ? null : serviceId;
  }

  function matchesFilter(service: ConnectionServiceStatus, mode: FilterMode): boolean {
    if (mode === 'oauth') {
      return (
        service.authModes.includes('oauth2_pkce') ||
        service.authModes.includes('oauth2_device') ||
        service.authModes.includes('cef_session')
      );
    }
    if (mode === 'api_key') {
      return service.authModes.includes('api_key');
    }
    if (mode === 'connected') {
      return service.configured;
    }
    return true;
  }

  const allServices = $derived(connectionsHub.status?.services ?? []);
  const filteredServices = $derived(allServices.filter((s) => matchesFilter(s, filter)));
  const groupedSections = $derived(
    GROUP_ORDER.map((group) => ({
      ...group,
      items: filteredServices.filter((s) => s.category === group.id),
    })).filter((group) => group.items.length > 0),
  );
  const progressPct = $derived(
    Math.round(
      (connectionsHub.configuredCount / Math.max(1, connectionsHub.totalCount)) * 100,
    ),
  );
</script>

<section class="conn-tab">
  <div class="conn-toolbar">
    <div class="conn-progress-wrap">
      <div class="conn-progress-top">
        <span class="conn-progress-title">
          {connectionsHub.configuredCount} / {connectionsHub.totalCount} services configurés
        </span>
        <span class="conn-progress-sub">0 € · Windows Keyring</span>
      </div>
      <div class="conn-progress-bar" aria-hidden="true">
        <div class="conn-progress-fill" style={`width: ${progressPct}%`}></div>
      </div>
    </div>

    <div class="conn-controls">
      <div class="conn-filters" role="tablist" aria-label="Filtrer les services">
        {#each [
          { id: 'all', label: 'Tous' },
          { id: 'oauth', label: 'OAuth / Navigateur' },
          { id: 'api_key', label: 'Clés API' },
          { id: 'connected', label: 'Connectés' },
        ] as opt}
          <button
            type="button"
            class="filter-pill"
            class:active={filter === opt.id}
            onclick={() => (filter = opt.id as FilterMode)}
          >
            {opt.label}
          </button>
        {/each}
      </div>
      <button
        type="button"
        class="refresh-btn"
        disabled={connectionsHub.loading}
        onclick={() => void connectionsHub.refresh()}
      >
        {connectionsHub.loading ? 'Actualisation…' : 'Actualiser'}
      </button>
    </div>
  </div>

  <LocalAgentSubscriptionsCard />

  {#if connectionsHub.error}
    <div class="conn-banner err" role="alert">{connectionsHub.error}</div>
  {:else if connectionsHub.notice}
    <div class="conn-banner ok" role="status">{connectionsHub.notice}</div>
  {/if}

  {#if connectionsHub.loading && allServices.length === 0}
    <div class="conn-empty">Chargement de l’état des connexions…</div>
  {:else if groupedSections.length === 0}
    <div class="conn-empty">Aucun service ne correspond à ce filtre.</div>
  {:else}
    {#each groupedSections as group (group.id)}
      <section class="conn-group">
        <header class="group-head">
          <h2 class="group-title">{group.label}</h2>
          <p class="group-desc">{group.desc}</p>
        </header>
        <div class="group-grid">
          {#each group.items as service (service.id)}
            <ConnectionServiceCard
              {service}
              expanded={expandedId === service.id}
              onToggleExpand={toggleExpand}
            />
          {/each}
        </div>
      </section>
    {/each}
  {/if}
</section>

{#if connectionsHub.activeGuide}
  <ConnectionGuidePopover guide={connectionsHub.activeGuide} />
{/if}

<style>
  .conn-tab {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .conn-toolbar {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px 14px;
    border-radius: var(--radius-panel);
    border: 1px solid var(--border-subtle);
    background: var(--bg-panel);
  }
  .conn-progress-wrap {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
  .conn-progress-top {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
  .conn-progress-title {
    font-size: 13px;
    font-weight: 700;
  }
  .conn-progress-sub {
    font-size: 11px;
    color: var(--text-muted);
  }
  .conn-progress-bar {
    height: 5px;
    border-radius: var(--radius-pill);
    background: var(--bg-surface);
    overflow: hidden;
  }
  .conn-progress-fill {
    height: 100%;
    border-radius: var(--radius-pill);
    background: var(--accent);
    transition: width 180ms ease;
  }
  .conn-controls {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
  .conn-filters {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }
  .filter-pill {
    padding: 5px 10px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    color: var(--text-secondary);
    font-size: 11.5px;
    font-weight: 600;
    cursor: pointer;
  }
  .filter-pill.active {
    background: var(--accent-soft);
    border-color: var(--accent-stroke);
    color: var(--accent);
  }
  .refresh-btn {
    padding: 5px 11px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-strong);
    background: var(--bg-surface);
    color: var(--text-primary);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }
  .refresh-btn:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }
  .conn-banner {
    padding: 9px 12px;
    border-radius: var(--radius-sm);
    font-size: 12px;
  }
  .conn-banner.ok {
    background: var(--success-soft);
    color: var(--success);
    border: 1px solid var(--success);
  }
  .conn-banner.err {
    background: var(--error-soft);
    color: var(--error);
    border: 1px solid var(--error);
  }
  .conn-empty {
    padding: 20px;
    border-radius: var(--radius-panel);
    border: 1px dashed var(--border-strong);
    text-align: center;
    font-size: 12.5px;
    color: var(--text-muted);
  }
  .conn-group {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .group-head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 10px;
    flex-wrap: wrap;
    padding: 0 2px;
  }
  .group-title {
    margin: 0;
    font-size: 13.5px;
    font-weight: 700;
  }
  .group-desc {
    margin: 0;
    font-size: 11.5px;
    color: var(--text-muted);
  }
  .group-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(340px, 1fr));
    gap: 10px;
  }
</style>
