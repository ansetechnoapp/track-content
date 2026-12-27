<script lang="ts">
  import { untrack } from 'svelte';
  import Icon from '../../Icon.svelte';
  import { app } from '../../../lib/state.svelte';
  import { studio, type ExtendedComposition } from '../../../lib/studio.svelte';
  import { retentionRibbon } from '../../../lib/studio/retentionRibbon.svelte';
  import { TIMELINE_MAX_PX_PER_SEC, TIMELINE_MIN_PX_PER_SEC } from '../../../lib/studio/timelineViewport.svelte';
  import { tooltip } from '../../../lib/tooltip';
  import UnifiedTimelineToolbar from './UnifiedTimelineToolbar.svelte';

  let {
    comp,
    fps,
    pxPerSec = $bindable(),
    rhythmView = false,
    onLinkButton,
    zoomAtPlayhead,
    recenterOnPlayhead,
    fitZoom,
  }: {
    comp: ExtendedComposition | null;
    fps: number;
    pxPerSec: number;
    rhythmView?: boolean;
    onLinkButton: () => Promise<void>;
    zoomAtPlayhead: (factor: number) => void;
    recenterOnPlayhead: () => void;
    fitZoom: () => void;
  } = $props();

  $effect(() => {
    const projectId = app.activeProject.projectId;
    const compositionId = comp?.composition_id;
    if (compositionId) untrack(() => retentionRibbon.follow(projectId, compositionId));
  });
</script>

{#snippet rhythmIsland()}
  <button
    type="button"
    class="tl-tool-btn icon-only"
    class:active={studio.shareSelectionEnabled}
    disabled={!comp}
    use:tooltip={{
      label: 'Sélection de passages',
      detail: studio.shareSelectionEnabled
        ? 'Désactiver le mode · liste conservée'
        : 'Sélectionner des plages et clips à partager',
    }}
    onclick={() => studio.toggleShareSelection()}
  >
    <Icon name="shareSelection" size={13} />
  </button>
{/snippet}

<UnifiedTimelineToolbar
  {comp}
  {fps}
  zoomValue={pxPerSec}
  zoomMin={TIMELINE_MIN_PX_PER_SEC}
  zoomMax={TIMELINE_MAX_PX_PER_SEC}
  zoomLabel={`${Math.round(pxPerSec)} px/s`}
  onZoomChange={(next) => (pxPerSec = next)}
  onZoomCommit={recenterOnPlayhead}
  onZoomOut={() => zoomAtPlayhead(1 / 1.2)}
  onZoomIn={() => zoomAtPlayhead(1.2)}
  onFit={fitZoom}
  onSplit={() => void studio.splitAtPlayhead()}
  onDelete={() => void studio.deleteSelectedClip(false)}
  onLink={() => void onLinkButton()}
  showViewControls={true}
  contextualIsland={rhythmView ? rhythmIsland : undefined}
/>
