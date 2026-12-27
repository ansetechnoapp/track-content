<script lang="ts">
  import { studio } from '../../lib/studio.svelte';
  import { studioX7 } from '../../lib/studio/studioX7.svelte';
  import { revealClipInTimeline } from '../../lib/studio/studioSelectionSync.svelte';
  import { formatTimecode } from '../../lib/studio/studioHelpers';

  type FilterKind = 'all' | 'added' | 'modified' | 'removed';

  let showDetails = $state(false);
  let activeIndex = $state(0);
  let filterKind = $state<FilterKind>('all');

  const diff = $derived(studioX7.diffReport?.diff);
  const entries = $derived(diff?.entries ?? []);
  const fps = $derived(
    studio.activeComp?.fps_num && studio.activeComp?.fps_den
      ? studio.activeComp.fps_num / studio.activeComp.fps_den
      : 30,
  );

  const safeIndex = $derived(entries.length > 0 ? activeIndex % entries.length : 0);
  const activeEntry = $derived(entries[safeIndex]);

  const filteredEntries = $derived(
    filterKind === 'all' ? entries : entries.filter((e) => e.changeKind === filterKind),
  );

  $effect(() => {
    const compId = studio.activeComp?.composition_id;
    const rev = studio.activeComp?.revision;
    if (compId && rev !== undefined) void studioX7.inspectDiff();
  });

  function jumpToEntry(entry: (typeof entries)[number]) {
    studio.seek(entry.startUs);
    if (entry.changeKind !== 'removed') {
      studio.selectClip(entry.clipId);
      revealClipInTimeline(entry.clipId);
    }
  }

  function step(delta: number) {
    if (entries.length === 0) return;
    const next = (safeIndex + delta + entries.length) % entries.length;
    activeIndex = next;
    jumpToEntry(entries[next]);
  }

  function trackName(trackId: string): string {
    return studio.activeComp?.tracks.find((t) => t.track_id === trackId)?.name ?? trackId;
  }

  function kindSymbol(kind: string): string {
    if (kind === 'added') return '+';
    if (kind === 'removed') return '−';
    return '~';
  }

  function handleWindowKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && showDetails) {
      showDetails = false;
    }
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

