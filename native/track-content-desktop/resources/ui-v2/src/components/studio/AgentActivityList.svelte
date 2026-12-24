<script lang="ts">
  import { studio } from '../../lib/studio.svelte';
  import { studioLiveSync, type StudioAgentActivity } from '../../lib/studioLiveSync.svelte';
  import { formatTimecode } from '../../lib/studio/studioHelpers';

  let { limit = 20, onOpened }: { limit?: number; onOpened?: () => void } = $props();

  const items = $derived(studioLiveSync.projectActivity.slice(0, limit));
  const fps = $derived(
    studio.activeComp?.fps_num && studio.activeComp?.fps_den
      ? studio.activeComp.fps_num / studio.activeComp.fps_den
      : 30,
  );
  const clock = new Intl.DateTimeFormat('fr-FR', { hour: '2-digit', minute: '2-digit' });

  function chronologyName(id: string): string {
    return studio.compositions.find((c) => c.composition_id === id)?.name ?? '';
  }

  async function open(item: StudioAgentActivity): Promise<void> {
    await studioLiveSync.openActivity(item);
    onOpened?.();
  }
</script>

<ul class="activity-list" data-testid="agent-activity-list">
  {#each items as item (item.id)}
    <li>
      <button type="button" class="activity-item" onclick={() => void open(item)}>
        <span class="activity-top">
          <span class="activity-agent">{item.agentLabel}</span>
          <span class="activity-meta">
            {clock.format(item.atMs)}{item.focusTimecodeUs !== null
              ? ` · ${formatTimecode(item.focusTimecodeUs, fps)}`
              : ''}
          </span>
        </span>
        <span class="activity-summary">{item.summary}</span>
        {#if item.compositionId !== studio.activeComp?.composition_id && chronologyName(item.compositionId)}
          <span class="activity-meta">{chronologyName(item.compositionId)}</span>
        {/if}
      </button>
    </li>
  {/each}
</ul>

<style>
  .activity-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .activity-item {
    display: flex;
    flex-direction: column;
    gap: 2px;
    width: 100%;
    padding: 6px 8px;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-primary);
    font: inherit;
    font-size: 11.5px;
    text-align: left;
    cursor: pointer;
  }
  .activity-item:hover { background: var(--bg-hover); }
  .activity-top {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 8px;
  }
  .activity-agent { color: var(--accent); font-weight: 600; }
  .activity-meta {
    color: var(--text-muted);
    font-size: 10.5px;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .activity-summary { overflow-wrap: anywhere; }
</style>
