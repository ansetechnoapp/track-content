<script lang="ts">
  export interface BulkActionItem {
    id: string;
    label: string;
    tone?: 'default' | 'accent' | 'danger';
    onRun: () => Promise<void> | void;
  }

  let {
    selectedCount,
    totalCount,
    actions,
    undoMessage = null,
    undoSecondsLeft = 0,
    onUndo,
    onSelectAll,
    onClearSelection,
  }: {
    selectedCount: number;
    totalCount: number;
    actions: BulkActionItem[];
    undoMessage?: string | null;
    undoSecondsLeft?: number;
    onUndo?: () => Promise<void> | void;
    onSelectAll: () => void;
    onClearSelection: () => void;
  } = $props();
</script>

{#if selectedCount > 0 || (undoMessage && undoSecondsLeft > 0)}
  <div class="bulk-bar" role="toolbar" aria-label="Actions en lot">
    {#if selectedCount > 0}
      <span class="bulk-count">{selectedCount} / {totalCount} sélectionné(s)</span>
      <button type="button" class="bulk-btn" onclick={onSelectAll}>Tout</button>
      <button type="button" class="bulk-btn" onclick={onClearSelection}>Effacer</button>
      {#each actions as act}
        <button
          type="button"
          class="bulk-btn"
          class:accent={act.tone === 'accent'}
          class:danger={act.tone === 'danger'}
          onclick={() => void act.onRun()}
        >
          {act.label}
        </button>
      {/each}
    {/if}
    {#if undoMessage && undoSecondsLeft > 0 && onUndo}
      <span class="bulk-undo-msg">{undoMessage}</span>
      <button type="button" class="bulk-btn accent" onclick={() => void onUndo()}>
        Annuler ({undoSecondsLeft} s)
      </button>
    {/if}
  </div>
{/if}

<style>
  .bulk-bar {
    position: sticky;
    bottom: 8px;
    z-index: 20;
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    padding: 8px 12px;
    border-radius: 10px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-elevated);
    color: var(--text-primary);
    font-size: 12px;
    box-shadow: 0 6px 20px color-mix(in srgb, var(--bg-canvas) 50%, transparent);
  }
  .bulk-count {
    font-weight: 600;
  }
  .bulk-undo-msg {
    color: var(--text-secondary);
    margin-left: auto;
  }
  .bulk-btn {
    padding: 4px 10px;
    border-radius: 6px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    color: var(--text-primary);
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
  }
  .bulk-btn.accent {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 18%, transparent);
  }
  .bulk-btn.danger {
    border-color: var(--error);
    color: var(--error);
  }
</style>
