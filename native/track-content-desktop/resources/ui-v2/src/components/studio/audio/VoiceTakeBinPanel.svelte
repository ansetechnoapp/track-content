<script lang="ts">
  import { onMount } from 'svelte';
  import { bridge } from '../../../lib/ipc';
  import { audio } from '../../../lib/audio.svelte';
  import { app } from '../../../lib/state.svelte';
  import { voiceStudio } from '../../../lib/voiceStudio.svelte';
  import {
    RESUMEABLE_SESSION_STATUSES,
    type VoiceSessionSummary,
  } from '../../../lib/voiceStudioTypes';

  let {
    projectId = '',
    compositionId = '',
    defaultStartUs = 0,
    onReuseParams = (_session: VoiceSessionSummary) => {},
  }: {
    projectId?: string;
    compositionId?: string;
    defaultStartUs?: number;
    onReuseParams?: (session: VoiceSessionSummary) => void;
  } = $props();

  let busy = $state<string | null>(null);
  let notice = $state<string | null>(null);
  let confirmDelete = $state(false);
  let compareOpen = $state(false);
  let rootEl = $state<HTMLElement | null>(null);
  let mediaErrors = $state<
    Record<string, { path: string; state: 'missing' | 'inaccessible' | 'error' }>
  >({});

  const effectiveProjectId = $derived(projectId || '');
  const effectiveCompositionId = $derived(compositionId || '');

  const queueSessions = $derived.by(() =>
    voiceStudio.sessions.filter((session) =>
      ['queued', 'running', 'paused_quota', 'interrupted'].includes(session.status),
    ),
  );
  const takes = $derived.by(() =>
    voiceStudio.visibleSessions.filter(
      (session) => session.status === 'completed' && Boolean(session.outputWavPath),
    ),
  );
  const selectedTakes = $derived.by(() =>
    voiceStudio.sessions.filter((session) =>
      voiceStudio.selectedSessionIds.includes(session.sessionId),
    ),
  );
  const allVisibleSelected = $derived(
    takes.length > 0 && takes.every((take) => voiceStudio.selectedSessionIds.includes(take.sessionId)),
  );
  const retentionLabel = $derived.by(() => {
    const policy = voiceStudio.retentionPolicy;
    if (!policy) return 'Nettoyage : inconnu';
    return policy.mode === 'auto'
      ? `Nettoyage : Auto · ${policy.retentionDays} j`
      : 'Nettoyage : Manuel';
  });

  onMount(() => {
    voiceStudio.initListeners();
    void voiceStudio.refreshStatus();
    void voiceStudio.loadSessions();
    void voiceStudio.loadRetention();
  });

  $effect(() => {
    if (projectId) voiceStudio.activeProjectId = projectId;
  });

  function message(error: unknown): string {
    return error instanceof Error ? error.message : String(error);
  }

  function audioFor(id: string): HTMLAudioElement | null {
    if (!rootEl) return null;
    return rootEl.querySelector<HTMLAudioElement>(`audio[data-session="${id}"]`);
  }

  function playExclusive(id: string) {
    rootEl?.querySelectorAll('audio').forEach((element) => {
      if (element.dataset.session !== id) element.pause();
    });
    voiceStudio.playingSessionId = id;
  }

  function takeMediaState(take: VoiceSessionSummary): 'ok' | 'missing' | 'inaccessible' | 'error' {
    if (!take.outputWavPath || take.outputFileExists === false) return 'missing';
    const recorded = mediaErrors[take.sessionId];
    if (recorded && recorded.path === take.outputWavPath) return recorded.state;
    return 'ok';
  }

  function setMediaError(
    take: VoiceSessionSummary,
    state: 'missing' | 'inaccessible' | 'error',
  ) {
    if (!take.outputWavPath) return;
    mediaErrors = {
      ...mediaErrors,
      [take.sessionId]: { path: take.outputWavPath, state },
    };
  }

  async function onAudioError(take: VoiceSessionSummary) {
    const path = take.outputWavPath;
    if (!path) {
      setMediaError(take, 'missing');
      return;
    }
    try {
      const response = await fetch(bridge.mediaUrl(path), {
        headers: { Range: 'bytes=0-0' },
      });
      if (response.status === 404) {
        await voiceStudio.loadSessions();
        const refreshed = voiceStudio.sessions.find((item) => item.sessionId === take.sessionId);
        if (refreshed?.outputFileExists === true) {
          setMediaError(refreshed, 'inaccessible');
        } else {
          setMediaError(take, 'missing');
        }
        return;
      }
      if (!response.ok) {
        setMediaError(take, 'error');
      }
    } catch {
      setMediaError(take, 'error');
    }
  }

  function playTake(id: string) {
    playExclusive(id);
    void audioFor(id)?.play();
  }

  function progressLabel(session: VoiceSessionSummary): string {
    switch (session.status) {
      case 'queued':
        return 'En attente';
      case 'running':
        return session.completedChunks >= session.totalChunks
          ? 'Mastering -14 LUFS'
          : `Synthèse ${Math.min(session.completedChunks + 1, session.totalChunks)}/${session.totalChunks}`;
      case 'paused_quota':
        return 'Pause quota';
      case 'interrupted':
        return 'Interrompue';
      case 'cancelled':
        return 'Annulée';
      default:
        return session.status;
    }
  }

  function progressPercent(session: VoiceSessionSummary): number {
    if (session.totalChunks <= 0) return 0;
    return Math.min(100, Math.round((session.completedChunks / session.totalChunks) * 100));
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

  function providerBadge(session: VoiceSessionSummary): string {
    return session.provider === 'gemini'
      ? session.model.includes('lite')
        ? 'Gemini Flash-Lite'
        : 'Gemini Flash'
      : 'Edge TTS';
  }

  function formatDurationClock(durationSec?: number | null): string {
    if (durationSec === null || durationSec === undefined || !Number.isFinite(durationSec) || durationSec < 0) {
      return '–';
    }
    const total = Math.floor(durationSec);
    const min = Math.floor(total / 60);
    const sec = total % 60;
    return `${String(min).padStart(2, '0')}:${String(sec).padStart(2, '0')}`;
  }

  function excerpt(session: VoiceSessionSummary): string {
    return session.displayLabel || session.voiceId;
  }

  function onCardClick(event: MouseEvent, sessionId: string) {
    if (event.shiftKey) voiceStudio.selectRange(sessionId);
    else voiceStudio.toggleSelection(sessionId);
  }

  async function insertSelected(layout: 'sequential' | 'stacked_tracks') {
    const ids = selectedTakes.map((session) => session.sessionId);
    if (ids.length === 0 || !effectiveProjectId) return;
    busy = 'insert';
    notice = null;
    try {
      const res = await voiceStudio.insertCandidatesBatch({
        projectId: effectiveProjectId,
        compositionId: effectiveCompositionId || undefined,
        sessionIds: ids,
        layout,
        startUs: defaultStartUs,
        gapUs: 350_000,
      });
      await audio.refresh();
      notice = `${res.insertedCount ?? ids.length} prise(s) insérée(s) · ${
        layout === 'sequential' ? 'à la suite' : 'pistes A/B empilées'
      }.`;
      voiceStudio.clearSelection();
      compareOpen = false;
    } catch (error) {
      notice = message(error);
    } finally {
      busy = null;
    }
  }

  async function insertOne(session: VoiceSessionSummary) {
    if (!effectiveProjectId) return;
    busy = session.sessionId;
    notice = null;
    try {
      await voiceStudio.insertCandidate(
        effectiveProjectId,
        effectiveCompositionId || undefined,
        session.sessionId,
        defaultStartUs,
      );
      await audio.refresh();
      notice = 'Prise candidate ajoutée sur la piste Voix (À VALIDER).';
    } catch (error) {
      notice = message(error);
    } finally {
      busy = null;
    }
  }

  async function pinSelected() {
    const pins = selectedTakes.map((session) => !(session.pinned ?? false));
    const target = pins.some(Boolean);
    await Promise.all(
      selectedTakes.map((session) => voiceStudio.togglePin(session.sessionId, target, false)),
    );
    await voiceStudio.loadSessions();
  }

  async function deleteSelected() {
    const ids = selectedTakes.map((session) => session.sessionId);
    if (ids.length === 0) return;
    busy = 'delete';
    try {
      await voiceStudio.deleteSessions(ids);
      notice = `${ids.length} prise(s) supprimée(s) du chutier.`;
      confirmDelete = false;
    } catch (error) {
      notice = message(error);
    } finally {
      busy = null;
    }
  }

  async function cancelAll() {
    for (const batch of voiceStudio.batches.filter((item) => item.status === 'running' || item.status === 'queued')) {
      await voiceStudio.cancelTarget(batch.batchId).catch(() => undefined);
    }
    for (const session of queueSessions) {
      await voiceStudio.cancelTarget(session.sessionId).catch(() => undefined);
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (!compareOpen) return;
    const el = event.target as HTMLElement | null;
    if (
      el &&
      (el.tagName === 'INPUT' ||
        el.tagName === 'TEXTAREA' ||
        el.tagName === 'SELECT' ||
        el.isContentEditable)
    ) {
      return;
    }
    const index = Number.parseInt(event.key, 10);
    if (Number.isNaN(index) || index < 1 || index > 9) return;
    const target = selectedTakes[index - 1];
    if (target) playTake(target.sessionId);
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="vb-root" bind:this={rootEl}>
  {#if queueSessions.length > 0}
    <section class="vb-queue">
      <header class="vb-section-head">
        <strong>File d'attente en cours</strong>
        <span>{queueSessions.length} voix</span>
        <button type="button" class="vb-ghost" onclick={cancelAll}>Annuler le lot</button>
      </header>
      <ul>
        {#each queueSessions as session (session.sessionId)}
          <li class="vb-queue-row">
            <span class="vb-queue-voice">{excerpt(session)}</span>
            <span class="vb-gauge">
              <span class="vb-gauge-fill" style={`width:${progressPercent(session)}%`}></span>
            </span>
            <span class="vb-queue-stage">{progressLabel(session)}</span>
            {#if RESUMEABLE_SESSION_STATUSES.includes(session.status)}
              <button type="button" class="vb-ghost" onclick={() => voiceStudio.resumeSession(session.sessionId)}>
                Reprendre
              </button>
            {/if}
            <button type="button" class="vb-ghost danger" onclick={() => voiceStudio.cancelTarget(session.sessionId)}>
              Annuler
            </button>
          </li>
        {/each}
      </ul>
    </section>
  {/if}

  <section class="vb-bin">
    <header class="vb-section-head">
      <strong>Prises générées</strong>
      <span>{takes.length} prise{takes.length > 1 ? 's' : ''}</span>
      {#if voiceStudio.loadingSessions}<span class="vb-muted">Synchronisation…</span>{/if}
    </header>

    <div class="vb-filters">
      <div class="vb-scope">
        <button type="button" class:active={voiceStudio.filterProjectScope === 'active'} onclick={() => (voiceStudio.filterProjectScope = 'active')}>
          Projet actif
        </button>
        <button type="button" class:active={voiceStudio.filterProjectScope === 'all'} onclick={() => (voiceStudio.filterProjectScope = 'all')}>
          Tous les projets
        </button>
      </div>
      <select bind:value={voiceStudio.filterProvider}>
        <option value="all">Tous moteurs</option>
        <option value="gemini">Gemini</option>
        <option value="edge_tts">Edge</option>
      </select>
      <label class="vb-inline"><input type="checkbox" bind:checked={voiceStudio.filterPinned} /> ★ Épinglées</label>
      <label class="vb-inline"><input type="checkbox" bind:checked={voiceStudio.filterUninserted} /> Non insérées</label>
      {#if takes.length > 0}
        <label class="vb-inline">
          <input
            type="checkbox"
            checked={allVisibleSelected}
            onchange={() => (allVisibleSelected ? voiceStudio.clearSelection() : voiceStudio.selectAllVisible())}
          />
          Tout sélectionner ({takes.length})
        </label>
      {/if}
    </div>

    {#if voiceStudio.selectedCount >= 1}
      <div class="vb-actions">
        <span class="vb-muted">{voiceStudio.selectedCount} sélectionnée(s)</span>
        <button type="button" disabled={busy === 'insert'} onclick={() => insertSelected('sequential')}>
          Insérer à la suite
        </button>
        <button type="button" disabled={busy === 'insert'} onclick={() => insertSelected('stacked_tracks')}>
          Insérer pistes A/B
        </button>
        <button type="button" onclick={() => (compareOpen = !compareOpen)}>
          {compareOpen ? 'Fermer A/B' : 'Comparer A/B'}
        </button>
        <button type="button" onclick={pinSelected}>Épingler ★ / Désépingler</button>
        {#if confirmDelete}
          <span class="vb-confirm">
            Supprimer {voiceStudio.selectedCount} prise(s) du chutier ? Les clips déjà copiés sur la timeline ne sont pas affectés.
            <button type="button" class="danger" disabled={busy === 'delete'} onclick={deleteSelected}>Confirmer</button>
            <button type="button" class="vb-ghost" onclick={() => (confirmDelete = false)}>Annuler</button>
          </span>
        {:else}
          <button type="button" class="danger" onclick={() => (confirmDelete = true)}>
            Supprimer ({voiceStudio.selectedCount})
          </button>
        {/if}
      </div>
    {/if}

    {#if compareOpen && selectedTakes.length > 0}
      <div class="vb-compare">
        <span class="vb-muted">A/B — touches 1…9</span>
        {#each selectedTakes.slice(0, 9) as take, index (take.sessionId)}
          <button
            type="button"
            class:active={voiceStudio.playingSessionId === take.sessionId}
            onclick={() => playTake(take.sessionId)}
          >
            {index + 1} · {excerpt(take)}
          </button>
        {/each}
      </div>
    {/if}

    <ul class="vb-takes">
      {#each takes as take (take.sessionId)}
        {@const mediaState = takeMediaState(take)}
        <li class="vb-card" class:selected={voiceStudio.selectedSessionIds.includes(take.sessionId)}>
          <header class="vb-card-head">
            <input
              type="checkbox"
              checked={voiceStudio.selectedSessionIds.includes(take.sessionId)}
              onclick={(event) => {
                event.stopPropagation();
                onCardClick(event, take.sessionId);
              }}
              aria-label="Sélectionner la prise"
            />
            <button
              type="button"
              class="vb-star"
              class:on={take.pinned}
              onclick={() => voiceStudio.togglePin(take.sessionId)}
              aria-label="Épingler"
            >
              {take.pinned ? '★' : '☆'}
            </button>
            <span class="vb-voice">{excerpt(take)}</span>
            <span class="vb-badge">{providerBadge(take)}</span>
            {#if (take.insertedCount ?? 0) > 0}
              <span class="vb-badge ok">Sur timeline (×{take.insertedCount})</span>
            {/if}
            <span class="vb-time">{relativeTime(take.createdAtMs)}</span>
          </header>
          {#if take.style}
            <p class="vb-style">{take.style}</p>
          {/if}
          {#if mediaState === 'missing'}
            <p class="vb-missing" role="alert">Fichier audio introuvable</p>
          {:else if mediaState === 'inaccessible'}
            <p class="vb-missing" role="alert">Fichier audio inaccessible</p>
          {:else if mediaState === 'error'}
            <p class="vb-missing" role="alert">Lecture audio impossible</p>
          {:else}
            <audio
              controls
              preload="metadata"
              data-session={take.sessionId}
              src={take.outputWavPath ? bridge.mediaUrl(take.outputWavPath) : undefined}
              onplay={() => playExclusive(take.sessionId)}
              onerror={() => void onAudioError(take)}
            ></audio>
          {/if}
          <div class="vb-metrics">
            <span>Durée : {formatDurationClock(take.durationSec)}</span>
            <span>LUFS : {take.measuredLufs?.toFixed(1) ?? '–'}</span>
            <span>True Peak : {take.truePeakDb?.toFixed(1) ?? '–'} dBTP</span>
          </div>
          <div class="vb-card-actions">
            <button
              type="button"
              disabled={busy === take.sessionId || mediaState === 'missing'}
              onclick={() => insertOne(take)}
            >
              Insérer
            </button>
            <button type="button" onclick={() => onReuseParams(take)}>Réutiliser</button>
            <button
              type="button"
              class="danger"
              onclick={() => voiceStudio.deleteSessions([take.sessionId])}
            >
              Supprimer
            </button>
          </div>
        </li>
      {:else}
        <li class="vb-empty">
          Aucune prise pour ces filtres. Lance une génération : les prises apparaissent ici sans bloquer l'écoute.
        </li>
      {/each}
    </ul>

    {#if notice}<p class="vb-notice">{notice}</p>{/if}
    {#if voiceStudio.lastError}<p class="vb-error">{voiceStudio.lastError}</p>{/if}
  </section>

  <footer class="vb-footer">
    <span class="vb-muted">{retentionLabel}</span>
    {#if voiceStudio.storageStats}
      <span class="vb-muted">
        {voiceStudio.storageStats.totalSessions} prises · {voiceStudio.storageStats.uninsertedSessions} non insérées
      </span>
    {/if}
    <button type="button" class="vb-ghost" onclick={() => app.openStudioView('code_artefacts')}>
      Configurer le nettoyage →
    </button>
  </footer>
</div>

<style>
  .vb-root {
    display: flex;
    flex-direction: column;
    gap: 12px;
    color: var(--text-primary);
  }
  .vb-section-head {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 0.82rem;
  }
  .vb-section-head span {
    color: var(--text-muted);
    font-size: 0.76rem;
  }
  .vb-muted {
    color: var(--text-muted);
    font-size: 0.76rem;
  }
  .vb-ghost {
    border: 1px solid var(--separator);
    background: var(--bg-panel);
    color: var(--text-primary);
    border-radius: var(--radius-sm);
    padding: 4px 10px;
    font-size: 0.76rem;
    cursor: pointer;
  }
  .vb-ghost:hover {
    background: var(--bg-hover);
  }
  .vb-queue,
  .vb-bin {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px;
    border: 1px solid var(--separator);
    border-radius: var(--radius-card);
    background: var(--bg-panel);
  }
  .vb-queue ul,
  .vb-takes {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .vb-queue-row {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 0.78rem;
  }
  .vb-queue-voice {
    min-width: 90px;
  }
  .vb-gauge {
    flex: 1;
    height: 5px;
    border-radius: var(--radius-pill);
    background: var(--bg-subtle);
    overflow: hidden;
  }
  .vb-gauge-fill {
    display: block;
    height: 100%;
    background: var(--accent);
  }
  .vb-queue-stage {
    color: var(--text-secondary);
    min-width: 110px;
  }
  button.danger {
    border-color: var(--error);
    color: var(--error);
    background: var(--bg-panel);
    border-radius: var(--radius-sm);
    padding: 4px 10px;
    font-size: 0.76rem;
    cursor: pointer;
  }
  .vb-filters,
  .vb-actions,
  .vb-compare,
  .vb-card-actions,
  .vb-metrics,
  .vb-footer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    font-size: 0.78rem;
  }
  .vb-scope {
    display: inline-flex;
    gap: 4px;
  }
  .vb-scope button,
  .vb-compare button {
    border: 1px solid var(--separator);
    background: var(--bg-surface);
    color: var(--text-secondary);
    border-radius: var(--radius-pill);
    padding: 3px 10px;
    font-size: 0.75rem;
    cursor: pointer;
  }
  .vb-scope button.active,
  .vb-compare button.active {
    border-color: var(--accent);
    color: var(--text-primary);
  }
  .vb-filters select,
  .vb-inline {
    border: 1px solid var(--separator);
    background: var(--bg-surface);
    color: var(--text-primary);
    border-radius: var(--radius-sm);
    padding: 3px 8px;
    font-size: 0.76rem;
  }
  .vb-inline {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .vb-actions {
    padding: 6px 8px;
    border-radius: var(--radius-sm);
    background: var(--bg-selection);
  }
  .vb-actions button {
    border: 1px solid var(--separator);
    background: var(--bg-surface);
    color: var(--text-primary);
    border-radius: var(--radius-sm);
    padding: 4px 10px;
    font-size: 0.76rem;
    cursor: pointer;
  }
  .vb-confirm {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    color: var(--warning);
    font-size: 0.76rem;
  }
  .vb-compare {
    padding: 6px 8px;
    border-radius: var(--radius-sm);
    background: var(--bg-subtle);
  }
  .vb-card {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px 10px;
    border: 1px solid var(--separator);
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
  }
  .vb-card.selected {
    border-color: var(--accent);
    background: var(--bg-surface-hover);
  }
  .vb-card-head {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 0.8rem;
  }
  .vb-voice {
    font-weight: 600;
  }
  .vb-badge {
    padding: 1px 7px;
    border-radius: var(--radius-pill);
    background: var(--bg-pill);
    color: var(--text-secondary);
    font-size: 0.7rem;
  }
  .vb-badge.ok {
    background: var(--success-soft);
    color: var(--success);
  }
  .vb-time {
    margin-left: auto;
    color: var(--text-muted);
    font-size: 0.72rem;
  }
  .vb-star {
    border: none;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    font-size: 0.95rem;
  }
  .vb-star.on {
    color: var(--warning);
  }
  .vb-style {
    margin: 0;
    color: var(--text-secondary);
    font-size: 0.75rem;
  }
  .vb-card audio {
    width: 100%;
    height: 30px;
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
  .vb-metrics {
    color: var(--text-muted);
    font-size: 0.74rem;
  }
  .vb-empty {
    padding: 10px;
    color: var(--text-muted);
    font-size: 0.8rem;
  }
  .vb-notice {
    margin: 0;
    color: var(--accent);
    font-size: 0.78rem;
  }
  .vb-error {
    margin: 0;
    color: var(--error);
    font-size: 0.78rem;
  }
  .vb-footer {
    justify-content: space-between;
    border-top: 1px solid var(--separator);
    padding-top: 8px;
  }
</style>
