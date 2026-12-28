<script lang="ts">
  import { bridge } from '../../../lib/ipc';
  import { storyboard } from '../../../lib/storyboardStore.svelte';
  import FrameReviewAnchorOverlay from '../frame-review/FrameReviewAnchorOverlay.svelte';
  import type { DesignAnchor, DesignComment } from '../../../lib/frameReviewTypes';
  import type { StoryboardPlanView } from '../../../lib/storyboardTypes';

  let { plan }: { plan: StoryboardPlanView } = $props();

  let activeKeyframeIdx = $state(0);
  let previewFailed = $state(false);
  let reworkCommentId = $state<string | null>(null);
  let reworkText = $state('');

  $effect(() => {
    void plan.planId;
    activeKeyframeIdx = 0;
  });

  const keyframes = $derived(plan.keyframes ?? []);
  const activeKeyframe = $derived(keyframes[activeKeyframeIdx] ?? keyframes[0] ?? null);
  const previewPath = $derived(
    activeKeyframe?.imagePath || plan.previewImagePath || plan.mediaPath || '',
  );

  $effect(() => {
    void previewPath;
    previewFailed = false;
  });
  const planComments = $derived(
    (storyboard.state?.comments ?? []).filter(
      (c) =>
        c.planId === plan.planId ||
        c.targetIds.includes(plan.planId) ||
        c.scopeKind === 'film',
    ),
  );

  const overlayComments = $derived<DesignComment[]>(
    planComments
      .filter((c) => c.anchor && c.anchor.type !== 'general')
      .map((c) => ({
        comment_id: c.commentId,
        revision_id: plan.fingerprint,
        frame_id: plan.planId,
        kind: c.kind,
        anchor: c.anchor as DesignAnchor,
        body: c.body,
        status: c.status,
        revision: c.revision,
        created_at_ms: c.createdAtMs,
      })),
  );

  const words = $derived(
    plan.narrationExcerpt
      .split(/\s+/)
      .map((w) => w.trim())
      .filter(Boolean),
  );

  function formatSec(us: number): string {
    const s = Math.max(0, Math.floor(us / 1_000_000));
    return `${String(Math.floor(s / 60)).padStart(2, '0')}:${String(s % 60).padStart(2, '0')}`;
  }

  function selectWord(word: string): void {
    const cur = storyboard.commentWordRange?.text ?? '';
    const next = cur ? `${cur} ${word}` : word;
    storyboard.commentWordRange = { text: next };
  }

  function handleAnchorChange(next: DesignAnchor): void {
    storyboard.commentAnchor = next;
  }

  async function sendRework(commentId: string): Promise<void> {
    if (!reworkText.trim()) return;
    await storyboard.requestRework(commentId, reworkText);
    reworkCommentId = null;
    reworkText = '';
  }
</script>

