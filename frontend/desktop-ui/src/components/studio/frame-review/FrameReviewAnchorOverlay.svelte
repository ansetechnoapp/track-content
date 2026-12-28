<script lang="ts">
  import type { DesignAnchor, DesignComment } from '../../../lib/frameReviewTypes';

  let {
    src,
    alt,
    zoom = 1,
    draftAnchor,
    comments = [],
    interactive = true,
    onAnchorChange,
    onError,
  }: {
    src: string;
    alt: string;
    zoom?: number;
    draftAnchor: DesignAnchor;
    comments?: DesignComment[];
    interactive?: boolean;
    onAnchorChange: (next: DesignAnchor) => void;
    onError?: () => void;
  } = $props();

  let imgEl = $state<HTMLImageElement | null>(null);
  let naturalW = $state(16);
  let naturalH = $state(9);
  let regionStart = $state<{ x: number; y: number } | null>(null);

  function onImageLoad(): void {
    if (!imgEl) return;
    naturalW = Math.max(1, imgEl.naturalWidth || 16);
    naturalH = Math.max(1, imgEl.naturalHeight || 9);
  }

  /**
   * Convertit un événement souris/pointeur en coordonnées normalisées [0..1]
   * strictement relatives au rectangle réel de l'image (tenant compte du zoom).
   */
  function imageCoords(event: MouseEvent | PointerEvent): { x: number; y: number } | null {
    if (!imgEl) return null;
    const rect = imgEl.getBoundingClientRect();
    if (rect.width <= 1 || rect.height <= 1) return null;
    const x = Math.max(0, Math.min(1, (event.clientX - rect.left) / rect.width));
    const y = Math.max(0, Math.min(1, (event.clientY - rect.top) / rect.height));
    return { x: Number(x.toFixed(4)), y: Number(y.toFixed(4)) };
  }

  function handlePointerDown(event: PointerEvent): void {
    if (!interactive || draftAnchor.type !== 'region') return;
    const pt = imageCoords(event);
    if (!pt) return;
    regionStart = pt;
  }

  function handlePointerUp(event: PointerEvent): void {
    if (!interactive || draftAnchor.type !== 'region' || !regionStart) return;
    const end = imageCoords(event);
    if (!end) {
      regionStart = null;
      return;
    }
    const w = Math.max(0.02, Math.abs(end.x - regionStart.x));
    const h = Math.max(0.02, Math.abs(end.y - regionStart.y));
    const x = Math.min(regionStart.x, end.x);
    const y = Math.min(regionStart.y, end.y);
    onAnchorChange({
      type: 'region',
      x,
      y,
      width: Math.min(1 - x, w),
      height: Math.min(1 - y, h),
    });
    regionStart = null;
  }

  function handleClick(event: MouseEvent): void {
    if (!interactive || draftAnchor.type !== 'point') return;
    const pt = imageCoords(event);
    if (!pt) return;
    onAnchorChange({ type: 'point', x: pt.x, y: pt.y });
  }

  const anchoredComments = $derived(
    comments.filter((c) => c.status !== 'dismissed' && c.anchor && c.anchor.type !== 'general'),
  );
</script>

<!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
<div
  class="anchor-stage"
  class:crosshair={interactive && draftAnchor.type !== 'general'}
  style={`transform:scale(${zoom}); aspect-ratio:${naturalW}/${naturalH};`}
  onpointerdown={handlePointerDown}
  onpointerup={handlePointerUp}
  onclick={handleClick}
>
  <img
    bind:this={imgEl}
    {src}
    {alt}
    onload={onImageLoad}
    onerror={() => onError?.()}
    draggable="false"
  />

  <div class="anchor-layer" aria-hidden="true">
    {#each anchoredComments as comment, idx (comment.comment_id)}
      {#if comment.anchor.type === 'point'}
        <span
          class="pin-dot"
          class:resolved={comment.status === 'resolved'}
          style={`left:${comment.anchor.x * 100}%; top:${comment.anchor.y * 100}%;`}
          title={comment.body}
        >
          {idx + 1}
        </span>
      {:else if comment.anchor.type === 'region'}
        <div
          class="region-box"
          class:resolved={comment.status === 'resolved'}
          style={`left:${comment.anchor.x * 100}%; top:${comment.anchor.y * 100}%; width:${comment.anchor.width * 100}%; height:${comment.anchor.height * 100}%;`}
          title={comment.body}
        >
          <span class="region-tag">{idx + 1}</span>
        </div>
      {/if}
    {/each}

    {#if interactive && draftAnchor.type === 'point'}
      <span
        class="pin-dot draft"
        style={`left:${draftAnchor.x * 100}%; top:${draftAnchor.y * 100}%;`}
      >
        +
      </span>
    {:else if interactive && draftAnchor.type === 'region'}
      <div
        class="region-box draft"
        style={`left:${draftAnchor.x * 100}%; top:${draftAnchor.y * 100}%; width:${draftAnchor.width * 100}%; height:${draftAnchor.height * 100}%;`}
      >
        <span class="region-tag">Zone</span>
      </div>
    {/if}
  </div>
</div>

<style>
  .anchor-stage {
    position: relative;
    max-width: 100%;
    max-height: 100%;
    display: inline-grid;
    place-items: center;
    transform-origin: center center;
    transition: transform 0.08s linear;
    user-select: none;
  }
  .anchor-stage.crosshair {
    cursor: crosshair;
  }
  .anchor-stage img {
    max-width: 100%;
    max-height: 100%;
    width: 100%;
    height: 100%;
    object-fit: contain;
    display: block;
    pointer-events: none;
  }
  .anchor-layer {
    position: absolute;
    inset: 0;
    pointer-events: none;
  }
  .pin-dot {
    position: absolute;
    transform: translate(-50%, -50%);
    width: 20px;
    height: 20px;
    border-radius: 999px;
    display: grid;
    place-items: center;
    font-size: 10px;
    font-weight: 700;
    background: var(--warning);
    color: var(--bg-app);
    border: 2px solid var(--bg-app);
    box-shadow: 0 2px 6px color-mix(in srgb, var(--bg-app) 55%, transparent);
  }
  .pin-dot.draft {
    background: var(--accent);
  }
  .pin-dot.resolved {
    background: var(--success);
    opacity: 0.72;
  }
  .region-box {
    position: absolute;
    border: 2px solid var(--warning);
    background: color-mix(in srgb, var(--warning) 16%, transparent);
    border-radius: 4px;
    box-sizing: border-box;
  }
  .region-box.draft {
    border-style: dashed;
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 16%, transparent);
  }
  .region-box.resolved {
    border-color: var(--success);
    background: color-mix(in srgb, var(--success) 10%, transparent);
  }
  .region-tag {
    position: absolute;
    top: -1px;
    left: -1px;
    padding: 1px 5px;
    font-size: 9.5px;
    font-weight: 700;
    border-radius: 0 0 4px 0;
    background: var(--warning);
    color: var(--bg-app);
  }
  .region-box.draft .region-tag {
    background: var(--accent);
  }
  .region-box.resolved .region-tag {
    background: var(--success);
  }
</style>
