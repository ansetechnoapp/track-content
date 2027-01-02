<script lang="ts">
  import { untrack } from 'svelte';
  import Icon from '../../Icon.svelte';
  import { bridge, rpc } from '../../../lib/ipc';
  import { studio } from '../../../lib/studio.svelte';
  import { videoReview, formatTimestamp } from '../../../lib/videoReviewStore.svelte';
  import { VIDEO_REVIEW_FILTERS, VIDEO_REVIEW_STATUS_LABELS } from '../../../lib/catalog';
  import {
    createDragEntity,
    MAX_CHAT_ENTITIES_PER_TURN,
    sendEntityToChat,
    type TcDragEntity,
  } from '../../../lib/dragEntity';
  import type { ReviewComment, ReviewFilter } from '../../../lib/videoReviewTypes';

  interface Props {
    isDrawer?: boolean;
    isFullOverlay?: boolean;
    onClose?: () => void;
  }

  let { isDrawer = false, isFullOverlay = false, onClose }: Props = $props();

  function proofUrl(path: string): string {
    return path ? bridge.mediaUrl(path) : '';
  }

  function statusLabel(status: string): string {
    return VIDEO_REVIEW_STATUS_LABELS[status] ?? 'Inconnu';
  }

  function canReopen(comment: ReviewComment): boolean {
    return ['resolved', 'blocked', 'to_verify'].includes(comment.status);
  }

  function plural(n: number, singular: string, pluralForm = `${singular}s`): string {
    return `${n} ${n <= 1 ? singular : pluralForm}`;
  }

  type ReviewRoute = 'timeline_fix' | 'project_skill' | 'niche_skill' | 'software_gap';
  const ROUTE_CHIPS: { id: ReviewRoute; label: string }[] = [
    { id: 'timeline_fix', label: 'Retouche' },
    { id: 'project_skill', label: '+ Skill Projet' },
    { id: 'niche_skill', label: '+ Skill Chaîne' },
    { id: 'software_gap', label: 'Gap Logiciel' },
  ];
  let routeByCommentId = $state<Record<string, ReviewRoute>>({});
  let planBatchBusy = $state(false);
  let planBatchSummary = $state('');
  let chatBatchNotice = $state('');

  function routeFor(commentId: string): ReviewRoute {
    return routeByCommentId[commentId] ?? 'timeline_fix';
  }

  function setRoute(commentId: string, route: ReviewRoute) {
    routeByCommentId = { ...routeByCommentId, [commentId]: route };
  }

  function buildReviewChatEntity(comment: ReviewComment): TcDragEntity {
    const isGlobal = Boolean(comment.meta?.isGlobal);
    const tcLabel = isGlobal
      ? 'Global'
      : comment.meta?.endTimestampUs && comment.meta.endTimestampUs > comment.timestamp_us
        ? `${formatTimestamp(comment.timestamp_us / 1_000_000)}→${formatTimestamp(comment.meta.endTimestampUs / 1_000_000)}`
        : formatTimestamp(comment.timestamp_us / 1_000_000);
    const bodyClean = comment.body.trim().replace(/\s+/g, ' ');
    const shortSnippet = bodyClean.length > 28 ? `${bodyClean.slice(0, 27)}…` : bodyClean;
    const proofPath = (comment.meta?.annotatedProofPath ?? comment.proof_path ?? '').trim();
    const meta: Record<string, unknown> = {
      route: routeFor(comment.comment_id),
    };
    if (videoReview.activeVersionId) meta.versionId = videoReview.activeVersionId;
    if (comment.meta?.categoryTag) meta.categoryTag = comment.meta.categoryTag;
    if (comment.meta?.targetClipId) meta.targetClipId = comment.meta.targetClipId;
    if (isGlobal) meta.isGlobal = true;

    return createDragEntity({
      kind: 'review_comment',
      id: comment.comment_id,
      label: shortSnippet ? `${tcLabel} · ${shortSnippet}` : tcLabel,
      detail: bodyClean.slice(0, 140),
      path: proofPath || undefined,
      startUs: isGlobal ? undefined : comment.timestamp_us,
      endUs: isGlobal ? undefined : (comment.meta?.endTimestampUs ?? undefined),
      projectId: videoReview.projectId || undefined,
      compositionId: studio.activeComp?.composition_id || undefined,
      meta,
    });
  }

  function sendSingleCommentToChat(comment: ReviewComment): void {
    sendEntityToChat(buildReviewChatEntity(comment), {
      openPanel: true,
      mode: 'studio',
    });
    chatBatchNotice = 'Remarque jointe au brouillon du Chat (mode Studio).';
  }

  function sendSelectedToChat(): void {
    const selected = videoReview.selectedForBatch;
    if (selected.length === 0) return;
    const batch = selected.slice(0, MAX_CHAT_ENTITIES_PER_TURN);
    const omitted = selected.length - batch.length;
    for (let i = 0; i < batch.length; i += 1) {
      const isLast = i === batch.length - 1;
      sendEntityToChat(buildReviewChatEntity(batch[i]), {
        openPanel: isLast,
        mode: 'studio',
        promptText: isLast ? 'Applique ces retouches de revue vidéo.' : undefined,
      });
    }
    chatBatchNotice =
      omitted > 0
        ? `${MAX_CHAT_ENTITIES_PER_TURN} remarques jointes au Chat (${omitted} omise${omitted > 1 ? 's' : ''} — plafond ${MAX_CHAT_ENTITIES_PER_TURN}/tour).`
        : `${plural(batch.length, 'remarque jointe', 'remarques jointes')} au brouillon du Chat (mode Studio).`;
  }

  async function sendToPlanAndSkills() {
    if (selectedCount === 0 || planBatchBusy) return;
    planBatchBusy = true;
    planBatchSummary = '';
    try {
      const items = videoReview.selectedForBatch.map((c) => ({
        commentId: c.comment_id,
        route: routeFor(c.comment_id),
      }));
      const res = (await rpc('active_planner.apply_review_batch', {
        projectId: videoReview.projectId,
        versionId: videoReview.activeVersionId || undefined,
        items,
      })) as {
        reopenedSteps?: number;
        insertedSteps?: number;
        createdProjectSkills?: number;
        promotedNicheSkills?: number;
        loggedSoftwareGaps?: number;
      };
      planBatchSummary = `Plan : ${plural(res.reopenedSteps ?? 0, 'rouverte')}, ${plural(res.insertedSteps ?? 0, 'insérée')} · Skills : ${res.createdProjectSkills ?? 0} projet, ${res.promotedNicheSkills ?? 0} chaîne · Gaps : ${res.loggedSoftwareGaps ?? 0}`;
    } catch (err) {
      planBatchSummary = `Erreur : ${err instanceof Error ? err.message : String(err)}`;
    } finally {
      planBatchBusy = false;
    }
  }

  function startVoiceDictation(): void {
    const SR = (window as unknown as Record<string, unknown>).SpeechRecognition ??
      (window as unknown as Record<string, unknown>).webkitSpeechRecognition;
    if (typeof SR !== 'function') {
      videoReview.notice = 'Dictée vocale non supportée par ce navigateur.';
      return;
    }
    const rec = new (SR as new () => {
      lang: string;
      interimResults: boolean;
      onresult: (e: { results: ArrayLike<ArrayLike<{ transcript: string }>> }) => void;
      start: () => void;
    })();
    rec.lang = 'fr-FR';
    rec.interimResults = true;
    rec.onresult = (e) => {
      const txt = Array.from(e.results)
        .map((r) => r[0]?.transcript ?? '')
        .join(' ')
        .trim();
      if (txt) {
        videoReview.draftText = txt;
        videoReview.markDraftChanged();
      }
    };
    rec.start();
  }

  let lastDictationNonce = untrack(() => videoReview.voiceDictationNonce);
  $effect(() => {
    const nonce = videoReview.voiceDictationNonce;
    if (nonce === lastDictationNonce) return;
    lastDictationNonce = nonce;
    if (videoReview.composing) {
      untrack(() => startVoiceDictation());
    }
  });

  const selectedCount = $derived(videoReview.selectedForBatch.length);
  const chatSendCount = $derived(Math.min(selectedCount, MAX_CHAT_ENTITIES_PER_TURN));
  const editing = $derived(videoReview.editingComment);
  const currentTimecodeLabel = $derived(formatTimestamp(videoReview.effectiveTimeSeconds));
  const activeContextLabel = $derived(
    videoReview.sourceMode === 'live'
      ? (studio.activeComp?.name ?? 'Montage en direct')
      : videoReview.currentRender
        ? `${videoReview.currentRender.name}${videoReview.currentVersion ? ` · v${videoReview.currentVersion.version_number}` : ''}`
        : 'Aucun rendu sélectionné',
  );
  const showEmptyCenter = $derived(
    videoReview.comments.length === 0 && !videoReview.composing && !videoReview.correctionReview,
  );
