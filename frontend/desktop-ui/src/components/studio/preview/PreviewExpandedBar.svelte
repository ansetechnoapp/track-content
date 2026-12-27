<script lang="ts">
  import Icon from '../../Icon.svelte';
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
  <div class="expanded-bar-left">
    <button type="button" class="btn sm" onclick={() => (studio.expandedPreviewOpen = false)}>
      ← Retour
    </button>
    <span class="expanded-bar-title" title={studio.activeComp?.name ?? 'Montage'}>
      Aperçu agrandi — {studio.activeComp?.name ?? 'Montage'}
    </span>
  </div>

  <div class="expanded-bar-center">
    <button type="button" class="btn xs" onclick={() => studio.stepFrame(-1)} title="Image précédente (←)">
      −1 img
    </button>
    <button type="button" class="btn xs" onclick={() => studio.stepFrame(1)} title="Image suivante (→)">
      +1 img
    </button>
    <input
      class="text-input mono"
      style="width:86px; height:24px; font-variant-numeric:tabular-nums;"
      type="number"
      aria-label="Position en secondes"
      step={Number((1 / fps).toFixed(4))}
      min="0"
      max={studio.durationUs / 1_000_000}
      value={(studio.playheadUs / 1_000_000).toFixed(3)}
      onchange={(e) => studio.seek(Number(e.currentTarget.value) * 1_000_000)}
    />
    <button
      type="button"
      class="btn xs"
      disabled={!hasComp}
      title="Couper au curseur (Ctrl+B)"
      onclick={() => void studio.splitAtPlayhead()}
    >
      Couper
    </button>
    <button
      type="button"
      class="btn xs"
      disabled={studio.undoStack.length === 0}
      title="Annuler (Ctrl+Z)"
      onclick={() => void studio.undo()}
    >
      Annuler
    </button>
  </div>

  <div class="expanded-bar-right">
    <button
      type="button"
      class="icon-btn"
      title="Fermer l’aperçu agrandi (Échap)"
      aria-label="Fermer l’aperçu agrandi"
      onclick={() => (studio.expandedPreviewOpen = false)}
    >
      <Icon name="close" size={14} />
    </button>
  </div>
</div>
