<script lang="ts">
  import { activePlanner, type PlannerCreator, type NicheStudyCreatorBundle } from '../../lib/activePlanner.svelte';
  import {
    REFERENCE_TIERS,
    defaultLangForTier,
    formatCadenceDays,
    formatRelativeDays,
    formatVelocity,
    freshnessLabel,
    freshnessTone,
    normalizeFreshness,
    normalizeTier,
    tierSubtitle,
    tierTitle,
    type ReferenceTier,
  } from '../../lib/referenceTiers';

  let { locked = false }: { locked?: boolean } = $props();

  let confirmRemoveId = $state('');

  const health = $derived(activePlanner.creatorsHealth);
  const studyPack = $derived(activePlanner.studyPack);

  const studyByCreatorId = $derived.by(() => {
    const map = new Map<string, NicheStudyCreatorBundle>();
    for (const bundle of studyPack?.creators ?? []) {
      map.set(bundle.creator.creatorId, bundle);
    }
    return map;
  });

  function creatorsForTier(tier: ReferenceTier): PlannerCreator[] {
    return activePlanner.creators.filter((c) => normalizeTier(c.referenceTier) === tier);
  }

  function tierSummary(tier: ReferenceTier) {
    return health?.tiers.find((t) => t.tier === tier) ?? null;
  }

  function emptyMessage(tier: ReferenceTier): string {
    switch (tier) {
      case 'local_leaders':
        return 'Aucune chaîne FR active — sélectionnez « Marché FR » ci-dessus pour en importer 3 à 5.';
      case 'us_vanguard':
        return 'Aucune chaîne US active — sélectionnez « Avant-Garde US » pour importer vos références.';
      case 'rising_challengers':
        return 'Aucune chaîne en croissance — importez des challengers récents (≤ 14 j).';
    }
  }

  function creatorTooltip(creator: PlannerCreator): string {
    const status = freshnessLabel(normalizeFreshness(creator.freshnessStatus));
    const last = formatRelativeDays(creator.lastUploadAtMs);
    const med = formatCadenceDays(creator.medianUploadIntervalDays);
    const count30 = creator.uploadsLast30d ?? 0;
    return `${status} · Dernière vidéo : ${last} · Médiane : ${med} · ${count30} vidéo(s) / 30 j`;
  }

  async function moveCreatorTier(creator: PlannerCreator, targetTier: ReferenceTier): Promise<void> {
    if (locked || normalizeTier(creator.referenceTier) === targetTier) return;
    confirmRemoveId = '';
    await activePlanner.updateForgeCreator(creator.creatorId, {
      referenceTier: targetTier,
      marketLang: defaultLangForTier(targetTier),
    });
  }

  async function handleRemoveClick(creatorId: string): Promise<void> {
    if (locked) return;
    if (confirmRemoveId !== creatorId) {
      confirmRemoveId = creatorId;
      return;
    }
    confirmRemoveId = '';
    await activePlanner.removeForgeCreator(creatorId);
  }
</script>

