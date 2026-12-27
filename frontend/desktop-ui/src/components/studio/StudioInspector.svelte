<script lang="ts">
  import Icon from '../Icon.svelte';
  import InspectorPausePanel from './InspectorPausePanel.svelte';
  import InspectorProjectDetails from './inspector/InspectorProjectDetails.svelte';
  import InspectorAnimationTab from './inspector/InspectorAnimationTab.svelte';
  import InspectorMediaTab from './inspector/InspectorMediaTab.svelte';
  import InspectorMotionCraftTab from './inspector/InspectorMotionCraftTab.svelte';
  import InspectorTextTab from './inspector/InspectorTextTab.svelte';
  import { studio } from '../../lib/studio.svelte';
  import { app } from '../../lib/state.svelte';
  import { motionWorkspace } from '../../lib/motionWorkspace.svelte';
  import { isMotionCraftHaystack, motionCraftLive } from '../../lib/studio/motionCraftLive.svelte';
  import { workspaceLeases } from '../../lib/workspaceLeases.svelte';

  let { onCollapse }: { onCollapse?: () => void } = $props();

  const comp = $derived(studio.activeComp);
  const fps = $derived(comp && comp.fps_den > 0 ? comp.fps_num / comp.fps_den : 30);

  const selectedIds = $derived(studio.selectedClipIds);
  const isMultiSelect = $derived(selectedIds.length > 1);
  const selectedId = $derived(studio.selectedClipId);
  const selectedRef = $derived(studio.allClips.find((c) => c.clipId === selectedId) ?? null);
  const selectedVideo = $derived(comp?.video_clips.find((c) => c.clip_id === selectedId) ?? null);
  const selectedAudio = $derived(comp?.audio_clips.find((c) => c.clip_id === selectedId) ?? null);
  const selectedGraphic = $derived(comp?.graphic_clips.find((c) => c.clip_id === selectedId) ?? null);
  const selectedQuiz = $derived(comp?.quiz_clips.find((c) => c.clip_id === selectedId) ?? null);
  const isAudioOnlyClip = $derived(selectedRef?.kind === 'audio');

  const isMotionCraftVideo = $derived.by(() => {
    if (!comp || !selectedVideo) return false;
    if (motionCraftLive.isKnownLiveSceneClip(selectedVideo.clip_id)) return true;
    const asset = comp.assets.find((a) => a.asset_id === selectedVideo.asset_id);
    const sourcePath = (asset as { source_path?: string | null } | undefined)?.source_path ?? '';
    return isMotionCraftHaystack(`${asset?.path ?? ''} ${sourcePath} ${asset?.name ?? ''} ${selectedRef?.label ?? ''}`);
  });

  const selectedTrackLocked = $derived.by(() => {
    if (!comp || !selectedRef) return false;
    return comp.tracks.find((t) => t.track_id === selectedRef.trackId)?.locked ?? false;
  });

  const selectedEffects = $derived(selectedId ? (comp?.clip_effects?.[selectedId] ?? []) : []);
  const selectedBlend = $derived(selectedId ? (comp?.clip_blend_modes?.[selectedId] ?? 'Normal') : 'Normal');
  const isDisabled = $derived(selectedId ? Boolean(comp?.disabled_clip_ids?.includes(selectedId)) : false);
  const blendModes = $derived(studio.data?.blendModes ?? []);

  const domainTabs = $derived.by<string[]>(() => {
    if (!selectedRef) return [];
    switch (selectedRef.kind) {
      case 'video':
        return isMotionCraftVideo
          ? ['Scène', 'Vidéo', 'Audio', 'Vitesse', 'Animation']
          : ['Vidéo', 'Audio', 'Vitesse', 'Animation'];
      case 'audio':
        return ['Audio', 'Vitesse'];
      case 'image':
        return ['Image', 'Animation'];
      case 'text':
        return ['Texte', 'Animation'];
      case 'quiz':
        return ['Quiz', 'Animation'];
      case 'graphic':
        return ['Graphisme'];
    }
  });

  const activeTabLabel = $derived(domainTabs[studio.inspectorDomainTab] ?? domainTabs[0] ?? '');

  const localTimeUs = $derived(
    selectedRef ? Math.max(0, studio.playheadUs - selectedRef.startUs) : 0,
  );
  const playheadInsideClip = $derived(
    selectedRef
      ? studio.playheadUs >= selectedRef.startUs &&
          studio.playheadUs < selectedRef.startUs + selectedRef.durationUs
      : false,
  );
  const currentFrame = $derived(Math.max(0, Math.round((localTimeUs / 1_000_000) * fps)));

  function updateClip(patch: Record<string, unknown>): void {
    if (!selectedId) return;
    if (app.activeProject.projectId) {
      workspaceLeases.touchHumanActivity(app.activeProject.projectId, 'timeline_all', studio.activeCompId || '*');
    }
    void studio.mutate('studio.composition.update_clip', { clipId: selectedId, ...patch });
  }

  function updateExtended(patch: Record<string, unknown>): void {
    if (!selectedId) return;
    if (app.activeProject.projectId) {
      workspaceLeases.touchHumanActivity(app.activeProject.projectId, 'timeline_all', studio.activeCompId || '*');
    }
    void studio.updateClipExtended(selectedId, patch);
  }

  let confirmMultiDelete = $state(false);
  $effect(() => {
    void selectedIds.length;
    confirmMultiDelete = false;
  });

  function deleteSelected(): void {
    if (isMultiSelect && !confirmMultiDelete) {
      confirmMultiDelete = true;
      return;
    }
    confirmMultiDelete = false;
    void studio.deleteSelectedClip(false);
  }
