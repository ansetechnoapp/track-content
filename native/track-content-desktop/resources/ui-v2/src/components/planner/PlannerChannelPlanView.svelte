<script lang="ts">
  import { untrack } from 'svelte';
  import Icon from '../Icon.svelte';
  import PlannerAudiencePanel from './PlannerAudiencePanel.svelte';
  import { app } from '../../lib/state.svelte';
  import { workspaceHub } from '../../lib/workspaceHub.svelte';
  import { activePlanner } from '../../lib/activePlanner.svelte';
  import { rpc } from '../../lib/ipc';
  import {
    channelPlan,
    type ChannelPlanBucket,
    type ChannelPlanItemRecord,
    type MonetizationMode,
    type NicheSponsorsSummary,
    type PillarDriftReport,
    type SponsorHintSummaryItem,
    type ChannelPlanItemStatus,
  } from '../../lib/channelPlan.svelte';

  const PILLAR_CMD = 'track-content-desktop channel-plan pillars upsert <pillar.json>';
  const ITEM_CMD = 'track-content-desktop channel-plan items upsert <item.json>';

  const BUCKETS: Array<{ id: ChannelPlanBucket; label: string }> = [
    { id: 'all', label: 'Tous' },
    { id: 'review', label: 'À valider' },
    { id: 'ready', label: 'Prêts' },
    { id: 'active', label: 'En prod' },
    { id: 'publish', label: 'À publier' },
    { id: 'published', label: 'Publiés' },
  ];

  $effect(() => {
    const channelId = workspaceHub.activeChannel?.channelId ?? '';
    if (channelId) {
      untrack(() => void channelPlan.loadBoard({ quiet: true, channelId }));
    }
  });

  function bucketCount(bucket: ChannelPlanBucket): number | null {
    if (bucket === 'review') return channelPlan.reviewCount;
    if (bucket === 'ready') return channelPlan.readyCount;
    if (bucket === 'active') return channelPlan.inProductionCount;
    if (bucket === 'publish') return channelPlan.publishCount;
    if (bucket === 'published') return channelPlan.publishedCount;
    return null;
  }

  function statusLabel(status: ChannelPlanItemStatus): string {
    if (status === 'idea') return 'Idée';
    if (status === 'proposed') return 'Proposé';
    if (status === 'approved') return 'Approuvé';
    if (status === 'scheduled') return 'Planifié';
    if (status === 'in_production') return 'En production';
    if (status === 'ready_to_publish') return 'Prêt à publier';
    if (status === 'published') return 'Publié';
    return 'Abandonné';
  }

  function statusTone(status: ChannelPlanItemStatus): string {
    if (status === 'approved' || status === 'scheduled' || status === 'published') return 'ok';
    if (status === 'in_production' || status === 'ready_to_publish') return 'active';
    if (status === 'proposed' || status === 'idea') return 'warn';
    return 'muted';
  }

  const locked = $derived(workspaceHub.locked);

  function pillarTitle(pillarId: string | null): string {
    if (!pillarId) return 'Sans pilier';
    return channelPlan.pillars.find((p) => p.pillarId === pillarId)?.title ?? 'Sans pilier';
  }

  /** Seuls les piliers qui perdent leur audience portent un badge. */
  const DRIFT_LABELS: Partial<Record<PillarDriftReport['status'], string>> = {
    warning: 'À revoir',
    split_recommended: 'Scission conseillée',
  };
  const drifts = $derived(
    new Map((channelPlan.board?.pillarDrifts ?? []).map((drift) => [drift.pillarId, drift])),
  );
  const platformLabel = $derived(workspaceHub.activeChannel?.platform === 'tiktok' ? 'TikTok' : 'YouTube');

  /** Liens saisis mais pas encore enregistrés. */
  let publishedDrafts = $state<Record<string, string>>({});

  async function savePublished(item: ChannelPlanItemRecord, url: string): Promise<void> {
    if (await channelPlan.savePublishedUrl(item, url)) delete publishedDrafts[item.itemId];
  }

  function copyCli(cmd: string): void {
    app.copyText(cmd, 'Commande copiée dans le presse-papiers.');
  }

  async function handleLaunch(item: ChannelPlanItemRecord, force = false): Promise<void> {
    const report = await channelPlan.launchItem(item.itemId, force ? { force: true } : undefined);
    if (report?.projectId) {
      await activePlanner.openProjectPlan(report.projectId);
    }
  }
  let sponsorsOpen = $state(false);
  let sponsorsLoading = $state(false);
  let sponsorHints = $state<SponsorHintSummaryItem[]>([]);
  let selectedMonetizationItemId = $state('');
  let monetizationMode = $state<MonetizationMode>('adsense_only');
  let monetizationOffer = $state('');
  let monetizationSlotSec = $state(60);

  /** Même limite que le plan de chaîne côté Rust : sous 90 s, l’insertion commence à 5 s et finit avant la fin. */
  const SHORT_VIDEO_MAX_SEC = 90;
  const slotRange = $derived.by(() => {
    const duration = channelPlan.items.find((i) => i.itemId === selectedMonetizationItemId)?.targetDurationSec ?? 0;
    return duration > 0 && duration < SHORT_VIDEO_MAX_SEC ? { min: 5, max: duration - 1 } : { min: 45, max: 3600 };
  });
  const slotSec = $derived(Math.min(slotRange.max, Math.max(slotRange.min, monetizationSlotSec)));

  function durationLabel(seconds: number): string {
    if (seconds < SHORT_VIDEO_MAX_SEC) return `${seconds} s`;
    const rest = seconds % 60;
    return rest && seconds < 600 ? `${Math.floor(seconds / 60)} min ${rest} s` : `${Math.round(seconds / 60)} min`;
  }

  async function loadSponsors() {
    sponsorsLoading = true;
    try {
      const res = (await rpc('creators.sponsors.summary', { limit: 20 })) as NicheSponsorsSummary;
      sponsorHints = res.sponsors ?? [];
    } catch {
      sponsorHints = [];
    } finally {
      sponsorsLoading = false;
    }
  }

  async function saveMonetizationForItem() {
    const item = channelPlan.items.find((i) => i.itemId === selectedMonetizationItemId);
    if (!item) return;
    await rpc('channel_plan.items.upsert', {
      itemId: item.itemId,
      title: item.title,
      monetizationPlan: {
        mode: monetizationMode,
        offerName: monetizationOffer,
        affiliateUrlOrNote: '',
        targetSlotSec: monetizationMode === 'adsense_only' ? null : slotSec,
        disclosureText: '',
      },
    });
    await channelPlan.loadBoard({ quiet: true });
  }