<section class="pnf-tri-board" aria-label="Références Tri-Pôles">
  <div class="pnf-health-bar">
    <div class="pnf-health-left">
      <strong class="pnf-health-title">Santé des Références</strong>
      <span class="pnf-pill">{health?.totalCreators ?? activePlanner.creators.length} chaîne(s)</span>
      <span class="pnf-pill pnf-pill-ok">Frais · {health?.freshCount ?? 0}</span>
      <span class="pnf-pill pnf-pill-warn">Lent · {health?.slowCount ?? 0}</span>
      <span class="pnf-pill pnf-pill-err">Dormant · {health?.staleCount ?? 0}</span>
      {#if (health?.unknownCount ?? 0) > 0}
        <span class="pnf-pill">Non synchro · {health?.unknownCount}</span>
      {/if}
    </div>
    <div class="pnf-health-right">
      <span class="pnf-pill {health?.readyForTriTierSynthesis ? 'pnf-pill-ok' : 'pnf-pill-warn'}">
        {health?.readyForTriTierSynthesis ? 'Tri-Pôles prêt' : 'Tri-Pôles à compléter'}
      </span>
      <button
        type="button"
        class="pnf-btn pnf-btn-ghost"
        disabled={locked || activePlanner.syncingCreators}
        onclick={() => void activePlanner.syncForgeCreators()}
      >
        {activePlanner.syncingCreators ? 'Synchronisation…' : 'Synchroniser cadences'}
      </button>
    </div>
  </div>

  {#if (health?.staleCount ?? 0) > 0 || (studyPack?.staleCreatorsExcluded?.length ?? 0) > 0}
    {@const staleNames = (studyPack?.staleCreatorsExcluded?.length
      ? studyPack.staleCreatorsExcluded.map((s) => s.title)
      : (health?.staleCreators ?? []).map((s) => s.title))}
    <div class="pnf-alert pnf-alert-warn">
      <span>
        Les chaînes <strong>Dormant</strong> sont exclues automatiquement de la synthèse de style (<code>--window-days 180</code>) :
        {staleNames.join(', ')}.
      </span>
    </div>
  {/if}

  {#if !health?.readyForTriTierSynthesis && (health?.recommendations.length ?? 0) > 0}
    <div class="pnf-alert pnf-alert-info">
      <span>{(health?.recommendations ?? []).slice(0, 2).join(' · ')}</span>
    </div>
  {/if}

  <div class="pnf-tiers-grid">
    {#each REFERENCE_TIERS as tier (tier)}
      {@const items = creatorsForTier(tier)}
      {@const summary = tierSummary(tier)}
      {@const activeCount = summary ? summary.fresh + summary.slow : items.length}
      {@const targetMin = summary?.targetMin ?? 3}
      {@const meetsTarget = summary?.meetsTarget ?? false}

      <div class="pnf-tier-col">
        <div class="pnf-tier-head">
          <div class="pnf-tier-head-text">
            <h4>{tierTitle(tier)}</h4>
            <p class="pnf-tier-sub">{tierSubtitle(tier)}</p>
          </div>
          <span class="pnf-pill {meetsTarget ? 'pnf-pill-ok' : 'pnf-pill-warn'}">
            {activeCount}/{targetMin}
          </span>
        </div>

        {#if items.length === 0}
          <p class="pnf-tier-empty">{emptyMessage(tier)}</p>
        {:else}
          <div class="pnf-tier-list">
            {#each items as creator (creator.creatorId)}
              {@const freshness = normalizeFreshness(creator.freshnessStatus)}
              {@const tone = freshnessTone(freshness)}
              {@const bundle = studyByCreatorId.get(creator.creatorId)}
              {@const videoCount = bundle?.topVideos.length ?? 0}
              {@const patternCount = bundle?.patterns.length ?? 0}
              {@const isUpdating = activePlanner.updatingCreatorId === creator.creatorId}

              <article class="pnf-tier-card {freshness === 'stale' ? 'is-stale' : ''}">
                <div class="pnf-tier-card-top">
                  <span
                    class="pnf-fresh-dot dot-{tone}"
                    title={creatorTooltip(creator)}
                    aria-label={freshnessLabel(freshness)}
                  ></span>
                  {#if creator.avatarUrl}
                    <img src={creator.avatarUrl} alt="" class="pnf-avatar-sm" />
                  {:else}
                    <span class="pnf-avatar-sm pnf-avatar-fallback">
                      {creator.title.slice(0, 1).toUpperCase()}
                    </span>
                  {/if}
                  <div class="pnf-tier-card-id">
                    <strong class="pnf-tier-card-name" title={creator.title}>{creator.title}</strong>
                    {#if creator.handle}
                      <span class="pnf-tier-card-handle">{creator.handle}</span>
                    {/if}
                  </div>
                  <button
                    type="button"
                    class="pnf-remove-btn {confirmRemoveId === creator.creatorId ? 'is-confirm' : ''}"
                    aria-label="Retirer {creator.title}"
                    title={confirmRemoveId === creator.creatorId ? 'Cliquer à nouveau pour confirmer' : `Retirer ${creator.title}`}
                    disabled={locked || isUpdating}
                    onclick={() => void handleRemoveClick(creator.creatorId)}
                  >
                    {confirmRemoveId === creator.creatorId ? 'Confirmer' : '×'}
                  </button>
                </div>

                <div class="pnf-tier-metrics">
                  <span>Méd. {formatCadenceDays(creator.medianUploadIntervalDays)}</span>
                  <span>·</span>
                  <span>{formatRelativeDays(creator.lastUploadAtMs)}</span>
                  {#if tier === 'rising_challengers' && (creator.growthVelocityScore ?? 0) >= 1.5}
                    <span class="pnf-velocity-badge">{formatVelocity(creator.growthVelocityScore)}</span>
                  {/if}
                  {#if freshness === 'stale'}
                    <span class="pnf-stale-badge">Dormant · exclu</span>
                  {/if}
                  {#if videoCount > 0 || patternCount > 0}
                    <span class="pnf-study-counts">{videoCount} étalons · {patternCount} pat.</span>
                  {/if}
                </div>

                <div class="pnf-move-row" role="group" aria-label="Changer le pôle de {creator.title}">
                  <button
                    type="button"
                    class="pnf-move-btn {tier === 'local_leaders' ? 'is-active' : ''}"
                    disabled={locked || isUpdating || tier === 'local_leaders'}
                    onclick={() => void moveCreatorTier(creator, 'local_leaders')}
                  >
                    FR
                  </button>
                  <button
                    type="button"
                    class="pnf-move-btn {tier === 'us_vanguard' ? 'is-active' : ''}"
                    disabled={locked || isUpdating || tier === 'us_vanguard'}
                    onclick={() => void moveCreatorTier(creator, 'us_vanguard')}
                  >
                    US
                  </button>
                  <button
                    type="button"
                    class="pnf-move-btn {tier === 'rising_challengers' ? 'is-active' : ''}"
                    disabled={locked || isUpdating || tier === 'rising_challengers'}
                    onclick={() => void moveCreatorTier(creator, 'rising_challengers')}
                  >
                    ↗
                  </button>
                </div>
              </article>
            {/each}
          </div>
        {/if}
      </div>
    {/each}
  </div>
</section>
