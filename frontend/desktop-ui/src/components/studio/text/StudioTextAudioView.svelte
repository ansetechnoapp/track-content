<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import StudioPreviewStage from '../StudioPreviewStage.svelte';
  import StudioSkillModals from '../StudioSkillModals.svelte';
  import TextAudioInspector from './TextAudioInspector.svelte';
  import TextAudioLeftPanel from './TextAudioLeftPanel.svelte';
  import TextAudioTimeline from './TextAudioTimeline.svelte';
  import ProposalTimelineRow from './ProposalTimelineRow.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { app } from '../../../lib/state.svelte';
  import ZoneLockShield from '../ZoneLockShield.svelte';
  import {
    TEXT_AUDIO_LAYOUT,
    resolveTextAudioWidths,
    resolveTimelineHeight,
    textAudio,
  } from '../../../lib/textAudio.svelte';

  let rootEl = $state<HTMLElement | null>(null);
  let rootWidth = $state(1200);
  let rootHeight = $state(800);

  const scriptMin = $derived(
    textAudio.leftTab === 'skills' || textAudio.leftTab === 'text'
      ? TEXT_AUDIO_LAYOUT.scriptMinWithSkills
      : TEXT_AUDIO_LAYOUT.scriptMin,
  );
  const widths = $derived(
    resolveTextAudioWidths(
      rootWidth,
      scriptMin,
      textAudio.scriptWidthOverride,
      textAudio.inspectorWidthOverride,
    ),
  );
  const stacked = $derived(!widths.columnsFit && !widths.compact);
  const timelineHeight = $derived(
    resolveTimelineHeight(rootHeight, textAudio.timelineHeightOverride),
  );

  onMount(() => {
    textAudio.init();
    if (studio.activeCompId) void textAudio.refresh();
  });

  let lastCompositionId = '';
  $effect(() => {
    const compositionId = studio.activeCompId;
    if (!compositionId || compositionId === lastCompositionId) return;
    lastCompositionId = compositionId;
    void textAudio.refresh();
  });

  $effect(() => {
    if (!rootEl) return;
    const observer = new ResizeObserver((entries) => {
      const rect = entries[0]?.contentRect;
      if (!rect) return;
      if (rect.width > 0) rootWidth = rect.width;
      if (rect.height > 0) rootHeight = rect.height;
    });
    observer.observe(rootEl);
    return () => observer.disconnect();
  });

  onDestroy(() => {
    void textAudio.flushScriptDraft();
  });

  function startResize(edge: 'left' | 'right', event: PointerEvent): void {
    if (event.button !== 0) return;
    event.preventDefault();
    const handleEl = event.currentTarget as HTMLElement | null;
    try {
      handleEl?.setPointerCapture(event.pointerId);
    } catch {
      // ignore if capture is unavailable
    }
    const startX = event.clientX;
    const startScript = widths.script;
    const startInspector = widths.inspector;
    const onMove = (ev: PointerEvent) => {
      const delta = ev.clientX - startX;
      if (edge === 'left') {
        textAudio.setColumnWidths(startScript + delta, textAudio.inspectorWidthOverride);
      } else {
        textAudio.setColumnWidths(textAudio.scriptWidthOverride, startInspector - delta);
      }
    };
    const cleanup = () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', cleanup);
      window.removeEventListener('pointercancel', cleanup);
      window.removeEventListener('blur', cleanup);
    };
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', cleanup);
    window.addEventListener('pointercancel', cleanup);
    window.addEventListener('blur', cleanup);
  }

  function startTimelineResize(event: PointerEvent): void {
    if (event.button !== 0) return;
    event.preventDefault();
    const handleEl = event.currentTarget as HTMLElement | null;
    try {
      handleEl?.setPointerCapture(event.pointerId);
    } catch {
      // ignore if capture is unavailable
    }
    const startY = event.clientY;
    const startHeight = timelineHeight;
    const onMove = (ev: PointerEvent) => {
      textAudio.setTimelineHeight(startHeight + (startY - ev.clientY));
    };
    const cleanup = () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', cleanup);
      window.removeEventListener('pointercancel', cleanup);
      window.removeEventListener('blur', cleanup);
    };
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', cleanup);
    window.addEventListener('pointercancel', cleanup);
    window.addEventListener('blur', cleanup);
  }

  function onKeydown(event: KeyboardEvent): void {
    const target = event.target as HTMLElement | null;
    const editable =
      !!target &&
      (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.isContentEditable);
    const mod = event.ctrlKey || event.metaKey;
    const key = event.key.toLowerCase();
    if (mod && key === 'z') {
      event.preventDefault();
      if (event.shiftKey) void studio.redo();
      else void studio.undo();
      return;
    }
    if (mod && key === 'y') {
      event.preventDefault();
      void studio.redo();
      return;
    }
    if (editable) return;
    if (key === 's' && !mod) {
      event.preventDefault();
      void textAudio.splitSelectedPassage();
      return;
    }
    if (event.key === 'Delete' || event.key === 'Backspace') {
      event.preventDefault();
      if (textAudio.selectedPassageId) void textAudio.deleteSelectedPassage();
      else void studio.deleteSelectedClip();
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions, a11y_no_noninteractive_element_interactions -->
<div class="studio-root ta-root" bind:this={rootEl} onkeydown={onKeydown} tabindex="-1">
  {#if widths.compact}
    <div class="studio-compact-bar">
      {#each [
        { id: 'script', label: 'Script', tooltip: 'Script, passages et revue' },
        { id: 'preview', label: 'Aperçu', tooltip: 'Prévisualiser le montage' },
        { id: 'inspector', label: 'Inspecteur', tooltip: 'Texte, mouvement et revue' },
      ] as pane (pane.id)}
        <button
          class="btn xs"
          class:active={textAudio.compactPane === pane.id}
          title={pane.tooltip}
          onclick={() => (textAudio.compactPane = pane.id as 'script' | 'preview' | 'inspector')}
        >
          {pane.label}
        </button>
      {/each}
    </div>
  {/if}

  <div
    class="ta-top"
    class:ta-stack={stacked}
    style={stacked
      ? ''
      : `grid-template-columns:${widths.compact ? 'minmax(0, 1fr)' : `${widths.script}px minmax(220px, 1fr) ${widths.inspector}px`};`}
  >
    <section
      class="studio-island ta-island-script"
      class:studio-col-hidden={widths.compact && textAudio.compactPane !== 'script'}
    >
      <TextAudioLeftPanel />
      <ZoneLockShield
        projectId={app.activeProject.projectId}
        scope="script"
        resourceId={app.activeProject.projectId || '*'}
        zoneLabel="Script"
      />
      {#if !stacked}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          class="col-resizer right"
          title="Glisser pour redimensionner · Double-clic pour réinitialiser"
          onpointerdown={(event) => startResize('left', event)}
          ondblclick={() => textAudio.setColumnWidths(null, textAudio.inspectorWidthOverride)}
        ></div>
      {/if}
    </section>

    <section
      class="studio-island ta-island-preview"
      class:studio-col-hidden={widths.compact && textAudio.compactPane !== 'preview'}
    >
      <StudioPreviewStage />
    </section>

    <section
      class="studio-island ta-island-inspector"
      class:studio-col-hidden={widths.compact && textAudio.compactPane !== 'inspector'}
    >
      {#if !stacked}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          class="col-resizer left"
          title="Glisser pour redimensionner · Double-clic pour réinitialiser"
          onpointerdown={(event) => startResize('right', event)}
          ondblclick={() => textAudio.setColumnWidths(textAudio.scriptWidthOverride, null)}
        ></div>
      {/if}
      <TextAudioInspector />
      <ZoneLockShield
        projectId={app.activeProject.projectId}
        scope="timeline_all"
        resourceId={studio.activeCompId || '*'}
        zoneLabel="Inspecteur Texte"
      />
    </section>
  </div>

  {#if !stacked}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="row-resizer"
      title="Glisser pour redimensionner la timeline · Double-clic pour réinitialiser"
      onpointerdown={startTimelineResize}
      ondblclick={() => textAudio.setTimelineHeight(null)}
    ></div>
  {/if}

  {#if textAudio.catalog}
    <ProposalTimelineRow />
  {/if}

  <div class="ta-timeline" style="position:relative; height:{stacked ? 320 : timelineHeight}px;">
    <TextAudioTimeline />
    <ZoneLockShield
      projectId={app.activeProject.projectId}
      scope="timeline_all"
      resourceId={studio.activeCompId || '*'}
      zoneLabel="Timeline Texte"
    />
  </div>
</div>

<StudioSkillModals section="text_motion" />

<style>
  .ta-root {
    display: flex;
    flex-direction: column;
    min-height: 0;
    outline: none;
  }
  .ta-top {
    display: grid;
    flex: 1 1 auto;
    min-height: 0;
    gap: 0;
  }
  .ta-top.ta-stack {
    display: flex;
    flex-direction: column;
    overflow: auto;
  }
  .ta-top.ta-stack .studio-island {
    min-height: 280px;
    flex: 0 0 auto;
  }
  .ta-island-script,
  .ta-island-inspector {
    position: relative;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .ta-island-preview {
    min-width: 220px;
    min-height: 0;
    overflow: hidden;
  }
  .ta-timeline {
    flex: 0 0 auto;
    min-height: 248px;
    border-radius: var(--radius-panel);
    overflow: visible;
    display: flex;
    flex-direction: column;
  }
</style>