<div class="sb-detail-root">
  <div class="sb-detail-topbar">
    <button type="button" class="btn xs" onclick={() => storyboard.openAct(plan.actId)}>
      ‹ {plan.actLabel}
    </button>
    <strong class="mono">
      Plan {plan.sequence} / {storyboard.state?.plans.length ?? 0} · {formatSec(plan.startUs)} → {formatSec(plan.endUs)} ({(plan.durationUs / 1_000_000).toFixed(1)} s)
    </strong>
    <div class="sb-detail-nav">
      <button type="button" class="btn xs" onclick={() => storyboard.stepPlan(-1)} aria-label="Plan précédent">‹</button>
      <button type="button" class="btn xs" onclick={() => storyboard.stepPlan(1)} aria-label="Plan suivant">›</button>
      <button
        type="button"
        class="btn xs primary"
        disabled={storyboard.busy}
        onclick={() => void storyboard.approvePlan(plan.planId)}
      >
        {plan.humanApproved ? '✓ Validé' : '✓ Bon (V)'}
      </button>
    </div>
  </div>

  <div class="sb-detail-grid">
    <div class="sb-detail-visual">
      <div class="sb-stage-frame" data-ratio={storyboard.state?.aspectRatio ?? '16:9'}>
        {#if previewPath && !previewFailed}
          <FrameReviewAnchorOverlay
            src={bridge.mediaUrl(previewPath)}
            alt={plan.title}
            zoom={1}
            draftAnchor={storyboard.commentAnchor as DesignAnchor}
            comments={overlayComments}
            onAnchorChange={handleAnchorChange}
            onError={() => (previewFailed = true)}
          />
        {:else}
          <div class="sb-intention-canvas">
            <span class="sb-chip">{plan.targetMedium}</span>
            <h4>{plan.intent || plan.title}</h4>
            {#if plan.focus}<p><strong>Regarder :</strong> {plan.focus}</p>{/if}
            {#if plan.onScreenText}<div class="sb-onscreen-preview">{plan.onScreenText}</div>{/if}
          </div>
        {/if}
      </div>

      {#if plan.videoOverlay}
        <div class="sb-overlay-banner">
          <strong>{plan.videoOverlay.sourceRole === 'a_roll' ? 'A-ROLL' : 'B-ROLL'} · Modifications visuelles prévues :</strong>
          <div class="sb-chips-row">
            {#if plan.videoOverlay.cropOrZoom}<span class="sb-chip">{plan.videoOverlay.cropOrZoom}</span>{/if}
            {#if plan.videoOverlay.overlayText}<span class="sb-chip">Texte : {plan.videoOverlay.overlayText}</span>{/if}
            {#if plan.videoOverlay.overlayGraphic}<span class="sb-chip">GFX : {plan.videoOverlay.overlayGraphic}</span>{/if}
            {#if plan.videoOverlay.worldOrGrade}<span class="sb-chip">Ambiance : {plan.videoOverlay.worldOrGrade}</span>{/if}
            {#if plan.videoOverlay.subjectMaskEffect}<span class="sb-chip">{plan.videoOverlay.subjectMaskEffect}</span>{/if}
          </div>
        </div>
      {/if}

      {#if keyframes.length > 1}
        <div class="sb-keyframes-strip">
          <span class="sb-eyebrow">Vignettes clés du plan ({keyframes.length}, sans plafond 12)</span>
          <div class="sb-keyframes-row">
            {#each keyframes as kf, idx (`${kf.index}-${idx}`)}
              <button
                type="button"
                class="sb-kf-pill"
                class:active={idx === activeKeyframeIdx}
                onclick={() => (activeKeyframeIdx = idx)}
              >
                <span class="mono">#{kf.index}</span>
                <span>{kf.label}</span>
              </button>
            {/each}
          </div>
        </div>
      {/if}
    </div>

    <div class="sb-detail-sheet">
      <section class="sb-sheet-section">
        <span class="sb-eyebrow">Voix (cliquer un mot pour cibler la remarque)</span>
        <div class="sb-words-cloud">
          {#each words as word, idx (`${idx}-${word}`)}
            <button type="button" class="sb-word-btn" onclick={() => selectWord(word)}>{word}</button>
          {/each}
        </div>
        {#if storyboard.commentWordRange}
          <div class="sb-word-selection">
            <span>Mots ciblés : « {storyboard.commentWordRange.text} »</span>
            <button type="button" class="btn xs" onclick={() => (storyboard.commentWordRange = null)}>Effacer</button>
          </div>
        {/if}
      </section>

      <section class="sb-sheet-facts">
        <div><span>Intention</span><strong>{plan.intent || '—'}</strong></div>
        <div><span>Regarder</span><strong>{plan.focus || '—'}</strong></div>
        <div><span>Matière / Format</span><strong>{plan.formatId || plan.targetMedium}</strong></div>
        <div><span>Mouvement</span><strong>{plan.motionNote || '—'}</strong></div>
        <div><span>Raccord</span><strong>{plan.transitionOut || '—'}</strong></div>
        <div><span>Son</span><strong>{plan.soundCue || '—'}</strong></div>
        <div><span>Droits</span><strong>{plan.rightsDeclared ? 'Déclarés' : 'À vérifier'}</strong></div>
        {#if plan.isWorkingCard}
          <div class="sb-warn-row"><span>Alerte</span><strong>Carte de travail provisoire (bloquée au montage)</strong></div>
        {/if}
      </section>

      <section class="sb-sheet-comments">
        <span class="sb-eyebrow">Remarques sur ce plan ({planComments.length})</span>
        {#each planComments as c (c.commentId)}
          <article class="sb-comment-item">
            <div class="sb-comment-head">
              <strong>{c.scopeKind} · {c.kind}</strong>
              <span class="sb-chip">{c.status}</span>
            </div>
            <p>{c.body}</p>
            {#if c.agentExplanation}
              <small class="sb-agent-reply">Agent : {c.agentExplanation}</small>
            {/if}
            <div class="sb-comment-btns">
              {#if c.status === 'to_verify' || c.status === 'open'}
                <button type="button" class="btn xs primary" onclick={() => void storyboard.acceptCorrection(c.commentId)}>Accepter</button>
              {/if}
              {#if c.status === 'to_verify'}
                <button type="button" class="btn xs" onclick={() => { reworkCommentId = c.commentId; reworkText = ''; }}>Reprendre</button>
              {/if}
              {#if c.status === 'resolved'}
                <button type="button" class="btn xs" onclick={() => void storyboard.reopenComment(c.commentId)}>Rouvrir</button>
              {/if}
              {#if c.status !== 'dismissed' && c.status !== 'resolved'}
                <button type="button" class="btn xs" onclick={() => void storyboard.dismissComment(c.commentId)}>Retirer</button>
              {/if}
            </div>
            {#if reworkCommentId === c.commentId}
              <div class="sb-rework-row">
                <input class="text-input" bind:value={reworkText} placeholder="Préciser la reprise…" />
                <button type="button" class="btn xs primary" onclick={() => void sendRework(c.commentId)}>Envoyer</button>
              </div>
            {/if}
          </article>
        {/each}
      </section>
    </div>
  </div>
</div>
