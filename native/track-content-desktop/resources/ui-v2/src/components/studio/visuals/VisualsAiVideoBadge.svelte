<script lang="ts">
  interface PassageLike {
    target_medium?: string;
    visual_role?: string;
    start_us?: number | null;
    end_us?: number | null;
  }

  interface TimelineClipLike {
    kind: string;
    name: string;
    localPath?: string;
    durationUs: number;
  }

  let {
    passages = [],
    timelineVisualClips = [],
    maxSharePct = 20,
    maxClips = 8,
  }: {
    passages?: PassageLike[];
    timelineVisualClips?: TimelineClipLike[];
    maxSharePct?: number;
    maxClips?: number;
  } = $props();

  const AI_VIDEO_MARKERS = [
    '02_generations/ai_videos',
    '02_generations\\ai_videos',
    'google_flow',
    'veo_',
    'loremotion',
    'ltx25',
    'hf_zerogpu',
    'wan22',
    'kandinsky',
    'firefly',
    'taaft',
    'vheer',
    'zsky',
  ];

  const BLACKLIST_MARKERS = [
    'movoa',
    'flyne',
    'dreamina',
    'pixverse',
    'qwen',
    'raphael',
    'viggle',
    'meta_vibes',
    'pavo',
  ];

  const stats = $derived.by(() => {
    let totalUs = 0;
    let aiUs = 0;
    let aiClips = 0;
    let hasBlacklisted = false;

    if (timelineVisualClips.length > 0) {
      for (const clip of timelineVisualClips) {
        totalUs += Math.max(0, clip.durationUs || 0);
        if (clip.kind !== 'video') continue;
        const hay = `${clip.name} ${clip.localPath ?? ''}`.toLowerCase();
        if (BLACKLIST_MARKERS.some((m) => hay.includes(m))) {
          hasBlacklisted = true;
          aiClips += 1;
          aiUs += Math.max(0, clip.durationUs || 0);
        } else if (AI_VIDEO_MARKERS.some((m) => hay.includes(m))) {
          aiClips += 1;
          aiUs += Math.max(0, clip.durationUs || 0);
        }
      }
    } else {
      for (const p of passages) {
        const s = p.start_us ?? 0;
        const e = p.end_us ?? 0;
        const dur = e > s ? e - s : 0;
        totalUs += dur;
        if (p.target_medium === 'ai_video_clip') {
          aiClips += 1;
          aiUs += dur;
        }
      }
    }

    const sharePct = totalUs > 0 ? Math.round((aiUs * 1000) / totalUs) / 10 : 0;
    const overHard = hasBlacklisted || sharePct > 25;
    const overSoft = !overHard && (sharePct > maxSharePct || aiClips > maxClips);
    return { aiClips, sharePct, hasBlacklisted, overHard, overSoft };
  });
</script>

{#if stats.aiClips > 0}
  <div
    class="ai-video-pill mono"
    class:warn={stats.overSoft}
    class:bad={stats.overHard}
    title={stats.hasBlacklisted
      ? 'Fournisseur vidéo IA non commercial détecté — bloqué pour la monétisation YouTube.'
      : `Part vidéo IA : ${stats.sharePct}% (plafond ${maxSharePct}%) · ${stats.aiClips}/${maxClips} clips · Audio IA coupé par défaut.`}
  >
    <span>Vidéo IA : {stats.sharePct}% / {maxSharePct}%</span>
    <span class="sep">·</span>
    <span>{stats.aiClips} clip{stats.aiClips > 1 ? 's' : ''}</span>
    {#if stats.hasBlacklisted}
      <span class="sep">·</span>
      <span>Non commercial</span>
    {:else if !stats.overHard}
      <span class="sep">·</span>
      <span>YPP OK</span>
    {/if}
  </div>
{/if}

<style>
  .ai-video-pill {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    border-radius: 999px;
    padding: 3px 9px;
    font-size: 11px;
    font-weight: 600;
    flex-shrink: 0;
    background: var(--bg-surface);
    color: var(--text-secondary);
    border: 1px solid var(--border-subtle);
  }
  .ai-video-pill.warn {
    background: var(--warning-soft, rgba(245, 158, 11, 0.14));
    color: var(--warning, #d97706);
    border-color: color-mix(in srgb, var(--warning, #d97706) 40%, transparent);
  }
  .ai-video-pill.bad {
    background: var(--error-soft);
    color: var(--error);
    border-color: color-mix(in srgb, var(--error) 45%, transparent);
  }
  .sep {
    opacity: 0.55;
  }
</style>
