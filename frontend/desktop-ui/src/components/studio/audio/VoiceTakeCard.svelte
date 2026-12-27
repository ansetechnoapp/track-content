<script lang="ts">
  import { bridge } from '../../../lib/ipc';
  import { reviewOf, voiceStudio } from '../../../lib/voiceStudio.svelte';
  import type { VoiceReviewStatus, VoiceSessionSummary } from '../../../lib/voiceStudioTypes';
  import Icon from '../../Icon.svelte';

  let {
    take,
    label,
    mediaState,
    selected,
    busy,
    onSelect,
    onPlay,
    onMediaError,
    onInsert,
    onReuse,
    onDelete,
  }: {
    take: VoiceSessionSummary;
    label: string;
    mediaState: 'ok' | 'missing' | 'inaccessible' | 'error';
    selected: boolean;
    busy: boolean;
    onSelect: (event: MouseEvent) => void;
    onPlay: () => void;
    onMediaError: () => void;
    onInsert: () => void;
    onReuse: () => void;
    onDelete: () => void;
  } = $props();

  let audioEl = $state<HTMLAudioElement | null>(null);
  let playing = $state(false);
  let position = $state(0);
  let mediaDuration = $state(0);
  let expanded = $state(false);
  let confirmRemove = $state(false);
  let editingNote = $state(false);
  let noteDraft = $state('');

  const PURPOSE_LABELS: Record<string, string> = {
    audition: 'Audition',
    full_narration: 'Complet',
    segment: 'Segment',
  };
  const MASTERING_LABELS: Record<string, string> = {
    documentary_warm: 'Doc Chaud',
    podcast_close: 'Podcast',
    clean_broadcast: 'Neutre',
    raw: 'Brut',
  };

  const REVIEW_ACTIONS: { id: VoiceReviewStatus; label: string; badge: string }[] = [
    { id: 'approved', label: '✓ Valider', badge: '✓ Validée' },
    { id: 'shortlist', label: '★ Top', badge: '★ Top' },
    { id: 'rejected', label: '✕ Écarter', badge: '✕ Écartée' },
  ];

  let replacing = $state(false);

  const review = $derived(reviewOf(take));
  const nichePreset = $derived(voiceStudio.nichePresetFor(take));

  function promoteToNiche() {
    const full =
      take.provider === 'gemini' &&
      voiceStudio.channelVoicePrimary.length >= voiceStudio.channelVoiceMaxPrimary;
    if (full) replacing = true;
    else void voiceStudio.promoteSessionToNicheTop(take.sessionId);
  }

  function replaceNicheEntry(presetId: string) {
    replacing = false;
    void voiceStudio.promoteSessionToNicheTop(take.sessionId, { replacePresetId: presetId });
  }
  const reviewBadge = $derived(REVIEW_ACTIONS.find((item) => item.id === review)?.badge);
  const active = $derived(playing && mediaState === 'ok');
  const duration = $derived(mediaDuration || take.durationSec || 0);
  const progress = $derived(duration > 0 ? Math.min(100, (position / duration) * 100) : 0);
  const model = $derived(
    take.provider === 'gemini'
      ? take.model.includes('lite')
        ? 'Gemini Flash-Lite'
        : 'Gemini Flash'
      : 'Edge TTS',
  );
  const shortId = $derived(take.sessionId.replace(/^vs_/, '').slice(0, 4));

  function clock(seconds?: number | null): string {
    if (seconds === null || seconds === undefined || !Number.isFinite(seconds) || seconds < 0) {
      return '–';
    }
    const total = Math.floor(seconds);
    return `${String(Math.floor(total / 60)).padStart(2, '0')}:${String(total % 60).padStart(2, '0')}`;
  }

  function relativeTime(ms?: number): string {
    if (!ms) return '';
    const delta = Date.now() - ms;
    if (delta < 60_000) return "à l'instant";
    const minutes = Math.round(delta / 60_000);
    if (minutes < 60) return `il y a ${minutes} min`;
    const hours = Math.round(minutes / 60);
    if (hours < 24) return `il y a ${hours} h`;
    return `il y a ${Math.round(hours / 24)} j`;
  }

  function toggleReview(status: VoiceReviewStatus) {
    confirmRemove = false;
    void voiceStudio.setReviewStatus(take.sessionId, review === status ? 'inbox' : status);
  }

  function editNote() {
    noteDraft = take.reviewNote ?? '';
    editingNote = true;
  }

  function saveNote() {
    if (!editingNote) return;
    editingNote = false;
    if (noteDraft.trim() !== (take.reviewNote ?? '')) {
      void voiceStudio.setReviewStatus(take.sessionId, review, noteDraft);
    }
  }

  function onNoteKey(event: KeyboardEvent) {
    if (event.key === 'Enter') saveNote();
    else if (event.key === 'Escape') editingNote = false;
  }

  function focusOnMount(node: HTMLInputElement) {
    node.focus();
  }

  function requestDelete() {
    if (review === 'approved') confirmRemove = true;
    else onDelete();
  }

  function togglePlay() {
    if (!audioEl) return;
    if (audioEl.paused) void audioEl.play().catch(() => onMediaError());
    else audioEl.pause();
  }

  function seek(event: Event) {
    if (!audioEl || duration <= 0) return;
    position = Number((event.currentTarget as HTMLInputElement).value);
    audioEl.currentTime = position;
  }

  function onDurationChange() {
    const value = audioEl?.duration ?? 0;
    mediaDuration = Number.isFinite(value) ? value : 0;
  }
