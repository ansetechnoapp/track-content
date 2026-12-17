<script lang="ts">
  import { onMount } from 'svelte';
  import { studioX6 } from '../../lib/studio/studioX6.svelte';

  onMount(() => {
    void studioX6.probeSubjectMask();
  });

  function backendLabel(): string {
    const b = studioX6.probe?.activeBackend;
    if (b === 'segmentation_onnx') return 'ONNX prêt';
    if (b === 'yolo_bbox_embedded') return 'YOLO embarqué';
    return 'Repli';
  }
</script>

<div class="x6-bar">
  <div class="x6-status">
    <span class="x6-dot" class:ready={studioX6.probe?.ready}></span>
    <span class="x6-label">{backendLabel()}</span>
  </div>
  <div class="x6-actions">
    <button
      type="button"
      class="x6-btn"
      disabled={studioX6.busy}
      onclick={() => studioX6.applySubjectFx('behind_people')}
    >
      Behind People
    </button>
    <button
      type="button"
      class="x6-btn x6-btn-accent"
      disabled={studioX6.busy}
      onclick={() => studioX6.runAutoReframe(true)}
    >
      Auto Reframe 9:16 (Shorts)
    </button>
  </div>
  {#if studioX6.lastNotice}
    <div class="x6-notice">{studioX6.lastNotice}</div>
  {/if}
  {#if studioX6.lastError}
    <div class="x6-error">{studioX6.lastError}</div>
  {/if}
</div>

<style>
  .x6-bar {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px 10px;
    border-bottom: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    color: var(--text-primary);
  }
  .x6-status {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    color: var(--text-secondary);
  }
  .x6-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--text-muted);
  }
  .x6-dot.ready {
    background: var(--success);
  }
  .x6-actions {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .x6-btn {
    padding: 5px 8px;
    border-radius: 6px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-elevated);
    color: var(--text-primary);
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
  }
  .x6-btn-accent {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 16%, transparent);
  }
  .x6-notice {
    font-size: 11px;
    color: var(--success);
  }
  .x6-error {
    font-size: 11px;
    color: var(--error);
  }
</style>
