<script lang="ts">
  import { studio } from '../../lib/studio.svelte';
  import { studioX7 } from '../../lib/studio/studioX7.svelte';

  let showDetails = $state(false);

  $effect(() => {
    const compId = studio.activeComp?.composition_id;
    const rev = studio.activeComp?.revision;
    if (compId && rev !== undefined) void studioX7.inspectDiff();
  });
</script>

{#if studioX7.diffReport?.hasActiveCheckpoint && studioX7.diffReport.diff.totalChanges > 0}
  <div class="diff-bar">
    <div class="diff-head">
      <span class="diff-owner">Agent : {studioX7.diffReport.ownerLabel ?? 'Assistant'}</span>
      <span class="diff-summary">{studioX7.diffReport.diff.summaryText}</span>
      <div class="diff-actions">
        <button
          type="button"
          class="diff-btn diff-keep"
          disabled={studioX7.busy}
          onclick={() => void studioX7.resolveDiff('keep')}
        >
          Tout garder
        </button>
        <button
          type="button"
          class="diff-btn diff-revert"
          disabled={studioX7.busy}
          onclick={() => void studioX7.resolveDiff('revert')}
        >
          Tout annuler
        </button>
        <button
          type="button"
          class="diff-btn"
          onclick={() => (showDetails = !showDetails)}
        >
          {showDetails ? 'Masquer' : 'Détails'}
        </button>
      </div>
    </div>
    {#if showDetails}
      <ul class="diff-list">
        {#each studioX7.diffReport.diff.entries as entry}
          <li class="diff-item">
            <button
              type="button"
              class="diff-jump"
              onclick={() => studio.seek(entry.startUs)}
            >
              [{entry.changeKind}] {entry.kind} · {entry.label}
            </button>
            <button
              type="button"
              class="diff-btn"
              disabled={studioX7.busy}
              onclick={() => void studioX7.resolveDiff('revert', entry.clipId)}
            >
              Annuler ce clip
            </button>
          </li>
        {/each}
      </ul>
    {/if}
    {#if studioX7.lastError}
      <div class="diff-error">{studioX7.lastError}</div>
    {/if}
  </div>
{/if}

<style>
  .diff-bar {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px 12px;
    border-bottom: 1px solid var(--border-subtle);
    background: color-mix(in srgb, var(--accent) 10%, var(--bg-surface));
    color: var(--text-primary);
    font-size: 12px;
  }
  .diff-error {
    color: var(--error);
    font-size: 11px;
  }
  .diff-head {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
  .diff-owner {
    font-weight: 600;
  }
  .diff-summary {
    color: var(--text-secondary);
    font-family: monospace;
  }
  .diff-actions {
    margin-left: auto;
    display: flex;
    gap: 6px;
  }
  .diff-btn {
    padding: 4px 8px;
    border-radius: 6px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-elevated);
    color: var(--text-primary);
    font-size: 11px;
    cursor: pointer;
  }
  .diff-keep {
    border-color: var(--success);
    color: var(--success);
  }
  .diff-revert {
    border-color: var(--error);
    color: var(--error);
  }
  .diff-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .diff-item {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
  }
  .diff-jump {
    background: transparent;
    border: none;
    color: var(--text-secondary);
    font-size: 11px;
    cursor: pointer;
    text-align: left;
  }
</style>
