<script lang="ts">
  import { untrack } from 'svelte';
  import StudioTimelineStrip from '../StudioTimelineStrip.svelte';
  import FrameReviewThumbnailComposer from './FrameReviewThumbnailComposer.svelte';
  import FrameReviewClipVideo from './FrameReviewClipVideo.svelte';
  import { focusedClipId, formatTime, imageEntryAt, mergePlans, sourceTimeSec, videoPlans, type VideoPlan } from './frameReviewVisuals';
  import FrameDesignStudioWorkspace from '../frame-design/FrameDesignStudioWorkspace.svelte';
  import { frameReview } from '../../../lib/frameReviewStore.svelte';
  import { frameDesign } from '../../../lib/frameDesignStore.svelte';
  import { app } from '../../../lib/state.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { bridge } from '../../../lib/ipc';

  let rootEl = $state<HTMLElement | null>(null);
  let verticalDrag = $state<{ startX: number; startWidth: number } | null>(null);
  let horizontalDrag = $state<{ startY: number; startHeight: number } | null>(null);
  let fullscreen = $state(false);
  let columns = $state<2 | 3 | 4>(3);
  let leftWidth = $state(540);
  let regionStart = $state<{ x: number; y: number } | null>(null);

  const totalBoardFrames = $derived(
    frameReview.board?.scenes.reduce((count, scene) => count + scene.frames.length, 0) ?? 0,
  );
  const totalTrackPlans = $derived(
    frameReview.timelineTracks.reduce((count, track) => count + track.image_count + track.video_clip_count, 0),
  );
  const timelineVisuals = $derived(
    mergePlans(studio.activeComp, frameReview.timelineEntries, {
      trackId: frameReview.selectedTrackId,
      visibleTracksOnly: frameReview.visibleTracksOnly,
      query: frameReview.timelineQuery,
      sort: frameReview.timelineSort,
    }),
  );
  const planFiltersActive = $derived(
    Boolean(frameReview.selectedTrackId || frameReview.visibleTracksOnly || frameReview.timelineQuery),
  );

  // Dernier geste : un clic sur un clip l'emporte jusqu'au prochain déplacement de la tête de lecture.
  let justSelected = $state(false);
  $effect(() => {
    void studio.selectedClipId;
    justSelected = true;
  });
  $effect(() => {
    void studio.playheadUs;
    justSelected = false;
  });

  const focusedId = $derived(
    focusedClipId(studio.activeComp, studio.playheadUs, studio.selectedClipId, justSelected),
  );
  const activeVideo = $derived(
    frameReview.rightTab === 'timeline_images'
      ? (videoPlans(studio.activeComp).find((plan) => plan.clip.clip_id === focusedId) ?? null)
      : null,
  );
  const timelineEmpty = $derived(
    frameReview.rightTab === 'timeline_images' && timelineVisuals.length === 0 && !activeVideo,
  );

  $effect(() => {
    const entry = imageEntryAt(frameReview.timelineEntries, focusedId, studio.playheadUs);
    if (entry) untrack(() => (frameReview.selectedTimelineItem = entry));
  });

  const activeThumbnailSource = $derived.by((): { url: string | null; localPath: string | null; label: string } => {
    if (activeVideo) return { url: null, localPath: null, label: '' };
    if (frameReview.rightTab === 'timeline_images' && frameReview.selectedTimelineItem) {
      return {
        url: previewUrl(frameReview.selectedTimelineItem.asset_path),
        localPath: frameReview.selectedTimelineItem.asset_path,
        label: frameReview.selectedTimelineItem.asset_name,
      };
    }
    if (frameReview.rightTab === 'design_board' && frameReview.selectedRevision?.image_available) {
      return {
        url: previewUrl(frameReview.selectedRevision.relative_path),
        localPath: frameReview.selectedRevision.relative_path,
        label: `Conception v${frameReview.selectedRevision.revision_number}`,
      };
    }
    if (frameReview.rightTab === 'video_captures' && frameReview.selectedCaptureIndex !== null) {
      const cap = frameReview.captureFrames[frameReview.selectedCaptureIndex];
      if (cap) {
        return {
          url: previewUrl(cap.file_path),
          localPath: cap.file_path,
          label: `Capture ${cap.timecode_str}`,
        };
      }
    }
    return { url: null, localPath: null, label: '' };
  });

  $effect(() => {
    const pid = app.activeProject.projectId;
    const cid = studio.activeCompId;
    if (pid) {
      untrack(() => void frameReview.ensureLoaded(pid, cid));
    }
  });

  function startVertical(event: PointerEvent): void {
    verticalDrag = { startX: event.clientX, startWidth: leftWidth };
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  }

  function moveVertical(event: PointerEvent): void {
    if (!verticalDrag || !rootEl) return;
    const width = rootEl.getBoundingClientRect().width;
    leftWidth = Math.max(380, Math.min(width - 320, verticalDrag.startWidth + event.clientX - verticalDrag.startX));
  }

  function startHorizontal(event: PointerEvent): void {
    horizontalDrag = { startY: event.clientY, startHeight: frameReview.timelineHeight };
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  }

  function moveHorizontal(event: PointerEvent): void {
    if (!horizontalDrag) return;
    frameReview.timelineHeight = Math.max(190, Math.min(480, horizontalDrag.startHeight - (event.clientY - horizontalDrag.startY)));
  }

  function previewUrl(path: string): string {
    return bridge.mediaUrl(path);
  }

  function openDesignWorkshop(): void {
    frameReview.thumbnailMode = false;
    frameReview.designMode = true;
    const pid = app.activeProject.projectId;
    const cid = studio.activeCompId || 'main';
    if (pid) {
      void frameDesign.openAtTimecode(
        pid,
        cid,
        studio.playheadUs / 1_000_000,
        activeVideo ? undefined : (activeThumbnailSource.localPath ?? undefined),
      );
    }
  }

  function setPoint(event: MouseEvent): void {
    if (frameReview.draftAnchor.type !== 'point') return;
    const element = event.currentTarget as HTMLElement;
    const rect = element.getBoundingClientRect();
    frameReview.draftAnchor = {
      type: 'point',
      x: Math.max(0, Math.min(1, (event.clientX - rect.left) / rect.width)),
      y: Math.max(0, Math.min(1, (event.clientY - rect.top) / rect.height)),
    };
  }

  function startRegion(event: PointerEvent): void {
    if (frameReview.draftAnchor.type !== 'region') return;
    const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
    regionStart = {
      x: Math.max(0, Math.min(1, (event.clientX - rect.left) / rect.width)),
      y: Math.max(0, Math.min(1, (event.clientY - rect.top) / rect.height)),
    };
  }

  function finishRegion(event: PointerEvent): void {
    if (!regionStart || frameReview.draftAnchor.type !== 'region') return;
    const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
    const endX = Math.max(0, Math.min(1, (event.clientX - rect.left) / rect.width));
    const endY = Math.max(0, Math.min(1, (event.clientY - rect.top) / rect.height));
    frameReview.draftAnchor = {
      type: 'region',
      x: Math.min(regionStart.x, endX),
      y: Math.min(regionStart.y, endY),
      width: Math.abs(endX - regionStart.x),
      height: Math.abs(endY - regionStart.y),
    };
    regionStart = null;
  }

  function selectBoardRevision(frameId: string, revisionId: string): void {
    frameReview.selectRevision(frameId, revisionId);
  }

  function selectTrackFilter(trackId: string): void {
    frameReview.selectedTrackId = trackId;
    void frameReview.refreshTimeline();
  }

  function setSort(sort: 'chronological' | 'by_track'): void {
    frameReview.timelineSort = sort;
    void frameReview.refreshTimeline();
  }

  function openSelectedInMontage(): void {
    const item = frameReview.selectedTimelineItem;
    if (item && !activeVideo) {
      studio.seek(item.start_us);
    }
    app.openStudioView('montage_video');
  }

  function selectPlan(clipId: string, startUs: number): void {
    studio.selectClip(clipId);
    studio.seek(startUs);
  }

  function capturesForClip(plan: VideoPlan): void {
    const wanted = plan.asset.path.toLowerCase().replaceAll('\\', '/');
    const source = frameReview.captureSources.find((s) => s.path.toLowerCase().replaceAll('\\', '/') === wanted);
    frameReview.selectCaptureSource(source?.path ?? plan.asset.path);
    frameReview.rightTab = 'video_captures';
    void frameReview.refreshCaptures();
  }

  function addClipMarker(plan: VideoPlan): void {
    void frameReview.addMarkerAt(studio.playheadUs, plan.asset.name);
  }
