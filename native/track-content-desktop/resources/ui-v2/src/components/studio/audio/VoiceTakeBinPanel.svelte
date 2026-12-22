<script lang="ts">
  import { onMount } from 'svelte';
  import { bridge } from '../../../lib/ipc';
  import { audio } from '../../../lib/audio.svelte';
  import { app } from '../../../lib/state.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { reviewOf, voiceStudio } from '../../../lib/voiceStudio.svelte';
  import VoiceTakeCard from './VoiceTakeCard.svelte';
  import {
    RESUMEABLE_SESSION_STATUSES,
    type VoiceReviewFilter,
    type VoiceReviewStatus,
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

  const effectiveProjectId = $derived(
    projectId || studio.data?.projectId || app.activeProject.projectId || '',
  );
  const effectiveCompositionId = $derived(compositionId || '');

  const queueSessions = $derived.by(() =>
    voiceStudio.sessions.filter((session) =>
      ['queued', 'running', 'paused_quota', 'interrupted'].includes(session.status),
    ),
  );
  const takes = $derived(voiceStudio.selectableTakes);
  const reviewCounts = $derived.by(() => {
    const counts: Record<VoiceReviewFilter, number> = {
      active: 0,
      approved: 0,
      shortlist: 0,
      inbox: 0,
      rejected: 0,
    };
    for (const take of voiceStudio.scopedTakes) {
      const status = reviewOf(take);
      counts[status] += 1;
      if (status !== 'rejected') counts.active += 1;
    }
    return counts;
  });
  const REVIEW_PILLS: { id: VoiceReviewFilter; label: string }[] = [
    { id: 'active', label: 'Actives' },
    { id: 'approved', label: '✓ Validées' },
    { id: 'shortlist', label: '★ Top' },
    { id: 'inbox', label: 'À trier' },
    { id: 'rejected', label: '✕ Écartées' },
  ];
  const SECTION_LABELS: Record<VoiceReviewStatus, string> = {
    approved: '✓ Validée pour le projet',
    shortlist: '★ Top sélection',
    inbox: 'À trier',
    rejected: '✕ Écartées',
  };
  let confirmPurge = $state(false);

  function pickReview(next: VoiceReviewFilter) {
    voiceStudio.filterReview = next;
    voiceStudio.clearSelection();
    compareOpen = false;
    confirmDelete = false;
    confirmPurge = false;
  }

  function compareTop() {
    voiceStudio.selectedSessionIds = takes
      .filter((take) => reviewOf(take) === 'shortlist')
      .map((take) => take.sessionId);
    compareOpen = true;
  }

  async function purgeRejected() {
    const ids = takes.map((take) => take.sessionId);
    busy = 'delete';
    try {
      await voiceStudio.deleteSessions(ids);
      notice = `${ids.length} prise(s) écartée(s) purgée(s).`;
    } catch (error) {
      notice = message(error);
    } finally {
      confirmPurge = false;
      busy = null;
    }
  }

  function report(kind: 'success' | 'error', text: string) {
    notice = text;
    app.notify(kind, text);
  }

  async function refreshTimeline() {
    await studio.bootstrap(effectiveProjectId);
    await audio.refresh();
  }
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

  const AUTO_REFRESH_THROTTLE_MS = 2_000;
  let lastRefreshMs = 0;

  function refreshTakes() {
    lastRefreshMs = Date.now();
    void voiceStudio.loadSessions();
    voiceStudio.refreshStatus().catch((error) => {
      voiceStudio.lastError = message(error);
    });
  }

  // Une prise générée par la CLI n'émet aucun événement : on relit au retour sur la fenêtre.
  function refreshOnReturn() {
    if (document.visibilityState !== 'visible') return;
    if (Date.now() - lastRefreshMs < AUTO_REFRESH_THROTTLE_MS) return;
    refreshTakes();
  }

  onMount(() => {
    voiceStudio.initListeners();
    refreshTakes();
    void voiceStudio.loadRetention();
    window.addEventListener('focus', refreshOnReturn);
    document.addEventListener('visibilitychange', refreshOnReturn);
    return () => {
      window.removeEventListener('focus', refreshOnReturn);
      document.removeEventListener('visibilitychange', refreshOnReturn);
    };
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

  function excerpt(session: VoiceSessionSummary): string {
    const label = session.displayLabel?.trim();
    if (session.mode === 'duo') {
      if (label && label !== session.voiceId) return label;
      const secondary = session.secondaryVoiceId?.trim() || 'Charon';
      return `${session.voiceId} / ${secondary}`;
    }
    return label || session.voiceId;
  }

  function onCardClick(event: MouseEvent, sessionId: string) {
    if (event.shiftKey) voiceStudio.selectRange(sessionId);
    else voiceStudio.toggleSelection(sessionId);
  }

  async function insertSelected(layout: 'sequential' | 'stacked_tracks') {
    const ids = selectedTakes.map((session) => session.sessionId);
    if (ids.length === 0) return;
    if (!effectiveProjectId) {
      report('error', 'Aucun projet actif : sélectionne un projet avant d’insérer une prise.');
      return;
    }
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
      await refreshTimeline();
      report(
        'success',
        `${res.insertedCount ?? ids.length} prise(s) insérée(s) · ${
          layout === 'sequential' ? 'à la suite' : 'pistes A/B empilées'
        }.`,
      );
      voiceStudio.clearSelection();
      compareOpen = false;
    } catch (error) {
      report('error', message(error));
    } finally {
      busy = null;
    }
  }

  async function insertOne(session: VoiceSessionSummary) {
    if (!effectiveProjectId) {
      report('error', 'Aucun projet actif : sélectionne un projet avant d’insérer une prise.');
      return;
    }
    busy = session.sessionId;
    notice = null;
    try {
      await voiceStudio.insertCandidate(
        effectiveProjectId,
        effectiveCompositionId || undefined,
        session.sessionId,
        defaultStartUs,
      );
      await refreshTimeline();
      report(
        'success',
        reviewOf(session) === 'approved'
          ? 'Prise validée ajoutée sur la piste Voix.'
          : 'Prise candidate ajoutée sur la piste Voix (À VALIDER).',
      );
    } catch (error) {
      report('error', message(error));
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

  async function deleteOne(sessionId: string) {
    notice = null;
    try {
      await voiceStudio.deleteSessions([sessionId]);
    } catch (error) {
      notice = message(error);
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
    if (!compareOpen || !rootEl?.offsetParent) return;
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
      <button
        type="button"
        class="vb-ghost vb-refresh"
        onclick={refreshTakes}
        disabled={voiceStudio.loadingSessions}
        title="Actualiser les prises"
        aria-label="Actualiser les prises"
      >↻</button>
    </header>

    <div class="vb-review" role="group" aria-label="Filtre de curation">
      {#each REVIEW_PILLS as pill (pill.id)}
        <button
          type="button"
          class:active={voiceStudio.filterReview === pill.id}
          aria-pressed={voiceStudio.filterReview === pill.id}
          onclick={() => pickReview(pill.id)}
        >{pill.label} <span>{reviewCounts[pill.id]}</span></button>
      {/each}
    </div>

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
        <button
          type="button"
          disabled={busy === 'insert' || voiceStudio.selectedCount < 2}
          title={voiceStudio.selectedCount < 2 ? 'Sélectionne au moins 2 prises pour les empiler en A/B' : undefined}
          onclick={() => insertSelected('stacked_tracks')}
        >
          Insérer pistes A/B
        </button>
        <button
          type="button"
          disabled={voiceStudio.selectedCount < 2}
          title={voiceStudio.selectedCount < 2 ? 'Sélectionne au moins 2 prises pour les comparer' : undefined}
          onclick={() => (compareOpen = !compareOpen)}
        >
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

    {#if compareOpen && selectedTakes.length > 1}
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

    {#if voiceStudio.filterReview === 'rejected' && takes.length > 0}
      <div class="vb-purge">
        {#if confirmPurge}
          <span class="vb-confirm">
            Supprimer définitivement {takes.length} prise(s) écartée(s) ?
            <button type="button" class="danger" disabled={busy === 'delete'} onclick={purgeRejected}>Confirmer</button>
            <button type="button" class="vb-ghost" onclick={() => (confirmPurge = false)}>Annuler</button>
          </span>
        {:else}
          <button type="button" class="danger" onclick={() => (confirmPurge = true)}>
            Purger les écartées ({takes.length})
          </button>
        {/if}
      </div>
    {/if}

    <ul class="vb-takes">
      {#each takes as take, index (take.sessionId)}
        {@const status = reviewOf(take)}
        {#if voiceStudio.filterReview === 'active' && (index === 0 || reviewOf(takes[index - 1]) !== status)}
          <li class="vb-group">
            <span>{SECTION_LABELS[status]} ({reviewCounts[status]})</span>
            {#if status === 'shortlist' && reviewCounts.shortlist >= 2}
              <button type="button" class="vb-ghost" onclick={compareTop}>
                Comparer Top ({reviewCounts.shortlist})
              </button>
            {/if}
          </li>
        {/if}
        <VoiceTakeCard
          {take}
          label={excerpt(take)}
          mediaState={takeMediaState(take)}
          selected={voiceStudio.selectedSessionIds.includes(take.sessionId)}
          busy={busy === take.sessionId}
          onSelect={(event) => onCardClick(event, take.sessionId)}
          onPlay={() => playExclusive(take.sessionId)}
          onMediaError={() => void onAudioError(take)}
          onInsert={() => insertOne(take)}
          onReuse={() => onReuseParams(take)}
          onDelete={() => deleteOne(take.sessionId)}
        />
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
    min-width: 0;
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
    min-width: 0;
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
    min-width: 0;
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
  .vb-actions button:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  .vb-confirm {
    display: inline-flex;
    flex-wrap: wrap;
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
  .vb-refresh {
    margin-left: auto;
  }
  .vb-review {
    display: flex;
    gap: 4px;
    min-width: 0;
    overflow-x: auto;
  }
  .vb-review button {
    flex: 0 0 auto;
    border: 1px solid var(--separator);
    border-radius: var(--radius-pill);
    background: var(--bg-surface);
    color: var(--text-secondary);
    padding: 3px 9px;
    font-size: 0.73rem;
    white-space: nowrap;
    cursor: pointer;
  }
  .vb-review button.active {
    border-color: var(--accent);
    background: var(--accent-soft);
    color: var(--text-primary);
  }
  .vb-review span {
    color: var(--text-muted);
  }
  .vb-group {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    color: var(--text-muted);
    font-size: 0.68rem;
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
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
