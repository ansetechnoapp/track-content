<script lang="ts">
  import { untrack } from 'svelte';
  import '../../styles/creators-radar.css';
  import Icon from '../Icon.svelte';
  import CreatorsRadarBriefing from './CreatorsRadarBriefing.svelte';
  import CreatorsRadarManageDrawer from './CreatorsRadarManageDrawer.svelte';
  import { creatorsRadar, type CreatorsRadarTab, type RadarVideo } from '../../lib/creatorsRadar.svelte';
  import { activePlanner } from '../../lib/activePlanner.svelte';
  import { channelPlan } from '../../lib/channelPlan.svelte';
  import { workspaceHub } from '../../lib/workspaceHub.svelte';
  import { normalizeTier } from '../../lib/referenceTiers';
  import { app } from '../../lib/state.svelte';

  let { onOpenWorkshop }: { onOpenWorkshop?: () => void } = $props();

  type SortMode = 'recent' | 'outlier' | 'views';

  let sortMode = $state<SortMode>('recent');
  let search = $state('');
  let discoverQuery = $state('');
  let showApiKey = $state(false);
  let apiKeyDraft = $state('');
  let drawerMode = $state<'add' | 'manage' | null>(null);

  $effect(() => {
    const channelId = workspaceHub.activeChannel?.channelId;
    if (!channelId) return;
    untrack(() => {
      void creatorsRadar.loadAll();
    });
  });

  const creatorsForTier = $derived.by(() => {
    if (!creatorsRadar.selectedTierFilter) return creatorsRadar.creators;
    return creatorsRadar.creators.filter(
      (c) => normalizeTier(c.referenceTier) === creatorsRadar.selectedTierFilter,
    );
  });

  const filteredVideos = $derived.by(() => {
    let list = [...creatorsRadar.videos];

    const q = search.trim().toLowerCase();
    if (q) {
      list = list.filter(
        (v) =>
          v.title.toLowerCase().includes(q) ||
          v.creatorTitle.toLowerCase().includes(q),
      );
    }

    if (sortMode === 'outlier') {
      list.sort((a, b) => b.outlierRatio - a.outlierRatio);
    } else if (sortMode === 'views') {
      list.sort((a, b) => (b.viewCount ?? 0) - (a.viewCount ?? 0));
    } else {
      list.sort((a, b) => (b.publishedAtMs ?? 0) - (a.publishedAtMs ?? 0));
    }
    return list;
  });

  function switchTab(tab: CreatorsRadarTab): void {
    creatorsRadar.activeTab = tab;
    void creatorsRadar.loadVideos();
  }

  const publishedDay = new Intl.DateTimeFormat('fr-FR', { day: 'numeric', month: 'short', year: 'numeric' });

  function formatDuration(sec: number): string {
    const m = Math.floor(sec / 60);
    const s = Math.floor(sec % 60);
    return `${m}:${String(s).padStart(2, '0')}`;
  }

  async function sendToChannelPlan(video: RadarVideo): Promise<void> {
    const created = await channelPlan.createItemFromVideo(video.videoId);
    if (created) {
      activePlanner.setWorkspaceMode('channel');
      app.openScreen('planner_canvas');
    }
  }

  /** Répare le bouton Produire : crée un Brief Remake structuré et ouvre le Plan Chaîne prêt à lancer. */
  async function produce(video: RadarVideo): Promise<void> {
    const created = await channelPlan.createRemakeBrief({ videoIds: [video.videoId] });
    if (created) {
      activePlanner.setWorkspaceMode('channel');
      app.openScreen('planner_canvas');
    }
  }

  async function produceCreatorRemakeBrief(): Promise<void> {
    const creatorId = creatorsRadar.selectedCreatorFilterId;
    if (!creatorId) return;
    const created = await channelPlan.createRemakeBrief({ creatorId, maxVideos: 5 });
    if (created) {
      activePlanner.setWorkspaceMode('channel');
      app.openScreen('planner_canvas');
    }
  }

  async function saveApiKey(): Promise<void> {
    if (!apiKeyDraft.trim()) return;
    await creatorsRadar.saveApiKey(apiKeyDraft.trim());
    apiKeyDraft = '';
    showApiKey = false;
  }

  function submitDiscover(e: SubmitEvent): void {
    e.preventDefault();
    if (!discoverQuery.trim()) return;
    void creatorsRadar.discover(discoverQuery.trim());
  }
</script>

