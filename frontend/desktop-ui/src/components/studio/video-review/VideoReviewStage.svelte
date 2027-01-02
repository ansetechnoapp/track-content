<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import Icon from '../../Icon.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { hasAnyTimelineContent, isCompositionAudioOnly } from '../../../lib/videoReviewLive';
  import { videoReview, formatTimestamp } from '../../../lib/videoReviewStore.svelte';
  import { pushCloudReviewPackAction } from '../../../lib/videoReviewActions';
  import { visionMissions } from '../../../lib/visionMissions.svelte';
  import type { QuickShareResolution } from '../../../lib/videoReviewTypes';
  import VideoReviewCommentsPanel from './VideoReviewCommentsPanel.svelte';
  import VideoReviewCompareViewport from './VideoReviewCompareViewport.svelte';
  import VideoReviewScrubber from './VideoReviewScrubber.svelte';
  import VideoReviewTransportBar from './VideoReviewTransportBar.svelte';
  import { formatVersionMetaSummary } from './videoReviewHelpers';

  interface Props {
    height?: number | null;
    commentsOpen?: boolean;
    commentsIsDrawer?: boolean;
    onToggleComments?: () => void;
  }

  let {
    height = null,
    commentsOpen = true,
    commentsIsDrawer = false,
    onToggleComments,
  }: Props = $props();

  let videoEl = $state<HTMLVideoElement | null>(null);
  let appliedSeek = $state(-1);
  let mediaError = $state<string | null>(null);
  let stageWidth = $state(0);
  let stageHeight = $state(0);
  let quickShareMenuOpen = $state(false);
  let quickShareWrapEl = $state<HTMLDivElement | null>(null);
  let quickShareBtnEl = $state<HTMLButtonElement | null>(null);
  let quickShareMenuEl = $state<HTMLDivElement | null>(null);
  let quickShareMenuStyle = $state('');

  const liveHasContent = $derived(hasAnyTimelineContent(studio.activeComp));
  const liveAudioOnly = $derived(
    videoReview.liveIsAudioOnly || isCompositionAudioOnly(studio.activeComp),
  );
  const hasVersion = $derived(
    videoReview.sourceMode === 'live' ? liveHasContent : videoReview.currentVersion !== null,
  );
  const canQuickShare = $derived(
    videoReview.sourceMode === 'live'
      ? liveHasContent && !liveAudioOnly
      : videoReview.currentVersion !== null &&
        videoReview.currentVersion.width >= 2 &&
        videoReview.currentVersion.height >= 2,
  );
  const ready = $derived(
    videoReview.sourceMode === 'live' ? liveHasContent : videoReview.frameCount > 0,
  );
  const versionMetaSummary = $derived(
    videoReview.sourceMode === 'live'
      ? liveAudioOnly
        ? `Audio seul · ${formatTimestamp(videoReview.effectiveDurationSeconds)}`
        : `${studio.activeComp?.width ?? 1920}×${studio.activeComp?.height ?? 1080} · ${Math.round(videoReview.effectiveFps)} i/s`
      : formatVersionMetaSummary(videoReview.currentVersion),
  );
  const quickSharePercent = $derived(
    Math.round(Math.max(0, Math.min(1, videoReview.quickShare.progress)) * 100),
  );
  const outboxJob = $derived(visionMissions.outboxJob);
  const outboxRunning = $derived(Boolean(outboxJob?.running));
  const outboxPercent = $derived(
    Math.round(Math.max(0, Math.min(1, outboxJob?.progress ?? 0)) * 100),
  );

  const showTitleText = $derived(stageWidth === 0 || stageWidth >= 460);
  const showMetaSummary = $derived(stageWidth === 0 || stageWidth >= 780);
  const compactSourceLabel = $derived(stageWidth > 0 && stageWidth < 860);
  const showLibraryLabel = $derived(stageWidth === 0 || stageWidth >= 700);
  const showShareFullLabel = $derived(stageWidth === 0 || stageWidth >= 760);
  const showShareShortLabel = $derived(stageWidth >= 520 && stageWidth < 760);
  const showCommentsLabel = $derived(stageWidth === 0 || stageWidth >= 600);
  const showRenderSubbar = $derived(videoReview.sourceMode === 'render' && (stageWidth === 0 || stageWidth < 1040));

  function computeQuickShareMenuPosition(): void {
    const btn = quickShareBtnEl;
    if (!btn) return;
    const rect = btn.getBoundingClientRect();
    const pad = 8;
    const menuW = Math.min(quickShareMenuEl?.offsetWidth || 240, window.innerWidth - pad * 2);
    const menuH = Math.min(quickShareMenuEl?.offsetHeight || 152, window.innerHeight - pad * 2);
    const left = Math.max(pad, Math.min(rect.right - menuW, window.innerWidth - menuW - pad));
    const openUp = rect.bottom + 6 + menuH > window.innerHeight - pad && rect.top - 6 - menuH >= pad;
    const top = openUp
      ? Math.max(pad, rect.top - 6 - menuH)
      : Math.max(pad, Math.min(window.innerHeight - menuH - pad, rect.bottom + 6));
    quickShareMenuStyle = `left:${Math.round(left)}px;top:${Math.round(top)}px;`;
  }

  function closeQuickShareMenu(restoreFocus = false): void {
    if (!quickShareMenuOpen) return;
    quickShareMenuOpen = false;
    if (restoreFocus) quickShareBtnEl?.focus();
  }

  async function toggleQuickShareMenu(): Promise<void> {
    if (quickShareMenuOpen) {
      closeQuickShareMenu();
      return;
    }
    computeQuickShareMenuPosition();
    quickShareMenuOpen = true;
    await tick();
    computeQuickShareMenuPosition();
    quickShareMenuEl?.querySelector<HTMLButtonElement>('[role="menuitem"]')?.focus();
  }

  function launchQuickShare(resolution: QuickShareResolution): void {
    closeQuickShareMenu();
    void videoReview.startQuickShare(resolution);
  }

  function launchCloudOutboxPush(resolution: QuickShareResolution): void {
    closeQuickShareMenu();
    void pushCloudReviewPackAction(videoReview, resolution);
  }

  function onQuickShareMenuKeydown(event: KeyboardEvent): void {
    const items = Array.from(
      quickShareMenuEl?.querySelectorAll<HTMLButtonElement>('[role="menuitem"]') ?? [],
    );
    if (items.length === 0) return;
    const current = items.indexOf(document.activeElement as HTMLButtonElement);
    if (event.key === 'ArrowDown') {
      event.preventDefault();
      items[(current + 1 + items.length) % items.length]?.focus();
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      items[(current - 1 + items.length) % items.length]?.focus();
    } else if (event.key === 'Home') {
      event.preventDefault();
      items[0]?.focus();
    } else if (event.key === 'End') {
      event.preventDefault();
      items[items.length - 1]?.focus();
    }
  }

  function onStageWindowClick(event: MouseEvent): void {
    if (!quickShareMenuOpen) return;
    const target = event.target instanceof Node ? event.target : null;
    if (target && (quickShareWrapEl?.contains(target) || quickShareMenuEl?.contains(target))) {
      return;
    }
    closeQuickShareMenu();
  }

  // Capture-phase listeners: Escape prioritaire sur StudioVideoReviewView + repositionnement au scroll interne.
  onMount(() => {
    const onCaptureKeydown = (event: KeyboardEvent): void => {
      if (quickShareMenuOpen && event.key === 'Escape') {
        event.preventDefault();
        event.stopImmediatePropagation();
        closeQuickShareMenu(true);
      }
    };
    const onCaptureScrollOrResize = (): void => {
      if (quickShareMenuOpen) computeQuickShareMenuPosition();
    };
    window.addEventListener('keydown', onCaptureKeydown, true);
    window.addEventListener('scroll', onCaptureScrollOrResize, true);
    window.addEventListener('resize', onCaptureScrollOrResize);
    return () => {
      window.removeEventListener('keydown', onCaptureKeydown, true);
      window.removeEventListener('scroll', onCaptureScrollOrResize, true);
      window.removeEventListener('resize', onCaptureScrollOrResize);
    };
  });

  // Referme automatiquement le menu sur changement de source, projet, disponibilité ou démarrage.
  $effect(() => {
    void videoReview.sourceMode;
    void videoReview.projectId;
    void canQuickShare;
    void videoReview.quickShare.running;
    void outboxRunning;
    quickShareMenuOpen = false;
  });

  // Resynchronise le statut d'envoi Cloud (_vision_outbox/) dès qu'on ouvre ou change de projet.
  $effect(() => {
    const pid = videoReview.projectId;
    if (pid) void visionMissions.refreshOutboxStatus(pid);
  });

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

