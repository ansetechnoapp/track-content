<script lang="ts">
  import { onMount } from 'svelte';
  import {
    creatorsRadar,
    type CreatorsRadarTab,
    type RadarCreator,
    type RadarVideo,
  } from '../../lib/creatorsRadar.svelte';
  import {
    REFERENCE_TIERS,
    defaultLangForTier,
    formatCadenceDays,
    formatRelativeDays,
    formatVelocity,
    freshnessTone,
    normalizeFreshness,
    normalizeTier,
    tierBadgeCode,
    tierShortLabel,
    type ReferenceTier,
  } from '../../lib/referenceTiers';
  import { workspaceHub } from '../../lib/workspaceHub.svelte';
  import { channelPlan } from '../../lib/channelPlan.svelte';
  import { activePlanner } from '../../lib/activePlanner.svelte';
  import { app } from '../../lib/state.svelte';

  const tabs: Array<{ id: CreatorsRadarTab; label: string; count: (count: CreatorsRadarSummaryCounts) => number }> = [
    { id: 'followed', label: 'Suivis', count: (c) => c.followed },
    { id: 'outliers', label: 'Ça cartonne', count: (c) => c.outliers },
    { id: 'discovery', label: 'Découverte', count: (c) => c.discovery },
    { id: 'to_study', label: 'À creuser', count: (c) => c.toStudy },
  ];

  interface CreatorsRadarSummaryCounts {
    followed: number;
    outliers: number;
    discovery: number;
    toStudy: number;
  }

  let creatorInput = $state('');
  let addCreatorTier = $state<ReferenceTier>('us_vanguard');
  let videoInput = $state('');
  let apiKeyInput = $state('');
  let apiKeyEditorOpen = $state(false);
  let queryInput = $state('');
  let discoveryTier = $state<ReferenceTier | ''>('');
  let discoveryLang = $state('');
  let discoveryWindowDays = $state<number>(90);
  let busyAction = $state(false);
  let lastChannelId = '';

  const creatorsById = $derived.by(() => {
    const map = new Map<string, RadarCreator>();
    for (const creator of creatorsRadar.creators) {
      map.set(creator.creatorId, creator);
    }
    return map;
  });

  const visibleCreators = $derived(
    creatorsRadar.selectedTierFilter
      ? creatorsRadar.creators.filter(
          (c) => normalizeTier(c.referenceTier) === creatorsRadar.selectedTierFilter,
        )
      : creatorsRadar.creators,
  );

  function selectTierFilter(tier: ReferenceTier | ''): void {
    creatorsRadar.selectedTierFilter = tier;
    if (tier && creatorsRadar.selectedCreatorFilterId) {
      const selected = creatorsById.get(creatorsRadar.selectedCreatorFilterId);
      if (selected && normalizeTier(selected.referenceTier) !== tier) {
        creatorsRadar.selectedCreatorFilterId = '';
      }
    }
    void runAction(() => creatorsRadar.loadVideos());
  }

  const channelId = $derived(workspaceHub.activeChannel?.channelId ?? '');
  const countSummary = $derived<CreatorsRadarSummaryCounts>({
    followed: creatorsRadar.summary?.followedVideoCount ?? 0,
    outliers: creatorsRadar.summary?.outlierVideoCount ?? 0,
    discovery: creatorsRadar.summary?.discoveryVideoCount ?? 0,
    toStudy: creatorsRadar.summary?.toStudyCount ?? 0,
  });

  onMount(() => {
    if (channelId) {
      if (creatorsRadar.summary?.channelId !== channelId) {
        creatorsRadar.discoveryQuery = workspaceHub.activeChannel?.nicheTopic ?? '';
      }
      lastChannelId = channelId;
      queryInput = creatorsRadar.discoveryQuery || workspaceHub.activeChannel?.nicheTopic || '';
      void creatorsRadar.loadAll();
    }
  });

  $effect(() => {
    if (channelId && channelId !== lastChannelId) {
      lastChannelId = channelId;
      creatorsRadar.selectedCreatorFilterId = '';
      creatorsRadar.discoveryQuery = workspaceHub.activeChannel?.nicheTopic ?? '';
      queryInput = creatorsRadar.discoveryQuery;
      void creatorsRadar.loadAll();
    }
  });

  async function runAction(action: () => Promise<void>): Promise<void> {
    busyAction = true;
    creatorsRadar.error = '';
    creatorsRadar.notice = '';
    try {
      await action();
    } catch (error) {
      creatorsRadar.error = error instanceof Error ? error.message : String(error);
    } finally {
      busyAction = false;
    }
  }

  function chooseTab(tab: CreatorsRadarTab): void {
    creatorsRadar.activeTab = tab;
    void runAction(() => creatorsRadar.loadVideos());
  }

  function formatCount(value: number): string {
    return new Intl.NumberFormat('fr-FR', { notation: value >= 10_000 ? 'compact' : 'standard' }).format(value);
  }

  function formatDuration(seconds: number): string {
    const safeSeconds = Math.max(0, Math.floor(seconds));
    return `${String(Math.floor(safeSeconds / 60)).padStart(2, '0')}:${String(safeSeconds % 60).padStart(2, '0')}`;
  }

  function ratioLabel(video: RadarVideo): string {
    const ratio = video.sourceKind === 'discovery_api' ? video.discoveryRatio : video.outlierRatio;
    return `×${ratio >= 10 ? ratio.toFixed(0) : ratio.toFixed(1)}`;
  }

  async function produce(video: RadarVideo): Promise<void> {
    await creatorsRadar.openPlayer(video);
    window.dispatchEvent(new CustomEvent('creators-radar-produce'));
  }

  async function sendToChannelPlan(video: RadarVideo): Promise<void> {
    if (workspaceHub.locked || busyAction) return;
    await runAction(async () => {
      const created = await channelPlan.createItemFromVideo(video.videoId);
      if (created) {
        activePlanner.setWorkspaceMode('channel');
        app.openScreen('planner_canvas');
      }
    });
  }

  function openDiscovery(): void {
    creatorsRadar.activeTab = 'discovery';
    queryInput = creatorsRadar.discoveryQuery || workspaceHub.activeChannel?.nicheTopic || '';
    void runAction(() => creatorsRadar.loadVideos());
  }
