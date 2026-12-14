<script lang="ts">
  import { studio } from '../../../lib/studio.svelte';

  let {
    fps,
    hasComp,
  }: {
    fps: number;
    hasComp: boolean;
  } = $props();
</script>

<div class="expanded-controls-bar">
  <button type="button" class="btn sm" onclick={() => (studio.expandedPreviewOpen = false)}>
    Retour au montage
  </button>
  <button type="button" class="btn xs" onclick={() => studio.stepFrame(-1)}>−1 image</button>
  <button type="button" class="btn xs" onclick={() => studio.stepFrame(1)}>+1 image</button>
  <input
    class="text-input mono"
    style="width:88px; height:24px;"
    type="number"
    aria-label="Position en secondes"
    step={Number((1 / fps).toFixed(4))}
    min="0"
    max={studio.durationUs / 1_000_000}
    value={(studio.playheadUs / 1_000_000).toFixed(3)}
    onchange={(e) => studio.seek(Number(e.currentTarget.value) * 1_000_000)}
  />
  <button type="button" class="btn xs" disabled={!hasComp} onclick={() => void studio.splitAtPlayhead()}>
    Couper au curseur
  </button>
  <button
    type="button"
    class="btn xs"
    disabled={studio.undoStack.length === 0}
    onclick={() => void studio.undo()}
  >
    Annuler
  </button>
</div>
