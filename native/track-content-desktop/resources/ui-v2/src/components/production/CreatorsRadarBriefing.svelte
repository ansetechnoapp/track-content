<script lang="ts">
  import { creatorsRadar, type RadarVideo } from '../../lib/creatorsRadar.svelte';
  import { activePlanner } from '../../lib/activePlanner.svelte';
  import { app } from '../../lib/state.svelte';
  import { bridge } from '../../lib/ipc';
  import { workspaceHub } from '../../lib/workspaceHub.svelte';

  let {
    onOpenManage,
  }: {
    onOpenManage: () => void;
  } = $props();

  const STORAGE_KEY = 'tc.radar.briefing.collapsed';
  let collapsed = $state(
    typeof localStorage !== 'undefined' && localStorage.getItem(STORAGE_KEY) === '1',
  );
  let sponsorDealsCount = $state<number | null>(null);

  $effect(() => {
    const channelId = workspaceHub.activeChannel?.channelId;
    if (!channelId) {
      sponsorDealsCount = null;
      return;
    }
    void bridge
      .call<{ totalDeals?: number; totalSponsors?: number }>('creators.sponsors.summary', { channelId })
      .then((res) => {
        sponsorDealsCount = res?.totalDeals ?? res?.totalSponsors ?? null;
      })
      .catch(() => {
        sponsorDealsCount = null;
      });
  });

  function toggleCollapsed(): void {
    collapsed = !collapsed;
    if (typeof localStorage !== 'undefined') {
      localStorage.setItem(STORAGE_KEY, collapsed ? '1' : '0');
    }
  }

  const topOutlier = $derived.by(() => {
    // Une vidéo TikTok épinglée n’a pas de ratio : elle ne peut pas être un « outlier ».
    const measured = creatorsRadar.videos.filter((v) => v.platform === 'youtube');
    const list = measured.filter((v) => v.outlierRatio >= 1.5);
    if (list.length === 0) return measured[0] ?? null;
    return [...list].sort((a, b) => b.outlierRatio - a.outlierRatio)[0] ?? null;
  });

  const poleStats = $derived.by(() => {
    const fr = creatorsRadar.summary?.localLeadersCount ?? 0;
    const us = creatorsRadar.summary?.usVanguardCount ?? 0;
    const growth = creatorsRadar.summary?.risingChallengersCount ?? 0;
    const total = fr + us + growth || creatorsRadar.creators.length;
    const denom = Math.max(1, total);
    return {
      fr,
      us,
      growth,
      total,
      frPct: Math.round((fr / denom) * 100),
      usPct: Math.round((us / denom) * 100),
      growthPct: Math.round((growth / denom) * 100),
    };
  });

  const dormantCount = $derived(creatorsRadar.summary?.staleCreatorCount ?? 0);
  const toDigCount = $derived(creatorsRadar.summary?.toStudyCount ?? 0);
  const benchmarkCount = $derived(creatorsRadar.summary?.benchmarkedCount ?? 0);
  const sponsorCount = $derived.by(() => {
    if (sponsorDealsCount !== null) return sponsorDealsCount;
    const unique = new Set<string>();
    for (const v of creatorsRadar.videos) {
      for (const s of v.sponsors ?? []) unique.add(s);
    }
    return unique.size;
  });

  function openOutliers(): void {
    creatorsRadar.activeTab = 'outliers';
    void creatorsRadar.loadVideos();
  }

  function openVideo(video: RadarVideo): void {
    void creatorsRadar.openPlayer(video);
  }

  function openChannelPlan(): void {
    activePlanner.setWorkspaceMode('channel');
    app.openScreen('planner_canvas');
  }
</script>

<section class="cr-briefing" aria-label="Briefing Veille">
  <div class="cr-briefing-bar">
    <button type="button" class="cr-briefing-toggle" onclick={toggleCollapsed}>
      <span>{collapsed ? '▸' : '▾'}</span>
      <span>Briefing Veille</span>
      {#if collapsed && topOutlier}
        <span class="cr-briefing-hint">
          · Top outlier : {topOutlier.title} ({topOutlier.outlierRatio.toFixed(1)}×)
        </span>
      {/if}
    </button>
  </div>

  {#if !collapsed}
    <div class="cr-briefing-grid">
      <article class="cr-brief-card">
        <div class="cr-brief-head">
          <span class="cr-brief-eyebrow">TOP OUTLIER RÉCENT</span>
          <button type="button" class="cr-brief-link" onclick={openOutliers}>
            Ça cartonne →
          </button>
        </div>
        {#if topOutlier}
          <button type="button" class="cr-brief-video" onclick={() => openVideo(topOutlier)}>
            <span class="cr-brief-score">{topOutlier.outlierRatio.toFixed(1)}×</span>
            <span class="cr-brief-vtitle">{topOutlier.title}</span>
          </button>
          <div class="cr-brief-meta">
            {topOutlier.creatorTitle} · {(topOutlier.viewCount ?? 0).toLocaleString('fr-FR')} vues
          </div>
        {:else}
          <div class="cr-brief-empty">Synchronisez vos chaînes pour détecter les outliers.</div>
        {/if}
      </article>

      <article class="cr-brief-card">
        <div class="cr-brief-head">
          <span class="cr-brief-eyebrow">TRI-PÔLES ({poleStats.total} CHAÎNES)</span>
          <button type="button" class="cr-brief-link" onclick={onOpenManage}>
            Gérer les chaînes
          </button>
        </div>
        <div class="cr-pole-gauge" aria-label="Répartition FR US Croissance">
          <span class="cr-pole-seg fr" style="width:{poleStats.frPct}%"></span>
          <span class="cr-pole-seg us" style="width:{poleStats.usPct}%"></span>
          <span class="cr-pole-seg growth" style="width:{poleStats.growthPct}%"></span>
        </div>
        <div class="cr-brief-meta">
          <span>FR {poleStats.fr} · US {poleStats.us} · Croissance {poleStats.growth}</span>
          {#if dormantCount > 0}
            <span class="cr-brief-warn">· {dormantCount} dormant(s)</span>
          {:else}
            <span>· Santé OK</span>
          {/if}
        </div>
      </article>

      <article class="cr-brief-card">
        <div class="cr-brief-head">
          <span class="cr-brief-eyebrow">PIPELINE VEILLE</span>
          <button type="button" class="cr-brief-link" onclick={openChannelPlan}>
            Plan Chaîne →
          </button>
        </div>
        <div class="cr-brief-counters">
          <div class="cr-brief-stat">
            <strong>{toDigCount}</strong>
            <span>À creuser</span>
          </div>
          <div class="cr-brief-stat">
            <strong>{benchmarkCount}</strong>
            <span>Benchmarks</span>
          </div>
          <div class="cr-brief-stat">
            <strong>{sponsorCount}</strong>
            <span>Sponsors</span>
          </div>
        </div>
      </article>
    </div>
  {/if}
</section>