</script>

<section class="vr-review-panel">
  <header class="vr-review-head">
    <div class="vr-review-head-left">
      {#if isFullOverlay && onClose}
        <button
          type="button"
          class="vr-btn xs vr-back-btn"
          onclick={onClose}
          title="Revenir à l’aperçu (Échap)"
        >
          <Icon name="chevronLeft" size={12} />
          <span>Aperçu</span>
        </button>
      {/if}
      <h2>Commentaires</h2>
      <span class="vr-count mono">{videoReview.comments.length}</span>
    </div>
    {#if isDrawer && !isFullOverlay && onClose}
      <button
        type="button"
        class="vr-close-btn"
        aria-label="Fermer les commentaires"
        title="Fermer (Échap)"
        onclick={onClose}
      >
        <Icon name="close" size={13} />
      </button>
    {/if}
  </header>

  <div class="vr-context-line" title={activeContextLabel}>
    <Icon name={videoReview.sourceMode === 'live' ? 'timeline' : 'film'} size={11} />
    <span class="vr-context-name">{activeContextLabel}</span>
  </div>

  {#if videoReview.error}
    <div class="vr-inline-error" role="alert">{videoReview.error}</div>
  {/if}
  {#if videoReview.mutationPending}
    <div class="vr-inline-status"><i class="vr-spinner" aria-hidden="true"></i> Enregistrement dans le Studio…</div>
  {/if}

  <nav class="vr-filters" aria-label="Filtres des commentaires">
    {#each VIDEO_REVIEW_FILTERS as filter (filter.id)}
      <button
        type="button"
        class="vr-filter"
        class:active={videoReview.filter === filter.id}
        onclick={() => (videoReview.filter = filter.id as ReviewFilter)}
      >
        {filter.label}
      </button>
    {/each}
  </nav>

  <div class="vr-review-body" class:is-empty-center={showEmptyCenter}>
    {#if videoReview.correctionReview}
      <div class="vr-correction-card">
        <div class="vr-correction-head">
          <h3>Correction proposée</h3>
          <button type="button" class="vr-btn ghost" onclick={() => void videoReview.returnToCorrectionOrigin()}>
            Retour aux remarques
          </button>
        </div>
        <p class="mono vr-correction-time">
          {formatTimestamp(videoReview.correctionReview.sourceComment.timestamp_us / 1_000_000)} · image
          {videoReview.correctionReview.sourceComment.frame_index + 1}
        </p>
        <div class="vr-caption">Remarque d’origine</div>
        <p class="vr-comment-body">{videoReview.correctionReview.sourceComment.body}</p>
        {#if videoReview.correctionReview.sourceComment.proof_path}
          <img
            class="vr-correction-proof"
            src={proofUrl(videoReview.correctionReview.sourceComment.proof_path)}
            alt="Preuve de la remarque d’origine"
          />
        {/if}
        <div class="vr-caption">Explication de l’agent</div>
        <p class="vr-comment-body">
          {videoReview.correctionReview.explanation ?? 'Aucune explication.'}
        </p>
        <div class="vr-card-actions">
          {#if videoReview.canCompare}
            <button type="button" class="vr-btn primary" onclick={() => videoReview.openCorrectionCompare()}>
              Comparer Avant / Après
            </button>
          {/if}
          <button
            type="button"
            class="vr-btn"
            disabled={videoReview.mutationPending}
            onclick={() => void videoReview.resolveComment(videoReview.correctionReview!.sourceComment)}
          >
            Valider la correction
          </button>
          <button
            type="button"
            class="vr-btn ghost"
            disabled={videoReview.mutationPending}
            onclick={() => void videoReview.reopenComment(videoReview.correctionReview!.sourceComment)}
          >
            Demander une autre correction
          </button>
        </div>
      </div>
    {:else if showEmptyCenter}
      <div class="vr-empty-state">
        <div class="vr-empty-icon" aria-hidden="true">
          <Icon name="comment" size={18} />
        </div>
        <p class="vr-empty">
          {videoReview.hasActiveSource
            ? 'Aucun commentaire pour cette source.'
            : 'Ajoute du contenu dans la timeline ou ouvre un rendu pour rédiger des remarques.'}
        </p>
        {#if videoReview.hasActiveSource}
          <button type="button" class="vr-btn primary" onclick={() => videoReview.beginComment()}>
            ＋ Commenter à <span class="mono">{currentTimecodeLabel}</span> · C
          </button>
        {/if}
      </div>
    {:else}
      {#if videoReview.comments.length > 0 && videoReview.visibleComments.length === 0}
        <p class="vr-empty">Aucune remarque ne correspond à ce filtre.</p>
      {/if}

      {#each videoReview.visibleComments as comment (comment.comment_id)}
        {@const shapesCount = videoReview.annotationShapesForComment(comment).length}
        <article
          class="vr-comment-card"
          class:selected={videoReview.selectedCommentId === comment.comment_id}
        >
          <div class="vr-card-head">
            <input
              type="checkbox"
              checked={comment.selected_for_batch}
              disabled={comment.status !== 'needs_correction' || videoReview.mutationPending}
              title="Inclure dans une demande groupée"
              aria-label="Sélectionner pour une demande groupée"
              onchange={() => void videoReview.toggleBatchSelection(comment)}
            />
            <button type="button" class="vr-time-link mono" onclick={() => videoReview.selectCommentAtPlayhead(comment)}>
              {#if comment.meta?.isGlobal}
                Global
              {:else if comment.meta?.endTimestampUs && comment.meta.endTimestampUs > comment.timestamp_us}
                {formatTimestamp(comment.timestamp_us / 1_000_000)} → {formatTimestamp(comment.meta.endTimestampUs / 1_000_000)}
              {:else}
                {formatTimestamp(comment.timestamp_us / 1_000_000)} · img {comment.frame_index + 1}
              {/if}
            </button>
            {#if comment.meta?.categoryTag}
              <span class="vr-badge">{comment.meta.categoryTag}</span>
            {/if}
            {#if comment.meta?.targetClipId}
              <span class="vr-badge">{comment.meta.targetClipId}</span>
            {/if}
            {#if shapesCount > 0}
              <span class="vr-badge">{plural(shapesCount, 'tracé')}</span>
            {/if}
            <span class="vr-status" class:verify={comment.status === 'to_verify'}>
              {statusLabel(comment.status)}
            </span>
          </div>

          <div class="vr-card-main">
            {#if comment.meta?.annotatedProofPath ?? comment.proof_path}
              <button
                type="button"
                class="vr-proof"
                title="Revenir à cette image"
                onclick={() => videoReview.selectCommentAtPlayhead(comment)}
              >
                <img
                  src={proofUrl(comment.meta?.annotatedProofPath ?? comment.proof_path)}
                  alt={`Preuve de l’image ${comment.frame_index + 1}`}
                />
              </button>
            {/if}
            <div class="vr-card-text">
              {#if editing && editing.commentId === comment.comment_id}
                <textarea
                  rows="3"
                  value={editing.body}
                  disabled={videoReview.mutationPending}
                  aria-label="Modifier le commentaire"
                  oninput={(event) => videoReview.setEditingBody(event.currentTarget.value)}
                ></textarea>

                <div class="vr-card-actions">
                  <button
                    type="button"
                    class="vr-btn primary"
                    disabled={videoReview.mutationPending}
                    onclick={() => void videoReview.saveCommentEdit()}
                  >
                    Enregistrer
                  </button>
                  <button type="button" class="vr-btn ghost" onclick={() => videoReview.cancelCommentEdit()}>
                    Annuler
                  </button>
                </div>
              {:else}
                <p class="vr-comment-body">{comment.body}</p>
              {/if}

              {#if comment.correction}
                {#if comment.correction.result_status === 'corrected'}
                  <p class="vr-caption">{comment.correction.explanation ?? 'Correction proposée.'}</p>
                  {#if comment.status === 'to_verify'}
                    <button type="button" class="vr-btn" onclick={() => void videoReview.openCorrection(comment)}>
                      Voir la correction
                    </button>
                  {/if}
                {:else if comment.correction.result_status === 'blocked'}
                  <p class="vr-blocked">
                    Bloqué : {comment.correction.blocked_reason ?? 'cause non fournie'}
                  </p>
                {:else}
                  <p class="vr-caption">{statusLabel(comment.status)}</p>
                {/if}
              {/if}

              {#if comment.status === 'needs_correction'}
                <div class="vr-route-chips">
                  {#each ROUTE_CHIPS as chip (chip.id)}
                    <button
                      type="button"
                      class="vr-btn xs"
                      class:active={routeFor(comment.comment_id) === chip.id}
                      onclick={() => setRoute(comment.comment_id, chip.id)}
                    >
                      {chip.label}
                    </button>
                  {/each}
                </div>
              {/if}

              <div class="vr-card-actions">
                <button
                  type="button"
                  class="vr-btn xs"
                  title="Joindre cette remarque au brouillon du Chat Copilote (mode Studio)"
                  onclick={() => sendSingleCommentToChat(comment)}
                >
                  ✦ Chat
                </button>
                {#if !editing || editing.commentId !== comment.comment_id}
                  <button type="button" class="vr-btn xs" onclick={() => videoReview.startCommentEdit(comment)}>
                    Modifier
                  </button>
                {/if}
                <button type="button" class="vr-btn xs ghost" onclick={() => void videoReview.openHistory(comment)}>
                  Historique
                </button>
                {#if canReopen(comment)}
                  <button
                    type="button"
                    class="vr-btn xs"
                    disabled={videoReview.mutationPending}
                    onclick={() => void videoReview.reopenComment(comment)}
                  >
                    Rouvrir
                  </button>
                {/if}
                {#if comment.status === 'to_verify'}
                  <button
                    type="button"
                    class="vr-btn xs primary"
                    disabled={videoReview.mutationPending}
                    onclick={() => void videoReview.resolveComment(comment)}
                  >
                    Valider
                  </button>
                {/if}
                {#if comment.status !== 'withdrawn'}
                  <button
                    type="button"
                    class="vr-btn xs ghost"
                    disabled={videoReview.mutationPending}
                    onclick={() => void videoReview.withdrawComment(comment)}
                  >
                    Retirer
                  </button>
                {/if}
              </div>
            </div>
          </div>
        </article>
      {/each}

      {#if videoReview.composing}
        <div class="vr-composer">
          <div class="vr-composer-head">
            <h3>{videoReview.draftAnchor ? 'Ajouter un commentaire' : 'Préparer l’image de référence'}</h3>
            <button type="button" class="vr-btn xs ghost" onclick={() => videoReview.cancelComposer()}>
              Annuler
            </button>
          </div>
          {#if videoReview.proofLoading}
            <div class="vr-inline-status"><i class="vr-spinner" aria-hidden="true"></i> Préparation de l’image exacte…</div>
          {:else if videoReview.draftAnchor}
            <p class="vr-caption mono">
              Ancrage figé · {formatTimestamp(videoReview.draftAnchor.timestampUs / 1_000_000)} · image
              {videoReview.draftAnchor.frameIndex + 1}
            </p>
            <img class="vr-proof-large" src={proofUrl(videoReview.draftAnchor.proofPath)} alt="Preuve exacte" />
            <button type="button" class="vr-btn xs ghost" onclick={() => void videoReview.useCurrentFrameImage()}>
              Utiliser l’image courante
            </button>
          {:else if videoReview.proofError}
            <p class="vr-inline-error" role="alert">{videoReview.proofError}</p>
          {/if}
          <div class="vr-cat-chips">
            {#each [
              { id: 'visual', label: 'Visuel' },
              { id: 'audio', label: 'Audio/Voix' },
              { id: 'pacing', label: 'Rythme/Cut' },
              { id: 'text', label: 'Texte' },
              { id: 'motion', label: 'Motion' },
              { id: 'fact_check', label: 'Fact-check' },
            ] as cat (cat.id)}
              <button
                type="button"
                class="vr-btn xs"
                class:primary={videoReview.draftCategoryTag === cat.id}
                onclick={() =>
                  (videoReview.draftCategoryTag =
                    videoReview.draftCategoryTag === cat.id ? null : (cat.id as typeof videoReview.draftCategoryTag))}
              >
                {cat.label}
              </button>
            {/each}
          </div>
          <label class="vr-global-toggle">
            <input type="checkbox" bind:checked={videoReview.draftIsGlobal} />
            <span>Note globale (sans timecode)</span>
          </label>
          {#if videoReview.draftTargetClip}
            <div class="vr-composer-proof">
              <span>Clip ciblé : {videoReview.draftTargetClip.label}</span>
              <button type="button" class="vr-btn xs ghost" onclick={() => (videoReview.draftTargetClip = null)}>
                ×
              </button>
            </div>
          {/if}
          {#if videoReview.draftTranscriptExcerpt}
            <p class="vr-caption">Extrait : « {videoReview.draftTranscriptExcerpt} »</p>
          {/if}
          <textarea
            rows="3"
            placeholder="Écris ta remarque sur cette image…"
            aria-label="Nouveau commentaire"
            bind:value={videoReview.draftText}
            disabled={videoReview.mutationPending}
            oninput={() => videoReview.markDraftChanged()}
            onkeydown={(event) => {
              if ((event.ctrlKey || event.metaKey) && event.key === 'Enter') {
                event.preventDefault();
                void videoReview.saveComment();
              }
            }}
          ></textarea>
          {#if videoReview.draftShapes.length > 0}
            <div class="vr-composer-proof">
              <span>{plural(videoReview.draftShapes.length, 'annotation')} prête{videoReview.draftShapes.length > 1 ? 's' : ''}</span>
              <button type="button" class="vr-btn xs ghost" onclick={() => videoReview.undoLastShape()}>
                Annuler trait
              </button>
              <button type="button" class="vr-btn xs ghost" onclick={() => videoReview.clearDraftAnnotation()}>
                Effacer
              </button>
            </div>
          {/if}
          <div class="vr-composer-actions">
            <button
              type="button"
              class="vr-btn xs"
              title="Dictée vocale (V)"
              onclick={startVoiceDictation}
            >
              <Icon name="mic" size={12} />
              <span>Dictée (V)</span>
            </button>
            <button
              type="button"
              class="vr-btn primary"
              disabled={!videoReview.canSaveComment}
              onclick={() => void videoReview.saveComment()}
            >
              Enregistrer
            </button>
            {#if videoReview.draftSaveError}
              <span class="vr-inline-error">
                Échec : {videoReview.draftSaveError}
              </span>
              <button type="button" class="vr-btn xs ghost" onclick={() => videoReview.retryDraftSave()}>Réessayer</button>
            {:else if videoReview.draftSaving}
              <span class="vr-caption">Sauvegarde…</span>
            {:else if videoReview.draftDirty}
              <span class="vr-caption">À sauvegarder…</span>
            {:else if videoReview.draftAnchor}
              <span class="vr-caption">Brouillon à jour.</span>
            {/if}
          </div>
        </div>
      {:else if videoReview.hasActiveSource}
        <button type="button" class="vr-btn primary composer-trigger" onclick={() => videoReview.beginComment()}>
          ＋ Commenter à <span class="mono">{currentTimecodeLabel}</span> · C
        </button>
      {/if}
    {/if}
  </div>

  <footer class="vr-batch" class:is-minimal={videoReview.comments.length === 0}>
    {#if videoReview.comments.length === 0}
      <div class="vr-batch-minimal">
        <span>Demande groupée</span>
        <span class="vr-caption">0 sélectionnée</span>
      </div>
    {:else}
      <div class="vr-batch-head">
        <h3>Demande groupée</h3>
        <span class="vr-caption">
          {selectedCount <= 1 ? `${selectedCount} sélectionnée` : `${selectedCount} sélectionnées`}
        </span>
      </div>
      <button
        type="button"
        class="vr-btn primary"
        disabled={selectedCount === 0}
        onclick={() => (videoReview.batchDialogOpen = true)}
      >
        Demander les corrections →
      </button>
      {#if selectedCount > 0}
        <div class="vr-batch-secondary">
          <button
            type="button"
            class="vr-btn"
            title="Pré-remplir le brouillon du Chat Copilote (mode Studio, max 12 remarques par tour)"
            onclick={sendSelectedToChat}
          >
            ✦ Envoyer au Chat ({chatSendCount}{selectedCount > MAX_CHAT_ENTITIES_PER_TURN ? `/${selectedCount}` : ''})
          </button>
          <button
            type="button"
            class="vr-btn"
            disabled={planBatchBusy}
            onclick={() => void sendToPlanAndSkills()}
          >
            Envoyer au Plan &amp; Skills ({selectedCount})
          </button>
        </div>
        <p class="vr-caption">Chaque lot fige le texte et les preuves de cette version.</p>
      {/if}
      {#if chatBatchNotice}
        <p class="vr-caption">{chatBatchNotice}</p>
      {/if}
      {#if planBatchSummary}
        <p class="vr-caption">{planBatchSummary}</p>
      {/if}
    {/if}
  </footer>
</section>

<style>
  .vr-review-panel {
    flex: 1;
    min-width: 240px;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 7px;
    padding: 12px 14px;
    background: var(--bg-panel);
    box-shadow: var(--shadow-island);
    border-radius: var(--radius-panel);
    border: none;
    overflow: hidden;
    font-variant-numeric: tabular-nums;
  }
  .vr-review-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .vr-review-head-left {
    display: flex;
    align-items: center;
    gap: 7px;
    min-width: 0;
  }
  .vr-review-head h2 {
    margin: 0;
    font-size: 14px;
    font-weight: 700;
  }
  .vr-back-btn {
    display: inline-flex;
    align-items: center;
    gap: 3px;
  }
  .vr-close-btn {
    width: 26px;
    height: 26px;
    border-radius: 6px;
    border: 1px solid transparent;
    background: transparent;
    color: var(--text-secondary);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }
  .vr-close-btn:hover {
    background: var(--bg-surface-hover);
    color: var(--text-primary);
  }
  .vr-count {
    padding: 1px 8px;
    border-radius: 6px;
    background: var(--accent-soft);
    color: var(--accent);
    font-size: 11px;
    font-weight: 700;
  }
  .vr-context-line {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11px;
    color: var(--text-secondary);
    min-width: 0;
  }
  .vr-context-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .vr-filters {
    display: flex;
    gap: 3px;
    flex-wrap: nowrap;
    overflow-x: auto;
    scrollbar-width: none;
    border-bottom: 1px solid var(--separator);
    padding-bottom: 7px;
  }
  .vr-filters::-webkit-scrollbar {
    display: none;
  }
  .vr-filter {
    flex: 0 0 auto;
    height: 24px;
    padding: 0 8px;
    font-size: 11px;
    border: 1px solid transparent;
    border-radius: var(--radius-pill);
    background: transparent;
    color: var(--text-secondary);
    white-space: nowrap;
    cursor: pointer;
  }
  .vr-filter:hover {
    color: var(--text-primary);
    background: var(--bg-surface-hover);
  }
  .vr-filter.active {
    color: var(--accent);
    border-color: var(--accent-stroke);
    background: var(--accent-soft);
    font-weight: 600;
  }
  .vr-review-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-right: 2px;
  }
  .vr-review-body.is-empty-center {
    justify-content: center;
  }
  .vr-empty-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 10px;
    padding: 16px 10px;
  }
  .vr-empty-icon {
    width: 36px;
    height: 36px;
    border-radius: 10px;
    background: var(--bg-surface);
    color: var(--text-muted);
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }
  .vr-comment-card {
    border: 1px solid var(--border-subtle);
    border-radius: 7px;
    background: var(--bg-surface);
    padding: 8px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .vr-comment-card.selected {
    border-color: var(--accent);
  }
  .vr-card-head {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }
  .vr-time-link {
    background: none;
    border: 0;
    padding: 0;
    font-size: 11px;
    color: var(--accent);
    cursor: pointer;
    text-decoration: underline dotted;
  }
  .vr-badge {
    font-size: 10px;
    padding: 1px 6px;
    border-radius: var(--radius-pill);
    background: var(--bg-panel);
    border: 1px solid var(--border-subtle);
    color: var(--text-secondary);
  }
  .vr-status {
    margin-left: auto;
    font-size: 10px;
    padding: 2px 8px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-subtle);
    background: var(--bg-panel);
    color: var(--warning);
  }
  .vr-status.verify {
    color: var(--accent);
    border-color: var(--accent-stroke);
  }
  .vr-card-main {
    display: flex;
    gap: 8px;
    align-items: flex-start;
  }
  .vr-proof {
    flex: 0 0 auto;
    width: 76px;
    height: 50px;
    padding: 0;
    border: 1px solid var(--border-subtle);
    border-radius: 5px;
    overflow: hidden;
    background: var(--player-bg, #0d0f14);
    cursor: pointer;
  }
  .vr-proof img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .vr-card-text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
  .vr-comment-body {
    margin: 0;
    font-size: 12px;
    white-space: pre-wrap;
    word-break: break-word;
  }
  .vr-caption {
    margin: 0;
    font-size: 10.5px;
    color: var(--text-secondary);
  }
  .vr-blocked {
    margin: 0;
    font-size: 10.5px;
    color: var(--warning);
  }
  .vr-card-actions,
  .vr-composer-actions,
  .vr-cat-chips,
  .vr-composer-proof {
    display: flex;
    align-items: center;
    gap: 5px;
    flex-wrap: wrap;
  }
  .vr-global-toggle {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    color: var(--text-secondary);
  }
  .vr-btn {
    min-height: 26px;
    padding: 2px 9px;
    font-size: 11.5px;
    border: 1px solid var(--border-subtle);
    border-radius: 6px;
    background: var(--bg-surface);
    color: var(--text-primary);
    cursor: pointer;
  }
  .vr-btn.xs {
    min-height: 22px;
    padding: 1px 7px;
    font-size: 10.5px;
  }
  .vr-btn.ghost {
    background: transparent;
  }
  .vr-btn.primary {
    border-color: var(--accent-stroke);
    background: var(--accent-soft);
    color: var(--accent);
    font-weight: 600;
  }
  .vr-btn:hover:not(:disabled) {
    border-color: var(--accent);
  }
  .vr-btn:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .composer-trigger {
    align-self: flex-start;
  }
  .vr-composer {
    border: 1px solid var(--accent-stroke);
    border-radius: 8px;
    padding: 10px;
    display: flex;
    flex-direction: column;
    gap: 7px;
    background: var(--bg-surface);
  }
  .vr-composer-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
  }
  .vr-composer h3 {
    margin: 0;
    font-size: 12.5px;
  }
  .vr-proof-large {
    max-width: 100%;
    max-height: 140px;
    object-fit: contain;
    align-self: flex-start;
    border: 1px solid var(--border-subtle);
    border-radius: 5px;
  }
  .vr-composer textarea,
  .vr-card-text textarea {
    width: 100%;
    box-sizing: border-box;
    resize: vertical;
    background: var(--bg-app);
    color: var(--text-primary);
    border: 1px solid var(--border-subtle);
    border-radius: 5px;
    padding: 6px 8px;
    font-size: 12px;
    font-family: inherit;
  }
  .vr-inline-status {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    color: var(--text-secondary);
  }
  .vr-inline-error {
    margin: 0;
    font-size: 11px;
    color: var(--error);
  }
  .vr-spinner {
    width: 11px;
    height: 11px;
    border-radius: 50%;
    border: 2px solid var(--separator);
    border-top-color: var(--accent);
    animation: vr-spin 0.8s linear infinite;
  }
  @keyframes vr-spin {
    to {
      transform: rotate(360deg);
    }
  }
  .vr-empty {
    margin: 0;
    font-size: 11.5px;
    color: var(--text-muted);
  }
  .vr-batch {
    border-top: 1px solid var(--separator);
    padding-top: 8px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .vr-batch.is-minimal {
    padding-top: 7px;
  }
  .vr-batch-minimal,
  .vr-batch-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    font-size: 11.5px;
    color: var(--text-secondary);
  }
  .vr-batch-head h3 {
    margin: 0;
    font-size: 12px;
    color: var(--text-primary);
  }
  .vr-batch-secondary {
    display: flex;
    gap: 5px;
    flex-wrap: wrap;
  }
  .vr-batch-secondary .vr-btn {
    flex: 1 1 auto;
  }
  .vr-route-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: 4px;
  }
  .vr-route-chips .vr-btn.active {
    border-color: var(--accent-stroke);
    background: var(--accent-soft);
    color: var(--accent);
  }
  .vr-correction-card {
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  .vr-correction-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .vr-correction-head h3 {
    margin: 0;
    font-size: 14px;
  }
  .vr-correction-time {
    margin: 0;
    font-size: 11px;
    color: var(--text-secondary);
  }
  .vr-correction-proof {
    width: 130px;
    height: 86px;
    object-fit: contain;
    border: 1px solid var(--border-subtle);
    border-radius: 5px;
  }
  .mono {
    font-family: var(--font-mono);
  }
</style>