{#if studioX7.diffReport?.hasActiveCheckpoint && diff && diff.totalChanges > 0}
  <div class="diff-bar">
    <div class="diff-left">
      <span class="diff-owner" title="Modifications proposées par l'assistant">
        {studioX7.diffReport.ownerLabel ?? 'Assistant'}
      </span>
      <span class="diff-counts">
        {#if diff.addedClips > 0}<span class="cnt-added">+{diff.addedClips}</span>{/if}
        {#if diff.modifiedClips > 0}<span class="cnt-mod">~{diff.modifiedClips}</span>{/if}
        {#if diff.removedClips > 0}<span class="cnt-rem">-{diff.removedClips}</span>{/if}
      </span>
    </div>

    <div class="diff-stepper">
      <button type="button" class="diff-step-btn" aria-label="Modification précédente" onclick={() => step(-1)}>← Précédent</button>
      <span class="diff-step-idx">{safeIndex + 1} / {entries.length}</span>
      <button type="button" class="diff-step-btn" aria-label="Modification suivante" onclick={() => step(1)}>Suivant →</button>
      {#if activeEntry}
        <button type="button" class="diff-step-preview" onclick={() => jumpToEntry(activeEntry)} title={activeEntry.label}>
          {activeEntry.label} · {formatTimecode(activeEntry.startUs, fps)}
        </button>
        <button
          type="button"
          class="diff-btn"
          disabled={studioX7.busy}
          title="Remettre ce clip dans son état d’avant l’agent"
          onclick={() => void studioX7.resolveDiff('revert', activeEntry.clipId)}
        >
          Réinitialiser ce clip
        </button>
      {/if}
    </div>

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
        aria-expanded={showDetails}
        onclick={() => (showDetails = !showDetails)}
      >
        Détails ({entries.length})
      </button>
    </div>

    {#if studioX7.lastError}
      <span class="diff-error">{studioX7.lastError}</span>
    {/if}

    {#if showDetails}
      <button
        type="button"
        class="diff-backdrop"
        aria-label="Fermer les détails"
        onclick={() => (showDetails = false)}
      ></button>
      <div class="diff-popover" role="dialog" aria-label="Détails des modifications">
        <div class="diff-pop-head">
          <div class="diff-filters">
            <button type="button" class="diff-filter" class:active={filterKind === 'all'} onclick={() => (filterKind = 'all')}>Tous</button>
            <button type="button" class="diff-filter" class:active={filterKind === 'added'} onclick={() => (filterKind = 'added')}>Ajoutés</button>
            <button type="button" class="diff-filter" class:active={filterKind === 'modified'} onclick={() => (filterKind = 'modified')}>Modifiés</button>
            <button type="button" class="diff-filter" class:active={filterKind === 'removed'} onclick={() => (filterKind = 'removed')}>Supprimés</button>
          </div>
          <button type="button" class="diff-close" aria-label="Fermer" onclick={() => (showDetails = false)}>×</button>
        </div>
        <ul class="diff-list">
          {#each filteredEntries as entry (entry.clipId + entry.changeKind)}
            <li class="diff-item">
              <button type="button" class="diff-jump" onclick={() => jumpToEntry(entry)}>
                <span class="diff-kind kind-{entry.changeKind}">{kindSymbol(entry.changeKind)}</span>
                <span class="diff-label">{entry.label}</span>
                <span class="diff-meta">{trackName(entry.trackId)} · {formatTimecode(entry.startUs, fps)}</span>
              </button>
              <button
                type="button"
                class="diff-btn diff-item-revert"
                disabled={studioX7.busy}
                onclick={() => void studioX7.resolveDiff('revert', entry.clipId)}
              >
                Annuler
              </button>
            </li>
          {/each}
        </ul>
      </div>
    {/if}
  </div>
{/if}

<style>
  .diff-bar {
    position: relative;
    z-index: 30;
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 32px;
    padding: 4px 10px;
    border-bottom: 1px solid var(--border-subtle);
    background: color-mix(in srgb, var(--accent) 8%, var(--bg-surface));
    color: var(--text-primary);
    font-size: 12px;
  }
  .diff-left {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
  }
  .diff-owner {
    padding: 1px 6px;
    border-radius: var(--radius-pill);
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    font-size: 11px;
    font-weight: 600;
  }
  .diff-counts {
    display: flex;
    align-items: center;
    gap: 5px;
    font-family: var(--font-mono, monospace);
    font-size: 11px;
    font-weight: 600;
  }
  .cnt-added { color: var(--success); }
  .cnt-mod { color: var(--accent); }
  .cnt-rem { color: var(--error); }

  .diff-stepper {
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
    flex: 1;
  }
  .diff-step-btn {
    height: 20px;
    padding: 0 7px;
    border-radius: var(--radius-sm, 4px);
    border: 1px solid var(--border-subtle);
    background: var(--bg-elevated);
    color: var(--text-primary);
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 11px;
    line-height: 1;
    white-space: nowrap;
  }
  .diff-step-idx {
    font-size: 11px;
    color: var(--text-secondary);
    white-space: nowrap;
  }
  .diff-step-preview {
    margin-left: 4px;
    background: transparent;
    border: none;
    color: var(--text-secondary);
    font-size: 11px;
    cursor: pointer;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 240px;
    text-align: left;
  }
  .diff-step-preview:hover { color: var(--text-primary); }

  .diff-actions {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
  }
  .diff-btn {
    padding: 3px 8px;
    border-radius: var(--radius-sm, 6px);
    border: 1px solid var(--border-subtle);
    background: var(--bg-elevated);
    color: var(--text-primary);
    font-size: 11px;
    cursor: pointer;
    white-space: nowrap;
  }
  .diff-keep { border-color: var(--success); color: var(--success); }
  .diff-revert { border-color: var(--error); color: var(--error); }
  .diff-error { color: var(--error); font-size: 11px; }

  .diff-backdrop {
    position: fixed;
    inset: 0;
    z-index: 44;
    background: transparent;
    border: 0;
    cursor: default;
  }
  .diff-popover {
    position: absolute;
    top: calc(100% + 4px);
    right: 10px;
    z-index: 45;
    width: min(560px, calc(100vw - 24px));
    max-height: min(360px, 52vh);
    display: flex;
    flex-direction: column;
    background: var(--bg-panel);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-panel);
    box-shadow: var(--shadow-popup);
    overflow: hidden;
  }
  .diff-pop-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 10px;
    border-bottom: 1px solid var(--border-subtle);
    background: var(--bg-surface);
  }
  .diff-filters { display: flex; gap: 4px; }
  .diff-filter {
    padding: 2px 8px;
    border-radius: var(--radius-pill);
    border: 1px solid transparent;
    background: transparent;
    color: var(--text-secondary);
    font-size: 11px;
    cursor: pointer;
  }
  .diff-filter.active {
    background: var(--bg-elevated);
    border-color: var(--border-subtle);
    color: var(--text-primary);
    font-weight: 600;
  }
  .diff-close {
    background: transparent;
    border: none;
    color: var(--text-secondary);
    font-size: 16px;
    line-height: 1;
    cursor: pointer;
    padding: 2px 6px;
  }
  .diff-list {
    list-style: none;
    margin: 0;
    padding: 6px;
    overflow-y: auto;
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .diff-item {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 6px;
    border-radius: var(--radius-sm, 4px);
  }
  .diff-item:hover { background: var(--bg-hover); }
  .diff-jump {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    background: transparent;
    border: none;
    color: var(--text-primary);
    font-size: 11.5px;
    cursor: pointer;
    text-align: left;
  }
  .diff-kind {
    width: 16px;
    height: 16px;
    border-radius: 4px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-weight: 700;
    font-size: 11px;
    flex-shrink: 0;
  }
  .kind-added { background: color-mix(in srgb, var(--success) 18%, transparent); color: var(--success); }
  .kind-modified { background: color-mix(in srgb, var(--accent) 18%, transparent); color: var(--accent); }
  .kind-removed { background: color-mix(in srgb, var(--error) 18%, transparent); color: var(--error); }
  .diff-label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .diff-meta {
    color: var(--text-muted);
    font-size: 11px;
    white-space: nowrap;
  }
  .diff-item-revert { opacity: 0.75; }
  .diff-item:hover .diff-item-revert { opacity: 1; }
</style>
