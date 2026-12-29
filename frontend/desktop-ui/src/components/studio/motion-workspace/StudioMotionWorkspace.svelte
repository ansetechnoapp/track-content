<script lang="ts">
  import StudioPreviewStage from '../StudioPreviewStage.svelte';
  import StudioTimelineStrip from '../StudioTimelineStrip.svelte';
  import TabMedia from '../TabMedia.svelte';
  import TabText from '../TabText.svelte';
  import TabEffects from '../TabEffects.svelte';
  import TabTemplate from '../TabTemplate.svelte';
  import TabSkills from '../TabSkills.svelte';
  import StudioSkillModals from '../StudioSkillModals.svelte';
  import TabSequences from '../TabSequences.svelte';
  import InspectorMotionCraftTab from '../inspector/InspectorMotionCraftTab.svelte';
  import LiveSceneLayersPanel from './LiveSceneLayersPanel.svelte';
  import LiveSceneTimelinePanel from './LiveSceneTimelinePanel.svelte';
  import MotionToolRail from './MotionToolRail.svelte';
  import MotionCanvasRibbon from './MotionCanvasRibbon.svelte';
  import MotionRightInspector from './MotionRightInspector.svelte';
  import ZoneLockShield from '../ZoneLockShield.svelte';
  import { app } from '../../../lib/state.svelte';
  import MotionDopeSheetPanel from './MotionDopeSheetPanel.svelte';
  import MotionCurvePanel from './MotionCurvePanel.svelte';
  import MotionStageCastPanel from './MotionStageCastPanel.svelte';
  import MotionStageInspector from './MotionStageInspector.svelte';
  import MotionActionBarsTimeline from './MotionActionBarsTimeline.svelte';
  import '../../../styles/studio-motion-workspace.css';
  import '../../../styles/studio-stage-director.css';
  import '../../../styles/studio-nle-overhaul.css';
  import { studio } from '../../../lib/studio.svelte';
  import { motionWorkspace } from '../../../lib/motionWorkspace.svelte';
  import { motionCraftLive } from '../../../lib/studio/motionCraftLive.svelte';
  import { workspaceLeases } from '../../../lib/workspaceLeases.svelte';

  const activeProjectId = $derived(app.activeProject.projectId);
  const activeLiveSceneId = $derived(motionWorkspace.activeLiveSceneClipId ?? motionCraftLive.clipId);
  const activeLiveTrackLocked = $derived.by(() => {
    const comp = studio.activeComp;
    if (!comp || !activeLiveSceneId) return false;
    const vc = comp.video_clips.find((v) => v.clip_id === activeLiveSceneId);
    if (!vc) return false;
    return comp.tracks.find((t) => t.track_id === vc.track_id)?.locked ?? false;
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

  let rootWidth = $state(1280);
  let rootHeight = $state(800);
  const bottomHeightPx = $derived(
    studio.timelineHeightOverride ?? Math.max(180, Math.min(460, Math.round(rootHeight * 0.34))),
  );

  // M22: Prevent 4 simultaneous columns from crushing the Viewer below 1240px CSS
  $effect(() => {
    if (rootWidth < 1240 && motionWorkspace.leftDrawerTab && motionWorkspace.rightInspectorOpen) {
      motionWorkspace.rightInspectorOpen = false;
    }
  });

  function startVerticalResize(e: PointerEvent): void {
    if (e.button !== 0) return;
    e.preventDefault();
    const handleEl = e.currentTarget as HTMLElement | null;
    try {
      handleEl?.setPointerCapture(e.pointerId);
    } catch {
      // ignore if capture is unavailable
    }
    const startY = e.clientY;
    const startH = bottomHeightPx;
    const onMove = (ev: PointerEvent) => {
      studio.setTimelineHeightOverride(Math.max(160, Math.min(520, startH + (startY - ev.clientY))));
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

  $effect(() => {
    motionWorkspace.syncCompositionContext(
      studio.data?.projectId ?? null,
      studio.activeComp?.composition_id ?? null,
    );
  });

  function handleCanvasToolPointerDown(coords: {
    xPercent: number;
    yPercent: number;
    shiftKey: boolean;
  }): void {
    const tool = motionWorkspace.activeTool;
    if (tool === 'text') {
      void motionWorkspace.createTextAt(coords.xPercent, coords.yPercent, coords.shiftKey);
    }
  }

  function handleKeyDown(e: KeyboardEvent): void {
    const target = e.target as HTMLElement | null;
    if (
      target &&
      (target.tagName === 'INPUT' ||
        target.tagName === 'TEXTAREA' ||
        target.tagName === 'SELECT' ||
        target.isContentEditable)
    ) {
      return;
    }

    if (motionWorkspace.workspaceMode === 'live_scene' && (e.ctrlKey || e.metaKey)) {
      const low = e.key.toLowerCase();
      // Hors de l'aperçu de scène, la timeline affichée traite déjà ces raccourcis.
      if (low === 'z' && !e.shiftKey && studio.canUndo) {
        e.preventDefault();
        void studio.undo();
        return;
      }
      if ((low === 'y' || (low === 'z' && e.shiftKey)) && studio.canRedo) {
        e.preventDefault();
        void studio.redo();
        return;
      }
    }

    if (e.key === 'Escape' && motionWorkspace.isolationContext && motionWorkspace.activeTool !== 'pen') {
      e.preventDefault();
      motionWorkspace.exitIsolation();
      return;
    }

    if (e.altKey) {
      if (e.key === 'w' || e.key === 'W') {
        e.preventDefault();
        motionWorkspace.wireframeMode = !motionWorkspace.wireframeMode;
        return;
      }
      const altTools: Record<string, typeof motionWorkspace.activeTool> = {
        '1': 'select',
        '2': 'node',
        '3': 'anchor',
        '4': 'shape',
        '5': 'pen',
        '6': 'text',
        '7': 'mask',
        '8': 'hand',
      };
      if (altTools[e.key]) {
        e.preventDefault();
        motionWorkspace.activeTool = altTools[e.key];
        if (altTools[e.key] === 'anchor' && studio.selectedClipId) {
          void motionWorkspace.alignSelectedClips('center_h');
          void motionWorkspace.alignSelectedClips('center_v');
        }
        return;
      }
    }
    if (e.shiftKey && e.key === 'F3') {
      e.preventDefault();
      motionWorkspace.timelineMode =
        motionWorkspace.timelineMode === 'graph' ? 'tracks' : 'graph';
      return;
    }
    if (e.key === 'F9' && (motionWorkspace.timelineMode === 'dopesheet' || motionWorkspace.timelineMode === 'graph')) {
      e.preventDefault();
      const targetId = motionWorkspace.selectedGroupId ?? studio.selectedClipId;
      if (targetId) {
        void motionWorkspace.applyEasyEaseToSelection(targetId);
      }
      return;
    }
    if (e.ctrlKey || e.metaKey || e.altKey) return;

    const k = e.key.toLowerCase();
    if (k === 'u') {
      if (motionWorkspace.timelineMode === 'dopesheet') {
        motionWorkspace.filterAnimatedOnly = !motionWorkspace.filterAnimatedOnly;
      } else {
        motionWorkspace.activeTool = 'shape';
      }
    } else if (k === 't') {
      motionWorkspace.activeTool = 'text';
    } else if (k === 'g') {
      motionWorkspace.activeTool = 'mask';
    }
  }
</script>

<svelte:window onkeydown={handleKeyDown} />

<div class="motion-workspace-shell" bind:clientWidth={rootWidth} bind:clientHeight={rootHeight}>
  <div class="motion-workspace-top">
    <!-- Mutuellement exclusif en mode Plateau : ouvrir un tiroir gauche masque temporairement le Casting afin de ne jamais écraser le lecteur. -->
    {#if motionWorkspace.workspaceMode === 'live_scene'}
      <LiveSceneLayersPanel />
    {:else if motionWorkspace.workspaceMode === 'stage' && !motionWorkspace.leftDrawerTab}
      <MotionStageCastPanel />
    {:else if motionWorkspace.workspaceMode !== 'stage'}
      <MotionToolRail />
    {/if}

    {#if motionWorkspace.leftDrawerTab && motionWorkspace.workspaceMode !== 'live_scene'}
      <div class="motion-left-drawer-wrap" style="position:relative;">
        <button
          type="button"
          class="motion-tab-btn"
          style="position:absolute;top:6px;right:6px;z-index:10;padding:2px 6px;"
          title={motionWorkspace.workspaceMode === 'stage' ? 'Fermer et revenir au Plateau' : 'Fermer le panneau'}
          onclick={() => (motionWorkspace.leftDrawerTab = null)}
        >
          ×
        </button>
        {#if motionWorkspace.leftDrawerTab === 'Médias'}
          <TabMedia />
        {:else if motionWorkspace.leftDrawerTab === 'Texte'}
          <TabText />
        {:else if motionWorkspace.leftDrawerTab === 'Effects'}
          <TabEffects />
        {:else if motionWorkspace.leftDrawerTab === 'Template'}
          <TabTemplate />
        {:else if motionWorkspace.leftDrawerTab === 'Skills'}
          <TabSkills />
        {:else if motionWorkspace.leftDrawerTab === 'Séquences'}
          <TabSequences />
        {/if}
      </div>
    {/if}

    <div class="motion-center-column">
      <MotionCanvasRibbon />
      <div class="motion-stage-wrap" class:stage-canvas-rec-ring={motionWorkspace.workspaceMode === 'stage' && motionWorkspace.cameraRecordArmed}>
        <StudioPreviewStage
          expandedTimeline={true}
          motionWorkspaceMode={true}
          wireframeMode={motionWorkspace.wireframeMode}
          soloTrackIds={motionWorkspace.effectiveSoloTrackSet}
          activeCanvasTool={motionWorkspace.activeTool}
          liveVectorRigOverride={motionWorkspace.liveVectorRigOverride}
          liveMaskOverride={motionWorkspace.liveMaskOverride}
          showMotionPath={motionWorkspace.showMotionPath}
          liveCamera25d={motionWorkspace.liveCamera25d}
          onCanvasToolPointerDown={handleCanvasToolPointerDown}
        />
      </div>
    </div>

    {#if motionWorkspace.workspaceMode === 'live_scene'}
      {#if motionWorkspace.rightInspectorOpen}
        <aside class="ls-right-panel">
          {#if activeLiveSceneId}
            <InspectorMotionCraftTab selectedId={activeLiveSceneId} selectedTrackLocked={activeLiveTrackLocked} />
          {:else}
            <div class="ls-right-empty">Choisis une scène à gauche pour inspecter ses éléments.</div>
          {/if}
          <ZoneLockShield
            projectId={activeProjectId}
            scope="timeline_all"
            resourceId={studio.activeCompId || '*'}
            zoneLabel="Inspecteur Scène"
          />
        </aside>
      {/if}
    {:else if motionWorkspace.workspaceMode === 'stage'}
      {#if motionWorkspace.rightInspectorOpen}
        <div class="motion-right-col is-stage">
          <MotionStageInspector />
          <ZoneLockShield
            projectId={activeProjectId}
            scope="timeline_all"
            resourceId={studio.activeCompId || '*'}
            zoneLabel="Inspecteur Motion"
          />
        </div>
      {/if}
    {:else if motionWorkspace.rightInspectorOpen}
      <div class="motion-right-col is-pro">
        <MotionRightInspector />
        <ZoneLockShield
          projectId={activeProjectId}
          scope="timeline_all"
          resourceId={studio.activeCompId || '*'}
          zoneLabel="Inspecteur Motion"
        />
      </div>
    {/if}
  </div>

  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="row-resizer" onpointerdown={startVerticalResize}></div>

  <div class="motion-workspace-bottom" style="position:relative; flex: 0 0 {bottomHeightPx}px;">
    <ZoneLockShield
      projectId={activeProjectId}
      scope="timeline_all"
      resourceId={studio.activeCompId || '*'}
      zoneLabel="Timeline Motion"
    />
    {#if motionWorkspace.workspaceMode === 'live_scene'}
      <LiveSceneTimelinePanel />
    {:else if motionWorkspace.timelineMode === 'actions'}
      <MotionActionBarsTimeline />
    {:else}
      <div class="motion-bottom-modebar">
        <button type="button" class="motion-tab-btn" onclick={() => (motionWorkspace.timelineMode = 'actions')}>Actions</button>
        <button type="button" class="motion-tab-btn" class:active={motionWorkspace.timelineMode === 'tracks'} onclick={() => (motionWorkspace.timelineMode = 'tracks')}>Pistes</button>
        <button type="button" class="motion-tab-btn" class:active={motionWorkspace.timelineMode === 'dopesheet'} onclick={() => (motionWorkspace.timelineMode = 'dopesheet')}>Dope Sheet</button>
        <button type="button" class="motion-tab-btn" class:active={motionWorkspace.timelineMode === 'graph'} onclick={() => (motionWorkspace.timelineMode = 'graph')}>Courbes (Maj+F3)</button>
        <div class="motion-modebar-spacer"></div>
        {#if motionWorkspace.shyTrackIds.length > 0}
          <button type="button" class="motion-mini-btn" class:active={motionWorkspace.hideShyTracks} onclick={() => (motionWorkspace.hideShyTracks = !motionWorkspace.hideShyTracks)}>
            {motionWorkspace.hideShyTracks ? 'Afficher Shy' : 'Masquer Shy'} ({motionWorkspace.shyTrackIds.length})
          </button>
        {/if}
        <span class="motion-modebar-target">
          Cible : {motionWorkspace.selectedGroupId
            ? `Parent 2D · ${(studio.activeComp?.transform_groups ?? []).find((g) => g.group_id === motionWorkspace.selectedGroupId)?.name ?? 'Objet nul'}`
            : (studio.selectedClip?.label ?? 'Aucun')}
        </span>
      </div>

      <div class="motion-bottom-content">
        {#if motionWorkspace.timelineMode === 'tracks'}
          <StudioTimelineStrip expandedTimeline={true} motionMode={true} timelineHeightPx={Math.max(140, bottomHeightPx - 28)} />
        {:else if motionWorkspace.timelineMode === 'dopesheet'}
          <MotionDopeSheetPanel />
        {:else}
          <MotionCurvePanel />
        {/if}
      </div>
    {/if}
  </div>
</div>

<StudioSkillModals section="video_montage" />

<style>
  .ls-right-panel {
    position: relative;
    width: 280px;
    flex: 0 0 280px;
    min-height: 0;
    overflow-y: auto;
    padding: 8px 10px;
    background: var(--bg-panel);
    border-radius: var(--radius-panel);
    box-shadow: var(--shadow-island);
    display: flex;
    flex-direction: column;
  }
  .ls-right-empty {
    padding: 24px 10px;
    text-align: center;
    font-size: 11px;
    color: var(--text-muted);
  }
</style>
