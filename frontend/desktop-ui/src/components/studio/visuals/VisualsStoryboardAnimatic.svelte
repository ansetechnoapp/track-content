<script lang="ts">
  import { onDestroy, untrack } from 'svelte';
  import { bridge } from '../../../lib/ipc';
  import { storyboard } from '../../../lib/storyboardStore.svelte';

  let { initialUs = 0 }: { initialUs?: number } = $props();

  const plan = $derived(storyboard.animaticPlan);
  const slides = $derived(plan?.slides ?? []);

  let playing = $state(false);
  let currentUs = $state(0);
  let audioEl = $state<HTMLAudioElement | null>(null);
  let rafId = 0;
  let lastTick = 0;
  let quickComment = $state('');
  let quickCommentEl = $state<HTMLInputElement | null>(null);

  let lastAppliedInitialUs = -1;
  $effect(() => {
    const requestedUs = initialUs;
    if (requestedUs !== lastAppliedInitialUs) {
      lastAppliedInitialUs = requestedUs;
      const maxUs = untrack(() => plan?.totalDurationUs ?? requestedUs);
      currentUs = Math.max(0, Math.min(maxUs, requestedUs));
    }
  });

  const activeSlide = $derived.by(() => {
    if (slides.length === 0) return null;
    return (
      slides.find((s) => currentUs >= s.startUs && currentUs < s.endUs) ??
      slides[slides.length - 1]
    );
  });

  function formatClock(us: number): string {
    const s = Math.max(0, Math.floor(us / 1_000_000));
    return `${String(Math.floor(s / 60)).padStart(2, '0')}:${String(s % 60).padStart(2, '0')}`;
  }

  function tick(ts: number): void {
    if (!playing || !plan) return;
    if (audioEl && plan.voiceAudioPath && !audioEl.paused) {
      currentUs = Math.round((audioEl.currentTime * 1_000_000) + plan.voiceStartUs);
    } else {
      const dt = lastTick ? (ts - lastTick) * 1000 : 16_000;
      currentUs = Math.min(plan.totalDurationUs, currentUs + dt);
    }
    lastTick = ts;
    if (currentUs >= plan.totalDurationUs) {
      pause();
      return;
    }
    rafId = requestAnimationFrame(tick);
  }

  function play(): void {
    if (!plan || slides.length === 0) return;
    playing = true;
    lastTick = 0;
    if (audioEl && plan.voiceAudioPath) {
      audioEl.currentTime = Math.max(0, (currentUs - plan.voiceStartUs) / 1_000_000);
      void audioEl.play().catch(() => {});
    }
    rafId = requestAnimationFrame(tick);
  }

  function pause(): void {
    playing = false;
    cancelAnimationFrame(rafId);
    if (audioEl) audioEl.pause();
  }

  function togglePlay(): void {
    if (playing) pause();
    else play();
  }

  function seekTo(us: number): void {
    currentUs = Math.max(0, Math.min(plan?.totalDurationUs ?? 0, us));
    if (audioEl && plan?.voiceAudioPath) {
      audioEl.currentTime = Math.max(0, (currentUs - plan.voiceStartUs) / 1_000_000);
    }
  }

  async function sendQuickComment(): Promise<void> {
    if (!activeSlide || !quickComment.trim()) return;
    pause();
    storyboard.openPlan(activeSlide.planId);
    storyboard.commentBody = quickComment.trim();
    quickComment = '';
    await storyboard.sendComment();
  }

  function stepSlide(delta: -1 | 1): void {
    if (slides.length === 0) return;
    const idx = activeSlide ? slides.findIndex((s) => s.planId === activeSlide.planId) : 0;
    const next = Math.max(0, Math.min(slides.length - 1, idx + delta));
    seekTo(slides[next].startUs);
  }

  function onKeydown(event: KeyboardEvent): void {
    const t = event.target as HTMLElement | null;
    if (t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA')) return;
    if (event.code === 'Space') {
      event.preventDefault();
      event.stopPropagation();
      togglePlay();
    } else if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      pause();
      storyboard.animaticOpen = false;
    } else if (event.key.toLowerCase() === 'c') {
      event.preventDefault();
      event.stopPropagation();
      pause();
      quickCommentEl?.focus();
    } else if (event.key.toLowerCase() === 'v' && activeSlide) {
      event.preventDefault();
      event.stopPropagation();
      void storyboard.approvePlan(activeSlide.planId);
    } else if (event.key === 'ArrowLeft') {
      event.preventDefault();
      event.stopPropagation();
      stepSlide(-1);
    } else if (event.key === 'ArrowRight') {
      event.preventDefault();
      event.stopPropagation();
      stepSlide(1);
    }
  }

  onDestroy(() => {
    pause();
  });
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="sb-modal-scrim" role="dialog" aria-modal="true" aria-label="Animatique storyboard" tabindex="-1" onkeydown={onKeydown}>
  <div class="sb-animatic-card">
    <header class="sb-animatic-head">
      <strong>Animatique · Aperçu du rythme (sans modifier la timeline)</strong>
      <span class="mono sb-muted">
        {formatClock(currentUs)} / {formatClock(plan?.totalDurationUs ?? 0)}
      </span>
      <button type="button" class="btn xs" onclick={() => { pause(); storyboard.animaticOpen = false; }}>Fermer</button>
    </header>

    {#if plan?.voiceAudioPath}
      <audio bind:this={audioEl} src={bridge.mediaUrl(plan.voiceAudioPath)} preload="auto"></audio>
    {/if}

    <div class="sb-animatic-stage">
      {#if activeSlide}
        <img src={bridge.mediaUrl(activeSlide.imagePath)} alt={activeSlide.title} />
        <div class="sb-animatic-caption">
          <div class="sb-animatic-meta">
            <strong class="mono">Plan {activeSlide.sequence} · {activeSlide.actLabel}</strong>
            {#each activeSlide.modificationBadges as badge}
              <span class="sb-chip">{badge}</span>
            {/each}
          </div>
          <p>{activeSlide.narrationExcerpt}</p>
        </div>
      {:else}
        <div class="sb-empty">Aucun plan dans l’animatique.</div>
      {/if}
    </div>

    <div class="sb-animatic-controls">
      <button type="button" class="btn sm primary" onclick={togglePlay}>
        {playing ? '⏸ Pause (Espace)' : '▶ Lire (Espace)'}
      </button>
      <input
        type="range"
        min="0"
        max={Math.max(1, plan?.totalDurationUs ?? 1)}
        value={currentUs}
        oninput={(e) => seekTo(Number((e.currentTarget as HTMLInputElement).value))}
      />
    </div>

    <div class="sb-animatic-comment">
      <input
        bind:this={quickCommentEl}
        class="text-input"
        bind:value={quickComment}
        placeholder={activeSlide ? `Commenter le plan ${activeSlide.sequence} (met en pause)…` : 'Commentaire…'}
        onfocus={() => pause()}
        onkeydown={(e) => e.key === 'Enter' && void sendQuickComment()}
      />
      <button type="button" class="btn sm" disabled={!quickComment.trim() || !activeSlide} onclick={() => void sendQuickComment()}>
        Envoyer remarque
      </button>
    </div>
  </div>
</div>
