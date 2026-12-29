<script lang="ts">
  import Icon from '../Icon.svelte';
  import AsyncView from '../AsyncView.svelte';
  import TabMedia from './TabMedia.svelte';
  import StudioPreviewStage from './StudioPreviewStage.svelte';
  import { studioLiveSync } from '../../lib/studioLiveSync.svelte';
  import StudioInspector from './StudioInspector.svelte';
  import StudioTimelineStrip from './StudioTimelineStrip.svelte';
  import LiveSceneTimelinePanel from './motion-workspace/LiveSceneTimelinePanel.svelte';
  import StudioSkillModals from './StudioSkillModals.svelte';
  import ZoneLockShield from './ZoneLockShield.svelte';
  import '../../styles/studio-nle-overhaul.css';
  import {
    COMPOSITION_COMPACT_PANES,
    COMPOSITION_LIBRARY_TAB,
    COMPOSITION_PANELS,
    COMPOSITION_TAB_TOOLTIPS,
    MONTAGE_PANEL_RESIZE,
    libraryTabTooltip,
    resolveMontageWidths,
    resolveTimelineHeight,
    resolveTimelineViewWidths,
    TIMELINE_VIEW_LAYOUT,
  } from '../../lib/catalog';
  import { app } from '../../lib/state.svelte';
  import { studio } from '../../lib/studio.svelte';
  import { motionWorkspace } from '../../lib/motionWorkspace.svelte';
  import { MOTION_CRAFT_COMPONENTS, motionCraftLive } from '../../lib/studio/motionCraftLive.svelte';
  import { isEditableKeyboardTarget, isImeComposing } from '../../lib/keyboardTarget';
  import { tooltip } from '../../lib/tooltip';
  import { workspaceHub } from '../../lib/workspaceHub.svelte';
  import { workspaceLayout } from '../../lib/workspaceLayout.svelte';
  import { workspaceLeases } from '../../lib/workspaceLeases.svelte';

  const loadTabSequences = () => import('./TabSequences.svelte');
  const loadTabSkills = () => import('./TabSkills.svelte');
  import StudioCatalogBrowser from './StudioCatalogBrowser.svelte';
  import StudioAudioCatalogPanel from './StudioAudioCatalogPanel.svelte';
  import StudioCaptionsPanel from './StudioCaptionsPanel.svelte';
  import StudioAdjustmentPanel from './StudioAdjustmentPanel.svelte';
  import StudioSubjectReframeBar from './StudioSubjectReframeBar.svelte';
  import StudioAgentDiffBar from './StudioAgentDiffBar.svelte';
  const loadRhythmGeneratorPanel = () => import('./rhythm/RhythmGeneratorPanel.svelte');

  let { mode = 'montage' }: { mode?: 'montage' | 'timeline' | 'rhythm' } = $props();
  const activeProjectId = $derived(app.activeProject.projectId);
  const projectChannel = $derived(
    activeProjectId ? workspaceHub.channelForProject(activeProjectId) : null,
  );
  const channelMismatch = $derived(
    Boolean(
      activeProjectId &&
        workspaceHub.activeChannel &&
        !workspaceHub.projectBelongsToActiveChannel(activeProjectId),
    ),
  );
  let rootEl = $state<HTMLElement | null>(null);
  let rootWidth = $state(1280);
  let rootHeight = $state(900);
  let timelineResize = $state<{ startY: number; startHeight: number } | null>(null);
  let compactPane = $state('preview');
  let leftDrawerCollapsed = $state(false);
  let manualInspectorCollapsed = $state<boolean | null>(null);

  const PANEL_ICON_MAP: Record<string, string> = {
    Médias: 'media',
    Son: 'volume',
    Texte: 'text',
    Légendes: 'file',
    Transitions: 'layout',
    Effets: 'sparkles',
    Filtres: 'image',
    Ajustement: 'gauge',
    'Modèles & Worlds': 'template',
    Séquences: 'layers',
    Skills: 'book',
  };

  const timelineView = $derived(mode === 'timeline');
  const rhythmView = $derived(mode === 'rhythm');

  const focusedLiveSceneClip = $derived.by(() => {
    if (timelineView || rhythmView) return null;
    const id = motionCraftLive.focusedLiveSceneClipId;
    const comp = studio.activeComp;
    if (!id || !comp) return null;
    const vclip = comp.video_clips.find((v) => v.clip_id === id);
    if (!vclip) return null;
    const asset = comp.assets.find((a) => a.asset_id === vclip.asset_id);
    const compLabel =
      MOTION_CRAFT_COMPONENTS.find((c) => c.id === motionCraftLive.component)?.label ??
      motionCraftLive.component;
    return {
      clipId: id,
      label: asset?.name?.replace(/\.[^.]+$/, '') || id,
      componentLabel: compLabel,
    };
  });

  $effect(() => {
    const id = motionCraftLive.focusedLiveSceneClipId;
    const comp = studio.activeComp;
    if (id && comp && !comp.video_clips.some((v) => v.clip_id === id)) {
      motionCraftLive.closeInPlaceLiveScene();
    }
  });

  const projectAvailable = $derived((studio.data?.projectId ?? '').trim() !== '');
  const visibleTabs = $derived<string[]>([...COMPOSITION_PANELS]);
  const compact = $derived(rootWidth < 920);
  const isMediumTier = $derived(!compact && rootWidth < 1220);
  const rightInspectorCollapsed = $derived(
    workspaceLayout.shareRightColumnWithInspector
      ? true
      : manualInspectorCollapsed !== null
        ? manualInspectorCollapsed
        : isMediumTier && !timelineView && !leftDrawerCollapsed,
  );

  // When a clip is selected on medium tier, reveal the contextual inspector automatically (unless Copilote owns right column)
  $effect(() => {
    const sel = studio.selectedClipId;
    if (
      !workspaceLayout.shareRightColumnWithInspector &&
      isMediumTier &&
      sel &&
      manualInspectorCollapsed === true
    ) {
      manualInspectorCollapsed = false;
      leftDrawerCollapsed = true;
    }
  });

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

  const effectiveLeftWidth = $derived(
    !timelineView && !rhythmView && leftDrawerCollapsed ? 44 : widths.media,
  );
  const effectiveInspectorWidth = $derived(
    !timelineView && rightInspectorCollapsed ? 38 : widths.inspector,
  );

  const gridColumns = $derived.by(() => {
    if (compact) return 'minmax(0, 1fr)';
    if (!timelineView) {
      return `${effectiveLeftWidth}px minmax(${MONTAGE_PANEL_RESIZE.previewMin}px, 1fr) ${effectiveInspectorWidth}px`;
    }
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

  $effect(() => {
    if (!studio.timelineDragActive || !activeProjectId) return;
    const compId = studio.activeCompId || '*';
    workspaceLeases.touchHumanActivity(activeProjectId, 'timeline_all', compId);
    const timer = window.setInterval(() => {
      workspaceLeases.touchHumanActivity(activeProjectId, 'timeline_all', compId);
    }, 2000);
    return () => window.clearInterval(timer);
  });

  function tabTooltip(tab: string): string {
    return COMPOSITION_TAB_TOOLTIPS[tab] ?? '';
  }

  function handleRailSelect(tab: string): void {
    if (!studio.libraryDrawerOpen && studio.leftTab === tab && !leftDrawerCollapsed) {
      leftDrawerCollapsed = true;
      return;
    }
    studio.setLeftTab(tab);
    leftDrawerCollapsed = false;
    if (isMediumTier) {
      manualInspectorCollapsed = true;
    }
  }

  function toggleInspectorCollapsed(): void {
    if (workspaceLayout.shareRightColumnWithInspector) {
      app.closeWorkPanel();
      manualInspectorCollapsed = false;
      return;
    }
    const next = !rightInspectorCollapsed;
    manualInspectorCollapsed = next;
    if (!next && isMediumTier) {
      leftDrawerCollapsed = true;
    }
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

  function handleFocusSceneKeydown(event: KeyboardEvent): void {
    if (!focusedLiveSceneClip) return;
    if (isEditableKeyboardTarget(event.target) || isImeComposing(event)) return;
    if (event.key === 'Escape' && !event.defaultPrevented) {
      event.preventDefault();
      if (motionCraftLive.selectedElementId) {
        motionCraftLive.selectElement(null);
      } else {
        motionCraftLive.closeInPlaceLiveScene();
      }
    }
  }
</script>

<svelte:window
  onpointermove={moveTimelineResize}
  onpointerup={stopTimelineResize}
  onpointercancel={stopTimelineResize}
  onblur={stopTimelineResize}
  onkeydown={handleFocusSceneKeydown}
/>

<div class="studio-root" bind:this={rootEl}>
  <StudioAgentDiffBar />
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
        class:studio-left-dock={!compact && !timelineView && !rhythmView}
        class:studio-col-hidden={compact && !timelineView && (compactPane === 'preview' || compactPane === 'inspector')}
      >
        {#if !compact && !timelineView && !rhythmView}
          <nav class="studio-nle-rail" aria-label="Catégories du montage">
            {#each visibleTabs as tab (tab)}
              {#if tab === 'Séquences'}
                <div class="studio-rail-sep" aria-hidden="true"></div>
              {/if}
              <button
                type="button"
                class="studio-rail-btn"
                class:active={!studio.libraryDrawerOpen && !leftDrawerCollapsed && studio.leftTab === tab}
                aria-label={tab}
                use:tooltip={{
                  label: tab,
                  detail: !leftDrawerCollapsed && studio.leftTab === tab
                    ? `${tabTooltip(tab)} · Cliquer pour replier`
                    : tabTooltip(tab),
                }}
                onclick={() => handleRailSelect(tab)}
              >
                <Icon name={PANEL_ICON_MAP[tab] ?? 'folder'} size={15} />
              </button>
            {/each}
            <div class="studio-rail-spacer"></div>
            {#if projectAvailable}
              <button
                type="button"
                class="studio-rail-btn"
                class:active={studio.libraryDrawerOpen}
                aria-label="Bibliothèque du projet"
                use:tooltip={{ label: 'Bibliothèque', detail: libraryTabTooltip(studio.libraryDrawerOpen) }}
                onclick={() => studio.setLeftTab(COMPOSITION_LIBRARY_TAB)}
              >
                <Icon name="bookmark" size={15} />
              </button>
            {/if}
          </nav>
        {/if}

        {#if compact || timelineView || rhythmView || !leftDrawerCollapsed}
          <div class="studio-left-pane">
            {#if !compact && !timelineView && !rhythmView}
              <div class="studio-left-pane-head">
                <span class="studio-left-pane-title">{studio.leftTab}</span>
                <button
                  type="button"
                  class="icon-btn"
                  style="width:22px;height:22px;"
                  title="Replier le tiroir pour agrandir le lecteur"
                  aria-label="Replier le tiroir"
                  onclick={() => (leftDrawerCollapsed = true)}
                >
                  <Icon name="sidebar" size={12} />
                </button>
              </div>
            {/if}

            <div class="studio-island-body">
              {#if rhythmView}
                <AsyncView loader={loadRhythmGeneratorPanel} compact />
              {:else if studio.leftTab === 'Séquences'}
                <AsyncView loader={loadTabSequences} compact />
              {:else if studio.leftTab === 'Médias'}
                <TabMedia />
              {:else if studio.leftTab === 'Son'}
                <StudioAudioCatalogPanel />
              {:else if studio.leftTab === 'Texte'}
                <StudioCatalogBrowser
                  domain="text_styles"
                  title="Texte & Styles"
                  subtitle="Titres et cartels prêts à poser"
                  workshopView="text_audio_workshop"
                  workshopLabel="Atelier Texte & Script"
                />
              {:else if studio.leftTab === 'Légendes'}
                <StudioCaptionsPanel />
              {:else if studio.leftTab === 'Transitions'}
                <StudioCatalogBrowser
                  domain="transitions"
                  title="Transitions"
                  subtitle="8 transitions pro posables sur les cuts"
                  workshopView="timeline"
                  workshopLabel="Atelier Motion & Vector"
                />
              {:else if studio.leftTab === 'Effets'}
                <StudioSubjectReframeBar />
                <StudioCatalogBrowser
                  domain="effects"
                  title="Effets vidéo"
                  subtitle="Effets appliqués au clip sélectionné"
                />
              {:else if studio.leftTab === 'Filtres'}
                <StudioCatalogBrowser
                  domain="filters_worlds"
                  title="Filtres, LUTs & Worlds"
                  subtitle="8 LUTs cinéma et ambiances 2.5D"
                  workshopView="timeline"
                  workshopLabel="Mode Plateau 2.5D"
                />
              {:else if studio.leftTab === 'Ajustement'}
                <StudioAdjustmentPanel />
              {:else if studio.leftTab === 'Modèles & Worlds'}
                <StudioCatalogBrowser
                  domain="templates"
                  title="Modèles & Worlds"
                  subtitle="Recettes de montage filtrées par niche"
                  workshopView="motion"
                  workshopLabel="Bibliothèque Motion"
                />
              {:else if studio.leftTab === 'Skills'}
                <AsyncView loader={loadTabSkills} compact />
              {/if}
            </div>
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
        {/if}
      </section>
    {/if}

    {#if showPreviewPanel}
      <section
        class="studio-island"
        class:studio-col-hidden={compact && !timelineView && compactPane !== 'preview'}
      >
        {#if studioLiveSync.recentActivityForActiveComp}
          {@const act = studioLiveSync.recentActivityForActiveComp}
          <div
            role="status"
            aria-live="polite"
            style="display:flex;align-items:center;gap:8px;padding:4px 10px;background:var(--accent-soft);border-bottom:1px solid var(--separator);color:var(--text-primary);font-size:12px;"
          >
            <span>⚡ {act.agentLabel} · {act.summary} (rév. {act.revision})</span>
            {#if act.focusTimecodeUs !== null}
              <button
                type="button"
                style="margin-left:auto;background:var(--bg-surface);border:1px solid var(--separator);color:var(--accent);border-radius:4px;padding:2px 8px;font-size:11px;cursor:pointer;"
                onclick={() => studioLiveSync.jumpToLastActivity()}
              >
                Voir ce passage
              </button>
            {/if}
            <button
              type="button"
              aria-label="Fermer la notification"
              style="background:transparent;border:none;color:var(--text-primary);cursor:pointer;padding:0 4px;font-size:14px;line-height:1;{act.focusTimecodeUs === null ? 'margin-left:auto;' : ''}"
              onclick={() => studioLiveSync.dismissActivity()}
            >
              ×
            </button>
          </div>
        {/if}
        <StudioPreviewStage expandedTimeline={timelineView} {rhythmView} />
      </section>
    {/if}

    {#if showInspectorPanel}
      {#if !compact && !timelineView && rightInspectorCollapsed}
        <aside class="studio-inspector-rail" aria-label="Inspecteur replié">
          <button
            type="button"
            class="studio-rail-btn"
            aria-label="Ouvrir l’inspecteur"
            use:tooltip={{
              label: 'Inspecteur',
              detail: workspaceLayout.shareRightColumnWithInspector
                ? 'Basculer de Copilote vers l’Inspecteur'
                : 'Ouvrir les propriétés du clip ou du projet',
            }}
            onclick={toggleInspectorCollapsed}
          >
            <Icon name="rightPanel" size={15} />
          </button>
        </aside>
      {:else}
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
          <StudioInspector onCollapse={!compact && !timelineView ? toggleInspectorCollapsed : undefined} />
        </section>
      {/if}
    {/if}
  </div>

  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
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
    {#if focusedLiveSceneClip}
      <div class="ls-inplace-focus" style="height:{timelineHeightPx}px;">
        <div class="ls-inplace-bar">
          <button
            type="button"
            class="ls-inplace-back"
            title="Revenir au montage principal (Échap)"
            onclick={() => motionCraftLive.closeInPlaceLiveScene()}
          >
            ← Montage principal
          </button>
          <span class="ls-inplace-sep" aria-hidden="true">›</span>
          <span class="ls-inplace-crumb">◈ {focusedLiveSceneClip.label}</span>
          <span class="ls-inplace-meta">{focusedLiveSceneClip.componentLabel}</span>
          <div class="ls-inplace-right">
            <span class="ls-inplace-esc">Échap pour revenir</span>
            <button
              type="button"
              class="ls-inplace-ext"
              title="Ouvrir dans l’atelier complet Motion & Vector (calques + outils vectoriels)"
              onclick={() => {
                const id = focusedLiveSceneClip.clipId;
                motionCraftLive.closeInPlaceLiveScene();
                motionWorkspace.openLiveScene(id);
              }}
            >
              Atelier complet ↗
            </button>
          </div>
        </div>
        <div class="ls-inplace-body">
          <LiveSceneTimelinePanel />
        </div>
      </div>
    {:else}
      <StudioTimelineStrip
        expandedTimeline={timelineView}
        {rhythmView}
        timelineHeightPx={timelineHeightPx}
      />
    {/if}
    <ZoneLockShield
      projectId={activeProjectId}
      scope="timeline_all"
      resourceId={studio.activeCompId || '*'}
      zoneLabel="Timeline"
    />
  </div>
</div>

<StudioSkillModals section="video_montage" />

<style>
  .studio-root {
    position: relative;
  }
  .ls-inplace-focus {
    display: flex;
    flex-direction: column;
    min-height: 0;
    background: var(--bg-panel);
    border-radius: var(--radius-panel);
    border: 1px solid var(--accent-stroke);
    overflow: hidden;
  }
  .ls-inplace-bar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 5px 10px;
    background: var(--bg-surface);
    border-bottom: 1px solid var(--separator);
    font-size: 11.5px;
  }
  .ls-inplace-back {
    padding: 3px 9px;
    border: 1px solid var(--accent-stroke);
    border-radius: var(--radius-sm);
    background: var(--accent-soft);
    color: var(--accent);
    font-size: 11px;
    font-weight: 700;
    cursor: pointer;
  }
  .ls-inplace-back:hover {
    background: var(--bg-surface-hover);
  }
  .ls-inplace-sep {
    color: var(--text-muted);
  }
  .ls-inplace-crumb {
    font-weight: 700;
    color: var(--text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 280px;
  }
  .ls-inplace-meta {
    font-size: 10.5px;
    color: var(--text-muted);
    white-space: nowrap;
  }
  .ls-inplace-right {
    margin-left: auto;
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }
  .ls-inplace-esc {
    font-size: 10.5px;
    color: var(--text-muted);
  }
  .ls-inplace-ext {
    padding: 2px 8px;
    border: 1px solid var(--separator);
    border-radius: var(--radius-sm);
    background: var(--bg-panel);
    color: var(--text-secondary);
    font-size: 10.5px;
    cursor: pointer;
  }
  .ls-inplace-ext:hover {
    color: var(--text-primary);
    background: var(--bg-surface-hover);
  }
  .ls-inplace-body {
    flex: 1 1 0;
    min-height: 0;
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