</script>

<section class="radar-view" aria-label="Hub Créateurs et Veille">
  <header class="radar-heading">
    <div>
      <div class="eyebrow">VEILLE PAR NICHE</div>
      <h2>{workspaceHub.activeChannel?.name ?? 'Aucune niche active'}</h2>
      <p class="muted">{workspaceHub.activeChannel?.nicheTopic || 'Choisis une niche dans le sélecteur de compte.'}</p>
    </div>
    <div class="heading-actions">
      <span class="creator-count">{creatorsRadar.summary?.creatorCount ?? creatorsRadar.creators.length} créateur(s) suivi(s)</span>
      <span class="tier-mini-bar">
        FR {creatorsRadar.summary?.localLeadersCount ?? 0} · US {creatorsRadar.summary?.usVanguardCount ?? 0} · Croissance {creatorsRadar.summary?.risingChallengersCount ?? 0}
        {#if (creatorsRadar.summary?.staleCreatorCount ?? 0) > 0}
          · <span class="stale-mini">Dormants {creatorsRadar.summary?.staleCreatorCount}</span>
        {/if}
      </span>
      <button type="button" class="button primary" disabled={creatorsRadar.syncing || workspaceHub.locked} onclick={() => void runAction(() => creatorsRadar.sync())}>
        {creatorsRadar.syncing ? 'Synchronisation…' : 'Synchroniser'}
      </button>
    </div>
  </header>

  <div class="key-row">
    <button type="button" class="key-status" class:configured={creatorsRadar.apiKeyConfigured} aria-expanded={apiKeyEditorOpen} onclick={() => (apiKeyEditorOpen = !apiKeyEditorOpen)}>
      <span class="status-dot"></span>
      Clé YouTube Data API v3 · {creatorsRadar.apiKeyConfigured ? 'Configurée' : 'À configurer'}
      <span class="muted">{apiKeyEditorOpen ? 'Masquer' : 'Gérer'}</span>
    </button>
    {#if creatorsRadar.summary?.lastSyncedAtMs}
      <span class="muted">Dernière synchro · {new Date(creatorsRadar.summary.lastSyncedAtMs).toLocaleString('fr-FR')}</span>
    {/if}
  </div>
  {#if apiKeyEditorOpen}
    <div class="key-editor">
      <p>Dans Google Cloud Console, active YouTube Data API v3 et crée une clé API, puis colle-la ici. Elle sera stockée dans le Keyring du compte actif et permet la découverte ainsi que l’enrichissement des vidéos.</p>
      {#if !workspaceHub.locked}
        <div class="inline-form">
          <input aria-label="Clé YouTube Data API v3" type="password" autocomplete="off" placeholder="Coller la clé API" bind:value={apiKeyInput} />
          <button type="button" class="button primary" disabled={busyAction || !apiKeyInput.trim()} onclick={() => void runAction(async () => {
            await creatorsRadar.saveApiKey(apiKeyInput);
            apiKeyInput = '';
          })}>Enregistrer la clé</button>
          {#if creatorsRadar.apiKeyConfigured}
            <button type="button" class="button" disabled={busyAction} onclick={() => void runAction(() => creatorsRadar.deleteApiKey())}>Retirer</button>
          {/if}
        </div>
      {:else}
        <p class="warning-text">Déverrouille le compte actif pour gérer sa clé API.</p>
      {/if}
    </div>
  {/if}

  <div class="quick-actions">
    <form class="quick-form" onsubmit={(event) => {
      event.preventDefault();
      void runAction(async () => {
        await creatorsRadar.addCreator(creatorInput, {
          referenceTier: addCreatorTier,
          marketLang: defaultLangForTier(addCreatorTier),
        });
        creatorInput = '';
      });
    }}>
      <label for="radar-creator">+ Suivre une chaîne (@handle ou URL)</label>
      <div class="inline-form">
        <input id="radar-creator" placeholder="@createur ou URL de chaîne" bind:value={creatorInput} />
        <select aria-label="Pôle de référence" bind:value={addCreatorTier}>
          <option value="local_leaders">1. Marché FR</option>
          <option value="us_vanguard">2. Avant-Garde US</option>
          <option value="rising_challengers">3. En Croissance</option>
        </select>
        <button type="submit" class="button" disabled={busyAction || workspaceHub.locked || !creatorInput.trim()}>Ajouter</button>
      </div>
    </form>
    <form class="quick-form" onsubmit={(event) => {
      event.preventDefault();
      void runAction(async () => {
        await creatorsRadar.addVideoUrl(videoInput);
        videoInput = '';
      });
    }}>
      <label for="radar-video">+ Coller une URL vidéo</label>
      <div class="inline-form">
        <input id="radar-video" placeholder="https://youtube.com/watch?v=…" bind:value={videoInput} />
        <button type="submit" class="button" disabled={busyAction || workspaceHub.locked || !videoInput.trim()}>Ajouter</button>
      </div>
    </form>
  </div>

  {#if creatorsRadar.error}
    <div class="notice error" role="alert">{creatorsRadar.error}</div>
  {:else if creatorsRadar.notice}
    <div class="notice success" role="status">{creatorsRadar.notice}</div>
  {/if}

  <div class="tabs-bar">
    <div class="tabs" role="tablist" aria-label="Filtres du hub créateurs">
      {#each tabs as tab (tab.id)}
        <button type="button" role="tab" aria-selected={creatorsRadar.activeTab === tab.id} class:active={creatorsRadar.activeTab === tab.id} onclick={() => chooseTab(tab.id)}>
          {tab.label}<span class="tab-count">{tab.count(countSummary)}</span>
        </button>
      {/each}
    </div>
  </div>

  {#if creatorsRadar.activeTab === 'discovery'}
    <form class="discovery-form" onsubmit={(event) => {
      event.preventDefault();
      void runAction(() =>
        creatorsRadar.discover(queryInput, {
          tier: discoveryTier,
          lang: discoveryLang || undefined,
          maxSubs: discoveryTier === 'rising_challengers' ? 150000 : undefined,
          publishedWithinDays: discoveryWindowDays > 0 ? discoveryWindowDays : undefined,
        }),
      );
    }}>
      <div>
        <label for="radar-query">Recherche de vidéos par niche</label>
        <p class="muted">La recherche utilise la clé gratuite YouTube Data API v3 du compte actif.</p>
      </div>
      <div class="discovery-controls">
        <input id="radar-query" bind:value={queryInput} placeholder="Sujet ou mots-clés" />
        <select aria-label="Pôle cible" bind:value={discoveryTier}>
          <option value="">Tous pôles</option>
          <option value="rising_challengers">En Croissance (≤ 150K abos)</option>
          <option value="us_vanguard">Avant-Garde US</option>
          <option value="local_leaders">Marché FR</option>
        </select>
        <select aria-label="Langue cible" bind:value={discoveryLang}>
          <option value="">Auto</option>
          <option value="fr">FR</option>
          <option value="en">EN</option>
        </select>
        <select aria-label="Fenêtre de publication" bind:value={discoveryWindowDays}>
          <option value={90}>90 derniers jours</option>
          <option value={30}>30 derniers jours</option>
          <option value={180}>180 derniers jours</option>
          <option value={0}>Toutes dates</option>
        </select>
      </div>
      <button type="submit" class="button primary" disabled={busyAction || creatorsRadar.discovering || workspaceHub.locked || !creatorsRadar.apiKeyConfigured || !queryInput.trim()}>
        {creatorsRadar.discovering ? 'Recherche…' : 'Rechercher des outsiders'}
      </button>
      {#if !creatorsRadar.apiKeyConfigured}
        <button type="button" class="text-button" onclick={() => (apiKeyEditorOpen = true)}>Configurer la clé YouTube Data API v3</button>
      {/if}
    </form>
  {/if}

  <div class="filter-row">
    <div class="tier-filter-pills" role="group" aria-label="Filtrer par pôle">
      <button
        type="button"
        class="tier-pill"
        class:active={creatorsRadar.selectedTierFilter === ''}
        onclick={() => selectTierFilter('')}
      >
        Tous
      </button>
      {#each REFERENCE_TIERS as tier (tier)}
        <button
          type="button"
          class="tier-pill"
          class:active={creatorsRadar.selectedTierFilter === tier}
          onclick={() => selectTierFilter(tier)}
        >
          {tierShortLabel(tier)}
        </button>
      {/each}
    </div>
    <div class="filters">
      <label class="shorts-toggle">
        <input type="checkbox" bind:checked={creatorsRadar.recentOnly90d} onchange={() => void runAction(() => creatorsRadar.loadVideos())} />
        Récents &lt; 90 j
      </label>
      <label class="creator-filter">
        <span class="sr-only">Filtrer par créateur</span>
        <select aria-label="Filtrer par créateur" bind:value={creatorsRadar.selectedCreatorFilterId} onchange={() => void runAction(() => creatorsRadar.loadVideos())}>
          <option value="">Tous les créateurs</option>
          {#each visibleCreators as creator (creator.creatorId)}
            <option value={creator.creatorId}>{creator.title}</option>
          {/each}
        </select>
      </label>
      <label class="shorts-toggle">
        <input type="checkbox" bind:checked={creatorsRadar.includeShorts} onchange={() => void runAction(() => creatorsRadar.loadVideos())} />
        Inclure les Shorts
      </label>
    </div>
  </div>

  {#if visibleCreators.length}
    <div class="creator-strip" aria-label="Créateurs suivis">
      {#each visibleCreators as creator (creator.creatorId)}
        {@const tier = normalizeTier(creator.referenceTier)}
        {@const tone = freshnessTone(normalizeFreshness(creator.freshnessStatus))}
        <span class="creator-chip" class:filtered={creatorsRadar.selectedCreatorFilterId === creator.creatorId}>
          <button
            type="button"
            class="creator-name"
            title={`Médiane ${formatCadenceDays(creator.medianUploadIntervalDays)} · Dernière : ${formatRelativeDays(creator.lastUploadAtMs)}`}
            onclick={() => {
              creatorsRadar.selectedCreatorFilterId = creatorsRadar.selectedCreatorFilterId === creator.creatorId ? '' : creator.creatorId;
              void runAction(() => creatorsRadar.loadVideos());
            }}
          >
            <span class="chip-dot dot-{tone}"></span>
            <span class="chip-tier">[{tier === 'rising_challengers' ? '↗' : tierBadgeCode(tier)}]</span>
            {creator.title}{creator.handle ? ` · ${creator.handle}` : ''}
          </button>
          <button type="button" class="remove-creator" aria-label={`Retirer ${creator.title}`} disabled={workspaceHub.locked} onclick={() => void runAction(() => creatorsRadar.removeCreator(creator.creatorId))}>×</button>
        </span>
      {/each}
    </div>
  {/if}

  {#if creatorsRadar.loading}
    <div class="empty-state" aria-live="polite">Chargement du Hub Créateurs…</div>
  {:else if creatorsRadar.videos.length}
    <div class="video-grid">
      {#each creatorsRadar.videos as video (video.videoId)}
        <article class="video-card">
          <button type="button" class="thumbnail" aria-label={`Regarder ${video.title}`} onclick={() => void creatorsRadar.openPlayer(video)}>
            <img src={video.thumbnailUrl || `https://i.ytimg.com/vi/${video.youtubeVideoId}/hqdefault.jpg`} alt="" loading="lazy" onerror={(event) => event.currentTarget.setAttribute('hidden', '')} />
            <span class="duration">{formatDuration(video.durationSec)}</span>
            <span class="ratio" class:discovery={video.sourceKind === 'discovery_api'}>
              {video.sourceKind === 'discovery_api' ? `Découverte ${ratioLabel(video)}` : video.outlierRatio >= 1.5 ? `Outlier ${ratioLabel(video)}` : 'Suivi'}
            </span>
          </button>
          <div class="video-info">
            <h3 title={video.title}>{video.title}</h3>
            <div class="video-meta">
              {#if video.creatorId && creatorsById.has(video.creatorId)}
                {@const owner = creatorsById.get(video.creatorId)!}
                <span class="meta-creator">
                  <span class="meta-tier-badge">{tierBadgeCode(normalizeTier(owner.referenceTier))}</span>
                  {video.creatorTitle || owner.title}
                </span>
                <span>
                  {formatCount(video.viewCount)} vues · {formatRelativeDays(video.publishedAtMs)}
                  {#if normalizeTier(owner.referenceTier) === 'rising_challengers' && owner.growthVelocityScore >= 1.5}
                    · <strong class="meta-velocity">Élan {formatVelocity(owner.growthVelocityScore)}</strong>
                  {/if}
                </span>
              {:else}
                <span>{video.creatorTitle || 'Créateur inconnu'}</span>
                <span>{formatCount(video.viewCount)} vues · {formatRelativeDays(video.publishedAtMs)}</span>
              {/if}
            </div>
            {#if video.sponsors.length}
              <div class="sponsors" aria-label="Sponsors détectés">
                {#each video.sponsors as sponsor (sponsor)}<span>{sponsor}</span>{/each}
              </div>
            {/if}
            <div class="card-actions">
              <button type="button" class="button" onclick={() => void creatorsRadar.openPlayer(video)}>Regarder</button>
              <button type="button" class="button" class:triaged={video.status === 'to_study'} disabled={workspaceHub.locked} onclick={() => void runAction(() => creatorsRadar.updateVideo(video.videoId, { status: video.status === 'to_study' ? 'inbox' : 'to_study' }).then(() => creatorsRadar.loadVideos()))}>
                {video.status === 'to_study' ? 'À creuser ✓' : 'À creuser'}
              </button>
              <button
                type="button"
                class="button"
                disabled={workspaceHub.locked || busyAction || channelPlan.busyItemId === video.videoId}
                onclick={() => void sendToChannelPlan(video)}
              >+ Plan Chaîne</button>
              <button type="button" class="button primary" onclick={() => void produce(video)}>Produire</button>
            </div>
          </div>
        </article>
      {/each}
    </div>
  {:else if creatorsRadar.activeTab === 'followed' && !creatorsRadar.creators.length}
    <div class="empty-state">
      <strong>Aucune chaîne suivie pour cette niche.</strong>
      <span>Ajoute un handle ou une URL de chaîne pour commencer la veille.</span>
    </div>
  {:else}
    <div class="empty-state">
      <strong>{creatorsRadar.activeTab === 'outliers' ? 'Aucun outlier repéré.' : creatorsRadar.activeTab === 'discovery' ? 'Aucun résultat de découverte.' : 'Rien à creuser pour le moment.'}</strong>
      <span>{creatorsRadar.activeTab === 'discovery' ? 'Essaie une requête liée à la niche active.' : 'Synchronise les créateurs suivis ou ajoute une URL vidéo.'}</span>
      {#if creatorsRadar.activeTab !== 'discovery'}
        <button type="button" class="text-button" onclick={openDiscovery}>Explorer la découverte</button>
      {/if}
    </div>
  {/if}
</section>

<style>
  .radar-view { container-type:inline-size; min-height:100%; padding:18px 22px 28px; display:flex; flex-direction:column; gap:14px; color:var(--text-primary); }
  .radar-view > * { flex-shrink:0; }
  .radar-heading { display:flex; justify-content:space-between; align-items:flex-start; gap:18px; flex-wrap:wrap; }
  .radar-heading h2 { margin:2px 0 3px; font-size:22px; font-weight:650; }
  .radar-heading p { margin:0; }
  .eyebrow { color:var(--text-muted); font-size:10px; font-weight:700; letter-spacing:.11em; }
  .muted { color:var(--text-muted); font-size:12px; }
  .heading-actions { display:flex; align-items:center; gap:12px; flex-wrap:wrap; }
  .creator-count { color:var(--text-secondary); font-size:12px; }
  .button,.text-button { border:1px solid var(--separator); border-radius:var(--radius-capsule); padding:7px 11px; background:var(--bg-surface); color:var(--text-primary); font-size:12px; font-weight:600; cursor:pointer; white-space:nowrap; }
  .button:hover,.text-button:hover { background:var(--bg-surface-hover); }
  .button.primary { border-color:var(--accent-stroke); background:var(--accent-soft); color:var(--accent); }
  .button:disabled { opacity:.5; cursor:not-allowed; }
  .key-row { display:flex; justify-content:space-between; align-items:center; gap:12px; flex-wrap:wrap; padding:9px 12px; border:1px solid var(--separator); border-radius:var(--radius-panel); background:var(--bg-panel); }
  .key-status { display:flex; align-items:center; gap:8px; border:0; background:transparent; color:var(--text-primary); font:inherit; font-size:12px; cursor:pointer; }
  .key-status .muted { margin-left:6px; }
  .status-dot { width:8px; height:8px; border-radius:var(--radius-pill); background:var(--warning); }
  .key-status.configured .status-dot { background:var(--success); }
  .key-editor { padding:12px; border:1px solid var(--separator); border-radius:var(--radius-panel); background:var(--bg-surface); }
  .key-editor p { margin:0 0 10px; color:var(--text-secondary); font-size:12px; }
  .inline-form { display:flex; align-items:center; gap:8px; min-width:0; }
  input,select { min-width:0; border:1px solid var(--separator); border-radius:var(--radius-capsule); padding:8px 10px; background:var(--bg-app); color:var(--text-primary); font-size:12px; }
  input:focus-visible,select:focus-visible,button:focus-visible { outline:2px solid var(--accent); outline-offset:2px; }
  .inline-form input { flex:1; }
  .quick-actions { display:grid; grid-template-columns:repeat(2,minmax(0,1fr)); gap:12px; }
  .quick-form { min-width:0; padding:11px 12px; border:1px solid var(--separator); border-radius:var(--radius-panel); background:var(--bg-panel); }
  .quick-form label,.discovery-form label { display:block; margin-bottom:8px; font-size:12px; font-weight:650; }
  .notice { padding:8px 11px; border-radius:var(--radius-capsule); font-size:12px; }
  .notice.error { border:1px solid color-mix(in srgb,var(--error) 45%,transparent); background:var(--error-soft); color:var(--error); }
  .notice.success { border:1px solid color-mix(in srgb,var(--success) 40%,transparent); background:var(--success-soft); color:var(--success); }
  .tabs-bar { padding-bottom:5px; border-bottom:1px solid var(--separator); }
  .tabs { display:flex; gap:4px; flex-wrap:wrap; }
  .tabs button { display:flex; align-items:center; gap:7px; padding:7px 10px; border:1px solid transparent; border-radius:var(--radius-capsule); background:transparent; color:var(--text-secondary); font:inherit; font-size:12px; cursor:pointer; }
  .tabs button:hover { background:var(--bg-surface); }
  .tabs button.active { border-color:var(--accent-stroke); background:var(--accent-soft); color:var(--accent); font-weight:650; }
  .tab-count { min-width:18px; padding:1px 5px; border-radius:var(--radius-pill); background:var(--bg-surface); font-size:10px; text-align:center; }
  .filter-row { display:flex; justify-content:flex-end; align-items:center; gap:12px; flex-wrap:wrap; }
  .filters { display:flex; align-items:center; gap:14px; }
  .creator-filter select { max-width:210px; }
  .shorts-toggle { display:flex; align-items:center; gap:6px; color:var(--text-secondary); font-size:11px; white-space:nowrap; }
  .shorts-toggle input { accent-color:var(--accent); }
  .creator-strip { display:flex; flex-wrap:wrap; overflow:visible; align-items:center; gap:6px; padding:2px 0; }
  .creator-chip { display:flex; align-items:center; flex:0 0 auto; border:1px solid var(--separator); border-radius:var(--radius-pill); background:var(--bg-surface); }
  .creator-chip.filtered { border-color:var(--accent); background:var(--accent-soft); }
  .creator-name,.remove-creator { border:0; background:transparent; color:var(--text-secondary); font:inherit; font-size:11px; cursor:pointer; }
  .creator-name { padding:5px 8px 5px 10px; }
  .remove-creator { padding:5px 8px 5px 3px; color:var(--text-muted); }
  .remove-creator:disabled { opacity:.45; }
  .discovery-form { display:grid; grid-template-columns:minmax(180px,1fr) minmax(180px,1.2fr) auto; align-items:center; gap:10px; padding:12px; border:1px solid var(--separator); border-radius:var(--radius-panel); background:var(--bg-panel); }
  .discovery-form label { margin:0; }
  .discovery-form p { margin:3px 0 0; }
  .discovery-form input { width:100%; }
  .text-button { border:0; background:transparent; color:var(--accent); }
  .warning-text { color:var(--warning) !important; }
  .video-grid { display:grid; grid-template-columns:repeat(4,minmax(0,1fr)); gap:12px; }
  .video-card { min-width:0; overflow:hidden; border:1px solid var(--separator); border-radius:var(--radius-card); background:var(--bg-panel); box-shadow:var(--shadow-island); }
  .thumbnail { position:relative; display:block; width:100%; aspect-ratio:16/9; overflow:hidden; padding:0; border:0; background:var(--bg-code); cursor:pointer; }
  .thumbnail img { width:100%; height:100%; object-fit:cover; }
  .duration,.ratio { position:absolute; bottom:8px; padding:3px 6px; border-radius:var(--radius-sm); background:var(--bg-app); color:var(--text-primary); font-size:10px; font-weight:650; }
  .duration { right:8px; }
  .ratio { left:8px; border:1px solid color-mix(in srgb,var(--success) 45%,transparent); background:var(--success-soft); color:var(--success); }
  .ratio.discovery { border-color:var(--accent-stroke); background:var(--accent-soft); color:var(--accent); }
  .video-info { padding:11px 12px 12px; }
  .video-info h3 { display:-webkit-box; min-height:38px; margin:0 0 7px; overflow:hidden; -webkit-box-orient:vertical; -webkit-line-clamp:2; line-clamp:2; font-size:13px; line-height:1.45; }
  .video-meta { display:flex; justify-content:space-between; gap:8px; color:var(--text-muted); font-size:11px; }
  .video-meta span:first-child { overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
  .sponsors { display:flex; gap:5px; flex-wrap:wrap; margin-top:8px; }
  .sponsors span { padding:2px 6px; border-radius:var(--radius-pill); background:var(--warning-soft); color:var(--warning); font-size:10px; }
  .card-actions { display:flex; gap:6px; flex-wrap:wrap; margin-top:10px; }
  .card-actions .button { padding:5px 8px; font-size:11px; }
  .card-actions .triaged { border-color:var(--warning); color:var(--warning); }
  .empty-state { display:flex; flex-direction:column; align-items:center; justify-content:center; gap:8px; min-height:160px; padding:22px; border:1px dashed var(--separator); border-radius:var(--radius-panel); color:var(--text-secondary); text-align:center; }
  .empty-state strong { color:var(--text-primary); font-size:14px; }
  .empty-state span { max-width:420px; font-size:12px; }
  .sr-only { position:absolute; width:1px; height:1px; overflow:hidden; clip:rect(0,0,0,0); white-space:nowrap; }
  @container (max-width:1159px) { .video-grid { grid-template-columns:repeat(3,minmax(0,1fr)); } }
  @container (max-width:839px) { .video-grid { grid-template-columns:repeat(2,minmax(0,1fr)); } }
  @container (max-width:559px) { .video-grid { grid-template-columns:1fr; } }
  @media (max-width:900px) { .discovery-form { grid-template-columns:1fr; } .quick-actions { grid-template-columns:1fr; } }
  .tier-mini-bar { font-size:11px; color:var(--text-secondary); padding:4px 8px; border-radius:var(--radius-pill); border:1px solid var(--separator); background:var(--bg-surface); }
  .stale-mini { color:var(--warning); font-weight:650; }
  .discovery-controls { display:flex; flex-wrap:wrap; gap:6px; align-items:center; }
  .discovery-controls input { flex:1 1 180px; }
  .tier-filter-pills { display:flex; flex-wrap:wrap; gap:6px; margin-right:auto; }
  .tier-pill { padding:4px 10px; border-radius:var(--radius-pill); border:1px solid var(--separator); background:var(--bg-surface); color:var(--text-secondary); font-size:11px; font-weight:600; cursor:pointer; }
  .tier-pill.active { border-color:var(--accent); background:var(--accent-soft); color:var(--accent); }
  .chip-dot { display:inline-block; width:7px; height:7px; border-radius:999px; margin-right:4px; vertical-align:middle; }
  .chip-dot.dot-ok { background:var(--success); }
  .chip-dot.dot-warn { background:var(--warning); }
  .chip-dot.dot-err { background:var(--error); }
  .chip-dot.dot-idle { background:var(--text-muted); }
  .chip-tier { font-size:10px; color:var(--text-muted); margin-right:3px; }
  .meta-creator { display:inline-flex; align-items:center; gap:4px; min-width:0; }
  .meta-tier-badge { padding:1px 5px; border-radius:var(--radius-sm); border:1px solid var(--separator); background:var(--bg-surface); color:var(--text-secondary); font-size:10px; font-weight:600; }
  .meta-velocity { color:var(--accent); font-weight:700; }
</style>
