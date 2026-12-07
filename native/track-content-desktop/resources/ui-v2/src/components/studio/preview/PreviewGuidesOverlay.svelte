<script lang="ts">
  import type { PreviewOverlayPrefs, SnapGuideLine } from './previewTransformHelpers';

  let {
    prefs,
    compWidth,
    compHeight,
    snapGuides = [],
  }: {
    prefs: PreviewOverlayPrefs;
    compWidth: number;
    compHeight: number;
    snapGuides?: SnapGuideLine[];
  } = $props();

  const socialZones = $derived.by(() => {
    if (prefs.socialMask9x16 === 'tiktok') {
      return {
        label: 'Zone UI TikTok',
        topH: 11,
        rightTop: 44,
        rightBottom: 20,
        rightW: 17,
        bottomH: 20,
      };
    }
    if (prefs.socialMask9x16 === 'reels') {
      return {
        label: 'Zone UI Reels',
        topH: 10,
        rightTop: 52,
        rightBottom: 18,
        rightW: 16,
        bottomH: 18,
      };
    }
    if (prefs.socialMask9x16 === 'shorts') {
      return {
        label: 'Zone UI Shorts',
        topH: 10,
        rightTop: 48,
        rightBottom: 16,
        rightW: 16,
        bottomH: 16,
      };
    }
    return null;
  });
</script>

<div class="stage-guides-layer" aria-hidden="true">
  {#if prefs.gridThirds}
    <svg class="stage-thirds-svg" viewBox="0 0 100 100" preserveAspectRatio="none">
      <line x1="33.333" y1="0" x2="33.333" y2="100" stroke="rgba(255,255,255,0.38)" stroke-width="0.25" />
      <line x1="66.667" y1="0" x2="66.667" y2="100" stroke="rgba(255,255,255,0.38)" stroke-width="0.25" />
      <line x1="0" y1="33.333" x2="100" y2="33.333" stroke="rgba(255,255,255,0.38)" stroke-width="0.25" />
      <line x1="0" y1="66.667" x2="100" y2="66.667" stroke="rgba(255,255,255,0.38)" stroke-width="0.25" />
    </svg>
  {/if}

  {#if prefs.safeZones16x9}
    <div class="stage-safe-action">
      <span class="stage-safe-label">ACTION 90%</span>
    </div>
    <div class="stage-safe-title">
      <span class="stage-safe-label is-title">TITRE 80%</span>
    </div>
    <div class="stage-safe-cross"></div>
  {/if}

  {#if socialZones}
    <div class="stage-social-mask-zone" style="top:0;left:0;right:0;height:{socialZones.topH}%"></div>
    <div
      class="stage-social-mask-zone"
      style="right:0;top:{socialZones.rightTop}%;bottom:{socialZones.rightBottom}%;width:{socialZones.rightW}%"
    ></div>
    <div class="stage-social-mask-zone" style="bottom:0;left:0;right:0;height:{socialZones.bottomH}%"></div>
    <div class="stage-social-badge">
      {socialZones.label}{compWidth > compHeight ? ' (9:16)' : ''}
    </div>
  {/if}

  {#each snapGuides as g, idx (idx)}
    {#if g.orientation === 'vertical'}
      <div
        class="stage-snap-line is-vertical"
        class:is-third={g.kind === 'third'}
        style="left:{g.percent}%"
      ></div>
    {:else}
      <div
        class="stage-snap-line is-horizontal"
        class:is-third={g.kind === 'third'}
        style="top:{g.percent}%"
      ></div>
    {/if}
  {/each}
</div>
