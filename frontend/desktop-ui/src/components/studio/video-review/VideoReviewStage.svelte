<script lang="ts">
  import { untrack } from 'svelte';
  import Icon from '../../Icon.svelte';
  import { app } from '../../../lib/state.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { hasAnyTimelineContent } from '../../../lib/videoReviewLive';
  import { videoReview, formatTimestamp } from '../../../lib/videoReviewStore.svelte';
  import VideoReviewCommentsPanel from './VideoReviewCommentsPanel.svelte';
  import VideoReviewCompareViewport from './VideoReviewCompareViewport.svelte';
  import VideoReviewScrubber from './VideoReviewScrubber.svelte';
  import { formatVersionMetaSummary, REVIEW_ANNOTATION_COLORS } from './videoReviewHelpers';

  interface Props {
    height?: number | null;
  }

  let { height = null }: Props = $props();

  let videoEl = $state<HTMLVideoElement | null>(null);
  let appliedSeek = $state(-1);
  let mediaError = $state<string | null>(null);

  const liveHasContent = $derived(hasAnyTimelineContent(studio.activeComp));
  const hasVersion = $derived(
    videoReview.sourceMode === 'live' ? liveHasContent : videoReview.currentVersion !== null,
  );
  const ready = $derived(
    videoReview.sourceMode === 'live' ? liveHasContent : videoReview.frameCount > 0,
  );
  const versionMetaSummary = $derived(
    videoReview.sourceMode === 'live'
      ? videoReview.liveIsAudioOnly
        ? `Audio seul · ${formatTimestamp(videoReview.effectiveDurationSeconds)}`
        : `Montage en direct · ${studio.activeComp?.width ?? 1920}×${studio.activeComp?.height ?? 1080} · ${Math.round(videoReview.effectiveFps)} i/s`
      : formatVersionMetaSummary(videoReview.currentVersion),
  );

  $effect(() => {
    const element = videoEl;
    const token = videoReview.seekToken;
    if (!element || token === appliedSeek) return;
    appliedSeek = token;
    const target = untrack(() => videoReview.currentTimeSeconds);
    if (Number.isFinite(target) && Math.abs(element.currentTime - target) > 0.02) {
      try {
        element.currentTime = Math.max(0, target);
      } catch {
        // Média pas encore prêt : la prochaine métadonnée réappliquera le temps.
      }
    }
  });

  $effect(() => {
    const element = videoEl;
    const playing = videoReview.isPlaying;
    if (!element) return;
    if (playing && element.paused) {
      void element.play().catch(() => videoReview.setPlaying(false));
    } else if (!playing && !element.paused) {
      element.pause();
    }
  });

  $effect(() => {
    const element = videoEl;
    if (!element) return;
    element.volume = videoReview.volume;
    element.muted = videoReview.muted;
  });

  $effect(() => {
    const path = videoReview.storagePath;
    mediaError = null;
    if (!path) videoReview.setPlaying(false);
  });

  function onLoadedMetadata(): void {
    const element = videoEl;
    if (!element) return;
    element.volume = videoReview.volume;
    element.muted = videoReview.muted;
    element.playbackRate = videoReview.playbackRate;
    element.currentTime = Math.max(0, videoReview.currentTimeSeconds);
  }

  function onTimeUpdate(): void {
    const element = videoEl;
    if (!element || !videoReview.isPlaying) return;
    videoReview.syncFromVideo(element.currentTime);
  }

  function onSeeked(): void {
    const element = videoEl;
    if (!element) return;
    videoReview.syncFromVideo(element.currentTime);
  }
</script>

<section
  class="vr-stage-panel"
  class:is-fullscreen={videoReview.stageFullscreen}
  style={height && !videoReview.stageFullscreen ? `height:${height}px` : ''}
