<script lang="ts">
  import { untrack } from 'svelte';
  import StudioPreviewStage from '../StudioPreviewStage.svelte';
  import VisualsTimeline from './VisualsTimeline.svelte';
  import VisualsAiVideoBadge from './VisualsAiVideoBadge.svelte';
  import VisualsStoryboardView from './VisualsStoryboardView.svelte';
  import TabSkills from '../TabSkills.svelte';
  import StudioSkillModals from '../StudioSkillModals.svelte';
  import MediaHoverScrubThumb from '../MediaHoverScrubThumb.svelte';
  import { createDragEntity, setDragEntity } from '../../../lib/dragEntity';
  import {
    candidateMediaPath,
    candidatePreviewUrl as helperCandidatePreviewUrl,
    resolveDefaultTransferTrackId,
  } from './visualsTimelineHelpers';
  import { app } from '../../../lib/state.svelte';
  import { visuals } from '../../../lib/visualsStore.svelte';
  import { storyboard } from '../../../lib/storyboardStore.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import ZoneLockShield from '../ZoneLockShield.svelte';
  import { bridge } from '../../../lib/ipc';
  import type { ScriptVisualCandidate, TimelineVisualClip } from '../../../lib/visualsTypes';

  let rootEl = $state<HTMLElement | null>(null);
  let rootWidth = $state(1200);
  const timelineHeight = $derived(visuals.timelineHeightOverride ?? 250);

  function plural(n: number, singular: string, pluralForm = `${singular}s`): string {
    return `${n} ${n <= 1 ? singular : pluralForm}`;
  }

  function startTimelineResize(e: PointerEvent): void {
    if (e.button !== 0) return;
    e.preventDefault();
    const handleEl = e.currentTarget as HTMLElement | null;
    try {
      handleEl?.setPointerCapture(e.pointerId);
    } catch {
      // ignore if capture is unavailable
    }
    const startY = e.clientY;
    const startH = timelineHeight;
    const onMove = (ev: PointerEvent) => {
      visuals.setTimelineHeight(startH - (ev.clientY - startY));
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

  const compact = $derived(rootWidth < 940);
  const document = $derived(visuals.state?.document ?? null);
  const candidates = $derived(document?.candidates ?? []);
  const passages = $derived(document?.passages ?? []);
  const placements = $derived(document?.placements ?? []);
  const timelineVisualClips = $derived(visuals.state?.timelineVisualClips ?? []);
  const timelineVisualCount = $derived(visuals.state?.timelineVisualCount ?? timelineVisualClips.length);
  const directMontageMode = $derived(placements.length === 0 && timelineVisualCount > 0);
  const showQualityError = $derived(
    !directMontageMode &&
      (placements.length > 0 || candidates.length > 0) &&
      !visuals.state?.check.passed,
  );
  const selectedCandidate = $derived(candidates.find((item) => item.candidate_id === visuals.selectedCandidateId) ?? null);
  const selectedTimelineClip = $derived(timelineVisualClips.find((item) => item.clipId === visuals.selectedTimelineClipId) ?? null);
  const selectedPassage = $derived(passages.find((item) => item.passage_id === visuals.selectedPassageId) ?? null);
  const selectedPlacement = $derived(placements.find((item) => item.placement_id === visuals.selectedPlacementId) ?? null);
  const hasInspectorContent = $derived(
    Boolean(
      (visuals.galleryFilter === 'timeline' && selectedTimelineClip) ||
        selectedCandidate ||
        selectedPassage ||
        selectedPlacement,
    ),
  );

  $effect(() => {
    const projectId = app.activeProject.projectId;
    const compositionId = studio.activeCompId;
    if (projectId) {
      untrack(() => {
        void visuals.ensureLoaded(projectId, compositionId);
        void storyboard.ensureLoaded(projectId, compositionId);
      });
    }
  });

  $effect(() => {
    if (!rootEl) return;
    const observer = new ResizeObserver((entries) => {
      rootWidth = entries[0]?.contentRect.width ?? 1200;
    });
    observer.observe(rootEl);
    return () => observer.disconnect();
  });

  function selectSection(section: 'visuals' | 'storyboard' | 'skills'): void {
    visuals.section = section;
  }

  function candidateFilter(candidate: ScriptVisualCandidate): boolean {
    if (visuals.galleryFilter === 'all') return true;
    if (visuals.galleryFilter === 'media') return ['image', 'video'].includes(candidate.kind);
    if (visuals.galleryFilter === 'web_references') return candidate.kind === 'reference';
    if (visuals.galleryFilter === 'agent') return candidate.origin === 'agent';
    return candidate.origin === 'user_submitted';
  }

  function candidatePreviewUrl(candidate: ScriptVisualCandidate | null): string {
    return helperCandidatePreviewUrl(candidate, (p) => bridge.mediaUrl(p));
  }

  function originLabel(origin: string): string {
    return origin === 'agent' ? 'Agent · Recommandé' : 'Mes médias';
  }

  function formatSec(us: number | null | undefined): string {
    const sec = Math.max(0, us ?? 0) / 1_000_000;
    return `${sec.toFixed(1)}s`;
  }

  function formatClock(us: number | null | undefined): string {
    const total = Math.max(0, Math.floor((us ?? 0) / 1_000_000));
    const min = Math.floor(total / 60);
    const sec = total % 60;
    return `${String(min).padStart(2, '0')}:${String(sec).padStart(2, '0')}`;
  }

  function timelineClipThumb(clip: TimelineVisualClip): string {
    return clip.localPath ? bridge.mediaUrl(clip.localPath) : '';
  }

  function placeCandidateOnTimeline(candidate: ScriptVisualCandidate): void {
    visuals.selectedCandidateId = candidate.candidate_id;
    const targetPassage = selectedPassage ?? passages[0] ?? null;
    if (!targetPassage) return;
    void visuals.apply([
      {
        op: 'create_placement_from_passage',
        candidate_id: candidate.candidate_id,
        passage_id: targetPassage.passage_id,
      },
    ]);
  }

  function onKeydown(event: KeyboardEvent): void {
    const target = event.target as HTMLElement | null;
    const editable =
      !!target &&
      (target.tagName === 'INPUT' ||
        target.tagName === 'TEXTAREA' ||
        target.tagName === 'SELECT' ||
        target.isContentEditable);
    if (editable) return;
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
    if (event.code === 'Space') {
      event.preventDefault();
      studio.togglePlay();
      return;
    }
    if (key === 's' && !mod && !event.altKey) {
      event.preventDefault();
      if (studio.selectedClipId) void studio.splitAtPlayhead();
      else if (visuals.selectedPlacementId) void visuals.splitSelectedPlacement(studio.playheadUs);
      return;
    }
    if (event.key === 'Delete' || event.key === 'Backspace') {
      event.preventDefault();
      if (studio.selectedClipId) void studio.deleteSelectedClip(false);
      else if (visuals.selectedPlacementId) void visuals.deleteSelectedPlacement();
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="studio-root visuals-root" bind:this={rootEl} tabindex="-1" onkeydown={onKeydown}>
  <header class="visuals-header">
    <nav class="visuals-tabs" aria-label="Sections Visuels">
      <button type="button" class:active={visuals.section === 'visuals'} onclick={() => selectSection('visuals')}>Visuels</button>
      <button type="button" class:active={visuals.section === 'storyboard' || visuals.section === 'script_passages'} onclick={() => selectSection('storyboard')}>Storyboard</button>
      <button type="button" class:active={visuals.section === 'skills'} onclick={() => selectSection('skills')}>Skills</button>
    </nav>
    <div class="visuals-policy-switch" role="group" aria-label="Comportement de l’agent après le storyboard">
      <button
        type="button"
        class="visuals-seg-btn"
        class:active={storyboard.pauseMode === 'off'}
        disabled={storyboard.busy || !app.activeProject.projectId}
        title="Par défaut : l’agent continue jusqu’au rendu final après son Triple Auto-Audit"
        onclick={() => void storyboard.setStoryboardPauseMode('off')}
      >
        ⚡ Auto
      </button>
      <button
        type="button"
        class="visuals-seg-btn"
        class:active={storyboard.pauseMode === 'hook_only'}
        disabled={storyboard.busy || !app.activeProject.projectId}
        title="L’agent s’arrête uniquement pour ta validation du Hook 0–30 s"
        onclick={() => void storyboard.setStoryboardPauseMode('hook_only')}
      >
        ◎ Hook 30s
      </button>
      <button
        type="button"
        class="visuals-seg-btn"
        class:active={storyboard.pauseMode === 'full_board'}
        disabled={storyboard.busy || !app.activeProject.projectId}
        title="L’agent s’arrête une fois tout le storyboard illustré prêt pour ta vérification"
        onclick={() => void storyboard.setStoryboardPauseMode('full_board')}
      >
        ✋ Pause
      </button>
    </div>
    <div class="visuals-counts mono">
      {plural(visuals.state?.candidateCount ?? 0, 'proposition')} · {plural(visuals.state?.placementCount ?? 0, 'placement')} · {visuals.state?.toIllustrateCount ?? 0} à illustrer
    </div>
    <VisualsAiVideoBadge {passages} {timelineVisualClips} />
    {#if directMontageMode}
      <div class="quality-badge neutral">
        {plural(timelineVisualCount, 'visuel')} au montage
        {#if passages.length === 0 || visuals.state?.passagesDerived}
          <button
            type="button"
            class="btn xs sync-inline-btn"
            disabled={visuals.busy}
            onclick={() => void visuals.syncFromScript()}
          >Synchroniser</button>
        {/if}
      </div>
    {:else}
      <div
        class="quality-badge"
        class:bad={showQualityError}
        title={visuals.state?.check.errors.map((item) => item.message).join('\n') ?? 'Contrôle qualité'}
      >
        Contrôle qualité{showQualityError && visuals.state?.check.errors?.length ? ` · ${plural(visuals.state.check.errors.length, 'erreur')}` : ' · OK'}
      </div>
    {/if}
  </header>

  {#if visuals.externalRevisionPending}
    <div class="revision-banner">
      Une révision externe est disponible ; le brouillon local est conservé.
      <button type="button" class="btn xs" onclick={() => { visuals.externalRevisionPending = false; void visuals.refresh(); }}>Recharger</button>
    </div>
  {/if}

  {#if visuals.error && visuals.state}
    <div class="visuals-error-banner" role="alert">
      <span>{visuals.error}</span>
      <div class="visuals-error-actions">
        <button type="button" class="btn xs" onclick={() => void visuals.refresh()}>Réessayer</button>
        <button type="button" class="btn xs" onclick={() => (visuals.error = null)}>Fermer</button>
      </div>
    </div>
  {/if}

  {#if visuals.loading && !visuals.state}
    <div class="empty-state">Chargement des visuels…</div>
  {:else if visuals.error && !visuals.state}
    <div class="empty-state error">
      <span>{visuals.error}</span>
      <button type="button" class="btn xs" onclick={() => void visuals.refresh()}>Réessayer</button>
    </div>
  {:else if visuals.section === 'visuals'}
    {#if compact}
      <div class="compact-tabs">
        {#each ['gallery', 'preview', 'inspector'] as pane}
          <button type="button" class:active={visuals.compactPanel === pane} onclick={() => (visuals.compactPanel = pane as 'gallery' | 'preview' | 'inspector')}>
            {pane === 'gallery' ? 'Galerie' : pane === 'preview' ? 'Lecteur' : 'Inspecteur'}
          </button>
        {/each}
      </div>
    {/if}
    <div class="visuals-columns" class:compact>
      <section class="studio-island gallery" style="position:relative;" class:hidden-pane={compact && visuals.compactPanel !== 'gallery'}>
        <ZoneLockShield
          projectId={app.activeProject.projectId}
          scope="visuals"
          resourceId={app.activeProject.projectId || '*'}
          zoneLabel="Galerie Visuels"
        />
        <div class="panel-title">
          Galerie visuelle
          <span class="count-sub mono">
            {visuals.galleryFilter === 'timeline' ? `${timelineVisualCount} sur timeline` : plural(candidates.length, 'visuel')}
          </span>
        </div>
        <div class="gallery-filters">
          {#each [
            ...(timelineVisualCount > 0 ? [{ id: 'timeline', label: `Sur la timeline (${timelineVisualCount})` }] : []),
            { id: 'all', label: `Tout (${candidates.length})` },
            { id: 'media', label: 'Médias' },
            { id: 'web_references', label: 'Réf. web' },
            { id: 'agent', label: 'Agent' },
            { id: 'user_submitted', label: 'Mes médias' },
          ] as filter}
            <button type="button" class:active={visuals.galleryFilter === filter.id} onclick={() => (visuals.galleryFilter = filter.id as typeof visuals.galleryFilter)}>{filter.label}</button>
          {/each}
        </div>
        <div class="gallery-search"><input class="text-input" placeholder="Rechercher un visuel…" bind:value={visuals.gallerySearch} /></div>
        <div class="gallery-import">
          <button type="button" class="btn sm" disabled={visuals.busy} onclick={() => void visuals.pickLocalMedia()}>
            ＋ Importer un fichier
          </button>
          <div class="url-import">
            <input class="text-input" placeholder="https://…" bind:value={visuals.importUrlDraft} />
            <button type="button" class="btn sm" disabled={visuals.busy || !visuals.importUrlDraft.trim()} onclick={() => void visuals.importUrl()}>
              Ajouter
            </button>
          </div>
        </div>
        <div class="gallery-cards">
          {#if visuals.galleryFilter === 'timeline'}
            {#each timelineVisualClips.filter((clip) => clip.name.toLowerCase().includes(visuals.gallerySearch.toLowerCase()) || clip.trackName.toLowerCase().includes(visuals.gallerySearch.toLowerCase())) as clip (clip.clipId)}
              {@const thumbUrl = timelineClipThumb(clip)}
              <div
                class="candidate-card"
                class:selected={visuals.selectedTimelineClipId === clip.clipId}
                role="button"
                tabindex="0"
                onclick={() => visuals.selectTimelineClip(clip.clipId)}
                onkeydown={(e) => e.key === 'Enter' && visuals.selectTimelineClip(clip.clipId)}
              >
                <div class="candidate-thumb">
                  {#if clip.localPath && clip.kind === 'video'}
                    <MediaHoverScrubThumb path={clip.localPath} durationUs={clip.durationUs} alt={clip.name} />
                  {:else if thumbUrl}
                    <img src={thumbUrl} alt={clip.name} loading="lazy" draggable="false" />
                  {:else}
                    <span class="thumb-fallback">{clip.kind}</span>
                  {/if}
                </div>
                <div class="candidate-body">
                  <strong class="candidate-title" title={clip.name}>{clip.name}</strong>
                  <small class="candidate-origin mono">{clip.trackName} · {formatClock(clip.startUs)} ({formatClock(clip.durationUs)})</small>
                </div>
              </div>
            {/each}
            {#if timelineVisualClips.length === 0}
              <div class="empty-state">Aucun visuel sur la timeline.</div>
            {/if}
          {:else}
            {#each candidates.filter((candidate) => candidateFilter(candidate) && candidate.label.toLowerCase().includes(visuals.gallerySearch.toLowerCase())) as candidate (candidate.candidate_id)}
              {@const thumbUrl = candidatePreviewUrl(candidate)}
              {@const mediaPath = candidateMediaPath(candidate)}
              <div
                class="candidate-card"
                class:selected={visuals.selectedCandidateId === candidate.candidate_id}
                role="button"
                tabindex="0"
                draggable="true"
                ondragstart={(e) => {
                  if (!e.dataTransfer) return;
                  e.dataTransfer.effectAllowed = 'copy';
                  e.dataTransfer.setData(
                    'application/x-tc-visual-candidate',
                    JSON.stringify({
                      candidateId: candidate.candidate_id,
                      label: candidate.label,
                      kind: candidate.kind,
                      localPath: mediaPath,
                    }),
                  );
                  setDragEntity(
                    e.dataTransfer,
                    createDragEntity({
                      kind: 'media_asset',
                      id: candidate.candidate_id,
                      label: candidate.label,
                      path: mediaPath || undefined,
                      detail: `Candidat ${candidate.kind}`,
                      projectId: app.activeProject.projectId || undefined,
                    }),
                  );
                }}
                onclick={() => (visuals.selectedCandidateId = candidate.candidate_id)}
                onkeydown={(e) => e.key === 'Enter' && (visuals.selectedCandidateId = candidate.candidate_id)}
              >
                <div class="candidate-thumb">
                  {#if mediaPath && candidate.kind === 'video'}
                    <MediaHoverScrubThumb path={mediaPath} alt={candidate.label} />
                  {:else if thumbUrl && candidate.kind === 'video'}
                    <video src={thumbUrl} muted preload="metadata" draggable="false"></video>
                  {:else if thumbUrl}
                    <img src={thumbUrl} alt={candidate.label} loading="lazy" draggable="false" />
                  {:else}
                    <span class="thumb-fallback">{candidate.kind}</span>
                  {/if}
                </div>
                <div class="candidate-body">
                  <strong class="candidate-title" title={candidate.label}>{candidate.label}</strong>
                  <small class="candidate-origin">{originLabel(candidate.origin)}</small>
                  <button
                    type="button"
                    class="btn xs place-btn"
                    disabled={visuals.busy || passages.length === 0}
                    onclick={(e) => {
                      e.stopPropagation();
                      placeCandidateOnTimeline(candidate);
                    }}
                  >
                    Placer sur la timeline
                  </button>
                </div>
              </div>
            {/each}
            {#if candidates.length === 0}
              <div class="empty-state">Aucun candidat visuel.</div>
            {/if}
          {/if}
        </div>
      </section>

      <section class="studio-island preview" class:hidden-pane={compact && visuals.compactPanel !== 'preview'}>
        <StudioPreviewStage />
      </section>

      <section class="studio-island inspector" class:hidden-pane={compact && visuals.compactPanel !== 'inspector'}>
        <div class="panel-title">Détails du visuel</div>
        {#if !hasInspectorContent}
          <div class="empty-state">
            Sélectionne un visuel dans la galerie ou un passage sur la timeline pour inspecter ses détails.
          </div>
        {/if}
        {#if visuals.galleryFilter === 'timeline' && selectedTimelineClip}
          {@const clipUrl = timelineClipThumb(selectedTimelineClip)}
          <div class="inspect-block">
            <div class="panel-eyebrow">Clip sur la timeline</div>
            {#if clipUrl && selectedTimelineClip.kind === 'video'}
              <!-- svelte-ignore a11y_media_has_caption -->
              <video class="inspector-media" src={clipUrl} controls preload="metadata"></video>
            {:else if clipUrl}
              <img class="inspector-media" src={clipUrl} alt={selectedTimelineClip.name} />
            {/if}
            <strong class="inspect-name">{selectedTimelineClip.name}</strong>
            <div class="sec">Piste : {selectedTimelineClip.trackName}</div>
            <div class="sec mono">Timecode : {formatClock(selectedTimelineClip.startUs)} · Durée : {formatClock(selectedTimelineClip.durationUs)}</div>
            {#if selectedTimelineClip.localPath}
              <div class="inspect-path mono" title={selectedTimelineClip.localPath}>{selectedTimelineClip.localPath}</div>
            {/if}
            <button
              type="button"
              class="btn sm primary"
              style="margin-top:8px;"
              onclick={() => {
                studio.selectClip(selectedTimelineClip.clipId);
                studio.seek(selectedTimelineClip.startUs);
                app.openStudioView('montage_video');
              }}
            >
              Voir dans Montage
            </button>
          </div>
        {:else if selectedCandidate}
          {@const inspUrl = candidatePreviewUrl(selectedCandidate)}
          {@const localPath = candidateMediaPath(selectedCandidate)}
          <div class="inspect-block">
            <div class="panel-eyebrow">Aperçu du média</div>
            {#if inspUrl && selectedCandidate.kind === 'video'}
              <!-- svelte-ignore a11y_media_has_caption -->
              <video class="inspector-media" src={inspUrl} controls preload="metadata"></video>
            {:else if inspUrl}
              <img class="inspector-media" src={inspUrl} alt={selectedCandidate.label} />
            {/if}
            <strong class="inspect-name">{selectedCandidate.label}</strong>
            {#if selectedCandidate.rationale}<p class="sec">{selectedCandidate.rationale}</p>{/if}
            {#if localPath}
              <div class="inspect-path mono" title={localPath}>{localPath}</div>
            {/if}
            {#if selectedCandidate.source_url}<small class="sec">{selectedCandidate.source_url}</small>{/if}
            {#if selectedCandidate && selectedPassage}
              <button
                type="button"
                class="btn sm primary"
                style="margin-top:8px;"
                disabled={visuals.busy}
                onclick={() => placeCandidateOnTimeline(selectedCandidate)}
              >
                Placer sur la piste active
              </button>
            {/if}
          </div>
        {/if}
        {#if selectedPassage}
          <div class="inspect-block">
            <div class="panel-eyebrow">Passage lié</div>
            <p class="passage-preview">{selectedPassage.text}</p>
            <div class="sec mono">{selectedPassage.timing_basis} · {formatSec(selectedPassage.start_us)} – {formatSec(selectedPassage.end_us)}</div>
          </div>
        {/if}
        {#if selectedPlacement}
          <div class="inspect-block">
            <div class="panel-eyebrow">Synchroniser et transférer</div>
            <div class="inspect-actions">
              <button
                type="button"
                class="btn sm"
                disabled={visuals.busy}
                onclick={() => void visuals.apply([{ op: 'set_placement_review_state', placement_id: selectedPlacement!.placement_id, review_state: 'approved' }])}
              >
                Valider
              </button>
              <button
                type="button"
                class="btn sm primary"
                disabled={visuals.busy}
                onclick={() => void visuals.transfer(selectedPlacement!.placement_id, visuals.targetTrackId || resolveDefaultTransferTrackId(studio.activeComp))}
              >
                Transférer au montage
              </button>
              <button
                type="button"
                class="btn sm danger"
                disabled={visuals.busy}
                onclick={() => void visuals.deleteSelectedPlacement()}
              >
                Supprimer
              </button>
            </div>
          </div>
        {/if}
      </section>
    </div>
  {:else if visuals.section === 'storyboard' || visuals.section === 'script_passages'}
    <section class="studio-island sections-full storyboard-host" style="position:relative;">
      <VisualsStoryboardView showPolicySwitch={false} />
    </section>
  {:else}
    <section class="studio-island sections-full">
      <TabSkills section="visual_research" />
    </section>
  {/if}

  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="row-resizer"
    title="Glisser pour redimensionner la timeline (double-clic pour réinitialiser)"
    onpointerdown={startTimelineResize}
    ondblclick={() => visuals.setTimelineHeight(250)}
  ></div>

  <div class="visuals-timeline-wrap" style={`position:relative; height:${timelineHeight}px; flex:0 0 auto;`}>
    <VisualsTimeline />
    <ZoneLockShield
      projectId={app.activeProject.projectId}
      scope="timeline_all"
      resourceId={studio.activeCompId || '*'}
      zoneLabel="Timeline Visuels"
    />
  </div>
</div>

<StudioSkillModals section="visual_research" />

<style>
  .visuals-error-banner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 6px 10px;
    border-radius: 8px;
    border: 1px solid color-mix(in srgb, var(--error) 40%, transparent);
    background: var(--error-soft);
    color: var(--error);
    font-size: 12px;
  }
  .visuals-error-actions {
    display: flex;
    align-items: center;
    gap: 6px;
    flex: 0 0 auto;
  }
  .visuals-root { display:flex; flex-direction:column; gap:6px; min-height:0; height:100%; font-variant-numeric:tabular-nums; }
  .visuals-header { height:38px; flex:0 0 auto; display:flex; align-items:center; gap:10px; min-width:0; padding:0 4px; }
  .visuals-tabs { display:flex; gap:4px; }
  .visuals-tabs button,.compact-tabs button { border:0; background:transparent; color:var(--text-secondary); padding:6px 10px; border-radius:6px; font-size:12px; cursor:pointer; }
  .visuals-tabs button.active,.compact-tabs button.active { color:var(--accent); background:var(--bg-selection); font-weight:600; }
  .visuals-policy-switch { display:inline-flex; border:1px solid var(--border-subtle); border-radius:999px; padding:2px; background:var(--bg-surface); gap:2px; flex-shrink:0; }
  .visuals-seg-btn { border:0; background:transparent; color:var(--text-secondary); padding:3px 9px; border-radius:999px; font-size:11px; font-weight:600; cursor:pointer; white-space:nowrap; }
  .visuals-seg-btn.active { background:var(--bg-selection); color:var(--accent); }
  .visuals-seg-btn:disabled { opacity:.5; cursor:not-allowed; }
  .storyboard-host { padding:0; overflow:hidden; display:flex; flex-direction:column; flex:1 1 auto; }
  .visuals-counts { margin-left:auto; font-size:11.5px; color:var(--text-secondary); white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
  .quality-badge { display:inline-flex; align-items:center; gap:6px; border-radius:999px; padding:4px 9px; background:var(--success-soft); color:var(--success); font-size:11px; font-weight:600; flex-shrink:0; }
  .quality-badge.neutral { background:var(--bg-surface); color:var(--text-secondary); border:1px solid var(--border-subtle); }
  .quality-badge.bad { background:var(--error-soft); color:var(--error); }
  .sync-inline-btn { margin-left:4px; }
  .revision-banner { position:absolute; z-index:20; left:16px; right:16px; top:48px; background:var(--bg-panel); border:1px solid var(--border); border-radius:8px; padding:8px 10px; display:flex; align-items:center; justify-content:space-between; gap:8px; }
  .visuals-columns { display:grid; grid-template-columns:minmax(250px,.30fr) minmax(320px,1fr) minmax(240px,.26fr); gap:8px; flex:1 1 auto; min-height:0; }
  .visuals-columns.compact { grid-template-columns:minmax(0,1fr); }
  .studio-island { background:var(--bg-panel); border:1px solid var(--border-subtle); border-radius:var(--radius-panel); min-height:0; overflow:auto; }
  .gallery,.inspector { padding:10px; position:relative; }
  .preview { overflow:hidden; display:flex; flex-direction:column; }
  .hidden-pane { display:none; }
  .compact-tabs { display:flex; gap:4px; height:36px; }
  .panel-title { font-weight:700; font-size:12.5px; margin-bottom:8px; display:flex; align-items:baseline; justify-content:space-between; gap:8px; }
  .count-sub { font-size:11px; font-weight:500; color:var(--text-muted); }
  .gallery-search { margin-bottom:8px; }
  .gallery-search .text-input { width:100%; }
  .gallery-import { display:flex; flex-direction:column; gap:6px; margin-bottom:8px; }
  .url-import { display:flex; gap:6px; }
  .url-import .text-input { flex:1; min-width:0; }
  .gallery-filters { display:flex; gap:4px; flex-wrap:wrap; margin-bottom:8px; }
  .gallery-filters button { border:1px solid var(--border-subtle); border-radius:999px; background:var(--bg-surface); color:var(--text-secondary); padding:3px 8px; font-size:10.5px; cursor:pointer; }
  .gallery-filters button.active { border-color:var(--accent-stroke); background:var(--bg-selection); color:var(--accent); font-weight:600; }
  .gallery-cards { display:grid; grid-template-columns:repeat(auto-fill,minmax(124px,1fr)); gap:7px; }
  .candidate-card { text-align:left; display:flex; flex-direction:column; border:1px solid var(--border-subtle); border-radius:8px; background:var(--bg-surface); color:var(--text-primary); overflow:hidden; cursor:pointer; }
  .candidate-card.selected { border-color:var(--accent); box-shadow:0 0 0 2px var(--accent-soft); }
  .candidate-thumb { width:100%; aspect-ratio:16/9; background:var(--bg-canvas); overflow:hidden; display:grid; place-items:center; }
  .candidate-thumb img, .candidate-thumb video { width:100%; height:100%; object-fit:cover; display:block; }
  .thumb-fallback { font-size:10px; text-transform:uppercase; color:var(--text-muted); }
  .candidate-body { padding:6px 7px; display:flex; flex-direction:column; gap:4px; }
  .candidate-title { font-size:11px; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
  .candidate-origin { font-size:10px; color:var(--text-muted); }
  .place-btn { width:100%; margin-top:2px; }
  .inspect-block { border-top:1px solid var(--separator); padding:10px 0; display:flex; flex-direction:column; gap:6px; }
  .inspect-block:first-of-type { border-top:none; padding-top:2px; }
  .inspector-media { width:100%; aspect-ratio:16/9; object-fit:cover; border-radius:7px; background:var(--bg-canvas); border:1px solid var(--border-subtle); }
  .inspect-name { font-size:12.5px; word-break:break-word; }
  .inspect-path { font-size:10px; color:var(--text-muted); word-break:break-all; }
  .passage-preview { margin:0; font-size:12px; line-height:1.45; color:var(--text-primary); }
  .inspect-actions { display:flex; flex-wrap:wrap; gap:6px; }
  .sections-full { grid-row:auto; height:100%; padding:12px; }
  .row-resizer { height:6px; flex:0 0 auto; cursor:ns-resize; border-radius:4px; background:transparent; transition:background .15s; }
  .row-resizer:hover { background:var(--accent-soft); }
  .visuals-timeline-wrap { min-height:170px; overflow:visible; display:flex; flex-direction:column; }
  .empty-state { flex:1; display:grid; place-items:center; min-height:100px; text-align:center; padding:12px; font-size:11.5px; color:var(--text-muted); }
  .empty-state.error { color:var(--error); }
</style>
