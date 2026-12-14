<script lang="ts">
  import Icon from '../../Icon.svelte';
  import { videoReview } from '../../../lib/videoReviewStore.svelte';

  let layerEl = $state<HTMLDivElement | null>(null);
  let drawingBox = $state<{ xPct: number; yPct: number; wPct: number; hPct: number } | null>(null);
  let suppressNextClick = false;

  const drawingActive = $derived(
    videoReview.annotationTool !== 'none' && videoReview.compareMode === 'single',
  );

  function armClickSuppression() {
    suppressNextClick = true;
    window.setTimeout(() => {
      suppressNextClick = false;
    }, 100);
  }

  function pctFromEvent(e: PointerEvent): { xPct: number; yPct: number } {
    if (!layerEl) return { xPct: 50, yPct: 50 };
    const rect = layerEl.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return { xPct: 50, yPct: 50 };
    return {
      xPct: Math.max(0, Math.min(100, ((e.clientX - rect.left) / rect.width) * 100)),
      yPct: Math.max(0, Math.min(100, ((e.clientY - rect.top) / rect.height) * 100)),
    };
  }

  function onPointerDown(e: PointerEvent) {
    if (!drawingActive || e.button !== 0 || !layerEl) return;
    e.stopPropagation();
    armClickSuppression();
    const start = pctFromEvent(e);

    if (videoReview.annotationTool === 'pin') {
      videoReview.setDraftAnnotation({
        kind: 'pin',
        xPct: start.xPct,
        yPct: start.yPct,
        color: videoReview.annotationColor,
      });
      videoReview.setAnnotationTool('none');
      return;
    }

    if (videoReview.annotationTool === 'box') {
      try {
        layerEl.setPointerCapture(e.pointerId);
      } catch {
        // ignore
      }
      drawingBox = { xPct: start.xPct, yPct: start.yPct, wPct: 0, hPct: 0 };
      let cancelled = false;

      const cleanup = () => {
        try {
          layerEl?.releasePointerCapture(e.pointerId);
        } catch {
          // ignore
        }
        window.removeEventListener('pointermove', onMove);
        window.removeEventListener('pointerup', onUp);
        window.removeEventListener('pointercancel', onCancel);
        window.removeEventListener('blur', onCancel);
        window.removeEventListener('keydown', onKeyDown, true);
      };

      const onKeyDown = (ke: KeyboardEvent) => {
        if (ke.key === 'Escape') {
          ke.preventDefault();
          ke.stopPropagation();
          onCancel();
        }
      };

      const onCancel = () => {
        cancelled = true;
        cleanup();
        drawingBox = null;
        videoReview.setAnnotationTool('none');
      };

      const onMove = (me: PointerEvent) => {
        if (cancelled) return;
        const cur = pctFromEvent(me);
        drawingBox = {
          xPct: Math.min(start.xPct, cur.xPct),
          yPct: Math.min(start.yPct, cur.yPct),
          wPct: Math.abs(cur.xPct - start.xPct),
          hPct: Math.abs(cur.yPct - start.yPct),
        };
      };

      const onUp = () => {
        cleanup();
        armClickSuppression();
        if (!cancelled && drawingBox) {
          videoReview.setDraftAnnotation({
            kind: 'box',
            xPct: drawingBox.xPct,
            yPct: drawingBox.yPct,
            wPct: Math.max(2, drawingBox.wPct),
            hPct: Math.max(2, drawingBox.hPct),
            color: videoReview.annotationColor,
          });
        }
        drawingBox = null;
        videoReview.setAnnotationTool('none');
      };

      window.addEventListener('pointermove', onMove);
      window.addEventListener('pointerup', onUp);
      window.addEventListener('pointercancel', onCancel);
      window.addEventListener('blur', onCancel);
      window.addEventListener('keydown', onKeyDown, true);
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
<div
  bind:this={layerEl}
  class="vr-anno-layer"
  class:is-drawing={drawingActive}
  onpointerdown={onPointerDown}
  onclick={(e) => {
    if (drawingActive || suppressNextClick) e.stopPropagation();
  }}
>
  {#if drawingBox}
    <div
      class="vr-anno-box is-draft"
      style="left:{drawingBox.xPct}%;top:{drawingBox.yPct}%;width:{drawingBox.wPct}%;height:{drawingBox.hPct}%;border-color:{videoReview.annotationColor};background:color-mix(in srgb, {videoReview.annotationColor} 14%, transparent);"
    ></div>
  {/if}

  {#if videoReview.draftAnnotation}
    {@const da = videoReview.draftAnnotation}
    {#if da.kind === 'pin'}
      <div
        class="vr-anno-pin is-draft"
        style="left:{da.xPct}%;top:{da.yPct}%;border-color:{da.color};color:{da.color};"
      >
        <Icon name="pin" size={11} />
        <span class="vr-anno-draft-tag">Brouillon</span>
      </div>
    {:else}
      <div
        class="vr-anno-box is-draft"
        style="left:{da.xPct}%;top:{da.yPct}%;width:{da.wPct}%;height:{da.hPct}%;border-color:{da.color};background:color-mix(in srgb, {da.color} 14%, transparent);"
      >
        <span class="vr-anno-draft-tag">Brouillon</span>
      </div>
    {/if}
  {/if}

  {#each videoReview.visibleFrameAnnotations as item (item.commentId)}
    {@const anno = item.annotation}
    {#if anno.kind === 'pin'}
      <button
        type="button"
        class="vr-anno-pin"
        class:is-selected={videoReview.selectedCommentId === item.commentId}
        style="left:{anno.xPct}%;top:{anno.yPct}%;border-color:{anno.color};color:{anno.color};"
        title={item.label}
        aria-label="Sélectionner la remarque annotée"
        onpointerdown={(e) => e.stopPropagation()}
        onclick={(e) => {
          e.stopPropagation();
          const c = videoReview.comments.find((cm) => cm.comment_id === item.commentId);
          if (c) videoReview.selectCommentAtPlayhead(c);
        }}
      >
        <Icon name="pin" size={11} />
      </button>
    {:else}
      <div
        class="vr-anno-box"
        style="left:{anno.xPct}%;top:{anno.yPct}%;width:{anno.wPct}%;height:{anno.hPct}%;border-color:{anno.color};background:color-mix(in srgb, {anno.color} 14%, transparent);"
      ></div>
    {/if}
  {/each}
</div>
