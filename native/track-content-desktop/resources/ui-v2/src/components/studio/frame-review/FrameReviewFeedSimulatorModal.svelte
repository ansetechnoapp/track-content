<script lang="ts">
  import { rpc } from '../../../lib/ipc';

  type FeedVariant = 'mobile' | 'home' | 'suggestions';
  type FeedTheme = 'light' | 'dark';
  interface FeedCard {
    id: string;
    title: string;
    channel: string;
    durationLabel: string;
    thumbnailUrl: string | null;
    ours?: boolean;
  }
  interface NicheVideo {
    title?: string;
    creatorTitle?: string;
    thumbnailUrl?: string;
    durationSec?: number;
  }

  let {
    open,
    thumbnailDataUrl,
    videoTitle,
    channelName,
    durationLabel,
    onClose,
  }: {
    open: boolean;
    thumbnailDataUrl: string | null;
    videoTitle: string;
    channelName: string;
    durationLabel: string;
    onClose: () => void;
  } = $props();

  const VARIANTS: { id: FeedVariant; label: string }[] = [
    { id: 'mobile', label: 'Mobile (360 px)' },
    { id: 'home', label: 'Accueil Desktop' },
    { id: 'suggestions', label: 'Suggestions' },
  ];
  const NEUTRAL_ROWS: [string, string][] = [
    ['Les 7 erreurs qui coûtent cher en automatisation', '12:48'],
    ['Ce que personne ne vous dit sur ce tutoriel', '08:05'],
    ['Test complet : mon avis après 30 jours', '21:30'],
    ['Pourquoi cette méthode fonctionne encore en 2026', '15:12'],
    ['Le guide complet pour débuter sans budget', '04:59'],
  ];
  const NEUTRAL_CARDS: FeedCard[] = NEUTRAL_ROWS.map(([title, duration], index) => ({
    id: `neutral-${index}`,
    title,
    channel: 'Chaîne concurrente',
    durationLabel: duration,
    thumbnailUrl: null,
  }));

  let variant = $state<FeedVariant>('mobile');
  let theme = $state<FeedTheme>('light');
  let squint = $state(false);
  let titleDraft = $state('');
  let nicheCards = $state<FeedCard[]>([]);
  let nicheLoading = $state(false);

  const feedCards = $derived(nicheCards.length > 0 ? nicheCards : NEUTRAL_CARDS);
  const sourceLabel = $derived(
    nicheLoading
      ? 'Chargement des vignettes de la niche…'
      : nicheCards.length > 0
        ? `Niche réelle · ${nicheCards.length} vignettes`
        : 'Repli hors-ligne · 5 cartes neutres',
  );
  const shownCards: FeedCard[] = $derived([
    {
      id: 'ours',
      title: titleDraft,
      channel: channelName,
      durationLabel,
      thumbnailUrl: thumbnailDataUrl,
      ours: true,
    },
    ...feedCards.slice(0, 5),
  ]);

  function formatDuration(totalSec: number): string {
    const sec = Math.max(0, Math.round(totalSec));
    return `${Math.floor(sec / 60)}:${String(sec % 60).padStart(2, '0')}`;
  }

  function clip(text: string, max: number): string {
    return text.length > max ? `${text.slice(0, max - 1).trimEnd()}…` : text;
  }

  $effect(() => {
    if (open) titleDraft = videoTitle;
  });

  $effect(() => {
    if (!open) return;
    let cancelled = false;
    nicheLoading = true;
    rpc<{ videos?: NicheVideo[] }>('creators.videos.list', { tab: 'followed', limit: 6 })
      .then((res) => {
        if (cancelled) return;
        nicheCards = (res?.videos ?? [])
          .filter((video) => (video.title ?? '').trim() !== '')
          .slice(0, 5)
          .map((video, index) => ({
            id: `niche-${index}`,
            title: video.title ?? '',
            channel: video.creatorTitle ?? 'Chaîne de la niche',
            durationLabel: formatDuration(video.durationSec ?? 0),
            thumbnailUrl: video.thumbnailUrl || null,
          }));
      })
      .catch(() => {
        if (!cancelled) nicheCards = [];
      })
      .finally(() => {
        if (!cancelled) nicheLoading = false;
      });
    return () => {
      cancelled = true;
    };
  });