</script>

<div class="pcp-root">
  <section class="pcp-island">
    <header class="pcp-island-head">
      <div>
        <h2>Piliers &amp; Séries de la chaîne</h2>
        <p class="pcp-sub">Répartition éditoriale et formats cibles.</p>
      </div>
      <button
        type="button"
        class="pcp-btn"
        onclick={() => void channelPlan.loadBoard()}
        disabled={channelPlan.loading}
      >
        <Icon name="refresh" size={14} />
        <span>Actualiser</span>
      </button>
    </header>

    {#if channelPlan.pillars.length > 0}
      <div class="pcp-pillars">
        <button
          type="button"
          class="pcp-pillar-pill"
          class:active={channelPlan.filterPillarId === 'all'}
          onclick={() => (channelPlan.filterPillarId = 'all')}
        >
          <span>Tous</span>
          <span class="pcp-count">{channelPlan.summary?.totalItems ?? 0}</span>
        </button>
        {#each channelPlan.pillars as pillar (pillar.pillarId)}
          {@const drift = drifts.get(pillar.pillarId)}
          <button
            type="button"
            class="pcp-pillar-pill"
            class:active={channelPlan.filterPillarId === pillar.pillarId}
            onclick={() => (channelPlan.filterPillarId = pillar.pillarId)}
          >
            <span>{pillar.title}</span>
            {#if pillar.defaultFormat}
              <span class="pcp-tag">{pillar.defaultFormat}</span>
            {/if}
            {#if pillar.targetSharePct > 0}
              <span class="pcp-tag">{pillar.targetSharePct}%</span>
            {/if}
            <span class="pcp-count">{pillar.itemCount}</span>
            {#if drift && DRIFT_LABELS[drift.status]}
              <span class="pcp-badge warn" title={drift.reason}>{DRIFT_LABELS[drift.status]}</span>
            {/if}
          </button>
        {/each}
      </div>
    {:else}
      <div class="pcp-empty-inline">
        <span>Aucun pilier éditorial défini pour cette chaîne.</span>
        <button type="button" class="pcp-btn" onclick={() => void copyCli(PILLAR_CMD)}>
          <Icon name="copy" size={13} />
          <span>Copier commande agent</span>
        </button>
      </div>
    {/if}
  </section>

  <PlannerAudiencePanel />

  <section class="pcp-island">
    <header class="pcp-island-head">
      <div>
        <h2>File des futurs sujets vidéo</h2>
        <p class="pcp-sub">Pipeline éditorial de l'idée jusqu'au lancement en projet.</p>
      </div>
      <div class="pcp-buckets" role="tablist" aria-label="Filtres de statut">
        {#each BUCKETS as bucket (bucket.id)}
          {@const count = bucketCount(bucket.id)}
          <button
            type="button"
            class="pcp-bucket-btn"
            class:active={channelPlan.filterBucket === bucket.id}
            onclick={() => (channelPlan.filterBucket = bucket.id)}
          >
            <span>{bucket.label}</span>
            {#if count !== null}
              <span class="pcp-count">{count}</span>
            {/if}
          </button>
        {/each}
      </div>
    </header>

    {#if channelPlan.error}
      <div class="pcp-error">{channelPlan.error}</div>
    {/if}

    {#if channelPlan.filteredItems.length > 0}
      <div class="pcp-grid">
        {#each channelPlan.filteredItems as item, idx (item.itemId)}
          {@const busy = channelPlan.busyItemId === item.itemId}
          {@const inProd = item.status === 'in_production'}
          <article class="pcp-card tone-{statusTone(item.status)}">
            <div class="pcp-card-top">
              <span class="pcp-badge {statusTone(item.status)}">{statusLabel(item.status)}</span>
              <span class="pcp-tag">{pillarTitle(item.pillarId)}</span>
              {#if item.monetizationPlan && item.monetizationPlan.mode !== 'adsense_only'}
                <span class="pcp-tag">
                  {item.monetizationPlan.mode === 'adsense_plus_affiliate' ? 'Affilié' : 'Sponsor'}
                  {#if item.monetizationPlan.offerName}· {item.monetizationPlan.offerName}{/if}
                </span>
              {/if}
              {#if item.styleVariationId}
                <span class="pcp-tag">{item.styleVariationId}</span>
              {/if}
              {#if item.targetDurationSec > 0}
                <span class="pcp-meta">{durationLabel(item.targetDurationSec)}</span>
              {/if}
              {#if item.plannedPublishDate}
                <span class="pcp-meta">{item.plannedPublishDate}</span>
              {/if}
              <span class="pcp-prio">P{item.priority}</span>
            </div>

            <h3 class="pcp-title">{item.title}</h3>
            {#if item.angle}
              <p class="pcp-angle">{item.angle}</p>
            {/if}

            {#if item.hookSeed || item.thumbnailConcept}
              <ul class="pcp-seeds">
                {#if item.hookSeed}
                  <li><strong>Hook :</strong> {item.hookSeed}</li>
                {/if}
                {#if item.thumbnailConcept}
                  <li><strong>Miniature :</strong> {item.thumbnailConcept}</li>
                {/if}
              </ul>
            {/if}

            {#if item.sourceVideoIds.length > 0 || item.projectSkillSeed.rulesAdd.length > 0 || item.sourceGapIds.length > 0}
              <div class="pcp-feeds">
                {#if item.sourceVideoIds.length > 0}
                  <span class="pcp-feed-tag">{item.sourceVideoIds.length} outlier(s)</span>
                {/if}
                {#if item.projectSkillSeed.rulesAdd.length > 0}
                  <span class="pcp-feed-tag">{item.projectSkillSeed.rulesAdd.length} règle(s) sujet</span>
                {/if}
                {#if item.sourceGapIds.length > 0}
                  <span class="pcp-feed-tag warn">{item.sourceGapIds.length} gap(s)</span>
                {/if}
              </div>
            {/if}

            {#if item.status === 'ready_to_publish' || item.status === 'published' || item.publishedUrl}
              {@const draft = publishedDrafts[item.itemId] ?? item.publishedUrl ?? ''}
              {@const changed = draft.trim() !== (item.publishedUrl ?? '')}
              <div class="pcp-published">
                <input
                  type="url"
                  aria-label="Lien de la vidéo publiée"
                  placeholder={`Lien ${platformLabel} de la vidéo publiée`}
                  value={draft}
                  disabled={busy || locked}
                  oninput={(event) => (publishedDrafts[item.itemId] = event.currentTarget.value)}
                  onkeydown={(event) => {
                    if (event.key === 'Enter' && changed) void savePublished(item, draft.trim());
                  }}
                />
                <button
                  type="button"
                  class="pcp-btn"
                  disabled={busy || locked || !changed}
                  onclick={() => void savePublished(item, draft.trim())}
                >
                  {!draft.trim() && item.publishedUrl ? 'Retirer le lien' : 'Lier la vidéo'}
                </button>
              </div>
            {/if}

            <div class="pcp-actions">
              {#if item.status === 'idea' || item.status === 'proposed'}
                <button
                  type="button"
                  class="pcp-btn primary"
                  disabled={busy || locked}
                  onclick={() => void channelPlan.setItemStatus(item.itemId, 'approved')}
                >
                  <span>Approuver</span>
                </button>
                <button
                  type="button"
                  class="pcp-btn"
                  disabled={busy || locked}
                  onclick={() => void handleLaunch(item, true)}
                >
                  <Icon name="play" size={13} />
                  <span>Lancer (forcer)</span>
                </button>
              {:else if item.status === 'approved' || item.status === 'scheduled'}
                <button
                  type="button"
                  class="pcp-btn primary"
                  disabled={busy || locked}
                  onclick={() => void handleLaunch(item, false)}
                >
                  <Icon name="play" size={13} />
                  <span>Lancer en Projet</span>
                </button>
              {:else if item.status === 'in_production'}
                {#if item.linkedProjectId}
                  <button
                    type="button"
                    class="pcp-btn primary"
                    disabled={busy}
                    onclick={() => void activePlanner.openProjectPlan(item.linkedProjectId!)}
                  >
                    <Icon name="link" size={13} />
                    <span>Ouvrir le Plan Projet</span>
                  </button>
                {/if}
              {:else if item.status === 'ready_to_publish'}
                {#if item.linkedProjectId}
                  <button
                    type="button"
                    class="pcp-btn"
                    disabled={busy}
                    onclick={() => void activePlanner.openProjectPlan(item.linkedProjectId!)}
                  >
                    <span>Ouvrir le Plan Projet</span>
                  </button>
                {/if}
                <button
                  type="button"
                  class="pcp-btn primary"
                  disabled={busy || locked}
                  onclick={() => void channelPlan.setItemStatus(item.itemId, 'published')}
                >
                  <span>Marquer publié</span>
                </button>
              {/if}

              <div class="pcp-spacer"></div>

              {#if !inProd}
                <button
                  type="button"
                  class="pcp-icon-btn"
                  title="Monter la priorité"
                  disabled={busy || locked || idx === 0}
                  onclick={() => void channelPlan.moveItemPriority(item.itemId, 'up')}
                >↑</button>
                <button
                  type="button"
                  class="pcp-icon-btn"
                  title="Baisser la priorité"
                  disabled={busy || locked || idx === channelPlan.filteredItems.length - 1}
                  onclick={() => void channelPlan.moveItemPriority(item.itemId, 'down')}
                >↓</button>
                <button
                  type="button"
                  class="pcp-icon-btn danger"
                  title="Supprimer le sujet"
                  disabled={busy || locked}
                  onclick={() => void channelPlan.deleteItem(item.itemId)}
                >✕</button>
              {/if}
            </div>
          </article>
        {/each}
      </div>
    {:else}
      <div class="pcp-empty">
        <p>Aucun sujet dans ce filtre. Les agents peuvent alimenter le plan chaîne via la CLI.</p>
        <button type="button" class="pcp-btn" onclick={() => void copyCli(ITEM_CMD)}>
          <Icon name="copy" size={13} />
          <span>Copier commande agent</span>
        </button>
      </div>
    {/if}
  </section>



  <section class="pcp-island">
    <header class="pcp-island-head">
      <div>
        <h2>Écarts de capacité ouverts</h2>
        <p class="pcp-sub">Limites techniques connues avant de lancer un sujet.</p>
      </div>
    </header>
    {#if channelPlan.openGaps.length > 0}
      <div class="pcp-gaps">
        {#each channelPlan.openGaps as gap (gap.gapId)}
          <div class="pcp-gap-row">
            <span class="pcp-badge warn">{gap.severity}</span>
            <span class="pcp-gap-title">{gap.title}</span>
            <span class="pcp-tag">{gap.layer}</span>
          </div>
        {/each}
      </div>
    {:else}
      <div class="pcp-ok-line">
        <span class="pcp-badge ok">✓ Aucun écart logiciel bloquant ouvert</span>
      </div>
    {/if}
  </section>

<details
  class="pcp-monetization"
  ontoggle={(e) => {
    sponsorsOpen = (e.currentTarget as HTMLDetailsElement).open;
    if (sponsorsOpen && sponsorHints.length === 0) void loadSponsors();
  }}
>
  <summary>Monétisation optionnelle (Indices sponsors niche)</summary>
  <div class="pcp-monetization-body">
    {#if sponsorsLoading}
      <p class="pcp-empty">Chargement des indices sponsors...</p>
    {:else if sponsorHints.length > 0}
      <div class="pcp-sponsor-list">
        {#each sponsorHints as hint (hint.sponsor)}
          <span class="pcp-tag">{hint.sponsor} ({hint.mentionCount}× · {hint.creatorCount} cr.)</span>
        {/each}
      </div>
    {:else}
      <p class="pcp-empty">Aucun sponsor détecté dans les vidéos de la niche.</p>
    {/if}
    {#if channelPlan.items.length > 0}
      <div class="pcp-monetization-controls">
        <select bind:value={selectedMonetizationItemId}>
          <option value="">Choisir un sujet...</option>
          {#each channelPlan.items as it (it.itemId)}
            <option value={it.itemId}>{it.title}</option>
          {/each}
        </select>
        <select bind:value={monetizationMode}>
          <option value="adsense_only">AdSense seul (défaut)</option>
          <option value="adsense_plus_affiliate">AdSense + Affiliation</option>
          <option value="adsense_plus_sponsor">AdSense + Sponsor</option>
        </select>
        {#if monetizationMode !== 'adsense_only'}
          <input type="text" placeholder="Offre / sponsor" bind:value={monetizationOffer} />
          <input type="number" min={slotRange.min} max={slotRange.max} value={slotSec} onchange={(event) => (monetizationSlotSec = event.currentTarget.valueAsNumber || slotRange.min)} />
        {/if}
        <button type="button" class="pcp-btn" disabled={!selectedMonetizationItemId} onclick={() => void saveMonetizationForItem()}>
          Appliquer
        </button>
      </div>
    {/if}
  </div>
</details>
</div>
