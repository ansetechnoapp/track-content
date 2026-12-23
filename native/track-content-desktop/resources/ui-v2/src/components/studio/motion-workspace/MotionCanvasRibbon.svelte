<script lang="ts">
  import Icon from '../../Icon.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { tooltip } from '../../../lib/tooltip';
  import { motionWorkspace } from '../../../lib/motionWorkspace.svelte';
  import { motionCraftLive } from '../../../lib/studio/motionCraftLive.svelte';
  import { resolveStageClipLabel } from './motionStageHelpers';

  const comp = $derived(studio.activeComp);
  const selectedInfo = $derived.by(() => {
    const cid = studio.selectedClipId;
    if (!comp || !cid) return null;
    const v = comp.video_clips.find((c) => c.clip_id === cid);
    if (v) {
      const assetName = comp.assets.find((a) => a.asset_id === v.asset_id)?.name ?? v.asset_id;
      return { id: cid, label: assetName, kind: 'Vidéo' };
    }
    const i = comp.image_clips.find((c) => c.clip_id === cid);
    if (i) {
      const assetName = comp.assets.find((a) => a.asset_id === i.asset_id)?.name ?? i.asset_id;
      return { id: cid, label: assetName, kind: 'Image' };
    }
    const g = comp.graphic_clips.find((c) => c.clip_id === cid);
    if (g) return { id: cid, label: g.label, kind: 'Vecteur' };
    const t = comp.text_clips.find((c) => c.clip_id === cid);
    if (t) return { id: cid, label: t.text || 'Texte', kind: 'Texte' };
    const q = comp.quiz_clips.find((c) => c.clip_id === cid);
    if (q) return { id: cid, label: q.draft?.question || 'Quiz', kind: 'Quiz' };
    return null;
  });

  const hasMask = $derived(
    Boolean(selectedInfo && comp?.clip_masks?.[selectedInfo.id])
  );

  const selectedGraphicCount = $derived.by(() => {
    if (!comp) return 0;
    const gfxIds = new Set(comp.graphic_clips.map((g) => g.clip_id));
    return studio.selectedClipIds.filter((id) => gfxIds.has(id)).length;
  });

  const liveLocalTimeSec = $derived.by(() => {
    const cid = motionWorkspace.activeLiveSceneClipId;
    const vc = cid && comp ? comp.video_clips.find((v) => v.clip_id === cid) : null;
    return vc ? Math.max(0, (studio.playheadUs - vc.start_us) / 1_000_000) : 0;
  });

  async function toggleQuickMask(): Promise<void> {
    if (!selectedInfo) return;
    if (hasMask) {
      await motionWorkspace.setClipMask(selectedInfo.id, null);
    } else {
      await motionWorkspace.setClipMask(selectedInfo.id, {
        shape: 'rounded_rect',
        x_percent: 50,
        y_percent: 50,
        width_percent: 70,
        height_percent: 70,
        corner_radius_px: 14,
        feather_px: 0,
        invert: false,
      });
    }
  }
</script>

