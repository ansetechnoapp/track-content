<script lang="ts">
  import { onMount } from 'svelte';
  import StudioPreviewStage from '../StudioPreviewStage.svelte';
  import AudioLeftPanel from './AudioLeftPanel.svelte';
  import AudioInspector from './AudioInspector.svelte';
  import AudioTimeline from './AudioTimeline.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { app } from '../../../lib/state.svelte';
  import ZoneLockShield from '../ZoneLockShield.svelte';

  const activeProjectId = $derived(app.activeProject.projectId);
  import {
    AUDIO_LAYOUT,
    audio,
    resolveAudioTimelineHeight,
    resolveAudioWidths,
  } from '../../../lib/audio.svelte';

  let rootEl = $state<HTMLElement | null>(null);
  let rootWidth = $state(1200);
  let rootHeight = $state(800);

  const widths = $derived(
    resolveAudioWidths(rootWidth, audio.leftWidthOverride, audio.inspectorWidthOverride),
  );
  const compact = $derived(widths.compact || !widths.columnsFit);
  const stacked = $derived(!widths.compact && !widths.columnsFit);
  const timelineHeight = $derived(
    resolveAudioTimelineHeight(rootHeight, audio.timelineHeightOverride),
  );

  onMount(() => {
    audio.init();
    if (studio.activeCompId) void audio.refresh();
  });

  let lastCompositionId = '';
  $effect(() => {
    const compositionId = studio.activeCompId;
    if (!compositionId || compositionId === lastCompositionId) return;
    lastCompositionId = compositionId;
    void audio.refresh();
  });

  // Mesure réelle : uniquement pendant la lecture de l'aperçu.
  $effect(() => {
    if (!studio.playing) {
      audio.stopPreviewMeter();
      return;
    }
    audio.startPreviewMeter(document.querySelector('.stage-viewport') ?? document);
    return () => audio.stopPreviewMeter();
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

  function startResize(edge: 'left' | 'right', event: MouseEvent): void {
    event.preventDefault();
    const startX = event.clientX;
    const startLeft = widths.left;
    const startInspector = widths.inspector;
    const onMove = (ev: MouseEvent) => {
      const delta = ev.clientX - startX;
      if (edge === 'left') {
        audio.setColumnWidths(startLeft + delta, audio.inspectorWidthOverride);
      } else {
        audio.setColumnWidths(audio.leftWidthOverride, startInspector - delta);
      }
    };
    const onUp = () => {
      window.removeEventListener('mousemove', onMove);
      window.removeEventListener('mouseup', onUp);
    };
    window.addEventListener('mousemove', onMove);
    window.addEventListener('mouseup', onUp);
  }

  function startTimelineResize(event: MouseEvent): void {
    event.preventDefault();
    const startY = event.clientY;
    const startHeight = timelineHeight;
    const onMove = (ev: MouseEvent) => {
      audio.setTimelineHeight(startHeight + (startY - ev.clientY));
    };
    const onUp = () => {
      window.removeEventListener('mousemove', onMove);
      window.removeEventListener('mouseup', onUp);
    };
    window.addEventListener('mousemove', onMove);
    window.addEventListener('mouseup', onUp);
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

    const selected = audio.selectedClip;
    const isCandidate = selected?.voiceover_generation?.status === 'candidate';
    if (event.key === 'Enter' && isCandidate) {
      event.preventDefault();
      void audio.candidateAction(selected.clip_id, 'validate');
      return;
    }
    if (
      (event.key === 'Delete' || event.key === 'Backspace') &&
      isCandidate &&
      audio.leftTab !== 'sources'
    ) {
      event.preventDefault();
      void audio.candidateAction(selected.clip_id, 'reject');
      return;
    }
    if (event.key === ' ') {
      event.preventDefault();
      studio.togglePlay();
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions a11y_no_noninteractive_element_interactions -->
<div class="studio-root aa-root" bind:this={rootEl} onkeydown={onKeydown} tabindex="-1">
  {#if compact}
    <div class="studio-compact-bar">
      {#each [
        { id: 'sources', label: 'Sources & Skills', tooltip: 'Sources, repères, skills et voix' },
        { id: 'preview', label: 'Aperçu', tooltip: 'Prévisualiser le montage' },
        { id: 'mixer', label: 'Mixage', tooltip: 'Console, mesures et attention' },
      ] as pane (pane.id)}
        <button
          class="btn xs"
          class:active={audio.compactPanel === pane.id}
          title={pane.tooltip}
          onclick={() =>
            (audio.compactPanel = pane.id as 'sources' | 'preview' | 'mixer')}
        >
          {pane.label}
        </button>
      {/each}
    </div>
  {/if}

  <div
    class="aa-top"
    class:aa-stack={stacked}
    style={stacked
      ? ''
      : `grid-template-columns:${compact ? 'minmax(0, 1fr)' : `${widths.left}px minmax(220px, 1fr) ${widths.inspector}px`};`}
  >
    <section
      class="studio-island aa-island-left"
      class:studio-col-hidden={compact && audio.compactPanel !== 'sources'}
    >
      <AudioLeftPanel />
      <ZoneLockShield
        projectId={activeProjectId}
        scope="audio_voice_queue"
        resourceId={activeProjectId || '*'}
        zoneLabel="File audio"
      />
      {#if !stacked}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          class="col-resizer right"
          title="Glisser pour redimensionner · Double-clic pour réinitialiser"
          onmousedown={(event) => startResize('left', event)}
          ondblclick={() => audio.setColumnWidths(null, audio.inspectorWidthOverride)}
        ></div>
      {/if}
    </section>

    <section
      class="studio-island aa-island-preview"
      class:studio-col-hidden={compact && audio.compactPanel !== 'preview'}
    >
      <StudioPreviewStage />
    </section>

    <section
      class="studio-island aa-island-inspector"
      class:studio-col-hidden={compact && audio.compactPanel !== 'mixer'}
    >
      {#if !stacked}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          class="col-resizer left"
          title="Glisser pour redimensionner · Double-clic pour réinitialiser"
          onmousedown={(event) => startResize('right', event)}
          ondblclick={() => audio.setColumnWidths(audio.leftWidthOverride, null)}
        ></div>
      {/if}
      <AudioInspector />
      <ZoneLockShield
        projectId={activeProjectId}
        scope="timeline_all"
        resourceId={studio.activeCompId || '*'}
        zoneLabel="Mixage"
      />
    </section>
  </div>

  {#if !stacked}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="row-resizer"
      title="Glisser pour redimensionner la timeline · Double-clic pour réinitialiser"
      onmousedown={startTimelineResize}
      ondblclick={() => audio.setTimelineHeight(null)}
    ></div>
  {/if}

  <div class="aa-timeline" style="position:relative; height:{stacked ? AUDIO_LAYOUT.timelineDefault : timelineHeight}px;">
    <AudioTimeline />
    <ZoneLockShield
      projectId={activeProjectId}
      scope="timeline_all"
      resourceId={studio.activeCompId || '*'}
      zoneLabel="Timeline Audio"
    />
  </div>
</div>

{#if studio.skillGuideModal}
  <!-- svelte-ignore a11y_no_static_element_interactions a11y_click_events_have_key_events -->
  <div class="modal-scrim" onclick={() => (studio.skillGuideModal = null)}>
    <!-- svelte-ignore a11y_no_static_element_interactions a11y_click_events_have_key_events -->
    <div class="modal-card wide" onclick={(e) => e.stopPropagation()}>
      <div style="display:flex; justify-content:space-between; align-items:center; margin-bottom:10px;">
        <div>
          <div class="panel-eyebrow">{studio.skillGuideModal.category_fr}</div>
          <h2 style="margin:2px 0 0;">{studio.skillGuideModal.name_fr}</h2>
        </div>
        <button class="icon-btn" onclick={() => (studio.skillGuideModal = null)}>✕</button>
      </div>
      <pre class="skill-md mono">{studio.skillGuideModal.markdown_guide ||
          studio.skillGuideModal.summary_fr}</pre>
      <div style="display:flex; justify-content:flex-end; gap:8px; margin-top:10px;">
        <button
          class="btn sm"
          onclick={() => {
            if (studio.skillGuideModal)
              void studio.copySkillPrompt(studio.skillGuideModal.id, 'audio');
          }}
        >
          Copier la consigne
        </button>
      </div>
    </div>
  </div>
{/if}

{#if studio.skillEditModal}
  <!-- svelte-ignore a11y_no_static_element_interactions a11y_click_events_have_key_events -->
  <div class="modal-scrim" onclick={() => (studio.skillEditModal = null)}>
    <!-- svelte-ignore a11y_no_static_element_interactions a11y_click_events_have_key_events -->
    <div class="modal-card" onclick={(e) => e.stopPropagation()}>
      <h2 style="margin:0 0 12px;">
        {studio.skillEditModal.mode === 'edit'
          ? 'Modifier le skill'
          : 'Nouveau skill Audio & Voix'}
      </h2>
      <div style="display:flex; flex-direction:column; gap:8px;">
        <input class="text-input" placeholder="Nom français" bind:value={studio.skillEditModal.item.name_fr} />
        <input class="text-input" placeholder="Catégorie" bind:value={studio.skillEditModal.item.category_fr} />
        <input class="text-input" placeholder="Résumé court" bind:value={studio.skillEditModal.item.summary_fr} />
        <textarea class="text-area" rows="3" placeholder="Modèle de consigne agent…" bind:value={studio.skillEditModal.item.prompt_template_fr}></textarea>
        <textarea class="text-area mono" rows="5" placeholder="Guide Markdown…" bind:value={studio.skillEditModal.item.markdown_guide}></textarea>
      </div>
      <div style="display:flex; justify-content:flex-end; gap:8px; margin-top:14px;">
        <button class="btn sm" onclick={() => (studio.skillEditModal = null)}>Annuler</button>
        <button
          class="btn sm primary"
          onclick={() => {
            if (studio.skillEditModal) {
              void studio.saveSkill(
                studio.skillEditModal.item,
                studio.skillEditModal.mode === 'edit',
                'audio',
              );
            }
          }}
        >
          Enregistrer
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .aa-root {
    display: flex;
    flex-direction: column;
    min-height: 0;
    outline: none;
  }
  .aa-top {
    display: grid;
    flex: 1 1 auto;
    min-height: 0;
    gap: 0;
  }
  .aa-top.aa-stack {
    display: flex;
    flex-direction: column;
    overflow: auto;
  }
  .aa-top.aa-stack .studio-island {
    min-height: 280px;
    flex: 0 0 auto;
  }
  .aa-island-left,
  .aa-island-inspector {
    position: relative;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .aa-island-preview {
    min-width: 220px;
    min-height: 0;
    overflow: hidden;
  }
  .aa-timeline {
    flex: 0 0 auto;
    min-height: 188px;
    border-radius: var(--radius-panel);
    overflow: visible;
    display: flex;
    flex-direction: column;
  }
  .skill-md {
    max-height: 320px;
    overflow: auto;
    background: var(--bg-app);
    border-radius: 8px;
    padding: 10px;
    margin: 0;
    font-size: 11.5px;
    white-space: pre-wrap;
  }
</style>