<svelte:window onclick={onStageWindowClick} />

<section
  class="vr-stage-panel"
  class:is-fullscreen={videoReview.stageFullscreen}
  style={height && !videoReview.stageFullscreen ? `height:${height}px` : ''}
  bind:clientWidth={stageWidth}
  bind:clientHeight={stageHeight}
>
  <header class="vr-stage-head">
    <div class="vr-stage-title">
      {#if showTitleText}
        <h2>Aperçu</h2>
      {/if}

      {#if videoReview.sourceMode === 'live' && studio.activeComp}
        {#if studio.compositions.length > 1}
          <div class="vr-chrono-select-wrap" title="Chronologie active : {studio.activeComp.name}">
            <Icon name="timeline" size={12} />
            <select
              class="vr-chrono-select"
              aria-label="Chronologie active"
              value={studio.activeComp.composition_id}
              onchange={(e) => studio.selectComposition(e.currentTarget.value)}
            >
              {#each studio.compositions as comp, idx (comp.composition_id)}
                <option value={comp.composition_id}>
                  {idx === 0 ? '★ ' : ''}{comp.name}
                </option>
              {/each}
            </select>
          </div>
        {:else}
          <span class="vr-chrono-badge" title="Chronologie active : {studio.activeComp.name}">
            <Icon name="timeline" size={12} />
            <span>{studio.activeComp.name}</span>
          </span>
        {/if}
      {/if}

      {#if videoReview.frameIndexPending}
        <span class="vr-indexing"><i class="vr-spinner" aria-hidden="true"></i> Indexation…</span>
      {:else if showMetaSummary}
        <span class="vr-sub mono">{versionMetaSummary}</span>
      {/if}
    </div>

    <div class="vr-quick-select">
      <div class="vr-source-tabs" role="tablist" aria-label="Source de revue">
        <button
          type="button"
          role="tab"
          aria-selected={videoReview.sourceMode === 'live'}
          class="vr-source-tab"
          class:active={videoReview.sourceMode === 'live'}
          disabled={!liveHasContent}
          title={studio.activeComp
            ? `Montage en direct · ${studio.activeComp.name}`
            : 'Montage en direct'}
          onclick={() => videoReview.setSourceMode('live')}
        >
          <span class="vr-live-dot" aria-hidden="true"></span>
          <span>{compactSourceLabel ? 'Direct' : 'Montage en direct'}</span>
          {#if liveAudioOnly && liveHasContent && !compactSourceLabel}
            <span class="vr-source-pill">Audio</span>
          {/if}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={videoReview.sourceMode === 'render'}
          class="vr-source-tab"
          class:active={videoReview.sourceMode === 'render'}
          onclick={() => videoReview.setSourceMode('render')}
        >
          Rendus ({videoReview.renders.length})
        </button>
      </div>

      {#if videoReview.sourceMode === 'render' && !showRenderSubbar}
        <select
          class="vr-head-select"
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
          class="vr-head-select"
          aria-label="Version active"
          value={videoReview.versionId}
          disabled={videoReview.versions.length === 0}
          onchange={(event) => void videoReview.selectVersion(event.currentTarget.value)}
        >
          {#if videoReview.versions.length === 0}
            <option value="">Aucune version</option>
          {/if}
          {#each videoReview.versions as version (version.version_id)}
            <option value={version.version_id}>v{version.version_number}</option>
          {/each}
        </select>
      {/if}

      <button
        type="button"
        class="vr-head-btn"
        aria-label="Ouvrir la bibliothèque des rendus"
        title="Ouvrir la bibliothèque › Rendus"
        onclick={() => {
          studio.libraryTab = 'renders';
          studio.libraryDrawerOpen = true;
        }}
      >
        <Icon name="bookmark" size={12} />
        {#if showLibraryLabel}<span>Bibliothèque</span>{/if}
      </button>

      <div class="vr-quick-share-wrap" bind:this={quickShareWrapEl}>
        <button
          bind:this={quickShareBtnEl}
          type="button"
          class="vr-head-btn vr-quick-share-btn"
          class:active={quickShareMenuOpen || videoReview.quickShare.running || outboxRunning}
          disabled={!canQuickShare || videoReview.quickShare.running || outboxRunning || videoReview.quickShare.busyOtherProject}
          aria-haspopup="menu"
          aria-expanded={quickShareMenuOpen}
          aria-label="Partage rapide"
          title={videoReview.quickShare.busyOtherProject
            ? 'Un partage rapide est déjà en cours sur un autre projet'
            : 'Exporter toute la vidéo en 240p ou 360p pour recueillir des retours rapidement'}
          onclick={() => void toggleQuickShareMenu()}
        >
          {#if videoReview.quickShare.running}
            <i class="vr-spinner" aria-hidden="true"></i>
            <span class="mono">{videoReview.quickShare.resolution}p · {quickSharePercent} %</span>
          {:else if outboxRunning && outboxJob}
            <i class="vr-spinner" aria-hidden="true"></i>
            <span class="mono">Cloud {outboxJob.resolution}p · {outboxPercent} %</span>
          {:else}
            <Icon name="share" size={12} />
            {#if showShareFullLabel}
              <span>Partage rapide</span>
            {:else if showShareShortLabel}
              <span>Partage</span>
            {/if}
            <span class="vr-caret" aria-hidden="true">▾</span>
          {/if}
        </button>
        {#if quickShareMenuOpen && !videoReview.quickShare.running && !outboxRunning}
          <div
            bind:this={quickShareMenuEl}
            class="vr-quick-share-menu"
            style={quickShareMenuStyle}
            role="menu"
            tabindex="-1"
            aria-label="Qualité du partage rapide"
            onkeydown={onQuickShareMenuKeydown}
          >
            <div class="vr-quick-share-head">Vidéo complète légère pour revue</div>
            <button
              type="button"
              role="menuitem"
              class="vr-quick-share-opt"
              onclick={() => launchQuickShare(240)}
            >
              <span class="vr-quick-share-opt-title">
                <strong>240p · Ultra-léger</strong>
                <span class="vr-quick-share-badge mono">240p</span>
              </span>
              <span class="vr-quick-share-opt-sub">Envoi très rapide, poids minimal</span>
            </button>
            <button
              type="button"
              role="menuitem"
              class="vr-quick-share-opt"
              onclick={() => launchQuickShare(360)}
            >
              <span class="vr-quick-share-opt-title">
                <strong>360p · Équilibré</strong>
                <span class="vr-quick-share-badge mono">360p</span>
              </span>
              <span class="vr-quick-share-opt-sub">Textes plus lisibles, fichier léger</span>
            </button>
            <div class="vr-quick-share-head">Pont Google Drive (_vision_outbox/)</div>
            <button
              type="button"
              role="menuitem"
              class="vr-quick-share-opt"
              onclick={() => launchCloudOutboxPush(240)}
            >
              <span class="vr-quick-share-opt-title">
                <strong>Drive Cloud · 240p + Storyboard</strong>
                <span class="vr-quick-share-badge mono">Cloud</span>
              </span>
              <span class="vr-quick-share-opt-sub">Pack autonome (_vision_outbox) ultra-léger</span>
            </button>
            <button
              type="button"
              role="menuitem"
              class="vr-quick-share-opt"
              onclick={() => launchCloudOutboxPush(360)}
            >
              <span class="vr-quick-share-opt-title">
                <strong>Drive Cloud · 360p + Storyboard</strong>
                <span class="vr-quick-share-badge mono">Cloud</span>
              </span>
              <span class="vr-quick-share-opt-sub">Pack autonome + INSTRUCTIONS.md pour tout chat</span>
            </button>
          </div>
        {/if}
      </div>

      {#if !videoReview.stageFullscreen && onToggleComments}
        <button
          type="button"
          class="vr-head-btn vr-comments-toggle"
          class:active={commentsOpen}
          aria-expanded={commentsOpen}
          title={commentsOpen
            ? 'Masquer le panneau Commentaires'
            : commentsIsDrawer
              ? 'Ouvrir les commentaires en tiroir (C)'
              : 'Afficher le panneau Commentaires'}
          onclick={onToggleComments}
        >
          <Icon name="comment" size={12} />
          {#if showCommentsLabel}<span>Commentaires</span>{/if}
          <span class="vr-count-mini mono">{videoReview.comments.length}</span>
        </button>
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

  {#if videoReview.sourceMode === 'render' && (showRenderSubbar || videoReview.canCompare)}
    <div class="vr-render-subbar">
      {#if showRenderSubbar}
        <select
          class="vr-head-select"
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
          class="vr-head-select"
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
      {#if videoReview.canCompare}
        <div class="vr-seg-group">
          <button
            type="button"
            class="vr-seg-btn"
            class:active={videoReview.compareMode === 'single'}
            onclick={() => videoReview.setCompareMode('single')}
          >
            Simple
          </button>
          <button
            type="button"
            class="vr-seg-btn"
            class:active={videoReview.compareMode === 'wipe'}
            onclick={() => videoReview.setCompareMode('wipe')}
          >
            <Icon name="splitWipe" size={12} />
            <span>Rideau</span>
          </button>
          <button
            type="button"
            class="vr-seg-btn"
            class:active={videoReview.compareMode === 'side_by_side'}
            onclick={() => videoReview.setCompareMode('side_by_side')}
          >
            <Icon name="layout" size={12} />
            <span>Côte à côte</span>
          </button>
        </div>
        {#if videoReview.compareMode !== 'single'}
          <select
            class="vr-head-select"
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
    </div>
  {/if}

  {#if videoReview.quickShare.running || videoReview.quickShare.lastPath || videoReview.quickShare.error}
    <div
      class="vr-quick-share-banner"
      class:is-error={Boolean(videoReview.quickShare.error)}
      role={videoReview.quickShare.error ? 'alert' : 'status'}
    >
      {#if videoReview.quickShare.running}
        <i class="vr-spinner" aria-hidden="true"></i>
        <span class="vr-quick-share-msg">
          Partage {videoReview.quickShare.resolution}p ({quickSharePercent} %) · {videoReview.quickShare.message}
        </span>
        <button
          type="button"
          class="vr-btn"
          onclick={() => void videoReview.cancelQuickShare()}
        >
          Annuler
        </button>
      {:else if videoReview.quickShare.error}
        <span class="vr-quick-share-msg">{videoReview.quickShare.error}</span>
        <button
          type="button"
          class="vr-btn"
          onclick={() => videoReview.dismissQuickShareBanner()}
        >
          Fermer
        </button>
      {:else if videoReview.quickShare.lastPath}
        <span class="vr-quick-share-msg" title={videoReview.quickShare.lastPath}>
          {videoReview.quickShare.message}
        </span>
        <button
          type="button"
          class="vr-btn"
          onclick={() => videoReview.dismissQuickShareBanner()}
        >
          OK
        </button>
      {/if}
    </div>
  {/if}

  {#if outboxJob}
    <div
      class="vr-quick-share-banner"
      class:is-error={outboxJob.stage === 'error'}
      role={outboxJob.stage === 'error' ? 'alert' : 'status'}
    >
      {#if outboxJob.running}
        <i class="vr-spinner" aria-hidden="true"></i>
        <span class="vr-quick-share-msg">
          Drive Cloud · <strong>{outboxJob.compositionName}</strong> ({outboxJob.resolution}p · {outboxPercent} %) · {outboxJob.message}
        </span>
        <progress value={outboxPercent} max="100" aria-label="Progression de l'envoi Cloud"></progress>
        <button
          type="button"
          class="vr-btn"
          onclick={() => void visionMissions.cancelOutboxPush()}
        >
          Annuler
        </button>
      {:else if outboxJob.stage === 'error'}
        <span class="vr-quick-share-msg">
          Drive Cloud ({outboxJob.compositionName}) : {outboxJob.error || outboxJob.message}
        </span>
        <button
          type="button"
          class="vr-btn"
          onclick={() => visionMissions.dismissOutboxJob()}
        >
          Fermer
        </button>
      {:else}
        <span class="vr-quick-share-msg">
          Drive Cloud · <strong>{outboxJob.compositionName}</strong> — {outboxJob.message}
        </span>
        <button
          type="button"
          class="vr-btn"
          onclick={() => visionMissions.dismissOutboxJob()}
        >
          OK
        </button>
      {/if}
    </div>
  {/if}

  {#if videoReview.notice}
    <div class="vr-quick-share-banner" role="status">
      <span class="vr-quick-share-msg">{videoReview.notice}</span>
      <button type="button" class="vr-btn" onclick={() => (videoReview.notice = null)}>OK</button>
    </div>
  {/if}

  <div class="vr-viewport-wrap">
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

    {#if videoReview.stageFullscreen && videoReview.fullscreenDrawerOpen}
      <aside class="vr-fullscreen-drawer" aria-label="Commentaires en plein écran">
        <VideoReviewCommentsPanel
          isDrawer={true}
          onClose={() => (videoReview.fullscreenDrawerOpen = false)}
        />
      </aside>
    {/if}
  </div>

  {#if hasVersion}
    <VideoReviewScrubber />
    <VideoReviewTransportBar {hasVersion} {ready} {stageWidth} {stageHeight} />
  {:else}
    <div class="vr-empty-footer">
      Les contrôles de lecture, de comparaison A/B et d’annotation s’activent dès qu’un rendu est chargé.
    </div>
  {/if}
</section>
