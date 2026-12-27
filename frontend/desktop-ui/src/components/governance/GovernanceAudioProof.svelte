<script lang="ts">
  import { onMount } from 'svelte';
  import { bridge } from '../../lib/ipc';
  import { app } from '../../lib/state.svelte';
  import { reviewOf, voiceStudio } from '../../lib/voiceStudio.svelte';
  import type { VoiceReviewStatus, VoiceSessionSummary } from '../../lib/voiceStudioTypes';
  import Icon from '../Icon.svelte';

  let {
    sessionIds,
    selectedSessionId,
    compact = false,
    onSelectSession,
  }: {
    sessionIds: string[];
    selectedSessionId?: string;
    compact?: boolean;
    onSelectSession?: (sessionId: string) => void;
  } = $props();

  const BADGES: Partial<Record<VoiceReviewStatus, string>> = {
    approved: '✓ Validée',
    shortlist: '★ Top',
    rejected: '✕ Écartée',
  };

  let audioEl = $state<HTMLAudioElement | null>(null);
  let activeId = $state('');
  let playing = $state(false);
  let position = $state(0);
  let duration = $state(0);
  let failedId = $state('');
  let loaded = $state(false);

  const takes = $derived(
    sessionIds.map((id) => ({
      id,
      take: voiceStudio.sessions.find((session) => session.sessionId === id),
    })),
  );

  onMount(() => {
    // L'écoute du store recharge les prises sur `studio.audio.voice.sessions.changed`,
    // même quand l'onglet Audio → Voix n'a jamais été monté.
    voiceStudio.initListeners();
    void voiceStudio.loadSessions().finally(() => (loaded = true));
    // Lecture exclusive : tout autre lecteur de la page met celui-ci en pause.
    const onOtherPlay = (event: Event) => {
      if (event.target !== audioEl) audioEl?.pause();
    };
    document.addEventListener('play', onOtherPlay, true);
    return () => {
      document.removeEventListener('play', onOtherPlay, true);
      audioEl?.pause();
    };
  });

  function clock(seconds: number): string {
    const total = Number.isFinite(seconds) && seconds > 0 ? Math.floor(seconds) : 0;
    return `${String(Math.floor(total / 60)).padStart(2, '0')}:${String(total % 60).padStart(2, '0')}`;
  }

  function togglePlay(take: VoiceSessionSummary): void {
    onSelectSession?.(take.sessionId);
    if (!audioEl || !take.outputWavPath) return;
    if (activeId === take.sessionId && !audioEl.paused) {
      audioEl.pause();
      return;
    }
    if (activeId !== take.sessionId) {
      activeId = take.sessionId;
      position = 0;
      duration = take.durationSec ?? 0;
      audioEl.src = bridge.mediaUrl(take.outputWavPath);
    }
    failedId = '';
    void audioEl.play().catch(() => (failedId = take.sessionId));
  }

  function seek(event: Event): void {
    if (!audioEl) return;
    position = Number((event.currentTarget as HTMLInputElement).value);
    audioEl.currentTime = position;
  }

  function toggleReview(take: VoiceSessionSummary, status: VoiceReviewStatus): void {
    const next = reviewOf(take) === status ? 'inbox' : status;
    void voiceStudio.setReviewStatus(take.sessionId, next);
  }

  async function openInVoiceTab(sessionId: string): Promise<void> {
    onSelectSession?.(sessionId);
    const { audio } = await import('../../lib/audio.svelte');
    app.openStudioView('audio_workshop');
    audio.setLeftTab('voice');
    voiceStudio.activeSubTab = 'takes';
  }
</script>