<section class="cr-root" aria-label="Veille & Radar">
  <header class="cr-topbar">
    <div class="cr-topbar-left">
      <h1 class="cr-title">Veille &amp; Radar</h1>
      {#if workspaceHub.activeChannel?.name}
        <span class="cr-niche-pill">
          {workspaceHub.activeChannel.name}
        </span>
      {/if}
      <button
        type="button"
        class="cr-api-pill"
        class:ok={creatorsRadar.apiKeyConfigured}
        onclick={() => (showApiKey = !showApiKey)}
        title="Configurer la clé API YouTube"
      >
        {creatorsRadar.apiKeyConfigured ? 'API OK' : 'Clé API'}
      </button>
      {#if creatorsRadar.summary?.lastSyncedAtMs}
        <span class="cr-sync-time mono">
          Synchro : {new Date(creatorsRadar.summary.lastSyncedAtMs).toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' })}
        </span>
      {/if}
    </div>

    <div class="cr-topbar-actions">
      <button type="button" class="btn sm" disabled={workspaceHub.locked} onclick={() => (drawerMode = 'add')}>
        + Ajouter
      </button>
      <button type="button" class="btn sm" onclick={() => (drawerMode = 'manage')}>
        Gérer
      </button>
      <button
        type="button"
        class="btn primary sm"
        disabled={creatorsRadar.syncing || workspaceHub.locked}
        onclick={() => void creatorsRadar.sync()}
      >
        {creatorsRadar.syncing ? 'Synchro…' : 'Synchroniser'}
      </button>
      {#if onOpenWorkshop}
        <button type="button" class="btn sm" onclick={onOpenWorkshop}>
          Recettes rapides
        </button>
      {/if}
    </div>
  </header>

  {#if creatorsRadar.error}
    <div class="cr-banner error" role="alert">{creatorsRadar.error}</div>
  {:else if creatorsRadar.notice}
    <div class="cr-banner info">{creatorsRadar.notice}</div>
  {/if}

  {#if showApiKey}
    <div class="cr-api-bar">
      <input
        type="password"
        placeholder="Clé YouTube Data API v3…"
        bind:value={apiKeyDraft}
      />
      <button type="button" class="btn primary xs" onclick={() => void saveApiKey()}>
        Enregistrer
      </button>
      <button type="button" class="btn xs" onclick={() => (showApiKey = false)}>
        Fermer
      </button>
    </div>
  {/if}

  <CreatorsRadarBriefing onOpenManage={() => (drawerMode = 'manage')} />

  <div class="cr-filter-bar">
    <div class="cr-tabs" role="tablist">
      <button type="button" class="cr-tab" class:active={creatorsRadar.activeTab === 'followed'} onclick={() => switchTab('followed')}>
        Suivies
      </button>
      <button type="button" class="cr-tab" class:active={creatorsRadar.activeTab === 'outliers'} onclick={() => switchTab('outliers')}>
        Ça cartonne
      </button>
      <button type="button" class="cr-tab" class:active={creatorsRadar.activeTab === 'discovery'} onclick={() => switchTab('discovery')}>
        Découverte
      </button>
      <button type="button" class="cr-tab" class:active={creatorsRadar.activeTab === 'to_study'} onclick={() => switchTab('to_study')}>
        À creuser
      </button>
    </div>

    <div class="cr-filters-right">
      <select
        class="cr-select"
        aria-label="Filtrer par pôle"
        bind:value={creatorsRadar.selectedTierFilter}
        onchange={() => {
          if (
            creatorsRadar.selectedCreatorFilterId &&
            !creatorsForTier.some((c) => c.creatorId === creatorsRadar.selectedCreatorFilterId)
          ) {
            creatorsRadar.selectedCreatorFilterId = '';
          }
          void creatorsRadar.loadVideos();
        }}
      >
        <option value="">Tous pôles</option>
        <option value="local_leaders">FR</option>
        <option value="us_vanguard">US</option>
        <option value="rising_challengers">Croissance</option>
      </select>
      <select
        class="cr-select"
        aria-label="Filtrer par créateur"
        bind:value={creatorsRadar.selectedCreatorFilterId}
        onchange={() => void creatorsRadar.loadVideos()}
      >
        <option value="">Tous créateurs</option>
        {#each creatorsForTier as c (c.creatorId)}
          <option value={c.creatorId}>{c.title}</option>
        {/each}
      </select>
      {#if creatorsRadar.selectedCreatorFilterId}
        <button
          type="button"
          class="btn xs active"
          title="Synthétiser un Brief Remake à partir des 3–5 meilleures vidéos de ce créateur"
          disabled={workspaceHub.locked || channelPlan.busyItemId === creatorsRadar.selectedCreatorFilterId}
          onclick={() => void produceCreatorRemakeBrief()}
        >
          ✦ Brief Remake (3–5 vidéos)
        </button>
      {/if}
      <label class="cr-check">
        <input
          type="checkbox"
          bind:checked={creatorsRadar.recentOnly90d}
          onchange={() => void creatorsRadar.loadVideos()}
        />
        <span>&lt; 90 j</span>
      </label>
      <label class="cr-check">
        <input
          type="checkbox"
          bind:checked={creatorsRadar.includeShorts}
          onchange={() => void creatorsRadar.loadVideos()}
        />
        <span>Shorts</span>
      </label>
      <select class="cr-select" aria-label="Trier" bind:value={sortMode}>
        <option value="recent">Récent</option>
        <option value="outlier">Outlier</option>
        <option value="views">Vues</option>
      </select>
      <input
        type="search"
        class="cr-search"
        placeholder="Filtrer…"
        bind:value={search}
      />
    </div>
  </div>

  {#if creatorsRadar.activeTab === 'discovery'}
    <form class="cr-discover-bar" onsubmit={submitDiscover}>
      <input
        type="search"
        placeholder="Rechercher un sujet sur YouTube (Découverte)…"
        bind:value={discoverQuery}
      />
      <button type="submit" class="btn primary sm" disabled={creatorsRadar.syncing || workspaceHub.locked}>
        Explorer
      </button>
    </form>
  {/if}

  {#if !creatorsRadar.initialized || (creatorsRadar.loading && creatorsRadar.videos.length === 0)}
    <div class="cr-skeleton-grid" aria-busy="true" aria-label="Chargement des vidéos de veille">
      {#each [0, 1, 2, 3, 4, 5] as i (i)}
        <div class="cr-skeleton-card">
          <div class="cr-skeleton-thumb"></div>
          <div class="cr-skeleton-line long"></div>
          <div class="cr-skeleton-line short"></div>
        </div>
      {/each}
    </div>
  {:else if filteredVideos.length === 0}
    <div class="cr-empty cr-empty-actionable">
      <strong>Aucune vidéo pour ces critères</strong>
      <p class="muted">Ajoute une chaîne de référence dans cette niche ou lance une synchronisation YouTube.</p>
      <div class="cr-empty-btns">
        <button type="button" class="btn primary sm" disabled={workspaceHub.locked} onclick={() => (drawerMode = 'add')}>
          + Ajouter une chaîne
        </button>
        <button type="button" class="btn sm" disabled={creatorsRadar.syncing || workspaceHub.locked} onclick={() => void creatorsRadar.sync()}>
          {creatorsRadar.syncing ? 'Synchro…' : 'Synchroniser'}
        </button>
      </div>
    </div>
  {:else}
    <div class="cr-grid">
      {#each filteredVideos as video (video.videoId)}
        <article class="cr-card">
          <button
            type="button"
            class="cr-thumb"
            onclick={() => void creatorsRadar.openPlayer(video)}
            aria-label={`Ouvrir ${video.title}`}
          >
            {#if video.thumbnailUrl}
              <img src={video.thumbnailUrl} alt="" loading="lazy" />
            {/if}
            {#if video.durationSec > 0}
              <span class="cr-duration mono">{formatDuration(video.durationSec)}</span>
            {/if}
            {#if video.platform === 'tiktok'}
              <span class="cr-signal platform">TikTok</span>
            {:else if video.outlierRatio >= 1.5}
              <span class="cr-signal outlier mono">{video.outlierRatio.toFixed(1)}×</span>
            {:else if video.discoveryRatio >= 1.5}
              <span class="cr-signal discovery">Découverte</span>
            {/if}
          </button>

          <div class="cr-card-body">
            <h3 class="cr-card-title">{video.title}</h3>
            <div class="cr-card-meta">
              <span>{video.creatorTitle}</span>
              {#if video.platform === 'youtube'}
                <span class="mono">· {(video.viewCount ?? 0).toLocaleString('fr-FR')} vues</span>
              {:else if video.publishedAtMs > 0}
                <span>· {publishedDay.format(video.publishedAtMs)}</span>
              {/if}
            </div>

            <div class="cr-card-actions">
              <button
                type="button"
                class="btn xs active"
                disabled={workspaceHub.locked || channelPlan.busyItemId === video.videoId}
                onclick={() => void sendToChannelPlan(video)}
              >
                + Plan Chaîne
              </button>
              <button
                type="button"
                class="btn xs"
                onclick={() => void creatorsRadar.openPlayer(video)}
              >
                Analyser
              </button>
              <button
                type="button"
                class="btn xs"
                class:active-bookmark={video.status === 'to_study'}
                title={video.status === 'to_study' ? 'Retirer de À creuser' : 'Marquer À creuser'}
                aria-label="À creuser"
                disabled={workspaceHub.locked}
                onclick={() =>
                  void creatorsRadar.updateVideo(video.videoId, {
                    status: video.status === 'to_study' ? 'inbox' : 'to_study',
                  })}
              >
                <Icon name="bookmark" size={12} />
              </button>
              <button
                type="button"
                class="btn xs"
                title="Créer un Brief Remake structuré et ouvrir Plan Chaîne"
                aria-label="Produire un Brief Remake"
                disabled={workspaceHub.locked || channelPlan.busyItemId === video.videoId}
                onclick={() => void produce(video)}
              >
                <Icon name="play" size={12} />
              </button>
            </div>
          </div>
        </article>
      {/each}
    </div>
  {/if}
</section>

{#if drawerMode}
  <CreatorsRadarManageDrawer mode={drawerMode} onClose={() => (drawerMode = null)} />
{/if}

<style>
  .cr-empty-actionable {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 28px 16px;
    text-align: center;
  }
  .cr-empty-actionable p {
    margin: 0;
    font-size: 12px;
  }
  .cr-empty-btns {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
    margin-top: 4px;
  }
</style>