</script>

<div class="frame-review-root" bind:this={rootEl}>
  {#if frameReview.staleCache}
    <div class="stale-banner">
      <span>Planche mémorisée · vérification du projet en cours.</span>
      <button type="button" class="btn sm" onclick={() => void frameReview.refreshBoard()}>Réessayer</button>
    </div>
  {/if}
  {#if frameReview.error}
    <div class="error-banner">{frameReview.error}</div>
  {/if}

  {#if frameReview.designMode}
    <FrameDesignStudioWorkspace onClose={() => (frameReview.designMode = false)} />
  {:else if frameReview.thumbnailMode}
    <FrameReviewThumbnailComposer
      sourceImageUrl={activeThumbnailSource.url}
      sourceLocalPath={activeThumbnailSource.localPath}
      sourceLabel={activeThumbnailSource.label}
      onClose={() => (frameReview.thumbnailMode = false)}
    />
  {:else}
    <div class="frame-review-stage">
      <section class="frame-review-left" style={`width:${leftWidth}px`}>
        <section class="preview-panel">
          <div class="preview-toolbar">
            {#if frameReview.rightTab === 'design_board'}
              <strong>CONCEPTION</strong>
              {#if frameReview.selectedRevision}
                <span class="meta-inline mono">{frameReview.selectedRevision.width}×{frameReview.selectedRevision.height} · v{frameReview.selectedRevision.revision_number}</span>
              {/if}
              <button type="button" class="btn xs" onclick={() => void frameReview.refreshBoard()}>{frameReview.loading ? '…' : 'Actualiser'}</button>
            {:else if activeVideo}
              <strong>VIDÉO TIMELINE</strong>
              <span class="meta-inline mono">{activeVideo.trackName} · {formatTime(studio.playheadUs)}</span>
              <button type="button" class="btn xs" title="Ouvrir ce clip dans Montage vidéo" onclick={openSelectedInMontage}>Montage</button>
            {:else if frameReview.rightTab === 'timeline_images'}
              <strong>IMAGE TIMELINE</strong>
              {#if frameReview.selectedTimelineItem}
                <span class="meta-inline mono">
                  {frameReview.selectedTimelineItem.track_name} · {formatTime(frameReview.selectedTimelineItem.start_us)}
                </span>
                <button type="button" class="btn xs" title="Ouvrir cette image dans Montage vidéo" onclick={openSelectedInMontage}>Montage</button>
              {/if}
            {:else}
              <strong>CAPTURE</strong>
              {#if frameReview.selectedCaptureIndex !== null}
                <span class="meta-inline mono">{frameReview.captureFrames[frameReview.selectedCaptureIndex]?.timecode_str ?? ''}</span>
              {/if}
            {/if}

            <div class="preview-tools-right">
              <button
                type="button"
                class="btn xs"
                title={activeThumbnailSource.localPath ? 'Retoucher cette image dans l’Atelier Instant t (2.5D)' : 'Ouvrir l’Atelier Instant t à la tête de lecture'}
                onclick={openDesignWorkshop}
              >
                Atelier Instant t
              </button>
              <button
                type="button"
                class="btn xs"
                class:primary={frameReview.thumbnailMode}
                title="Ouvrir le Studio Miniature YouTube 1280×720"
                onclick={() => (frameReview.thumbnailMode = !frameReview.thumbnailMode)}
              >
                Miniature
              </button>
              <div class="zoom-controls">
                <button type="button" class="icon-btn" title="Dézoomer" onclick={() => (frameReview.zoom = Math.max(0.4, Number((frameReview.zoom - 0.15).toFixed(2))))}>−</button>
                <button type="button" class="btn xs mono" title="Réinitialiser le zoom" onclick={() => (frameReview.zoom = 1)}>{Math.round(frameReview.zoom * 100)}%</button>
                <button type="button" class="icon-btn" title="Zoomer" onclick={() => (frameReview.zoom = Math.min(5, Number((frameReview.zoom + 0.15).toFixed(2))))}>+</button>
              </div>
            </div>
          </div>

          <div
            class="preview-canvas"
            onpointerdown={startRegion}
            onpointerup={finishRegion}
            onclick={setPoint}
            onkeydown={(event) => {
              if (event.key === 'Enter') frameReview.draftAnchor = { type: 'point', x: 0.5, y: 0.5 };
            }}
            role="button"
            tabindex="0"
          >
            {#if frameReview.rightTab === 'design_board'}
              {#if frameReview.selectedRevision?.image_available}
                <img
                  src={previewUrl(frameReview.selectedRevision.relative_path)}
                  alt="Frame de conception"
                  style={`transform:scale(${frameReview.zoom})`}
                />
              {:else}
                <div class="empty-preview">{frameReview.loading ? 'Chargement…' : 'Aperçu disponible dès qu’une frame est sélectionnée.'}</div>
              {/if}
            {:else if activeVideo}
              {#key activeVideo.asset.path}
                <FrameReviewClipVideo
                  path={activeVideo.asset.path}
                  targetSec={sourceTimeSec(activeVideo.clip, studio.playheadUs)}
                  playing={studio.playing && studio.playheadUs >= activeVideo.startUs && studio.playheadUs < activeVideo.startUs + activeVideo.clip.duration_us}
                  zoom={frameReview.zoom}
                />
              {/key}
            {:else if frameReview.rightTab === 'timeline_images'}
              {#if frameReview.selectedTimelineItem}
                <img
                  src={previewUrl(frameReview.selectedTimelineItem.asset_path)}
                  alt={frameReview.selectedTimelineItem.asset_name}
                  style={`transform:scale(${frameReview.zoom})`}
                />
              {:else}
                <div class="empty-preview">
                  {timelineEmpty ? 'Aperçu inactif' : 'Clique sur une image à droite pour l’inspecter.'}
                </div>
              {/if}
            {:else}
              {#if frameReview.selectedCaptureIndex !== null}
                {@const frame = frameReview.captureFrames[frameReview.selectedCaptureIndex]}
                {#if frame}
                  <img src={previewUrl(frame.file_path)} alt={`Capture ${frame.timecode_str}`} style={`transform:scale(${frameReview.zoom})`} />
                {/if}
              {:else}
                <div class="empty-preview">Sélectionne une capture vidéo à droite.</div>
              {/if}
            {/if}
          </div>
        </section>

        {#if !(timelineEmpty && frameReview.rightTab === 'timeline_images')}
          <section class="comments-panel">
            <div class="panel-heading">
              <strong>{frameReview.rightTab === 'timeline_images' ? 'Repères & informations' : 'Commentaires · Facultatif'}</strong>
              {#if frameReview.rightTab !== 'timeline_images'}<span class="badge mono">{frameReview.comments.length}</span>{/if}
            </div>
            {#if activeVideo}
              <div class="timeline-info-block">
                <div class="details-grid">
                  <div><span>Piste</span><strong>{activeVideo.trackName}</strong></div>
                  <div><span>Plage</span><strong class="mono">{formatTime(activeVideo.startUs)}–{formatTime(activeVideo.startUs + activeVideo.clip.duration_us)}</strong></div>
                  <div><span>Durée</span><strong class="mono">{(activeVideo.clip.duration_us / 1_000_000).toFixed(1)} s</strong></div>
                  <div><span>Entrée source</span><strong class="mono">{formatTime(activeVideo.clip.source_in_us)}</strong></div>
                  <div><span>Format</span><strong class="mono">{activeVideo.asset.width}×{activeVideo.asset.height}</strong></div>
                </div>
                <div class="asset-path mono" title={activeVideo.asset.path}>{activeVideo.asset.path}</div>
                <button type="button" class="btn sm" onclick={() => capturesForClip(activeVideo)}>Extraire captures de ce clip</button>
                <div class="marker-row">
                  <input
                    class="text-input"
                    bind:value={frameReview.markerLabelDraft}
                    placeholder="Marqueur à la tête de lecture…"
                    onkeydown={(e) => e.key === 'Enter' && addClipMarker(activeVideo)}
                  />
                  <button type="button" class="btn sm" onclick={() => addClipMarker(activeVideo)}>+ Marqueur</button>
                </div>
              </div>
            {:else if frameReview.rightTab === 'timeline_images'}
              {#if frameReview.selectedTimelineItem}
                <div class="timeline-info-block">
                  <div class="details-grid">
                    <div><span>Piste</span><strong>{frameReview.selectedTimelineItem.track_name}</strong></div>
                    <div><span>Plage</span><strong class="mono">{formatTime(frameReview.selectedTimelineItem.start_us)}–{formatTime(frameReview.selectedTimelineItem.start_us + frameReview.selectedTimelineItem.duration_us)}</strong></div>
                    <div><span>Durée</span><strong class="mono">{(frameReview.selectedTimelineItem.duration_us / 1_000_000).toFixed(1)} s</strong></div>
                    <div><span>Effets</span><strong class="mono">{frameReview.selectedTimelineItem.effect_count}</strong></div>
                    <div><span>Format</span><strong class="mono">{frameReview.selectedTimelineItem.width}×{frameReview.selectedTimelineItem.height}</strong></div>
                  </div>
                  <div class="asset-path mono" title={frameReview.selectedTimelineItem.asset_path}>
                    {frameReview.selectedTimelineItem.asset_path}
                  </div>
                  <div class="marker-row">
                    <input
                      class="text-input"
                      bind:value={frameReview.markerLabelDraft}
                      placeholder="Ajouter un marqueur sur la timeline…"
                      onkeydown={(e) => e.key === 'Enter' && void frameReview.addMarkerForSelected()}
                    />
                    <button type="button" class="btn sm" onclick={() => void frameReview.addMarkerForSelected()}>+ Marqueur</button>
                  </div>
                </div>
              {:else}
                <div class="empty-preview">Clique sur une vignette à droite pour afficher ses métadonnées.</div>
              {/if}
            {:else}
              <div class="comments-layout">
                <div class="comments-list">
                  {#each frameReview.comments as comment (comment.comment_id)}
                    <div class="comment-card">
                      <div class="comment-meta">
                        <strong>{comment.kind === 'correct' ? 'Corriger' : comment.kind === 'redo' ? 'Refaire' : 'Remarque'} · v{comment.revision}</strong>
                        <button type="button" class="btn xs" onclick={() => void frameReview.resolveComment(comment.comment_id, comment.status !== 'resolved')}>
                          {comment.status === 'resolved' ? 'Rouvrir' : 'Résoudre'}
                        </button>
                      </div>
                      <p>{comment.body}</p>
                    </div>
                  {:else}
                    <div class="empty-preview">Aucun retour requis pour continuer.</div>
                  {/each}
                </div>
                <div class="comment-form">
                  <span class="muted">Nouvelle remarque · version ciblée</span>
                  <div class="kind-row">
                    <button type="button" class:active={frameReview.draftKind === 'correct'} onclick={() => (frameReview.draftKind = 'correct')}>Corriger</button>
                    <button type="button" class:active={frameReview.draftKind === 'redo'} onclick={() => (frameReview.draftKind = 'redo')}>Refaire</button>
                    <button type="button" class:active={frameReview.draftKind === 'note'} onclick={() => (frameReview.draftKind = 'note')}>Remarque</button>
                  </div>
                  <div class="anchor-row">
                    <button type="button" class:active={frameReview.draftAnchor.type === 'general'} onclick={() => (frameReview.draftAnchor = { type: 'general' })}>Texte</button>
                    <button type="button" class:active={frameReview.draftAnchor.type === 'point'} onclick={() => (frameReview.draftAnchor = { type: 'point', x: 0.5, y: 0.5 })}>Point</button>
                    <button type="button" class:active={frameReview.draftAnchor.type === 'region'} onclick={() => (frameReview.draftAnchor = { type: 'region', x: 0.25, y: 0.25, width: 0.5, height: 0.5 })}>Zone</button>
                  </div>
                  <textarea class="text-area" bind:value={frameReview.draftText} oninput={() => (frameReview.draftSaved = false)} placeholder="Écrire le retour…" rows="3"></textarea>
                  <div class="comment-actions">
                    <span>{frameReview.draftSaved ? 'Brouillon sauvegardé' : ''}</span>
                    <button type="button" class="btn sm" onclick={() => void frameReview.saveDraft()}>Sauvegarder</button>
                    <button type="button" class="btn sm primary" disabled={!frameReview.draftText.trim()} onclick={() => void frameReview.publishComment()}>Publier</button>
                  </div>
                </div>
              </div>
            {/if}
          </section>
        {/if}
      </section>

      <div
        class="frame-v-resizer"
        role="separator"
        aria-orientation="vertical"
        onpointerdown={startVertical}
        onpointermove={moveVertical}
        onpointerup={() => (verticalDrag = null)}
      ></div>

      <section class="frame-review-right">
        <div class="right-tabs">
          <button type="button" class:active={frameReview.rightTab === 'timeline_images'} onclick={() => (frameReview.rightTab = 'timeline_images')}>
            Plans ({timelineVisuals.length})
          </button>
          <button type="button" class:active={frameReview.rightTab === 'design_board'} onclick={() => (frameReview.rightTab = 'design_board')}>
            Planche ({totalBoardFrames})
          </button>
          <button type="button" class:active={frameReview.rightTab === 'video_captures'} onclick={() => (frameReview.rightTab = 'video_captures')}>
            Captures ({frameReview.captureFrames.length})
          </button>
        </div>

        {#if frameReview.rightTab === 'timeline_images'}
          <div class="timeline-tab">
            {#if timelineVisuals.length > 0 || planFiltersActive}
              <div class="track-chips">
                <button
                  type="button"
                  class="chip-btn"
                  class:active={frameReview.selectedTrackId === ''}
                  onclick={() => selectTrackFilter('')}
                >
                  Toutes ({totalTrackPlans || timelineVisuals.length})
                </button>
                {#each frameReview.timelineTracks as track (track.track_id)}
                  <button
                    type="button"
                    class="chip-btn"
                    class:active={frameReview.selectedTrackId === track.track_id}
                    onclick={() => selectTrackFilter(track.track_id)}
                  >
                    {track.track_name} ({track.image_count + track.video_clip_count})
                  </button>
                {/each}
              </div>
              <div class="tab-toolbar">
                <label class="vis-check">
                  <input
                    type="checkbox"
                    bind:checked={frameReview.visibleTracksOnly}
                    onchange={() => void frameReview.refreshTimeline()}
                  />
                  <span>Pistes visibles</span>
                </label>
                <input
                  class="text-input"
                  bind:value={frameReview.timelineQuery}
                  oninput={() => void frameReview.refreshTimeline()}
                  placeholder="Filtrer par nom…"
                />
                <div class="sort-toggle">
                  <button
                    type="button"
                    class="chip-btn"
                    class:active={frameReview.timelineSort === 'chronological'}
                    onclick={() => setSort('chronological')}
                  >
                    Chronologique
                  </button>
                  <button
                    type="button"
                    class="chip-btn"
                    class:active={frameReview.timelineSort === 'by_track'}
                    onclick={() => setSort('by_track')}
                  >
                    Par piste
                  </button>
                </div>
                <input type="range" min="0.55" max="2.6" step="0.05" bind:value={frameReview.gridZoom} />
              </div>
            {/if}
            <div class="timeline-grid" style={`--grid-scale:${frameReview.gridZoom}`}>
              {#each timelineVisuals as plan (plan.key)}
                {#if plan.kind === 'image'}
                  {@const entry = plan.entry}
                  <button
                    type="button"
                    class="timeline-card"
                    class:selected={!activeVideo && frameReview.selectedTimelineItem?.item_key === entry.item_key}
                    onclick={() => {
                      frameReview.selectedTimelineItem = entry;
                      selectPlan(entry.select_clip_id, entry.start_us);
                    }}
                  >
                    <img src={previewUrl(entry.asset_path)} alt={entry.asset_name} />
                    <div class="card-meta">
                      <strong class="card-name" title={entry.asset_name}>{entry.asset_name}</strong>
                      <span class="card-sub mono">{entry.track_name} · {formatTime(entry.start_us)} · {(entry.duration_us / 1_000_000).toFixed(1)} s</span>
                    </div>
                    <b>IMAGE</b>
                    {#if entry.disabled}<b>Désactivée</b>{/if}
                    {#if entry.effect_count > 0}<b>{entry.effect_count} {entry.effect_count <= 1 ? 'effet' : 'effets'}</b>{/if}
                  </button>
                {:else}
                  <button
                    type="button"
                    class="timeline-card"
                    class:selected={activeVideo?.clip.clip_id === plan.clip.clip_id}
                    onclick={() => selectPlan(plan.clip.clip_id, plan.startUs)}
                  >
                    <video src={`${previewUrl(plan.asset.path)}#t=${plan.clip.source_in_us / 1_000_000}`} muted playsinline preload="metadata"></video>
                    <div class="card-meta">
                      <strong class="card-name" title={plan.asset.name}>{plan.asset.name}</strong>
                      <span class="card-sub mono">{plan.trackName} · {formatTime(plan.startUs)} · {(plan.clip.duration_us / 1_000_000).toFixed(1)} s</span>
                    </div>
                    <b>VIDÉO</b>
                  </button>
                {/if}
              {:else}
                <div class="empty-action-box">
                  <div class="empty-action-title">Aucun plan à afficher</div>
                  <p class="empty-action-desc">Ajoute des visuels sur la timeline pour les inspecter, créer des miniatures ou ouvrir l’Atelier Instant t.</p>
                  <div class="empty-action-btns">
                    <button type="button" class="btn sm primary" onclick={() => app.openStudioView('montage_video')}>
                      Ouvrir Montage vidéo
                    </button>
                    <button type="button" class="btn sm" onclick={() => app.openStudioView('script_visuals')}>
                      Ouvrir Visuels
                    </button>
                    <button type="button" class="btn sm" onclick={openDesignWorkshop}>
                      Atelier Instant t
                    </button>
                  </div>
                </div>
              {/each}
            </div>
          </div>
        {:else if frameReview.rightTab === 'design_board'}
          <div class="board-tab">
            <div class="board-toolbar">
              <div>
                <strong>Frames de conception</strong>
                <span class="badge" class:success={frameReview.board?.approval_current}>{frameReview.board?.approval_current ? 'Validée' : 'À vérifier'}</span>
              </div>
              <button type="button" class="btn sm" onclick={() => (fullscreen = true)}>Agrandir</button>
            </div>
            {#each frameReview.board?.scenes ?? [] as scene (scene.scene_id)}
              <section class="scene-section">
                <h3>{scene.sequence}. {scene.title}</h3>
                <div class="board-grid">
                  {#each scene.frames as frame (frame.frame_id)}
                    {#each frame.revisions as revision (revision.revision_id)}
                      <button
                        type="button"
                        class:selected={frameReview.selectedRevisionId === revision.revision_id}
                        onclick={() => selectBoardRevision(frame.frame_id, revision.revision_id)}
                      >
                        {#if revision.image_available}
                          <img src={previewUrl(revision.relative_path)} alt={`${scene.title} · v${revision.revision_number}`} />
                        {:else}
                          <div class="empty-preview">v{revision.revision_number}</div>
                        {/if}
                        <span class="mono">v{revision.revision_number}</span>
                      </button>
                    {/each}
                  {/each}
                </div>
              </section>
            {:else}
              <div class="empty-action-box">
                <div class="empty-action-title">Aucune planche de conception</div>
                <p class="empty-action-desc">Actualise la planche ou lance un script agent pour générer les révisions.</p>
                <div class="empty-action-btns">
                  <button type="button" class="btn sm primary" onclick={() => void frameReview.refreshBoard()}>
                    Actualiser la planche
                  </button>
                  <button type="button" class="btn sm" onclick={() => app.openScreen('agent_scripts')}>
                    Ouvrir Scripts agents
                  </button>
                </div>
              </div>
            {/each}
          </div>
        {:else}
          <div class="captures-tab">
            <div class="tab-toolbar">
              <select class="text-select" bind:value={frameReview.selectedVideoPath} onchange={() => {
                frameReview.selectCaptureSource(frameReview.selectedVideoPath);
                void frameReview.refreshCaptures();
              }}>
                {#each frameReview.captureSources as source, idx (`${source.path}::${idx}`)}
                  <option value={source.path}>{source.label}</option>
                {:else}
                  <option value="" disabled>Aucune vidéo source</option>
                {/each}
              </select>
              <select class="text-select" bind:value={frameReview.captureMode}>
                <option value="intelligent">Intelligent (anti-flou)</option>
                <option value="every_second">1 s fixe</option>
              </select>
              <button type="button" class="btn sm primary" disabled={!frameReview.selectedVideoPath || frameReview.extracting} onclick={() => void frameReview.extractCaptures()}>
                {frameReview.extracting ? 'Extraction…' : 'Extraire les frames'}
              </button>
            </div>
            <div class="capture-status">
              <span class="mono muted">Stockage : {frameReview.captureFrames.length} frames · {(frameReview.totalCacheBytes / 1024 / 1024).toFixed(1)} Mo</span>
              <button type="button" class="btn xs" onclick={() => void frameReview.purgeCaptures()}>Vider</button>
            </div>
            <div class="capture-grid">
              {#each frameReview.captureFrames as frame, index (`${frame.frame_number}:${frame.timestamp_us}:${frame.sha256}:${index}`)}
                <button type="button" class:selected={frameReview.selectedCaptureIndex === index} onclick={() => (frameReview.selectedCaptureIndex = index)}>
                  <img src={previewUrl(frame.file_path)} alt={frame.timecode_str} />
                  <span class="mono">{frame.timecode_str}</span>
                  {#if frame.has_comment}<b>Commentée</b>{/if}
                </button>
              {:else}
                <div class="empty-action-box">
                  <div class="empty-action-title">Aucune capture extraite</div>
                  <p class="empty-action-desc">Sélectionne une vidéo source puis extrais les frames pour révision.</p>
                  <div class="empty-action-btns">
                    <button
                      type="button"
                      class="btn sm primary"
                      disabled={!frameReview.selectedVideoPath || frameReview.extracting}
                      onclick={() => void frameReview.extractCaptures()}
                    >
                      Extraire les frames
                    </button>
                    <button type="button" class="btn sm" onclick={() => app.openStudioView('montage_video')}>
                      Ouvrir Montage vidéo
                    </button>
                  </div>
                </div>
              {/each}
            </div>
          </div>
        {/if}
      </section>
    </div>
  {/if}

  <div
    class="frame-h-resizer"
    role="separator"
    aria-orientation="horizontal"
    onpointerdown={startHorizontal}
    onpointermove={moveHorizontal}
    onpointerup={() => (horizontalDrag = null)}
  ></div>
  <div class="frame-review-timeline" style={`height:${frameReview.timelineHeight}px`}>
    <StudioTimelineStrip timelineHeightPx={frameReview.timelineHeight} />
  </div>
</div>

{#if fullscreen}
  <div class="fullscreen-scrim" role="dialog" aria-modal="true">
    <div class="fullscreen-card">
      <div class="fullscreen-toolbar">
        <strong>Planche de conception</strong>
        <div>
          {#each [2, 3, 4] as count}
            <button type="button" class="btn xs" class:active={columns === count} onclick={() => (columns = count as 2 | 3 | 4)}>{count}</button>
          {/each}
          <button type="button" class="btn sm primary" onclick={() => void frameReview.approveBoard()}>Valider la planche</button>
          <button type="button" class="btn sm" onclick={() => (fullscreen = false)}>Fermer</button>
        </div>
      </div>
      <div class="fullscreen-board" style={`grid-template-columns:repeat(${columns}, minmax(0, 1fr))`}>
        {#each frameReview.board?.scenes ?? [] as scene (scene.scene_id)}
          {#each scene.frames as frame (frame.frame_id)}
            <button type="button" onclick={() => selectBoardRevision(frame.frame_id, frame.current.revision_id)}>
              {#if frame.current.image_available}<img src={previewUrl(frame.current.relative_path)} alt={`${scene.title} · v${frame.current.revision_number}`} />{/if}
              <span class="mono">{scene.sequence}.{frame.sequence} · v{frame.current.revision_number}</span>
            </button>
          {/each}
        {/each}
      </div>
    </div>
  </div>
{/if}

<style>
  .frame-review-root { height:100%; min-height:0; display:flex; flex-direction:column; background:var(--bg-app); color:var(--text-primary); font-variant-numeric:tabular-nums; }
  .frame-review-stage { min-height:280px; flex:1; display:flex; min-width:0; }
  .frame-review-left { min-width:380px; max-width:calc(100% - 320px); display:flex; flex-direction:column; gap:8px; }
  .frame-v-resizer { width:8px; flex:0 0 8px; cursor:col-resize; background:transparent; }
  .frame-v-resizer:hover { background:var(--accent-soft); }
  .frame-review-right { flex:1; min-width:300px; display:flex; flex-direction:column; border:1px solid var(--border-subtle); border-radius:var(--radius-panel); background:var(--bg-panel); overflow:hidden; }
  .preview-panel,.comments-panel { border:1px solid var(--border-subtle); background:var(--bg-panel); border-radius:var(--radius-panel); min-height:0; }
  .preview-panel { flex:1 1 60%; display:flex; flex-direction:column; overflow:hidden; }
  .comments-panel { flex:0 1 40%; overflow:auto; padding:10px; }
  .preview-toolbar,.board-toolbar,.tab-toolbar,.capture-status,.comment-actions,.panel-heading,.comment-meta { display:flex; align-items:center; gap:6px; }
  .preview-toolbar { height:38px; padding:0 10px; border-bottom:1px solid var(--separator); background:var(--bg-surface); flex-wrap:nowrap; overflow-x:auto; scrollbar-width:none; }
  .preview-toolbar strong { font-size:10.5px; letter-spacing:.06em; white-space:nowrap; flex-shrink:0; color:var(--text-secondary); }
  .preview-tools-right { margin-left:auto; display:inline-flex; align-items:center; gap:5px; flex-shrink:0; }
  .preview-toolbar .btn { white-space:nowrap; flex-shrink:0; }
  .meta-inline { font-size:11px; color:var(--text-secondary); min-width:0; flex:0 1 auto; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
  .zoom-controls { display:inline-flex; align-items:center; gap:2px; flex-shrink:0; }
  .preview-canvas { flex:1; min-height:170px; display:grid; place-items:center; overflow:hidden; background:var(--bg-canvas); position:relative; }
  .preview-canvas img { max-width:100%; max-height:100%; object-fit:contain; transition:transform .08s linear; }
  .empty-preview { width:100%; height:100%; min-height:70px; display:grid; place-items:center; color:var(--text-muted); font-size:11.5px; text-align:center; padding:10px; }
  .empty-action-box { grid-column: 1 / -1; width:100%; min-height:160px; padding:18px; border:1px dashed var(--separator); border-radius:var(--radius-panel); background:var(--bg-surface); display:flex; flex-direction:column; align-items:center; justify-content:center; gap:8px; text-align:center; box-sizing:border-box; }
  .empty-action-title { font-size:13px; font-weight:700; color:var(--text-primary); }
  .empty-action-desc { margin:0; font-size:12px; color:var(--text-muted); max-width:340px; line-height:1.45; }
  .empty-action-btns { display:flex; flex-wrap:wrap; justify-content:center; gap:8px; margin-top:4px; }
  .right-tabs { display:grid; grid-template-columns:repeat(3, minmax(0,1fr)); border-bottom:1px solid var(--separator); background:var(--bg-surface); }
  .right-tabs button { height:38px; border:0; border-right:1px solid var(--separator); background:transparent; color:var(--text-secondary); font-size:11.5px; font-weight:500; cursor:pointer; }
  .right-tabs button:last-child { border-right:0; }
  .right-tabs button.active { color:var(--accent); background:var(--bg-selection); box-shadow:inset 0 -2px var(--accent); font-weight:600; }
  .timeline-tab,.board-tab,.captures-tab { flex:1; min-height:0; overflow:auto; padding:10px; }
  .track-chips { display:flex; flex-wrap:wrap; gap:5px; margin-bottom:8px; }
  .chip-btn { height:24px; padding:0 9px; border-radius:999px; border:1px solid var(--border-subtle); background:var(--bg-surface); color:var(--text-secondary); font-size:11px; cursor:pointer; }
  .chip-btn.active { background:var(--bg-selection); border-color:var(--accent-stroke); color:var(--accent); font-weight:600; }
  .vis-check { display:inline-flex; align-items:center; gap:5px; font-size:11.5px; color:var(--text-secondary); cursor:pointer; }
  .sort-toggle { display:inline-flex; gap:4px; }
  .tab-toolbar { flex-wrap:wrap; margin-bottom:10px; }
  .tab-toolbar input[type="range"] { width:92px; }
  .timeline-grid,.capture-grid { display:grid; grid-template-columns:repeat(auto-fill,minmax(calc(144px * var(--grid-scale, 1)),1fr)); gap:8px; }
  .timeline-card,.capture-grid button,.board-grid button,.fullscreen-board button { border:1px solid var(--border-subtle); background:var(--bg-surface); color:var(--text-primary); border-radius:7px; overflow:hidden; padding:0; text-align:left; cursor:pointer; }
  .timeline-card.selected,.capture-grid button.selected,.board-grid button.selected { outline:2px solid var(--accent); background:var(--bg-selection); }
  .timeline-card img,.timeline-card video,.capture-grid img,.board-grid img,.fullscreen-board img { width:100%; aspect-ratio:16/9; object-fit:cover; display:block; }
  .card-meta { padding:6px 7px; display:flex; flex-direction:column; gap:2px; }
  .card-name { font-size:11px; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
  .card-sub { font-size:10px; color:var(--text-muted); }
  .capture-grid span,.board-grid span,.fullscreen-board span { display:block; padding:5px; font-size:11px; }
  .timeline-card b,.capture-grid b { display:inline-block; margin:0 6px 5px; font-size:9px; color:var(--accent); }
  .timeline-info-block { display:flex; flex-direction:column; gap:8px; margin-top:8px; }
  .asset-path { font-size:10.5px; color:var(--text-muted); overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
  .marker-row { display:flex; gap:6px; align-items:center; }
  .marker-row .text-input { flex:1; min-width:0; }
  .board-toolbar { justify-content:space-between; margin-bottom:8px; }
  .scene-section h3 { font-size:12px; margin:10px 0 6px; }
  .board-grid { display:grid; grid-template-columns:repeat(4,minmax(0,1fr)); gap:8px; }
  .capture-status { justify-content:space-between; margin-bottom:8px; }
  .comments-layout { display:grid; grid-template-columns:minmax(160px,.55fr) minmax(220px,.45fr); gap:10px; height:calc(100% - 28px); }
  .comments-list,.comment-form { min-height:0; overflow:auto; }
  .comment-card { border:1px solid var(--border-subtle); border-radius:6px; padding:8px; margin-bottom:8px; background:var(--bg-surface); }
  .comment-card p { margin:6px 0 0; font-size:12px; }
  .comment-meta { justify-content:space-between; }
  .comment-form { display:flex; flex-direction:column; gap:7px; }
  .kind-row,.anchor-row { display:flex; gap:5px; }
  .kind-row button,.anchor-row button { flex:1; height:26px; border:1px solid var(--border-subtle); background:var(--bg-surface); color:var(--text-primary); border-radius:5px; font-size:11px; cursor:pointer; }
  .kind-row button.active,.anchor-row button.active { border-color:var(--accent-stroke); background:var(--bg-selection); color:var(--accent); font-weight:600; }
  .comment-actions { justify-content:flex-end; }
  .comment-actions span { margin-right:auto; color:var(--text-secondary); font-size:10px; }
  .details-grid { display:grid; grid-template-columns:repeat(5,1fr); gap:8px; }
  .details-grid div { display:flex; flex-direction:column; }
  .details-grid span { color:var(--text-muted); font-size:10px; }
  .details-grid strong { font-size:11.5px; }
  .frame-h-resizer { height:8px; flex:0 0 8px; cursor:row-resize; background:transparent; }
  .frame-h-resizer:hover { background:var(--accent-soft); }
  .frame-review-timeline { flex:0 0 auto; overflow:hidden; }
  .stale-banner,.error-banner { height:34px; flex:0 0 34px; display:flex; align-items:center; justify-content:center; gap:10px; background:var(--bg-panel); border-bottom:1px solid var(--separator); }
  .error-banner { color:var(--error); }
  .fullscreen-scrim { position:fixed; inset:0; z-index:1000; background:rgba(0,0,0,.72); display:grid; place-items:center; }
  .fullscreen-card { width:calc(100vw - 40px); height:calc(100vh - 40px); background:var(--bg-app); border:1px solid var(--separator); border-radius:var(--radius-panel); overflow:hidden; display:flex; flex-direction:column; }
  .fullscreen-toolbar { height:46px; display:flex; align-items:center; justify-content:space-between; padding:0 12px; border-bottom:1px solid var(--separator); background:var(--bg-surface); }
  .fullscreen-toolbar div { display:flex; gap:6px; align-items:center; }
  .fullscreen-board { flex:1; min-height:0; overflow:auto; display:grid; gap:10px; padding:10px; }
</style>
