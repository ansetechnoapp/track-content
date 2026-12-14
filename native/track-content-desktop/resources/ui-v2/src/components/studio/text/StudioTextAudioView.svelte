<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from '../../Icon.svelte';
  import StudioPreviewStage from '../StudioPreviewStage.svelte';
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

  function startResize(edge: 'left' | 'right', event: MouseEvent): void {
    event.preventDefault();
    const startX = event.clientX;
    const startScript = widths.script;
    const startInspector = widths.inspector;
    const onMove = (ev: MouseEvent) => {
      const delta = ev.clientX - startX;
      if (edge === 'left') {
        textAudio.setColumnWidths(startScript + delta, textAudio.inspectorWidthOverride);
      } else {
        textAudio.setColumnWidths(textAudio.scriptWidthOverride, startInspector - delta);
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
      textAudio.setTimelineHeight(startHeight + (startY - ev.clientY));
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

<!-- svelte-ignore a11y_no_static_element_interactions a11y_no_noninteractive_element_interactions -->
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
          onmousedown={(event) => startResize('left', event)}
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
          onmousedown={(event) => startResize('right', event)}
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
      onmousedown={startTimelineResize}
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

<!-- Modale Guide Markdown d'un Skill -->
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
        <button class="icon-btn" onclick={() => (studio.skillGuideModal = null)}>
          <Icon name="close" size={14} />
        </button>
      </div>
      <pre class="skill-md mono">{studio.skillGuideModal.markdown_guide || studio.skillGuideModal.summary_fr}</pre>
      <div style="display:flex; justify-content:flex-end; gap:8px; margin-top:10px;">
        <button
          class="btn sm"
          onclick={() => {
            if (studio.skillGuideModal) void studio.copySkillPrompt(studio.skillGuideModal.id, 'text_motion');
          }}
        >
          Copier la consigne
        </button>
      </div>
    </div>
  </div>
{/if}

<!-- Modale Création / Édition Skill Texte & Motion -->
{#if studio.skillEditModal}
  <!-- svelte-ignore a11y_no_static_element_interactions a11y_click_events_have_key_events -->
  <div class="modal-scrim" onclick={() => (studio.skillEditModal = null)}>
    <!-- svelte-ignore a11y_no_static_element_interactions a11y_click_events_have_key_events -->
    <div class="modal-card" onclick={(e) => e.stopPropagation()}>
      <h2 style="margin:0 0 12px;">
        {studio.skillEditModal.mode === 'edit' ? 'Modifier le skill' : 'Nouveau skill Texte & Motion'}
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
                'text_motion',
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
