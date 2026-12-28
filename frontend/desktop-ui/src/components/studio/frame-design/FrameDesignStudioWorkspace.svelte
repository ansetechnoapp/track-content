<script lang="ts">
  import { onMount } from 'svelte';
  import { bridge } from '../../../lib/ipc';
  import { app } from '../../../lib/state.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { frameReview } from '../../../lib/frameReviewStore.svelte';
  import { frameDesign } from '../../../lib/frameDesignStore.svelte';
  import { formatTimecode, STUDIO_TOOLS } from './frameDesignHelpers';
  import FrameDesignLayersPanel from './FrameDesignLayersPanel.svelte';
  import FrameDesignCanvasStage from './FrameDesignCanvasStage.svelte';
  import FrameDesignInspectorPanel from './FrameDesignInspectorPanel.svelte';
  import '../../../styles/frame-design.css';

  let {
    onClose
  }: {
    onClose?: () => void;
  } = $props();

  onMount(() => {
    frameDesign.subscribeEvents();
    void frameDesign.loadProbe();
    void frameDesign.loadComponents();
    const pid = app.activeProject.projectId;
    void frameDesign.list(pid || undefined).then(() => {
      if (frameDesign.activeDoc) return;
      if (frameDesign.documents.length > 0) {
        const targetUs = studio.playheadUs;
        let closest = frameDesign.documents[0];
        let bestDiff = Math.abs((closest.timecodeUs ?? 0) - targetUs);
        for (const doc of frameDesign.documents) {
          const diff = Math.abs((doc.timecodeUs ?? 0) - targetUs);
          if (diff < bestDiff) {
            bestDiff = diff;
            closest = doc;
          }
        }
        void frameDesign.selectDocument(closest.docId);
      } else if (pid && studio.activeComp && !frameDesign.busy) {
        void frameDesign.openAtTimecode(pid, studio.activeCompId || 'main', studio.playheadUs / 1_000_000);
      }
    });
  });

  function captureCurrentInstant() {
    const pid = app.activeProject.projectId;
    if (!pid) return;
    void frameDesign.openAtTimecode(pid, studio.activeCompId || 'main', studio.playheadUs / 1_000_000);
  }

  async function sendToThumbnailStudio() {
    await frameDesign.inspectSingleComposite();
    frameReview.designMode = false;
    frameReview.thumbnailMode = true;
  }
</script>

<section class="fd-workspace">
  <header class="fd-toolbar">
    <span class="fd-pill accent">
      0 € · {frameDesign.probe?.geminiVisionFreeReady ? 'Gemini Free + Flow CEF' : 'Pur Rust + Flow CEF'}
    </span>

    {#if frameDesign.documents.length > 0}
      <select
        class="fd-btn"
        aria-label="Documents Frame & Design"
        value={frameDesign.activeDoc?.docId ?? ''}
        onchange={(e) => void frameDesign.selectDocument((e.currentTarget as HTMLSelectElement).value)}
      >
        {#each frameDesign.documents as doc (doc.docId)}
          <option value={doc.docId}>{doc.title} ({formatTimecode(doc.timecodeUs)})</option>
        {/each}
      </select>
    {/if}

    <button type="button" class="fd-btn" disabled={frameDesign.busy} onclick={captureCurrentInstant}>
      Capturer instant t courant ({formatTimecode(studio.playheadUs)})
    </button>

    <div class="fd-row" role="group" aria-label="Outils de retouche">
      {#each STUDIO_TOOLS as tool (tool.id)}
        <button
          type="button"
          class="fd-btn"
          class:primary={frameDesign.activeTool === tool.id && !frameDesign.parallaxPreview}
          onclick={() => {
            frameDesign.parallaxPreview = false;
            frameDesign.activeTool = tool.id;
          }}
        >
          {tool.label}
        </button>
      {/each}
    </div>

    <button
      type="button"
      class="fd-btn"
      class:primary={frameDesign.parallaxPreview}
      onclick={() => (frameDesign.parallaxPreview = !frameDesign.parallaxPreview)}
    >
      Aperçu Parallaxe 3D
    </button>

    <button
      type="button"
      class="fd-btn"
      disabled={!frameDesign.activeDoc || frameDesign.busy}
      onclick={() => void sendToThumbnailStudio()}
    >
      Miniature 1280×720
    </button>

    {#if onClose}
      <button type="button" class="fd-btn" style="margin-left:auto;" onclick={onClose}>
        Retour révision
      </button>
    {/if}
  </header>

  <div class="fd-grid">
    <FrameDesignLayersPanel />
    <FrameDesignCanvasStage />
    <FrameDesignInspectorPanel />
  </div>

  {#if frameDesign.showGridModal && frameDesign.lastGridReport}
    <div class="fd-modal-backdrop" role="presentation" onclick={() => (frameDesign.showGridModal = false)}>
      <div
        class="fd-modal"
        role="dialog"
        aria-modal="true"
        tabindex="-1"
        aria-label="Aperçu Grille Parallaxe 3 vues"
        onclick={(e) => e.stopPropagation()}
        onkeydown={(e) => e.key === 'Escape' && (frameDesign.showGridModal = false)}
      >
        <div class="fd-row" style="justify-content:space-between;">
          <strong>
            Grille Parallaxe 3 vues — {frameDesign.lastGridReport.overscanSafe ? 'Overscan OK' : 'Overscan insuffisant'}
            (bords exposés : {(frameDesign.lastGridReport.exposedBorderRatio * 100).toFixed(2)} %)
          </strong>
          <button type="button" class="fd-btn" onclick={() => (frameDesign.showGridModal = false)}>Fermer</button>
        </div>
        <img
          src={`${bridge.mediaUrl(frameDesign.lastGridReport.outputPath)}&rev=${frameDesign.activeDoc?.revision ?? 0}`}
          alt="Planche parallaxe 3 vues Gauche Centre Droite"
        />
      </div>
    </div>
  {/if}
</section>
