<script lang="ts">
  import AgentActivityList from '../AgentActivityList.svelte';
  import { studioLiveSync } from '../../../lib/studioLiveSync.svelte';

  let { narrow = false }: { narrow?: boolean } = $props();
  let open = $state(false);
  const count = $derived(studioLiveSync.projectActivity.length);
</script>

{#if count > 0}
  <div class="stage-pop-anchor">
    <button
      type="button"
      class="stage-follow-btn"
      class:active={open}
      aria-expanded={open}
      aria-label={`Activité des agents (${count})`}
      title="Dernières modifications des agents"
      onclick={() => (open = !open)}
    >
      {narrow ? `⚡ ${count}` : `⚡ Activité (${count})`}
    </button>
    {#if open}
      <button type="button" class="popover-backdrop" aria-label="Fermer" onclick={() => (open = false)}></button>
      <div class="stage-dropdown stage-dropdown-right activity-pop">
        <AgentActivityList onOpened={() => (open = false)} />
      </div>
    {/if}
  </div>
{/if}

<style>
  .activity-pop {
    width: 320px;
    max-height: 320px;
    overflow-y: auto;
  }
</style>