</script>

<div class="insp-head">
  {#if isMultiSelect}
    <span class="insp-flush-tab">Sélection ({selectedIds.length})</span>
    <div class="insp-head-actions">
      <button class="btn xs danger" title="Supprimer les clips sélectionnés" onclick={deleteSelected}>
        {#if confirmMultiDelete}
          Confirmer ({selectedIds.length})
        {:else}
          <Icon name="trash" size={11} />
        {/if}
      </button>
      {#if onCollapse}
        <button type="button" class="icon-btn" style="width:22px;height:22px;" title="Replier l’inspecteur" onclick={onCollapse}>
          <Icon name="rightPanel" size={12} />
        </button>
      {/if}
    </div>
  {:else if selectedRef}
    <div class="insp-domain-tabs">
      {#each domainTabs as tab, idx (tab)}
        <button
          class="insp-domain-tab"
          class:active={studio.inspectorDomainTab === idx}
          onclick={() => (studio.inspectorDomainTab = idx)}
        >
          {tab}
        </button>
      {/each}
    </div>
    <div class="insp-head-actions">
      <button class="btn xs danger" title="Supprimer le clip (Suppr)" onclick={deleteSelected}>
        <Icon name="trash" size={11} />
      </button>
      {#if onCollapse}
        <button type="button" class="icon-btn" style="width:22px;height:22px;" title="Replier l’inspecteur" onclick={onCollapse}>
          <Icon name="rightPanel" size={12} />
        </button>
      {/if}
    </div>
  {:else}
    <span class="insp-flush-tab">Détails</span>
    {#if onCollapse}
      <button type="button" class="icon-btn" style="width:22px;height:22px;" title="Replier l’inspecteur" onclick={onCollapse}>
        <Icon name="rightPanel" size={12} />
      </button>
    {/if}
  {/if}
</div>

<div class="studio-island-body">
  {#if !comp}
    <div class="insp-empty">Aucun montage actif</div>
  {:else if isMultiSelect}
    <div class="flat-section-title first" style="color:var(--accent);">
      SÉLECTION MULTIPLE · {selectedIds.length} CLIPS
    </div>
    <div class="insp-hint">
      Les actions groupées s’appliquent à tous les clips sélectionnés.
    </div>
    <button
      class="btn sm danger"
      style="width:100%; margin-top:8px;"
      onclick={deleteSelected}
    >
      {confirmMultiDelete
        ? `Confirmer (${selectedIds.length})`
        : `Supprimer les ${selectedIds.length} clips sélectionnés`}
    </button>
  {:else if !selectedRef || !selectedId}
    <InspectorProjectDetails />
  {:else}
    <div class="insp-clip-banner">
      <span class="insp-clip-title" title={selectedRef.label}>{selectedRef.label}</span>
      <span class="badge">{isMotionCraftVideo ? 'Scène vivante' : selectedRef.kind}</span>
    </div>
    {#if app.studioView === 'montage_video' && selectedRef.kind !== 'audio'}
      {#if isMotionCraftVideo}
        <button
          type="button"
          class="btn sm primary"
          style="margin-top:4px;width:100%;"
          onclick={() => motionWorkspace.openLiveScene(selectedId)}
        >
          ◈ Ouvrir l’atelier scène
        </button>
      {:else}
        <button
          type="button"
          class="stage-open-stage-btn"
          style="margin-top:4px;width:100%;"
          onclick={() => motionWorkspace.openSelectionInStage()}
        >
          Ouvrir en Plateau
        </button>
      {/if}
    {/if}
    {#if selectedTrackLocked}
      <div class="insp-warn">Piste verrouillée : déverrouille-la pour modifier ce clip.</div>
    {/if}

    {#if activeTabLabel === 'Scène' && isMotionCraftVideo}
      <InspectorMotionCraftTab
        {selectedId}
        {selectedTrackLocked}
      />
    {:else if activeTabLabel === 'Animation'}
      <InspectorAnimationTab
        {selectedId}
        {selectedTrackLocked}
        {playheadInsideClip}
        {localTimeUs}
        {currentFrame}
        {updateExtended}
      />
    {:else if activeTabLabel === 'Vidéo' || activeTabLabel === 'Image' || activeTabLabel === 'Vitesse' || activeTabLabel === 'Audio'}
      <InspectorMediaTab
        {activeTabLabel}
        {selectedId}
        {selectedTrackLocked}
        {playheadInsideClip}
        {localTimeUs}
        {currentFrame}
        {updateClip}
        {updateExtended}
      />
    {:else if activeTabLabel === 'Texte'}
      <InspectorTextTab
        {selectedId}
        {selectedTrackLocked}
        {updateClip}
        {updateExtended}
      />
    {:else if selectedGraphic && activeTabLabel === 'Graphisme'}
      <div class="flat-section-title first">Placement</div>
      <div class="flat-row">
        <span class="k">Position X (%)</span>
        <input
          class="text-input mono"
          style="height:24px;"
          type="number"
          min="0"
          max="100"
          step="0.5"
          disabled={selectedTrackLocked}
          value={selectedGraphic.x_percent}
          onchange={(e) => updateExtended({ xPercent: Number(e.currentTarget.value) })}
        />
      </div>
      <div class="flat-row">
        <span class="k">Position Y (%)</span>
        <input
          class="text-input mono"
          style="height:24px;"
          type="number"
          min="0"
          max="100"
          step="0.5"
          disabled={selectedTrackLocked}
          value={selectedGraphic.y_percent}
          onchange={(e) => updateExtended({ yPercent: Number(e.currentTarget.value) })}
        />
      </div>
    {:else if selectedQuiz && activeTabLabel === 'Quiz'}
      <div class="flat-section-title first">Quiz</div>
      <div class="flat-row"><span class="k">Question</span><span class="v">{selectedQuiz.draft?.question || 'Quiz'}</span></div>
      {#if selectedQuiz.draft?.country}
        <div class="flat-row"><span class="k">Pays</span><span class="v">{selectedQuiz.draft.country}</span></div>
      {/if}
      <div class="flat-row">
        <span class="k">Couleur fond</span>
        <input
          type="color"
          disabled={selectedTrackLocked}
          value={selectedQuiz.background_color || '#121822'}
          onchange={(e) => updateExtended({ quizBgColor: e.currentTarget.value })}
        />
      </div>
      <div class="flat-row">
        <span class="k">Couleur accent</span>
        <input
          type="color"
          disabled={selectedTrackLocked}
          value={selectedQuiz.accent_color || '#22b8cf'}
          onchange={(e) => updateExtended({ quizAccentColor: e.currentTarget.value })}
        />
      </div>
    {/if}

    <div class="flat-section-title">{isAudioOnlyClip ? 'État' : 'État & Fusion'}</div>
    <div class="flat-row">
      <span class="k">{isAudioOnlyClip ? 'Son' : 'Visibilité'}</span>
      <label class="insp-inline-toggle">
        <input
          type="checkbox"
          checked={!isDisabled}
          disabled={selectedTrackLocked}
          onchange={(e) => updateClip({ disabled: !e.currentTarget.checked })}
        />
        <span>{isDisabled ? (isAudioOnlyClip ? 'Muet' : 'Masqué') : (isAudioOnlyClip ? 'Actif' : 'Visible')}</span>
      </label>
    </div>

    {#if !isAudioOnlyClip}
      <div class="flat-row">
        <span class="k">Fusion</span>
        <select
          class="text-select"
          style="height:24px;"
          disabled={selectedTrackLocked}
          value={selectedBlend}
          onchange={(e) => updateClip({ blendMode: e.currentTarget.value })}
        >
          {#each blendModes as bm (bm.mode)}
            <option value={bm.mode}>{bm.label}</option>
          {/each}
        </select>
      </div>

      <div class="flat-section-title">Effets appliqués ({selectedEffects.length})</div>
      {#if selectedEffects.length === 0}
        <div class="muted" style="font-size:11px;">Aucun effet appliqué (ajoutez-en depuis l’onglet Effets).</div>
      {:else}
        {#each selectedEffects as eff (eff.effect_id)}
          <div class="studio-card">
            <div class="studio-card-head">
              <span class="studio-card-title">{eff.kind}</span>
              <div style="display:flex; gap:3px;">
                <button
                  class="btn xs"
                  disabled={selectedTrackLocked}
                  onclick={() => updateClip({ toggleEffectId: eff.effect_id })}
                >
                  {eff.enabled ? 'On' : 'Off'}
                </button>
                <button
                  class="btn xs danger"
                  disabled={selectedTrackLocked}
                  onclick={() => updateClip({ removeEffectId: eff.effect_id })}
                >
                  ×
                </button>
              </div>
            </div>
            <input
              type="range"
              min="0"
              max="1"
              step="0.05"
              disabled={selectedTrackLocked}
              value={eff.intensity}
              onchange={(e) =>
                updateClip({ effectIntensityId: eff.effect_id, effectIntensity: Number(e.currentTarget.value) })}
            />
          </div>
        {/each}
      {/if}
    {/if}

    {#if selectedVideo || selectedAudio}
      <InspectorPausePanel />
    {/if}

    <div class="flat-section-title">Actions</div>
    <button
      class="btn sm danger"
      style="width:100%;"
      onclick={deleteSelected}
    >
      Supprimer le clip
    </button>
  {/if}
</div>

<style>
  .insp-head {
    height: 36px;
    min-height: 36px;
    padding: 0 10px;
    background: var(--bg-surface);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    font-size: 12px;
    font-weight: 700;
    border-bottom: 1px solid var(--separator);
  }
  .insp-head-actions {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex-shrink: 0;
  }
  .insp-domain-tabs {
    display: flex;
    align-items: stretch;
    height: 100%;
    gap: 2px;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .insp-domain-tabs::-webkit-scrollbar {
    display: none;
  }
  .insp-domain-tab {
    position: relative;
    height: 100%;
    padding: 0 8px;
    border: none;
    background: transparent;
    color: var(--text-muted);
    font-size: 11.5px;
    font-weight: 500;
    cursor: pointer;
    white-space: nowrap;
  }
  .insp-domain-tab:hover {
    color: var(--text-primary);
  }
  .insp-domain-tab.active {
    color: var(--text-primary);
    font-weight: 600;
  }
  .insp-domain-tab.active::after {
    content: '';
    position: absolute;
    left: 4px;
    right: 4px;
    bottom: 0;
    height: 2px;
    border-radius: 2px 2px 0 0;
    background: var(--accent);
  }
  .insp-flush-tab {
    position: relative;
    height: 100%;
    display: flex;
    align-items: center;
    font-size: 12px;
    font-weight: 600;
    color: var(--text-primary);
  }
  .insp-flush-tab::after {
    content: '';
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 2px;
    border-radius: 2px 2px 0 0;
    background: var(--accent);
  }
  .insp-clip-banner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    padding-bottom: 2px;
  }
  .insp-clip-title {
    font-size: 12px;
    font-weight: 700;
    color: var(--text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .insp-inline-toggle {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    color: var(--text-primary);
    cursor: pointer;
  }
  .insp-warn {
    font-size: 11px;
    color: var(--warning);
    padding: 4px 6px;
    border-radius: 5px;
    background: var(--warning-soft);
  }
  .insp-hint {
    font-size: 10.5px;
    color: var(--text-muted);
    padding: 2px 0 4px;
  }
  .insp-empty {
    padding: 24px 0;
    text-align: center;
    font-size: 11.5px;
    color: var(--text-muted);
  }
</style>
