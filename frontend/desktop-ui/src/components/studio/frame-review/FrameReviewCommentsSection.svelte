<script lang="ts">
  import { frameReview } from '../../../lib/frameReviewStore.svelte';

  let reworkTargetId = $state<string | null>(null);
  let reworkDraft = $state('');

  function statusLabel(status: string): string {
    switch (status) {
      case 'pending':
        return 'À corriger';
      case 'in_progress':
        return 'En cours';
      case 'to_verify':
        return 'À vérifier';
      case 'resolved':
        return 'Résolue';
      case 'dismissed':
        return 'Retirée';
      default:
        return 'Ouverte';
    }
  }

  function startRework(commentId: string): void {
    reworkTargetId = commentId;
    reworkDraft = '';
  }

  async function submitRework(commentId: string): Promise<void> {
    if (!reworkDraft.trim()) return;
    await frameReview.requestRework(commentId, reworkDraft.trim());
    reworkTargetId = null;
    reworkDraft = '';
  }
</script>

<div class="comments-layout">
  <div class="comments-list">
    {#if frameReview.selectedRevision?.intent}
      <div class="intent-box">
        <span class="intent-label">Intention de la frame</span>
        <p>{frameReview.selectedRevision.intent}</p>
      </div>
    {/if}

    {#each frameReview.comments as comment (comment.comment_id)}
      <article class="comment-card" class:muted-card={comment.status === 'dismissed' || comment.status === 'resolved'}>
        <div class="comment-meta">
          <strong>
            {comment.kind === 'correct' ? 'Corriger' : comment.kind === 'redo' ? 'Refaire' : 'Remarque'} · v{comment.revision}
          </strong>
          <span class="status-pill" data-status={comment.status}>{statusLabel(comment.status)}</span>
        </div>
        <p class="comment-body">{comment.body}</p>

        <div class="comment-row-actions">
          {#if comment.status === 'to_verify'}
            <button
              type="button"
              class="btn xs primary"
              onclick={() => void frameReview.acceptCorrection(comment.comment_id)}
            >
              Accepter
            </button>
            <button
              type="button"
              class="btn xs"
              onclick={() => startRework(comment.comment_id)}
            >
              Reprendre
            </button>
          {:else if comment.status === 'open' && comment.kind === 'note'}
            <button
              type="button"
              class="btn xs"
              onclick={() => void frameReview.resolveComment(comment.comment_id, true)}
            >
              Résoudre
            </button>
          {:else if comment.status === 'resolved'}
            <button
              type="button"
              class="btn xs"
              onclick={() => void frameReview.reopenComment(comment.comment_id)}
            >
              Rouvrir
            </button>
          {/if}

          {#if comment.status !== 'dismissed' && comment.status !== 'resolved'}
            <button
              type="button"
              class="btn xs ghost"
              title="Retirer cette remarque afin qu'elle ne bloque plus la validation"
              onclick={() => void frameReview.dismissComment(comment.comment_id)}
            >
              Retirer
            </button>
          {/if}
        </div>

        {#if reworkTargetId === comment.comment_id}
          <div class="rework-box">
            <input
              class="text-input"
              bind:value={reworkDraft}
              placeholder="Préciser ce qui reste à corriger…"
              onkeydown={(e) => e.key === 'Enter' && void submitRework(comment.comment_id)}
            />
            <button
              type="button"
              class="btn xs primary"
              disabled={!reworkDraft.trim()}
              onclick={() => void submitRework(comment.comment_id)}
            >
              Renvoyer
            </button>
            <button type="button" class="btn xs" onclick={() => (reworkTargetId = null)}>
              Annuler
            </button>
          </div>
        {/if}
      </article>
    {:else}
      <div class="empty-note">Aucun retour requis pour continuer.</div>
    {/each}
  </div>

  <div class="comment-form">
    <span class="muted">Nouvelle remarque · version ciblée</span>
    <div class="kind-row">
      <button type="button" class:active={frameReview.draftKind === 'correct'} onclick={() => (frameReview.draftKind = 'correct')}>Corriger</button>
      <button type="button" class:active={frameReview.draftKind === 'redo'} onclick={() => (frameReview.draftKind = 'redo')}>Refaire</button>
      <button type="button" class:active={frameReview.draftKind === 'note'} onclick={() => (frameReview.draftKind = 'note')}>Remarque</button>
    </div>
    <div class="anchor-row">
      <button type="button" class:active={frameReview.draftAnchor.type === 'general'} onclick={() => (frameReview.draftAnchor = { type: 'general' })}>Texte</button>
      <button type="button" class:active={frameReview.draftAnchor.type === 'point'} onclick={() => (frameReview.draftAnchor = { type: 'point', x: 0.5, y: 0.5 })}>Point</button>
      <button type="button" class:active={frameReview.draftAnchor.type === 'region'} onclick={() => (frameReview.draftAnchor = { type: 'region', x: 0.25, y: 0.25, width: 0.5, height: 0.5 })}>Zone</button>
    </div>
    <textarea
      class="text-area"
      bind:value={frameReview.draftText}
      oninput={() => (frameReview.draftSaved = false)}
      placeholder="Écrire le retour…"
      rows="3"
    ></textarea>
    <div class="comment-actions">
      <span>{frameReview.draftSaved ? 'Brouillon sauvegardé' : ''}</span>
      <button type="button" class="btn sm" onclick={() => void frameReview.saveDraft()}>Sauvegarder</button>
      <button
        type="button"
        class="btn sm primary"
        disabled={!frameReview.draftText.trim()}
        onclick={() => void frameReview.publishComment()}
      >
        Publier
      </button>
    </div>
  </div>
</div>

<style>
  .comments-layout {
    display: grid;
    grid-template-columns: minmax(180px, 0.56fr) minmax(210px, 0.44fr);
    gap: 10px;
    height: calc(100% - 28px);
  }
  .comments-list,
  .comment-form {
    min-height: 0;
    overflow: auto;
  }
  .intent-box {
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    border-radius: 6px;
    padding: 7px 8px;
    margin-bottom: 8px;
  }
  .intent-label {
    font-size: 10px;
    font-weight: 700;
    color: var(--text-muted);
    text-transform: uppercase;
  }
  .intent-box p {
    margin: 3px 0 0;
    font-size: 11.5px;
    color: var(--text-primary);
  }
  .comment-card {
    border: 1px solid var(--border-subtle);
    border-radius: 6px;
    padding: 8px;
    margin-bottom: 8px;
    background: var(--bg-surface);
  }
  .comment-card.muted-card {
    opacity: 0.72;
  }
  .comment-meta {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    font-size: 11.5px;
  }
  .status-pill {
    font-size: 10px;
    font-weight: 600;
    padding: 2px 7px;
    border-radius: 999px;
    background: var(--bg-panel);
    color: var(--text-secondary);
    border: 1px solid var(--border-subtle);
  }
  .status-pill[data-status='to_verify'] {
    background: var(--accent-soft);
    color: var(--accent);
    border-color: var(--accent-stroke);
  }
  .status-pill[data-status='pending'] {
    background: var(--warning-soft);
    color: var(--warning);
  }
  .status-pill[data-status='resolved'] {
    background: var(--success-soft);
    color: var(--success);
  }
  .comment-body {
    margin: 6px 0;
    font-size: 12px;
    line-height: 1.4;
  }
  .comment-row-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }
  .rework-box {
    margin-top: 7px;
    display: flex;
    gap: 5px;
    align-items: center;
  }
  .rework-box .text-input {
    flex: 1;
    min-width: 0;
  }
  .comment-form {
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  .kind-row,
  .anchor-row {
    display: flex;
    gap: 5px;
  }
  .kind-row button,
  .anchor-row button {
    flex: 1;
    height: 26px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    color: var(--text-primary);
    border-radius: 5px;
    font-size: 11px;
    cursor: pointer;
  }
  .kind-row button.active,
  .anchor-row button.active {
    border-color: var(--accent-stroke);
    background: var(--bg-selection);
    color: var(--accent);
    font-weight: 600;
  }
  .comment-actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 6px;
  }
  .comment-actions span {
    margin-right: auto;
    color: var(--text-secondary);
    font-size: 10px;
  }
  .empty-note {
    padding: 16px 8px;
    text-align: center;
    font-size: 11.5px;
    color: var(--text-muted);
  }
</style>