<section class="proof" class:compact aria-label="Preuve audio">
  <audio
    bind:this={audioEl}
    preload="none"
    onplay={() => (playing = true)}
    onpause={() => (playing = false)}
    onended={() => (playing = false)}
    ontimeupdate={() => (position = audioEl?.currentTime ?? 0)}
    ondurationchange={() => {
      if (Number.isFinite(audioEl?.duration)) duration = audioEl?.duration ?? 0;
    }}
    onerror={() => (failedId = activeId)}
  ></audio>

  {#each takes as { id, take } (id)}
    {#if !take}
      <div class="take muted">
        {loaded ? 'Prise introuvable dans Voice Studio' : 'Chargement de la prise…'} ({id})
      </div>
    {:else}
      {@const review = reviewOf(take)}
      {@const current = activeId === id}
      {@const total = (current ? duration : take.durationSec) || 0}
      {@const at = current ? position : 0}
      <article class="take {review}" class:selected={selectedSessionId === id}>
        <header>
          <strong>{take.displayLabel || take.voiceId}</strong>
          <span class="badge">{take.mode === 'duo' ? 'Duo' : 'Solo'}</span>
          <span class="badge">{take.measuredLufs?.toFixed(1) ?? '–'} LUFS</span>
          {#if BADGES[review]}<span class="badge {review}" role="status">{BADGES[review]}</span>{/if}
        </header>
        {#if take.sourceText}<p class="excerpt" title={take.sourceText}>{take.sourceText}</p>{/if}
        {#if !take.outputWavPath || take.outputFileExists === false || failedId === id}
          <p class="error" role="alert">Lecture audio impossible</p>
        {:else}
          <div class="player">
            <button
              type="button"
              class="btn xs"
              aria-label={current && playing ? 'Pause' : 'Lecture'}
              onclick={() => togglePlay(take)}
            >
              <Icon name={current && playing ? 'pause' : 'play'} size={12} />
            </button>
            <input
              type="range"
              min="0"
              max={total || 1}
              step="0.05"
              value={at}
              disabled={!current}
              aria-label="Position de lecture"
              oninput={seek}
            />
            <span class="clock">{clock(at)} / {clock(total)}</span>
          </div>
        {/if}
        <footer>
          <button
            type="button"
            class="btn xs"
            aria-pressed={review === 'shortlist'}
            onclick={() => toggleReview(take, 'shortlist')}
          >★ Top</button>
          <button
            type="button"
            class="btn xs"
            aria-pressed={review === 'rejected'}
            onclick={() => toggleReview(take, 'rejected')}
          >✕ Écarter</button>
          <button type="button" class="link" onclick={() => void openInVoiceTab(id)}>
            Ouvrir dans Audio → Voix ↗
          </button>
        </footer>
      </article>
    {/if}
  {/each}
  {#if voiceStudio.lastError}<p class="error" role="alert">{voiceStudio.lastError}</p>{/if}
</section>

<style>
  .proof {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
  }
  .proof.compact {
    gap: 6px;
  }
  audio {
    display: none;
  }
  .take {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
    padding: 8px 10px;
    border: 1px solid var(--separator);
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    font-size: 0.78rem;
  }
  .take.approved {
    border-color: var(--success);
  }
  .take.shortlist {
    border-color: var(--warning);
  }
  .take.rejected {
    border-color: var(--error);
  }
  .take.selected {
    border-color: var(--accent);
    background: var(--bg-surface-hover);
  }
  header,
  footer,
  .player {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .badge {
    padding: 1px 7px;
    border-radius: var(--radius-pill);
    background: var(--bg-pill);
    color: var(--text-secondary);
    font-size: 0.7rem;
  }
  .badge.approved {
    background: var(--success-soft);
    color: var(--success);
  }
  .badge.shortlist {
    background: var(--warning-soft);
    color: var(--warning);
  }
  .badge.rejected {
    background: var(--error-soft);
    color: var(--error);
  }
  .excerpt {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    margin: 0;
    overflow-wrap: anywhere;
  }
  .player input {
    flex: 1 1 0;
    min-width: 0;
    accent-color: var(--accent);
  }
  .clock {
    color: var(--text-muted);
    font-family: var(--font-mono);
    font-size: 0.7rem;
  }
  .link {
    margin-left: auto;
    padding: 0;
    border: none;
    background: transparent;
    color: var(--text-muted);
    font-size: 0.72rem;
    cursor: pointer;
  }
  .link:hover {
    color: var(--accent);
  }
  .muted {
    color: var(--text-muted);
  }
  .error {
    margin: 0;
    color: var(--error);
  }
</style>