</script>

<li
  class="vb-card"
  class:approved={review === 'approved'}
  class:shortlist={review === 'shortlist'}
  class:rejected={review === 'rejected'}
  class:selected
  class:playing={active}
>
  <header class="vb-card-head">
    <input
      type="checkbox"
      checked={selected}
      onclick={(event) => {
        event.stopPropagation();
        onSelect(event);
      }}
      aria-label="Sélectionner la prise"
    />
    <span class="vb-voice">{label}</span>
    {#if reviewBadge}<span class="vb-badge {review}">{reviewBadge}</span>{:else if take.pinned}
      <span class="vb-badge">Épinglée</span>
    {/if}
    {#if take.mode === 'duo'}<span class="vb-badge">Duo</span>{/if}
    {#if take.purpose && PURPOSE_LABELS[take.purpose]}
      <span class="vb-badge">{PURPOSE_LABELS[take.purpose]}</span>
    {/if}
    <span class="vb-badge">{model}</span>
    {#if (take.insertedCount ?? 0) > 0}
      <span class="vb-badge ok">Sur timeline (×{take.insertedCount})</span>
    {/if}
    <span class="vb-time" title={take.sessionId}>#{shortId} · {relativeTime(take.createdAtMs)}</span>
  </header>

  {#if take.sourceText}
    <button
      type="button"
      class="vb-excerpt"
      class:expanded
      aria-expanded={expanded}
      title={expanded ? 'Réduire le texte' : 'Lire tout le texte'}
      onclick={() => (expanded = !expanded)}
    >{take.sourceText}</button>
  {/if}

  <p class="vb-style" title={take.style?.trim() || 'Naturel pur'}>
    Style : {take.style?.trim() || 'Naturel pur'}
  </p>
  <div class="vb-metrics">
    <span>{MASTERING_LABELS[take.masteringProfile ?? ''] ?? '–'}</span>
    <span>{clock(take.durationSec)}</span>
    <span>{take.measuredLufs?.toFixed(1) ?? '–'} LUFS</span>
    <span>{take.truePeakDb?.toFixed(1) ?? '–'} dBTP</span>
  </div>

  {#if mediaState === 'missing'}
    <p class="vb-missing" role="alert">Fichier audio introuvable</p>
  {:else if mediaState === 'inaccessible'}
    <p class="vb-missing" role="alert">Fichier audio inaccessible</p>
  {:else if mediaState === 'error'}
    <p class="vb-missing" role="alert">Lecture audio impossible</p>
  {:else}
    <audio
      bind:this={audioEl}
      preload="metadata"
      data-session={take.sessionId}
      src={take.outputWavPath ? bridge.mediaUrl(take.outputWavPath) : undefined}
      onplay={() => {
        playing = true;
        onPlay();
      }}
      onpause={() => (playing = false)}
      onended={() => (playing = false)}
      ontimeupdate={() => (position = audioEl?.currentTime ?? 0)}
      ondurationchange={onDurationChange}
      onerror={() => onMediaError()}
    ></audio>
    <div class="vb-player">
      <button type="button" class="vb-play" onclick={togglePlay} aria-label={active ? 'Pause' : 'Lecture'}>
        <Icon name={active ? 'pause' : 'play'} size={12} />
      </button>
      <input
        type="range"
        class="vb-seek"
        min="0"
        max={duration || 1}
        step="0.05"
        value={position}
        style={`--progress:${progress}%`}
        oninput={seek}
        aria-label="Position de lecture"
      />
      <span class="vb-clock">{clock(position)} / {clock(duration)}</span>
    </div>
  {/if}

  <div class="vb-curation" role="group" aria-label="Curation de la prise">
    {#each REVIEW_ACTIONS as action (action.id)}
      <button
        type="button"
        class={action.id}
        class:on={review === action.id}
        aria-pressed={review === action.id}
        onclick={() => toggleReview(action.id)}
      >{action.label}</button>
    {/each}
    <button type="button" class="vb-note-btn" onclick={editNote}>✎ Note</button>
  </div>
  {#if editingNote}
    <input
      type="text"
      class="vb-note-input"
      maxlength="280"
      placeholder="Note courte (Entrée pour enregistrer)"
      aria-label="Note de curation"
      bind:value={noteDraft}
      use:focusOnMount
      onkeydown={onNoteKey}
      onblur={saveNote}
    />
  {:else if take.reviewNote}
    <p class="vb-style" title={take.reviewNote}>✎ {take.reviewNote}</p>
  {/if}

  <div class="vb-card-actions">
    <button
      type="button"
      class="vb-insert"
      disabled={busy || mediaState === 'missing' || review === 'rejected'}
      title={review === 'rejected' ? 'Prise écartée : retire ce statut pour l’insérer' : undefined}
      onclick={onInsert}
    >
      {review === 'approved' ? '✓ Insérer (validée)' : 'Insérer'}
    </button>
    <button type="button" class="vb-reuse" onclick={onReuse}>Réutiliser</button>
    {#if nichePreset}
      <span class="vb-badge ok" title="Recette présente dans le casting de la niche active">
        {nichePreset.role === 'fallback' ? 'Secours Edge' : `Top #${nichePreset.rank}`}
      </span>
    {:else if take.status === 'completed' && review !== 'rejected' && !replacing}
      <button
        type="button"
        class="vb-reuse"
        title="Ajouter cette recette au casting de la niche active"
        onclick={promoteToNiche}
      >+ Top Niche</button>
    {/if}
    {#if replacing}
      <span class="vb-confirm" role="group" aria-label="Entrée du Top Voix à remplacer">
        Top plein, remplacer :
        {#each voiceStudio.channelVoicePrimary as preset (preset.presetId)}
          <button
            type="button"
            class="vb-reuse"
            title={preset.label}
            onclick={() => replaceNicheEntry(preset.presetId)}
          >#{preset.rank}</button>
        {/each}
        <button type="button" class="vb-reuse" onclick={() => (replacing = false)}>Annuler</button>
      </span>
    {/if}
    {#if confirmRemove}
      <span class="vb-confirm">
        Supprimer la prise validée ?
        <button type="button" class="vb-danger" onclick={onDelete}>Confirmer</button>
        <button type="button" class="vb-reuse" onclick={() => (confirmRemove = false)}>Annuler</button>
      </span>
    {:else}
      <button type="button" class="vb-trash" onclick={requestDelete} title="Supprimer la prise" aria-label="Supprimer la prise">
        <Icon name="trash" size={13} />
      </button>
    {/if}
  </div>
</li>

<style>
  .vb-card {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
    padding: 8px 10px;
    border: 1px solid var(--separator);
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
  }
  .vb-card.selected {
    background: var(--bg-surface-hover);
  }
  .vb-card.approved {
    border-color: var(--success);
  }
  .vb-card.shortlist {
    border-color: var(--warning);
  }
  .vb-card.rejected {
    border-color: var(--error);
  }
  .vb-card.selected,
  .vb-card.playing {
    border-color: var(--accent);
  }
  .vb-card-head,
  .vb-metrics,
  .vb-card-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .vb-card-head {
    font-size: 0.8rem;
  }
  .vb-voice {
    min-width: 0;
    overflow-wrap: anywhere;
    font-weight: 600;
  }
  .vb-badge {
    padding: 1px 7px;
    border-radius: var(--radius-pill);
    background: var(--bg-pill);
    color: var(--text-secondary);
    font-size: 0.7rem;
  }
  .vb-badge.ok,
  .vb-badge.approved {
    background: var(--success-soft);
    color: var(--success);
  }
  .vb-badge.shortlist {
    background: var(--warning-soft);
    color: var(--warning);
  }
  .vb-badge.rejected {
    background: var(--error-soft);
    color: var(--error);
  }
  .vb-time {
    margin-left: auto;
    color: var(--text-muted);
    font-size: 0.72rem;
  }
  .vb-excerpt {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    padding: 0;
    border: none;
    background: transparent;
    color: var(--text-primary);
    font: inherit;
    font-size: 0.76rem;
    text-align: left;
    white-space: pre-line;
    overflow-wrap: anywhere;
    cursor: pointer;
  }
  .vb-excerpt.expanded {
    display: block;
  }
  .vb-style {
    margin: 0;
    overflow: hidden;
    color: var(--text-secondary);
    font-size: 0.74rem;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .vb-metrics {
    color: var(--text-muted);
    font-size: 0.72rem;
  }
  .vb-metrics span + span::before {
    content: '· ';
  }
  audio {
    display: none;
  }
  .vb-player {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .vb-play {
    display: inline-flex;
    flex: 0 0 auto;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    border: none;
    border-radius: var(--radius-pill);
    background: var(--accent);
    color: var(--accent-fg);
    cursor: pointer;
  }
  .vb-seek {
    flex: 1 1 0;
    min-width: 0;
    height: 4px;
    margin: 0;
    appearance: none;
    border-radius: var(--radius-pill);
    background: linear-gradient(
      to right,
      var(--accent) var(--progress),
      var(--bg-subtle) var(--progress)
    );
    cursor: pointer;
  }
  .vb-seek::-webkit-slider-thumb {
    width: 10px;
    height: 10px;
    appearance: none;
    border-radius: var(--radius-pill);
    background: var(--accent);
  }
  .vb-clock {
    flex: 0 0 auto;
    color: var(--text-muted);
    font-family: var(--font-mono);
    font-size: 0.7rem;
  }
  .vb-card-actions button {
    display: inline-flex;
    align-items: center;
    padding: 4px 10px;
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    font-size: 0.76rem;
    cursor: pointer;
  }
  .vb-card-actions button:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  .vb-insert {
    background: var(--accent-soft);
    color: var(--accent);
  }
  .vb-reuse {
    background: transparent;
    color: var(--text-secondary);
  }
  .vb-reuse:hover {
    background: var(--bg-hover);
  }
  .vb-trash {
    margin-left: auto;
    background: transparent;
    color: var(--text-muted);
  }
  .vb-trash:hover {
    background: var(--error-soft);
    color: var(--error);
  }
  .vb-curation,
  .vb-confirm {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px;
    min-width: 0;
  }
  .vb-curation button {
    padding: 3px 8px;
    border: 1px solid var(--separator);
    border-radius: var(--radius-pill);
    background: transparent;
    color: var(--text-secondary);
    font-size: 0.73rem;
    cursor: pointer;
  }
  .vb-curation button.approved.on {
    border-color: var(--success);
    background: var(--success-soft);
    color: var(--success);
  }
  .vb-curation button.shortlist.on {
    border-color: var(--warning);
    background: var(--warning-soft);
    color: var(--warning);
  }
  .vb-curation button.rejected.on {
    border-color: var(--error);
    background: var(--error-soft);
    color: var(--error);
  }
  .vb-curation .vb-note-btn {
    margin-left: auto;
    border-color: transparent;
  }
  .vb-note-input {
    min-width: 0;
    padding: 4px 8px;
    border: 1px solid var(--separator);
    border-radius: var(--radius-sm);
    background: var(--bg-panel);
    color: var(--text-primary);
    font-size: 0.75rem;
  }
  .vb-confirm {
    margin-left: auto;
    color: var(--warning);
    font-size: 0.74rem;
  }
  .vb-card-actions .vb-danger {
    border-color: var(--error);
    background: transparent;
    color: var(--error);
  }
  .vb-missing {
    margin: 0;
    padding: 6px 8px;
    border: 1px solid var(--error);
    border-radius: var(--radius-sm);
    background: var(--error-soft);
    color: var(--error);
    font-size: 0.76rem;
    font-weight: 500;
  }
</style>