>
  <header class="vr-stage-head">
    <div class="vr-stage-title">
      <h2>Aperçu</h2>
      {#if videoReview.frameIndexPending}
        <span class="vr-indexing"><i class="vr-spinner" aria-hidden="true"></i> Indexation des images…</span>
      {:else}
        <span class="vr-sub mono">{versionMetaSummary}</span>
      {/if}
    </div>
    <div class="vr-quick-select">
      <div class="vr-source-tabs" role="tablist" aria-label="Source de revue">
        <button
          type="button"
          class="vr-source-tab"
          class:active={videoReview.sourceMode === 'live'}
          disabled={!liveHasContent}
          onclick={() => videoReview.setSourceMode('live')}
        >
          ● Montage en direct
          {#if videoReview.liveIsAudioOnly && liveHasContent}
            <span class="vr-source-pill">Audio seul</span>
          {/if}
        </button>
        <button
          type="button"
          class="vr-source-tab"
          class:active={videoReview.sourceMode === 'render'}
          onclick={() => videoReview.setSourceMode('render')}
        >
          Rendus ({videoReview.renders.length})
        </button>
      </div>
      {#if videoReview.sourceMode === 'render'}
      <select
        aria-label="Rendu actif"
        value={videoReview.renderId}
        disabled={videoReview.renders.length === 0}
        onchange={(event) => void videoReview.selectRender(event.currentTarget.value)}
      >
        {#if videoReview.renders.length === 0}
          <option value="">Aucun rendu</option>
        {/if}
        {#each videoReview.renders as render (render.render_id)}
          <option value={render.render_id}>{render.name}</option>
        {/each}
      </select>
      <select
        aria-label="Version active"
        value={videoReview.versionId}
        disabled={videoReview.versions.length === 0}
        onchange={(event) => void videoReview.selectVersion(event.currentTarget.value)}
      >
        {#if videoReview.versions.length === 0}
          <option value="">Aucune version</option>
        {/if}
        {#each videoReview.versions as version (version.version_id)}
          <option value={version.version_id}>Version {version.version_number}</option>
        {/each}
      </select>
      {/if}
      <button
        type="button"
        class="vr-render-count"
        title="Ouvrir la bibliothèque › Rendus"
        onclick={() => {
          studio.libraryTab = 'renders';
          studio.libraryDrawerOpen = true;
        }}
      >
        Bibliothèque
      </button>
      {#if videoReview.canCompare}
        <div class="vr-seg-group">
          <button
            type="button"
            class="vr-pill-btn"
            class:active={videoReview.compareMode === 'single'}
            onclick={() => videoReview.setCompareMode('single')}
          >
            Simple
          </button>
          <button
            type="button"
            class="vr-pill-btn"
            class:active={videoReview.compareMode === 'wipe'}
            onclick={() => videoReview.setCompareMode('wipe')}
          >
            <Icon name="splitWipe" size={12} />
            <span>Rideau</span>
          </button>
          <button
            type="button"
            class="vr-pill-btn"
            class:active={videoReview.compareMode === 'side_by_side'}
            onclick={() => videoReview.setCompareMode('side_by_side')}
          >
            <Icon name="layout" size={12} />
            <span>Côte à côte</span>
          </button>
        </div>
        {#if videoReview.compareMode !== 'single'}
          <select
            aria-label="Version comparée"
            value={videoReview.compareVersionId}
            onchange={(e) => videoReview.setCompareVersion(e.currentTarget.value)}
          >
            {#each videoReview.versions.filter((v) => v.version_id !== videoReview.versionId) as v (v.version_id)}
              <option value={v.version_id}>v{v.version_number}</option>
            {/each}
          </select>
        {/if}
      {/if}
      {#if videoReview.stageFullscreen}
        <button
          type="button"
          class="vr-pill-btn active"
          title="Quitter le plein écran (Échap / F)"
          onclick={() => videoReview.setStageFullscreen(false)}
        >
          <Icon name="exitFullscreen" size={12} />
          <span>Quitter</span>
        </button>
      {/if}
    </div>
  </header>

  <VideoReviewCompareViewport
    bind:videoEl
    {mediaError}
    {onLoadedMetadata}
    {onTimeUpdate}
    {onSeeked}
    onPlay={() => videoReview.setPlaying(true)}
    onPause={() => videoReview.setPlaying(false)}
    onEnded={() => videoReview.setPlaying(false)}
    onError={() => (mediaError = 'Le lecteur n’est pas disponible. Vérifiez le fichier de la version.')}
  />

  {#if hasVersion}
    <VideoReviewScrubber />
    <div class="vr-controls">
    <div class="vr-controls-row">
      <button
        type="button"
        class="vr-icon-btn"
        disabled={!hasVersion}
        title="Revenir au début · Début"
        onclick={() => videoReview.goFirst()}
      >
        <Icon name="skipStart" size={13} />
      </button>
      <button
        type="button"
        class="vr-icon-btn"
        disabled={!hasVersion || !ready}
        title="Image précédente"
        onclick={() => videoReview.step(-1)}
      >
        <Icon name="stepBack" size={13} />
      </button>
      <button
        type="button"
        class="vr-icon-btn"
        class:active={videoReview.effectivePlaying}
        disabled={!hasVersion}
        title="Lecture ou pause · Espace"
        onclick={() => videoReview.togglePlay()}
      >
        <Icon name={videoReview.effectivePlaying ? 'pause' : 'play'} size={14} />
      </button>
      <button
        type="button"
        class="vr-icon-btn"
        disabled={!hasVersion || !ready}
        title="Image suivante"
        onclick={() => videoReview.step(1)}
      >
        <Icon name="stepForward" size={13} />
      </button>
      <button
        type="button"
        class="vr-icon-btn"
        disabled={!hasVersion}
        title="Aller à la dernière image · Fin"
        onclick={() => videoReview.goLast()}
      >
        <Icon name="skipEnd" size={13} />
      </button>
      <button type="button" class="vr-btn" disabled={!hasVersion} title="Reculer d’une seconde" onclick={() => videoReview.seekSeconds(videoReview.effectiveTimeSeconds - 1)}>
        − 1 s
      </button>
      <button type="button" class="vr-btn" disabled={!hasVersion} title="Avancer d’une seconde" onclick={() => videoReview.seekSeconds(videoReview.effectiveTimeSeconds + 1)}>
        ＋ 1 s
      </button>
      <span class="vr-divider" aria-hidden="true"></span>
      <button
        type="button"
        class="vr-pill-btn"
        class:active={videoReview.loopMode !== 'off'}
        disabled={!hasVersion}
        title={videoReview.loopMode === 'comment'
          ? 'Boucle : autour du commentaire'
          : videoReview.loopMode === 'all'
            ? 'Boucle : tout le rendu'
            : 'Boucle désactivée'}
        onclick={() => videoReview.cycleLoopMode()}
      >
        <Icon name="repeat" size={12} />
        {#if videoReview.loopMode === 'comment'}
          <span>Com</span>
        {/if}
      </button>
      <button
        type="button"
        class="vr-pill-btn mono"
        class:active={videoReview.playbackRate !== 1}
        disabled={!hasVersion}
        title="Vitesse de lecture (J / K / L)"
        onclick={() => videoReview.cyclePlaybackRate()}
      >
        {videoReview.playbackRate}×
      </button>
      <span class="vr-timecode mono" aria-live="off">
        {videoReview.currentFrameLabel} / {formatTimestamp(videoReview.effectiveDurationSeconds)}
      </span>
    </div>

    <div class="vr-controls-row align-end">
      <button
        type="button"
        class="vr-icon-btn"
        class:active={videoReview.muted}
        disabled={!hasVersion}
        title="Muet (M)"
        onclick={() => videoReview.toggleMuted()}
      >
        <Icon name={videoReview.muted ? 'volumeOff' : 'volume'} size={13} />
      </button>
      <input
        class="vr-volume"
        type="range"
        min="0"
        max="1"
        step="0.05"
        value={videoReview.volume}
        disabled={!hasVersion}
        aria-label="Volume"
        oninput={(event) => videoReview.setVolume(Number(event.currentTarget.value))}
      />
      <button
        type="button"
        class="vr-btn"
        class:active={videoReview.fitMode === 'fit'}
        disabled={!hasVersion}
        title="Adapter au cadre"
        onclick={() => videoReview.setFitMode('fit')}
      >
        Cadre
      </button>
      <button
        type="button"
        class="vr-btn"
        class:active={videoReview.fitMode === 'actual'}
        disabled={!hasVersion}
        title="Taille native"
        onclick={() => videoReview.setFitMode('actual')}
      >
        100 %
      </button>
      <span class="vr-divider" aria-hidden="true"></span>
      <button
        type="button"
        class="vr-pill-btn"
        class:active={videoReview.annotationTool === 'pin'}
        disabled={!hasVersion || (videoReview.sourceMode === 'render' && videoReview.compareMode !== 'single')}
        title="Épingle (1)"
        onclick={() => videoReview.setAnnotationTool(videoReview.annotationTool === 'pin' ? 'none' : 'pin')}
      >
        <Icon name="pin" size={12} />
        <span>Épingle</span>
      </button>
      <button
        type="button"
        class="vr-pill-btn"
        class:active={videoReview.annotationTool === 'arrow'}
        disabled={!hasVersion || (videoReview.sourceMode === 'render' && videoReview.compareMode !== 'single')}
        title="Flèche (2)"
        onclick={() => videoReview.setAnnotationTool(videoReview.annotationTool === 'arrow' ? 'none' : 'arrow')}
      >
        <span>↗ Flèche</span>
      </button>
      <button
        type="button"
        class="vr-pill-btn"
        class:active={videoReview.annotationTool === 'box'}
        disabled={!hasVersion || (videoReview.sourceMode === 'render' && videoReview.compareMode !== 'single')}
        title="Cadre (3)"
        onclick={() => videoReview.setAnnotationTool(videoReview.annotationTool === 'box' ? 'none' : 'box')}
      >
        <Icon name="annotationBox" size={12} />
        <span>Cadre</span>
      </button>
      <button
        type="button"
        class="vr-pill-btn"
        class:active={videoReview.annotationTool === 'circle'}
        disabled={!hasVersion || (videoReview.sourceMode === 'render' && videoReview.compareMode !== 'single')}
        title="Cercle (4)"
        onclick={() => videoReview.setAnnotationTool(videoReview.annotationTool === 'circle' ? 'none' : 'circle')}
      >
        <span>◯ Cercle</span>
      </button>
      <button
        type="button"
        class="vr-pill-btn"
        class:active={videoReview.annotationTool === 'freehand'}
        disabled={!hasVersion || (videoReview.sourceMode === 'render' && videoReview.compareMode !== 'single')}
        title="Dessin libre (5)"
        onclick={() => videoReview.setAnnotationTool(videoReview.annotationTool === 'freehand' ? 'none' : 'freehand')}
      >
        <span>✎ Dessin</span>
      </button>
      {#if videoReview.annotationTool !== 'none' || videoReview.draftShapes.length > 0}
        {#each REVIEW_ANNOTATION_COLORS as color (color)}
          <button
            type="button"
            class="vr-color-dot"
            class:active={videoReview.annotationColor === color}
            style="background:{color}"
            aria-label="Couleur d’annotation {color}"
            onclick={() => (videoReview.annotationColor = color)}
          ></button>
        {/each}
      {/if}
      {#if videoReview.draftShapes.length > 0}
        <button
          type="button"
          class="vr-pill-btn"
          title="Annuler le dernier tracé"
          onclick={() => videoReview.undoLastShape()}
        >
          <span>Annuler trait</span>
        </button>
        <button
          type="button"
          class="vr-icon-btn"
          title="Effacer les annotations brouillon"
          onclick={() => videoReview.clearDraftAnnotation()}
        >
          <Icon name="trash" size={12} />
        </button>
      {/if}
      <span class="vr-divider" aria-hidden="true"></span>
      <button
        type="button"
        class="vr-pill-btn"
        disabled={!hasVersion}
        title="Début de plage [A (I)"
        onclick={() => {
          if (!videoReview.composing) videoReview.beginComment();
        }}
      >
        <span>[A</span>
      </button>
      <button
        type="button"
        class="vr-pill-btn"
        disabled={!hasVersion}
        title="Fin de plage B] (O)"
        onclick={() => {
          const curUs =
            videoReview.sourceMode === 'live'
              ? studio.playheadUs
              : Math.round(videoReview.currentTimeSeconds * 1_000_000);
          videoReview.draftEndTimestampUs = curUs;
          if (!videoReview.composing) videoReview.beginComment();
        }}
      >
        <span>B]</span>
      </button>
      {#if videoReview.draftEndTimestampUs !== null}
        <button
          type="button"
          class="vr-pill-btn active"
          title="Effacer la plage [A → B]"
          onclick={() => (videoReview.draftEndTimestampUs = null)}
        >
          <span>B: {formatTimestamp(videoReview.draftEndTimestampUs / 1_000_000)} ×</span>
        </button>
      {/if}
      {#if videoReview.stageFullscreen}
        <button
          type="button"
          class="vr-pill-btn active"
          onclick={() => {
            videoReview.fullscreenDrawerOpen = true;
            videoReview.beginComment();
          }}
        >
          <span>Commenter (C)</span>
        </button>
      {/if}
    </div>

    <div class="vr-controls-row wrap">
      <input
        class="vr-time-input mono"
        placeholder="00:12.433"
        aria-label="Aller à un timecode"
        bind:value={videoReview.timeEntry}
        onkeydown={(event) => {
          if (event.key === 'Enter') videoReview.submitTimeEntry();
        }}
      />
      <button type="button" class="vr-btn" disabled={!hasVersion} onclick={() => videoReview.submitTimeEntry()}>
        Aller
      </button>
      <span class="vr-hint">J/K/L : navette · M : muet · F : plein écran · C : commenter</span>
      {#if videoReview.composing}
        <button type="button" class="vr-btn ghost" onclick={() => videoReview.cancelComposer()}>
          Annuler le commentaire
        </button>
      {/if}
      <button
        type="button"
        class="vr-pill-btn"
        disabled={!hasVersion || videoReview.frameCount === 0}
        onclick={() => void videoReview.shareInstant()}
      >
        <Icon name="share" size={12} />
        <span>Partager cet instant</span>
      </button>
      <button
        type="button"
        class="vr-icon-btn"
        class:active={videoReview.stageFullscreen}
        title="Plein écran (F)"
        onclick={() => videoReview.toggleStageFullscreen()}
      >
        <Icon name={videoReview.stageFullscreen ? 'exitFullscreen' : 'fullscreen'} size={13} />
      </button>
    </div>
    {#if videoReview.composing && videoReview.draftAnchor}
      <p class="vr-anchor mono">
        Ancrage figé · {formatTimestamp(videoReview.draftAnchor.timestampUs / 1_000_000)} · image {videoReview.draftAnchor.frameIndex + 1}
      </p>
    {/if}
  </div>
  {:else}
    <div class="vr-empty-footer">
      Les contrôles de lecture, de comparaison A/B et d’annotation s’activent dès qu’un rendu est chargé.
    </div>
  {/if}
  {#if videoReview.stageFullscreen && videoReview.fullscreenDrawerOpen}
    <aside class="vr-fullscreen-drawer" aria-label="Commentaires en plein écran">
      <div class="vr-fullscreen-drawer-head">
        <strong>Commentaires</strong>
        <button
          type="button"
          class="vr-icon-btn"
          title="Fermer le tiroir"
          onclick={() => (videoReview.fullscreenDrawerOpen = false)}
        >
          ×
        </button>
      </div>
      <VideoReviewCommentsPanel />
    </aside>
  {/if}
</section>

<style>
  .vr-stage-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
  }
  .vr-stage-title {
    display: flex;
    align-items: baseline;
    gap: 8px;
    flex-wrap: wrap;
  }
  .vr-stage-title h2 {
    margin: 0;
    font-size: 15px;
    font-weight: 700;
  }
  .vr-sub {
    font-size: 11px;
    color: var(--text-secondary);
  }
  .vr-indexing {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    color: var(--text-secondary);
  }
  .vr-spinner {
    width: 11px;
    height: 11px;
    border-radius: 50%;
    border: 2px solid var(--separator);
    border-top-color: var(--accent);
    animation: vr-spin 0.8s linear infinite;
  }
  @keyframes vr-spin {
    to {
      transform: rotate(360deg);
    }
  }
  .vr-quick-select {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    flex-wrap: wrap;
  }
  .vr-quick-select select {
    max-width: 170px;
    height: 26px;
    padding: 0 6px;
    background: var(--bg-surface);
    color: var(--text-primary);
    border: 1px solid var(--separator);
    border-radius: 6px;
    font-size: 11px;
  }
  .vr-render-count {
    height: 26px;
    padding: 0 8px;
    border-radius: 6px;
    border: none;
    background: var(--bg-surface);
    font-size: 10.5px;
    color: var(--text-secondary);
    white-space: nowrap;
    cursor: pointer;
  }
  .vr-render-count:hover {
    background: var(--bg-surface-hover);
    color: var(--text-primary);
  }
  .vr-controls-row {
    display: flex;
    align-items: center;
    gap: 4px;
    flex-wrap: wrap;
  }
  .vr-controls-row.align-end {
    justify-content: flex-end;
    min-height: 26px;
  }
  .vr-btn {
    min-height: 26px;
    padding: 2px 7px;
    font-size: 11.5px;
    border: 1px solid var(--separator);
    border-radius: 5px;
    background: var(--bg-surface);
    color: var(--text-primary);
    cursor: pointer;
  }
  .vr-btn:hover:not(:disabled) {
    background: var(--bg-surface-hover);
    border-color: var(--accent);
  }
  .vr-btn.active {
    background: var(--accent-soft);
    border-color: var(--accent);
    color: var(--accent);
  }
  .vr-btn.ghost {
    background: transparent;
  }
  .vr-btn:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .vr-divider {
    width: 1px;
    height: 18px;
    background: var(--separator);
    margin: 0 4px;
  }
  .vr-timecode {
    font-size: 11.5px;
    font-weight: 700;
    color: var(--text-primary);
    white-space: nowrap;
  }
  .vr-volume {
    width: 82px;
    accent-color: var(--accent);
  }
  .vr-time-input {
    width: 96px;
    height: 26px;
    padding: 0 7px;
    font-size: 12px;
    background: var(--bg-app);
    color: var(--text-primary);
    border: 1px solid var(--separator);
    border-radius: 5px;
  }
  .vr-hint {
    font-size: 10.5px;
    color: var(--text-muted);
    margin-left: 4px;
  }
  .vr-anchor {
    margin: 0;
    font-size: 10.5px;
    color: var(--text-secondary);
  }
  .mono {
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  }
  .vr-empty-footer {
    padding: 8px 12px;
    font-size: 11.5px;
    color: var(--text-muted);
    text-align: center;
  }
</style>