</script>

<svelte:window
  onkeydown={(e) => {
    if (open && e.key === 'Escape') onClose();
  }}
/>

{#snippet feedCard(card: FeedCard, maxTitle: number)}
  <article class="feed-card" class:is-ours={card.ours === true}>
    <div class="feed-thumb">
      {#if card.thumbnailUrl}
        <img class="feed-thumb-img" src={card.thumbnailUrl} alt="" />
      {:else}
        <div class="feed-thumb-img feed-thumb-ph" aria-hidden="true"></div>
      {/if}
      <span class="feed-duration">{card.durationLabel}</span>
    </div>
    <div class="feed-meta">
      <h4 class="feed-card-title">{clip(card.title, maxTitle)}</h4>
      <span class="feed-channel">{card.channel}</span>
    </div>
  </article>
{/snippet}

{#if open}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="feed-scrim" onclick={onClose}>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div
      class="feed-modal"
      role="dialog"
      aria-modal="true"
      aria-label="Aperçu Feed YouTube"
      tabindex="-1"
      onclick={(e) => e.stopPropagation()}
    >
      <header class="feed-bar">
        <strong class="feed-eyebrow">APERÇU FEED YOUTUBE</strong>
        <div class="feed-group" role="group" aria-label="Mise en page">
          {#each VARIANTS as item (item.id)}
            <button
              type="button"
              class="feed-chip"
              class:is-active={variant === item.id}
              aria-pressed={variant === item.id}
              onclick={() => (variant = item.id)}
            >
              {item.label}
            </button>
          {/each}
        </div>
        <div class="feed-group" role="group" aria-label="Thème YouTube simulé">
          <button
            type="button"
            class="feed-chip"
            class:is-active={theme === 'light'}
            aria-pressed={theme === 'light'}
            onclick={() => (theme = 'light')}>Clair</button
          >
          <button
            type="button"
            class="feed-chip"
            class:is-active={theme === 'dark'}
            aria-pressed={theme === 'dark'}
            onclick={() => (theme = 'dark')}>Sombre</button
          >
        </div>
        <button
          type="button"
          class="feed-chip"
          class:is-active={squint}
          aria-pressed={squint}
          onclick={() => (squint = !squint)}
        >
          Squint Test (flou 4 px)
        </button>
        <label class="feed-title-field">
          <span>Titre simulé</span>
          <input class="text-input" type="text" maxlength="120" bind:value={titleDraft} />
        </label>
        <button type="button" class="btn sm feed-close" onclick={onClose}>Fermer</button>
      </header>

      <div
        class="feed-body {theme === 'light' ? 'yt-light' : 'yt-dark'} layout-{variant}"
        class:is-squint={squint}
      >
        {#if variant === 'home'}
          <div class="feed-grid">
            {#each shownCards as card (card.id)}
              {@render feedCard(card, 100)}
            {/each}
          </div>
        {:else if variant === 'suggestions'}
          <div class="feed-list">
            {#each shownCards as card (card.id)}
              {@render feedCard(card, 60)}
            {/each}
          </div>
        {:else}
          <div class="feed-stack">
            {#each shownCards as card (card.id)}
              {@render feedCard(card, 60)}
            {/each}
          </div>
        {/if}
      </div>

      <footer class="feed-foot">
        <span>{sourceLabel}</span>
        <span>Titre : {titleDraft.length} car. · coupure mobile après 60</span>
      </footer>
    </div>
  </div>
{/if}

<style>
  .feed-scrim {
    position: fixed;
    inset: 0;
    z-index: 900;
    display: grid;
    place-items: center;
    padding: 16px;
    background: var(--preview-vignette);
  }
  .feed-modal {
    width: min(1180px, 100%);
    max-height: calc(100vh - 32px);
    display: flex;
    flex-direction: column;
    border: 1px solid var(--separator);
    border-radius: var(--radius-panel);
    background: var(--bg-panel);
    box-shadow: var(--shadow-floating);
    overflow: hidden;
  }
  .feed-bar {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
    padding: 9px 12px;
    border-bottom: 1px solid var(--separator);
  }
  .feed-eyebrow {
    font-size: 11px;
    letter-spacing: 0.06em;
    color: var(--text-secondary);
  }
  .feed-group {
    display: inline-flex;
    gap: 4px;
  }
  .feed-chip {
    border: 1px solid var(--separator);
    background: var(--bg-app);
    color: var(--text-primary);
    font-size: 11px;
    font-weight: 600;
    padding: 5px 9px;
    border-radius: var(--radius-sm);
    cursor: pointer;
    white-space: nowrap;
  }
  .feed-chip:hover {
    background: var(--bg-surface-hover);
  }
  .feed-chip.is-active {
    border-color: var(--accent);
    background: var(--accent-soft);
    color: var(--accent);
  }
  .feed-title-field {
    display: flex;
    flex-direction: column;
    gap: 3px;
    flex: 1 1 260px;
    min-width: 220px;
    font-size: 11px;
    color: var(--text-secondary);
  }
  .feed-close {
    margin-left: auto;
  }
  .feed-body {
    flex: 1;
    min-height: 320px;
    overflow: auto;
    padding: 18px;
    background: var(--sim-bg);
    color: var(--sim-text);
  }
  .feed-body.yt-light {
    --sim-bg: var(--yt-light-bg);
    --sim-text: var(--yt-light-text);
    --sim-muted: var(--yt-light-muted);
    --sim-ph-a: var(--yt-light-ph-a);
    --sim-ph-b: var(--yt-light-ph-b);
    --sim-duration-bg: var(--yt-light-duration-bg);
    --sim-duration-text: var(--yt-light-duration-text);
  }
  .feed-body.yt-dark {
    --sim-bg: var(--yt-dark-bg);
    --sim-text: var(--yt-dark-text);
    --sim-muted: var(--yt-dark-muted);
    --sim-ph-a: var(--yt-dark-ph-a);
    --sim-ph-b: var(--yt-dark-ph-b);
    --sim-duration-bg: var(--yt-dark-duration-bg);
    --sim-duration-text: var(--yt-dark-duration-text);
  }
  .feed-stack {
    width: 360px;
    margin: 0 auto;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .feed-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 18px 14px;
  }
  .feed-list {
    width: 402px;
    margin: 0 auto;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .feed-card {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
  }
  .feed-list .feed-card {
    flex-direction: row;
  }
  .feed-thumb {
    position: relative;
    width: 100%;
    aspect-ratio: 16 / 9;
    border-radius: 10px;
    overflow: hidden;
    flex-shrink: 0;
    background: var(--sim-ph-b);
  }
  .feed-list .feed-thumb {
    width: 168px;
  }
  .feed-card.is-ours .feed-thumb {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .feed-thumb-img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
    transition: filter 0.15s ease, transform 0.15s ease;
  }
  .feed-thumb-ph {
    background: linear-gradient(135deg, var(--sim-ph-a), var(--sim-ph-b));
  }
  .feed-duration {
    position: absolute;
    right: 6px;
    bottom: 6px;
    padding: 1px 5px;
    border-radius: 4px;
    font-size: 12px;
    font-weight: 600;
    background: var(--sim-duration-bg);
    color: var(--sim-duration-text);
  }
  .feed-meta {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
  }
  .feed-card-title {
    margin: 0;
    font-size: 14px;
    line-height: 1.3;
    font-weight: 600;
    color: var(--sim-text);
    overflow-wrap: anywhere;
    display: -webkit-box;
    line-clamp: 2;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .feed-channel {
    font-size: 12px;
    color: var(--sim-muted);
  }
  .is-squint .feed-thumb-img {
    filter: blur(4px);
    transform: scale(0.6);
  }
  .feed-foot {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    padding: 8px 12px;
    border-top: 1px solid var(--separator);
    font-size: 11px;
    color: var(--text-secondary);
  }
</style>