<header class="motion-canvas-ribbon">
  <div class="motion-ribbon-left">
    <div class="stage-mode-segmented" role="tablist" aria-label="Mode de travail">
      <button
        type="button"
        role="tab"
        aria-selected={motionWorkspace.workspaceMode === 'stage'}
        class="stage-mode-tab"
        class:is-active={motionWorkspace.workspaceMode === 'stage'}
        onclick={() => motionWorkspace.setWorkspaceMode('stage')}
      >
        Plateau
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={motionWorkspace.workspaceMode === 'pro'}
        class="stage-mode-tab"
        class:is-active={motionWorkspace.workspaceMode === 'pro'}
        onclick={() => motionWorkspace.setWorkspaceMode('pro')}
      >
        ✦ Pro
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={motionWorkspace.workspaceMode === 'live_scene'}
        class="stage-mode-tab"
        class:is-active={motionWorkspace.workspaceMode === 'live_scene'}
        onclick={() => motionWorkspace.setWorkspaceMode('live_scene')}
      >
        ◈ Scène
      </button>
    </div>

    {#if motionWorkspace.workspaceMode === 'live_scene'}
      <button
        type="button"
        class="motion-crumb-btn"
        onclick={() => motionWorkspace.exitLiveSceneToMontage()}
        title="Revenir au Montage principal"
      >
        ← {comp?.name ?? 'Montage principal'}
      </button>
      <span class="motion-crumb-sep">›</span>
      {#if motionWorkspace.activeLiveSceneClipId}
        <span class="motion-crumb-clip">{motionCraftLive.component.replace(/_/g, ' ')}</span>
        <span class="motion-type-badge">LiveScene</span>
      {:else}
        <span class="motion-crumb-empty">Aucune scène</span>
      {/if}
    {:else if motionWorkspace.isolationContext}
      {@const iso = motionWorkspace.isolationContext}
      <button type="button" class="motion-crumb-btn" onclick={() => motionWorkspace.exitIsolation()}>
        {comp?.name ?? 'Chronologie active'}
      </button>
      <span class="motion-crumb-sep">›</span>
      <span class="motion-isolation-pill">
        {iso.kind === 'template' ? 'Pré-comp' : 'Null'} · {iso.label}
        <button type="button" class="motion-mini-btn" onclick={() => motionWorkspace.exitIsolation()}>Quitter (Échap)</button>
      </span>
    {:else}
      <span class="motion-crumb-root" title={comp?.name ?? 'Chronologie active'}>{comp?.name ?? 'Chronologie active'}</span>
      <span class="motion-crumb-sep">›</span>
      {#if selectedInfo}
        <span class="motion-crumb-clip" title={selectedInfo.label}>{selectedInfo.label}</span>
        <span class="motion-type-badge">{selectedInfo.kind}</span>
      {:else}
        <span class="motion-crumb-empty">Aucun calque</span>
      {/if}
    {/if}
  </div>

  {#if motionWorkspace.workspaceMode === 'live_scene' && motionWorkspace.activeLiveSceneClipId}
    <div class="motion-ribbon-center">
      <button type="button" class="motion-mini-btn" onclick={() => motionCraftLive.addElement('text')}>+ Texte</button>
      <button type="button" class="motion-mini-btn" onclick={() => motionCraftLive.addElement('badge')}>+ Badge</button>
      <button type="button" class="motion-mini-btn" onclick={() => motionCraftLive.addElement('arrow')}>+ Flèche</button>
      <span class="motion-ribbon-sep"></span>
      <button type="button" class="motion-mini-btn" disabled={!motionCraftLive.canUndo} onclick={() => motionCraftLive.undo(liveLocalTimeSec)} title="Annuler (Ctrl+Z)">↶</button>
      <button type="button" class="motion-mini-btn" disabled={!motionCraftLive.canRedo} onclick={() => motionCraftLive.redo(liveLocalTimeSec)} title="Rétablir (Ctrl+Y)">↷</button>
      {#if motionCraftLive.hasOverrides}
        <button type="button" class="motion-mini-btn" onclick={() => motionCraftLive.resetBoxOffsets(liveLocalTimeSec)}>Réinit.</button>
      {/if}
    </div>
  {:else if selectedInfo && motionWorkspace.workspaceMode === 'pro'}
    {@const isoTarget = !motionWorkspace.isolationContext ? motionWorkspace.findIsolationTargetForClip(selectedInfo.id) : null}
    <div class="motion-ribbon-center">
      {#if isoTarget}
        <button
          type="button"
          class="motion-mini-btn"
          use:tooltip={`Isoler ${isoTarget.label}`}
          onclick={() => {
            if (isoTarget.kind === 'template') {
              void motionWorkspace.enterTemplateIsolation(isoTarget.id);
            } else {
              motionWorkspace.enterGroupIsolation(isoTarget.id);
            }
          }}
        >
          Isoler
        </button>
      {/if}
      <button type="button" class="motion-ribbon-btn" use:tooltip={'Aligner à gauche'} onclick={() => motionWorkspace.alignSelectedClips('left')}><Icon name="alignLeft" size={14} /></button>
      <button type="button" class="motion-ribbon-btn" use:tooltip={'Centrer horizontalement'} onclick={() => motionWorkspace.alignSelectedClips('center_h')}><Icon name="alignCenterH" size={14} /></button>
      <button type="button" class="motion-ribbon-btn" use:tooltip={'Aligner à droite'} onclick={() => motionWorkspace.alignSelectedClips('right')}><Icon name="alignRight" size={14} /></button>
      <button type="button" class="motion-ribbon-btn" use:tooltip={'Aligner en haut'} onclick={() => motionWorkspace.alignSelectedClips('top')}><Icon name="alignTop" size={14} /></button>
      <button type="button" class="motion-ribbon-btn" use:tooltip={'Centrer verticalement'} onclick={() => motionWorkspace.alignSelectedClips('center_v')}><Icon name="alignCenterV" size={14} /></button>
      <button type="button" class="motion-ribbon-btn" use:tooltip={'Aligner en bas'} onclick={() => motionWorkspace.alignSelectedClips('bottom')}><Icon name="alignBottom" size={14} /></button>
      <span class="motion-ribbon-sep"></span>
      <button type="button" class="motion-ribbon-btn" use:tooltip={'Réinitialiser la transformation'} onclick={() => void motionWorkspace.resetSelectedTransformations()}><Icon name="restore" size={14} /></button>
      <button type="button" class="motion-ribbon-btn" class:active={hasMask} use:tooltip={hasMask ? 'Supprimer le masque' : 'Ajouter un masque'} onclick={toggleQuickMask}><Icon name="mask" size={14} /></button>
      {#if selectedInfo?.kind === 'Vecteur'}
        <button type="button" class="motion-mini-btn" class:active={motionWorkspace.activeTool === 'node'} onclick={() => (motionWorkspace.activeTool = 'node')}>Nœuds</button>
      {/if}
      {#if selectedGraphicCount >= 2}
        <button type="button" class="motion-mini-btn" onclick={() => void motionWorkspace.combineSelectedGraphics('merge')}>Fusionner</button>
        <button type="button" class="motion-mini-btn" onclick={() => void motionWorkspace.combineSelectedGraphics('subtract')}>Soustraire</button>
      {/if}
    </div>
  {/if}

  <div class="motion-ribbon-right">
    {#if motionWorkspace.soloTrackIds.length > 0 && motionWorkspace.workspaceMode !== 'live_scene'}
      <button type="button" class="motion-solo-pill" onclick={() => motionWorkspace.clearSoloTracks()}>
        Solo ({motionWorkspace.soloTrackIds.length}) · Quitter
      </button>
    {/if}
    {#if motionWorkspace.workspaceMode === 'live_scene'}
      <button
        type="button"
        class="motion-ribbon-btn"
        class:active={motionWorkspace.rightInspectorOpen}
        use:tooltip={'Afficher / Masquer l’inspecteur'}
        onclick={() => (motionWorkspace.rightInspectorOpen = !motionWorkspace.rightInspectorOpen)}
      >
        <Icon name="rightPanel" size={14} />
      </button>
    {:else if motionWorkspace.workspaceMode === 'pro'}
      <button type="button" class="motion-ribbon-btn" class:active={motionWorkspace.showMotionPath} use:tooltip={'Afficher / Masquer la trajectoire spatiale (Motion Path)'} onclick={() => (motionWorkspace.showMotionPath = !motionWorkspace.showMotionPath)}><Icon name="node" size={14} /></button>
      <button type="button" class="motion-ribbon-btn" class:active={motionWorkspace.wireframeMode} use:tooltip={'Fil de fer (Alt+W)'} onclick={() => (motionWorkspace.wireframeMode = !motionWorkspace.wireframeMode)}><Icon name="wireframe" size={14} /></button>
      <button type="button" class="motion-ribbon-btn" class:active={motionWorkspace.rightInspectorOpen} use:tooltip={'Afficher / Masquer l’inspecteur'} onclick={() => (motionWorkspace.rightInspectorOpen = !motionWorkspace.rightInspectorOpen)}><Icon name="rightPanel" size={14} /></button>
    {:else}
      <select
        class="stage-focus-select"
        aria-label="Focus caméra"
        value={comp?.stage_camera?.focus_mode?.mode === 'clip'
          ? `clip:${comp.stage_camera.focus_mode.clip_id}`
          : comp?.stage_camera?.focus_mode?.mode === 'manual_z'
            ? 'manual_z'
            : 'all_sharp'}
        onchange={(e) => {
          const val = (e.currentTarget as HTMLSelectElement).value;
          if (val === 'all_sharp') {
            void motionWorkspace.setStageCamera({ focusMode: { mode: 'all_sharp' } });
          } else if (val === 'manual_z') {
            void motionWorkspace.setStageCamera({ focusMode: { mode: 'manual_z', z: 0 } });
          } else if (val.startsWith('clip:')) {
            void motionWorkspace.setStageCamera({ focusMode: { mode: 'clip', clip_id: val.slice(5) } });
          }
        }}
      >
        <option value="all_sharp">Focus : Tout net</option>
        {#if comp}
          {#each [...comp.video_clips, ...comp.image_clips, ...comp.graphic_clips] as c (c.clip_id)}
            <option value={`clip:${c.clip_id}`}>Focus : {resolveStageClipLabel(comp, c.clip_id)}</option>
          {/each}
        {/if}
        <option value="manual_z">Focus : Z manuel</option>
      </select>
      <button
        type="button"
        class="stage-rec-btn"
        class:is-armed={motionWorkspace.cameraRecordArmed}
        title="Armer l'enregistrement des mouvements caméra (● REC Caméra)"
        onclick={() => (motionWorkspace.cameraRecordArmed = !motionWorkspace.cameraRecordArmed)}
      >
        ● REC
      </button>
    {/if}
  </div>
</header>
