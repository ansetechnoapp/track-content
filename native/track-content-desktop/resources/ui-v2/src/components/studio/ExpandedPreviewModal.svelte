<script lang="ts">
  import StudioPreviewStage from './StudioPreviewStage.svelte';
  import { studio } from '../../lib/studio.svelte';
</script>

{#if studio.expandedPreviewOpen}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div class="modal-scrim" onclick={() => (studio.expandedPreviewOpen = false)}>
    <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
    <div class="expanded-preview-card" onclick={(e) => e.stopPropagation()}>
      <StudioPreviewStage expandedMode={true} />
    </div>
  </div>
{/if}
