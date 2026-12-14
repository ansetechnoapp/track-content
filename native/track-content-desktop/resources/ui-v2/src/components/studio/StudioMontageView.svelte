<script lang="ts">
  import Icon from '../Icon.svelte';
  import AsyncView from '../AsyncView.svelte';
  import TabMedia from './TabMedia.svelte';
  import StudioPreviewStage from './StudioPreviewStage.svelte';
  import StudioInspector from './StudioInspector.svelte';
  import StudioTimelineStrip from './StudioTimelineStrip.svelte';
  import ZoneLockShield from './ZoneLockShield.svelte';
  import {
    COMPOSITION_COMPACT_PANES,
    COMPOSITION_LIBRARY_TAB,
    COMPOSITION_PANELS,
    COMPOSITION_TAB_TOOLTIPS,
    libraryTabTooltip,
    resolveMontageWidths,
    resolveTimelineHeight,
    resolveTimelineViewWidths,
    TIMELINE_VIEW_LAYOUT,
  } from '../../lib/catalog';
  import { app } from '../../lib/state.svelte';
  import { studio } from '../../lib/studio.svelte';
  import { tooltip } from '../../lib/tooltip';
  import { workspaceHub } from '../../lib/workspaceHub.svelte';

  const loadTabSequences = () => import('./TabSequences.svelte');
  const loadTabText = () => import('./TabText.svelte');
  const loadTabSkills = () => import('./TabSkills.svelte');
  const loadTabEffects = () => import('./TabEffects.svelte');
  const loadTabTemplate = () => import('./TabTemplate.svelte');
  const loadRhythmGeneratorPanel = () => import('./rhythm/RhythmGeneratorPanel.svelte');

  let { mode = 'montage' }: { mode?: 'montage' | 'timeline' | 'rhythm' } = $props();
  const activeProjectId = $derived(app.activeProject.projectId);
  const projectChannel = $derived(
    activeProjectId ? workspaceHub.channelForProject(activeProjectId) : null
  );
  const channelMismatch = $derived(
    Boolean(
      activeProjectId &&
      workspaceHub.activeChannel &&
      !workspaceHub.projectBelongsToActiveChannel(activeProjectId)
    )
  );
  let rootEl = $state<HTMLElement | null>(null);
  let rootWidth = $state(1200);
  let rootHeight = $state(900);
  let timelineResize = $state<{ startY: number; startHeight: number } | null>(null);
  let compactPane = $state('preview');
  const timelineView = $derived(mode === 'timeline');
  const rhythmView = $derived(mode === 'rhythm');

  const projectAvailable = $derived((studio.data?.projectId ?? '').trim() !== '');
  const visibleTabs = $derived<string[]>([...COMPOSITION_PANELS]);
  const compact = $derived(rootWidth < 980);
  const widths = $derived.by(() =>
    timelineView
      ? resolveTimelineViewWidths(
          rootWidth,
          studio.timelineWorkspaceOpen,
          studio.timelineInspectorOpen,
          studio.timelineWorkspaceWidthOverride,
          studio.timelineInspectorWidthOverride,
        )
      : resolveMontageWidths(rootWidth, studio.mediaWidthOverride, studio.inspectorWidthOverride),
  );
  const timelineHeightPx = $derived(
    resolveTimelineHeight(
      rootHeight,
      studio.timelineHeightOverride,
      timelineView ? 'timeline' : 'montage',
    ),
  );
  const showWorkspacePanel = $derived(
    !timelineView ||
      (compact
        ? compactPane !== 'preview' && compactPane !== 'inspector'
        : studio.timelineWorkspaceOpen),
  );
  const showPreviewPanel = $derived(!timelineView || !compact || compactPane === 'preview');
  const showInspectorPanel = $derived(
    !timelineView ||
      (compact ? compactPane === 'inspector' : studio.timelineInspectorOpen),
  );
  const gridColumns = $derived.by(() => {
    if (compact) return 'minmax(0, 1fr)';
    if (!timelineView) return `${widths.media}px minmax(220px, 1fr) ${widths.inspector}px`;
    const columns: string[] = [];
    if (studio.timelineWorkspaceOpen) columns.push(`${widths.media}px`);
    columns.push(`minmax(${TIMELINE_VIEW_LAYOUT.previewMin}px, 1fr)`);
    if (studio.timelineInspectorOpen) columns.push(`${widths.inspector}px`);
    return columns.join(' ');
  });

  $effect(() => {
    if (!rootEl) return;
    const observer = new ResizeObserver((entries) => {
      const width = entries[0]?.contentRect.width;
      const height = entries[0]?.contentRect.height;
      if (width && width > 0) rootWidth = width;
      if (height && height > 0) rootHeight = height;
    });
    observer.observe(rootEl);
    return () => observer.disconnect();
  });

  function tabTooltip(tab: string): string {
    return COMPOSITION_TAB_TOOLTIPS[tab] ?? '';
  }

  function selectCompactPane(id: string): void {
    compactPane = id;
    const pane = COMPOSITION_COMPACT_PANES.find((candidate) => candidate.id === id);
    if (pane?.panel) studio.setLeftTab(pane.panel);
  }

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
    const startMedia = widths.media;
    const startInspector = widths.inspector;
    const onMove = (ev: PointerEvent) => {
      const delta = ev.clientX - startX;
      if (edge === 'left') {
        if (timelineView) {
          studio.setTimelinePanelWidths(
            startMedia + delta,
            studio.timelineInspectorWidthOverride,
          );
        } else {
          studio.setColumnWidths(startMedia + delta, studio.inspectorWidthOverride);
        }
      } else {
        if (timelineView) {
          studio.setTimelinePanelWidths(
            studio.timelineWorkspaceWidthOverride,
            startInspector - delta,
          );
        } else {
          studio.setColumnWidths(studio.mediaWidthOverride, startInspector - delta);
        }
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
    try {
      (event.currentTarget as HTMLElement | null)?.setPointerCapture(event.pointerId);
    } catch {
      // ignore
    }
    timelineResize = { startY: event.clientY, startHeight: timelineHeightPx };
  }

  function moveTimelineResize(event: PointerEvent): void {
    if (!timelineResize) return;
    const delta = timelineResize.startY - event.clientY;
    studio.setTimelineHeightOverride(timelineResize.startHeight + delta);
  }

  function stopTimelineResize(): void {
    timelineResize = null;
  }

  function resizeTimelineByKeyboard(event: KeyboardEvent): void {
    const delta = event.key === 'ArrowUp' ? 16 : event.key === 'ArrowDown' ? -16 : 0;
    if (delta === 0) return;
    event.preventDefault();
    studio.setTimelineHeightOverride(timelineHeightPx + delta);
  }
</script>

<svelte:window
  onpointermove={moveTimelineResize}
  onpointerup={stopTimelineResize}
  onpointercancel={stopTimelineResize}
  onblur={stopTimelineResize}
/>

<div class="studio-root" bind:this={rootEl}>
  {#if channelMismatch && workspaceHub.activeChannel}
    <div class="niche-guard-banner" role="status">
      <span class="niche-guard-text">
        Discordance : ce projet appartient à <strong>{projectChannel?.name ?? 'une autre niche'}</strong>
        (niche active : <strong>{workspaceHub.activeChannel.name}</strong>).
      </span>
      <div class="niche-guard-actions">
        {#if projectChannel}
          <button
            type="button"
            class="niche-guard-btn"
            disabled={workspaceHub.loading}
            onclick={() => void workspaceHub.activateChannel(projectChannel.channelId)}
          >
            Basculer sur la chaîne du projet
          </button>
        {/if}
        <button
          type="button"
          class="niche-guard-btn primary"
          disabled={workspaceHub.loading}
          onclick={() => void workspaceHub.assignProject(activeProjectId, workspaceHub.activeChannel!.channelId)}
        >
          Rattacher ce projet à la niche active
        </button>
      </div>
    </div>
  {/if}
  {#if compact}
    <div class="studio-compact-bar">
      {#each (rhythmView
        ? [
            { id: 'generators', label: 'Générateurs', tooltip: 'Habillage B-roll · Teaser · Séquenceur', panel: undefined },
            { id: 'preview', label: 'Aperçu', tooltip: 'Prévisualiser le montage', panel: undefined },
            { id: 'inspector', label: 'Inspecteur', tooltip: 'Modifier les propriétés de la sélection', panel: undefined },
          ]
        : COMPOSITION_COMPACT_PANES) as pane (pane.id)}
        <button
          class="btn xs"
          class:active={compactPane === pane.id}
          title={pane.tooltip}
          onclick={() => selectCompactPane(pane.id)}
        >
          {pane.label}
        </button>
        {#if pane.id === 'media' && projectAvailable}
          <button
            class="btn xs"
            class:active={studio.libraryDrawerOpen}
            title={libraryTabTooltip(studio.libraryDrawerOpen)}
            onclick={() => studio.setLeftTab(COMPOSITION_LIBRARY_TAB)}
          >
            Bibliothèque
          </button>
        {/if}
      {/each}
    </div>
  {/if}

  <div
    class="studio-top-split"
    class:timeline-view={timelineView}
    class:compact-layout={compact}
    style="grid-template-columns:{gridColumns};"
  >
    {#if showWorkspacePanel}
      <section
        class="studio-island"
        class:studio-col-hidden={compact && !timelineView && compactPane !== 'media' && compactPane !== 'text' && compactPane !== 'skills' && compactPane !== 'effects' && compactPane !== 'template' && compactPane !== 'generators' && compactPane !== 'sequences'}
      >
        {#if !compact && !timelineView && !rhythmView}
          <div class="studio-tabbar">
            {#each visibleTabs as tab (tab)}
              {#if tab === 'Séquences'}
                <span class="studio-tab-sep" aria-hidden="true"></span>
              {/if}
              <button
                type="button"
                class="studio-tab"
                class:active={!studio.libraryDrawerOpen && studio.leftTab === tab}
                use:tooltip={tabTooltip(tab)}
                onclick={() => studio.setLeftTab(tab)}
              >
                {tab}
              </button>
            {/each}
            {#if !app.sidebarOpen && projectAvailable}
              <button
                type="button"
                class="icon-btn studio-tabbar-lib-btn"
                class:active={studio.libraryDrawerOpen}
                use:tooltip={libraryTabTooltip(studio.libraryDrawerOpen)}
                onclick={() => studio.setLeftTab(COMPOSITION_LIBRARY_TAB)}
              >
                <Icon name="bookmark" size={13} />
              </button>
            {/if}
          </div>
        {/if}

        <div class="studio-island-body">
          {#if rhythmView}
            <AsyncView loader={loadRhythmGeneratorPanel} compact />
          {:else if studio.leftTab === 'Séquences'}
            <AsyncView loader={loadTabSequences} compact />
          {:else if studio.leftTab === 'Médias'}
            <TabMedia />
          {:else if studio.leftTab === 'Texte'}
            <AsyncView loader={loadTabText} compact />
          {:else if studio.leftTab === 'Skills'}
            <AsyncView loader={loadTabSkills} compact />
          {:else if studio.leftTab === 'Effects'}
            <AsyncView loader={loadTabEffects} compact />
          {:else if studio.leftTab === 'Template'}
            <AsyncView loader={loadTabTemplate} compact />
          {/if}
        </div>

        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          class="col-resizer right"
          title="Glisser pour redimensionner · Double-clic pour réinitialiser"
          onpointerdown={(event) => startResize('left', event)}
          ondblclick={() =>
            timelineView
              ? studio.setTimelinePanelWidths(null, studio.timelineInspectorWidthOverride)
              : studio.setColumnWidths(null, studio.inspectorWidthOverride)}
        ></div>
      </section>
    {/if}

    {#if showPreviewPanel}
      <section
        class="studio-island"
        class:studio-col-hidden={compact && !timelineView && compactPane !== 'preview'}
      >
        <StudioPreviewStage expandedTimeline={timelineView} {rhythmView} />
      </section>
    {/if}

    {#if showInspectorPanel}
      <section
        class="studio-island"
        style="position:relative;"
        class:studio-col-hidden={compact && !timelineView && compactPane !== 'inspector'}
      >
        <ZoneLockShield
          projectId={activeProjectId}
          scope="timeline_all"
          resourceId={studio.activeCompId || '*'}
          zoneLabel="Inspecteur"
        />
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          class="col-resizer left"
          title="Glisser pour redimensionner · Double-clic pour réinitialiser"
          onpointerdown={(event) => startResize('right', event)}
          ondblclick={() =>
            timelineView
              ? studio.setTimelinePanelWidths(studio.timelineWorkspaceWidthOverride, null)
              : studio.setColumnWidths(studio.mediaWidthOverride, null)}
        ></div>
        <StudioInspector />
      </section>
    {/if}
  </div>

  <!-- svelte-ignore a11y_no_noninteractive_tabindex a11y_no_noninteractive_element_interactions -->
  <div
    class="row-resizer studio-timeline-row-resizer"
    role="separator"
    aria-orientation="horizontal"
    aria-valuemin={timelineView ? TIMELINE_VIEW_LAYOUT.timelineMinHeight : TIMELINE_VIEW_LAYOUT.montageMinHeight}
    aria-valuemax={timelineView ? TIMELINE_VIEW_LAYOUT.timelineMaxHeight : TIMELINE_VIEW_LAYOUT.montageMaxHeight}
    aria-valuenow={Math.round(timelineHeightPx)}
    aria-label="Redimensionner la hauteur de la timeline"
    title="Glisser pour redimensionner la hauteur de la timeline"
    tabindex="0"
    onpointerdown={startTimelineResize}
    onkeydown={resizeTimelineByKeyboard}
  ></div>

  <div class="studio-timeline-shield-wrap" style="position:relative; flex:0 0 auto;">
    <StudioTimelineStrip
      expandedTimeline={timelineView}
      {rhythmView}
      timelineHeightPx={timelineHeightPx}
    />
    <ZoneLockShield
      projectId={activeProjectId}
      scope="timeline_all"
      resourceId={studio.activeCompId || '*'}
      zoneLabel="Timeline"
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
        <button class="icon-btn" onclick={() => (studio.skillGuideModal = null)}>
          <Icon name="close" size={14} />
        </button>
      </div>
      <pre class="skill-md mono">{studio.skillGuideModal.markdown_guide || studio.skillGuideModal.summary_fr}</pre>
      <div style="display:flex; justify-content:flex-end; gap:8px; margin-top:12px;">
        <button
          class="btn sm primary"
          onclick={() => {
            if (studio.skillGuideModal) void studio.copySkillPrompt(studio.skillGuideModal.id);
          }}
        >
          Copier la consigne agent
        </button>
        <button class="btn sm" onclick={() => (studio.skillGuideModal = null)}>Fermer</button>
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
        {studio.skillEditModal.mode === 'edit' ? 'Modifier le skill' : 'Nouveau skill Montage Vidéo'}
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
                studio.skillEditModal.section ?? 'video_montage',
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
  .skill-md {
    max-height: 55vh;
    overflow: auto;
    padding: 12px;
    border-radius: 8px;
    background: var(--bg-app);
    font-size: 12px;
    line-height: 1.5;
    white-space: pre-wrap;
    word-break: break-word;
    margin: 0;
  }
  .niche-guard-banner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
    padding: 6px 12px;
    border-bottom: 1px solid var(--warning);
    background: var(--warning-soft);
    color: var(--text-primary);
    font-size: 12px;
  }
  .niche-guard-actions {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }
  .niche-guard-btn {
    padding: 4px 10px;
    border: 1px solid var(--separator);
    border-radius: var(--radius-capsule);
    background: var(--bg-surface);
    color: var(--text-primary);
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
  }
  .niche-guard-btn.primary {
    border-color: var(--accent-stroke);
    background: var(--accent-soft);
    color: var(--accent);
  }
  .niche-guard-btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
</style>
