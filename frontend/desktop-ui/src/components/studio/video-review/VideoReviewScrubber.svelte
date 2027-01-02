<script lang="ts">
  import { studio } from '../../../lib/studio.svelte';
  import { formatTimestamp, videoReview } from '../../../lib/videoReviewStore.svelte';
  import type { ReviewComment } from '../../../lib/videoReviewTypes';
  import { commentMarkerColor } from './videoReviewHelpers';

  let trackEl = $state<HTMLDivElement | null>(null);
  let dragging = $state(false);
  let hoverRatio = $state<number | null>(null);
  let hoveredComment = $state<ReviewComment | null>(null);

  const durationSec = $derived(Math.max(0.001, videoReview.effectiveDurationSeconds));
  const currentSec = $derived(videoReview.effectiveTimeSeconds);
  const progressPct = $derived(
    Math.max(0, Math.min(100, (currentSec / durationSec) * 100)),
  );
  const loopWindow = $derived(videoReview.activeLoopWindow);
  const loopLeftPct = $derived(loopWindow ? (loopWindow.startSec / durationSec) * 100 : 0);
  const loopWidthPct = $derived(
    loopWindow ? Math.max(0.5, ((loopWindow.endSec - loopWindow.startSec) / durationSec) * 100) : 0,
  );
  const hoverSec = $derived(hoverRatio !== null ? hoverRatio * durationSec : 0);
  const hoverFrameNum = $derived(
    videoReview.sourceMode === 'live'
      ? Math.floor(hoverSec * videoReview.effectiveFps) + 1
      : videoReview.frameForTime(hoverSec) + 1,
  );
  const tipPct = $derived(hoverRatio !== null ? Math.max(8, Math.min(92, hoverRatio * 100)) : 50);

  function ratioFromClientX(clientX: number): number {
    if (!trackEl) return 0;
    const rect = trackEl.getBoundingClientRect();
    if (rect.width <= 0) return 0;
    return Math.max(0, Math.min(1, (clientX - rect.left) / rect.width));
  }

  function seekToSeconds(targetSec: number): void {
    const clamped = Math.max(0, Math.min(durationSec, targetSec));
    if (videoReview.sourceMode === 'live') {
      studio.seek(Math.round(clamped * 1_000_000));
    } else {
      videoReview.seekSeconds(clamped);
    }
  }

  function onPointerDown(e: PointerEvent) {
    if (e.button !== 0 || !trackEl) return;
    dragging = true;
    try {
      trackEl.setPointerCapture(e.pointerId);
    } catch {
      // ignore
    }
    seekToSeconds(ratioFromClientX(e.clientX) * durationSec);
  }

  function onPointerMove(e: PointerEvent) {
    const r = ratioFromClientX(e.clientX);
    hoverRatio = r;
    if (dragging) {
      seekToSeconds(r * durationSec);
    }
  }

  function onPointerUp(e: PointerEvent) {
    if (!dragging) return;
    dragging = false;
    try {
      trackEl?.releasePointerCapture(e.pointerId);
    } catch {
      // ignore
    }
  }

  function onKeyDown(e: KeyboardEvent) {
    if (e.key === 'ArrowLeft') {
      e.preventDefault();
      seekToSeconds(currentSec - (e.shiftKey ? 5 : 1));
    } else if (e.key === 'ArrowRight') {
      e.preventDefault();
      seekToSeconds(currentSec + (e.shiftKey ? 5 : 1));
    } else if (e.key === 'Home') {
      e.preventDefault();
      videoReview.goFirst();
    } else if (e.key === 'End') {
      e.preventDefault();
      videoReview.goLast();
    }
  }
</script>

<div class="vr-scrubber">
  <div
    class="vr-scrubber-track"
    role="slider"
    tabindex="0"
    aria-label="Barre de lecture de revue"
    aria-valuemin={0}
    aria-valuemax={durationSec}
    aria-valuenow={currentSec}
    bind:this={trackEl}
    onpointerdown={onPointerDown}
    onpointermove={onPointerMove}
    onpointerup={onPointerUp}
    onpointercancel={onPointerUp}
    onpointerleave={() => (hoverRatio = null)}
    onkeydown={onKeyDown}
  >
    {#if loopWindow}
      <div class="vr-scrubber-loop" style="left:{loopLeftPct}%;width:{loopWidthPct}%"></div>
    {/if}

    <div class="vr-scrubber-fill" style="width:{progressPct}%"></div>

    {#if videoReview.draftAnchor && videoReview.draftEndTimestampUs && videoReview.draftEndTimestampUs > videoReview.draftAnchor.timestampUs}
      {@const dStart = Math.max(0, Math.min(100, ((videoReview.draftAnchor.timestampUs / 1_000_000) / durationSec) * 100))}
      {@const dEnd = Math.max(dStart, Math.min(100, ((videoReview.draftEndTimestampUs / 1_000_000) / durationSec) * 100))}
      <div class="vr-scrubber-range is-draft" style="left:{dStart}%;width:{Math.max(0.6, dEnd - dStart)}%"></div>
    {/if}

    {#each videoReview.visibleComments as comment (comment.comment_id)}
      {#if comment.meta?.endTimestampUs && comment.meta.endTimestampUs > comment.timestamp_us}
        {@const rStart = Math.max(0, Math.min(100, ((comment.timestamp_us / 1_000_000) / durationSec) * 100))}
        {@const rEnd = Math.max(rStart, Math.min(100, ((comment.meta.endTimestampUs / 1_000_000) / durationSec) * 100))}
        <button
          type="button"
          class="vr-scrubber-range"
          style="left:{rStart}%;width:{Math.max(0.6, rEnd - rStart)}%;background:{commentMarkerColor(comment.status)}"
          aria-label="Plage commentaire"
          onpointerdown={(e) => e.stopPropagation()}
          onclick={(e) => {
            e.stopPropagation();
            videoReview.selectCommentAtPlayhead(comment);
          }}
        ></button>
      {/if}
      {@const markerPct = Math.max(
        0,
        Math.min(100, ((comment.timestamp_us / 1_000_000) / durationSec) * 100),
      )}
      <button
        type="button"
        class="vr-scrubber-marker"
        class:is-selected={videoReview.selectedCommentId === comment.comment_id}
        style="left:{markerPct}%;background:{commentMarkerColor(comment.status)}"
        aria-label="Commentaire à {formatTimestamp(comment.timestamp_us / 1_000_000)}"
        onpointerdown={(e) => e.stopPropagation()}
        onmouseenter={() => (hoveredComment = comment)}
        onmouseleave={() => {
          if (hoveredComment?.comment_id === comment.comment_id) hoveredComment = null;
        }}
        onclick={(e) => {
          e.stopPropagation();
          videoReview.selectCommentAtPlayhead(comment);
        }}
      ></button>
    {/each}

    <div class="vr-scrubber-thumb" style="left:{progressPct}%"></div>

    {#if hoverRatio !== null && !hoveredComment}
      <div class="vr-scrubber-tip mono" style="left:{tipPct}%">
        {formatTimestamp(hoverSec)} · img {hoverFrameNum}
      </div>
    {/if}

    {#if hoveredComment}
      {@const popPct = Math.max(
        10,
        Math.min(90, ((hoveredComment.timestamp_us / 1_000_000) / durationSec) * 100),
      )}
      <div class="vr-marker-popover" style="left:{popPct}%">
        <div class="vr-marker-pop-head">
          <span class="mono">{formatTimestamp(hoveredComment.timestamp_us / 1_000_000)}</span>
          <span
            class="vr-marker-dot"
            style="background:{commentMarkerColor(hoveredComment.status)}"
          ></span>
          {#if videoReview.annotationForComment(hoveredComment.comment_id)}
            <span class="vr-marker-anno-tag">Annotation</span>
          {/if}
        </div>
        <div class="vr-marker-pop-body">
          {hoveredComment.body.slice(0, 84)}{hoveredComment.body.length > 84 ? '…' : ''}
        </div>
      </div>
    {/if}
  </div>
</div>
