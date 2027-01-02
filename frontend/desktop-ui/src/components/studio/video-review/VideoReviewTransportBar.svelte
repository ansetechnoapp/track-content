<script lang="ts">
  import { onMount, tick } from 'svelte';
  import Icon from '../../Icon.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { formatTimestamp, videoReview } from '../../../lib/videoReviewStore.svelte';
  import { REVIEW_ANNOTATION_COLORS } from './videoReviewHelpers';

  interface Props {
    hasVersion: boolean;
    ready: boolean;
    stageWidth: number;
    stageHeight: number;
  }

  let { hasVersion, ready, stageWidth, stageHeight }: Props = $props();

  let editingTimecode = $state(false);
  let tcInputEl = $state<HTMLInputElement | null>(null);
  let toolsToggleOpen = $state(false);
  let overflowOpen = $state(false);
  let shortcutsOpen = $state(false);
  let overflowBtnEl = $state<HTMLButtonElement | null>(null);
  let overflowPopEl = $state<HTMLDivElement | null>(null);
  let overflowStyle = $state('');
  let shortcutsBtnEl = $state<HTMLButtonElement | null>(null);
  let shortcutsPopEl = $state<HTMLDivElement | null>(null);
  let shortcutsStyle = $state('');

  const isUltraCompact = $derived(stageWidth > 0 && stageWidth < 560);
  const isCompactWidth = $derived(stageWidth > 0 && stageWidth < 760);
  const isLowHeight = $derived(stageHeight > 0 && stageHeight < 460);
  const showVolumeSlider = $derived(stageWidth === 0 || stageWidth >= 680);
  const showFrameIndex = $derived(stageWidth === 0 || stageWidth >= 640);
  const showFullZoomPair = $derived(stageWidth === 0 || stageWidth >= 660);
  const showToolLabels = $derived(stageWidth === 0 || stageWidth >= 780);
  const canShareInstant = $derived(
    videoReview.sourceMode === 'render' && hasVersion && videoReview.frameCount > 0,
  );
  const annotationDisabled = $derived(
    !hasVersion || (videoReview.sourceMode === 'render' && videoReview.compareMode !== 'single'),
  );
  const hasActiveReviewTool = $derived(
    videoReview.annotationTool !== 'none' ||
      videoReview.draftShapes.length > 0 ||
      videoReview.draftEndTimestampUs !== null,
  );
  const collapseToolsRow = $derived(isUltraCompact || isLowHeight);
  const showToolsRow = $derived(!collapseToolsRow || toolsToggleOpen || hasActiveReviewTool);

  const currentTimeStr = $derived(formatTimestamp(videoReview.effectiveTimeSeconds));
  const durationStr = $derived(formatTimestamp(videoReview.effectiveDurationSeconds));
  const currentFrameNumber = $derived(
    videoReview.sourceMode === 'live'
      ? Math.floor(videoReview.effectiveTimeSeconds * videoReview.effectiveFps) + 1
      : videoReview.currentFrameIndex + 1,
  );

  function computeFixedPopoverStyle(
    anchor: HTMLButtonElement | null,
    pop: HTMLDivElement | null,
    fallbackW: number,
    fallbackH: number,
  ): string {
    if (!anchor) return '';
    const rect = anchor.getBoundingClientRect();
    const pad = 10;
    const popW = Math.min(pop?.offsetWidth || fallbackW, window.innerWidth - pad * 2);
    const popH = Math.min(pop?.offsetHeight || fallbackH, window.innerHeight - pad * 2);
    const left = Math.max(pad, Math.min(rect.right - popW, window.innerWidth - popW - pad));
    const preferUp = rect.top - 6 - popH >= pad;
    const top = preferUp
      ? Math.max(pad, rect.top - 6 - popH)
      : Math.max(pad, Math.min(window.innerHeight - popH - pad, rect.bottom + 6));
    return `left:${Math.round(left)}px;top:${Math.round(top)}px;`;
  }

  function repositionPopovers(): void {
    if (overflowOpen) {
      overflowStyle = computeFixedPopoverStyle(overflowBtnEl, overflowPopEl, 232, 180);
    }
    if (shortcutsOpen) {
      shortcutsStyle = computeFixedPopoverStyle(shortcutsBtnEl, shortcutsPopEl, 276, 250);
    }
  }

  async function toggleOverflowMenu(): Promise<void> {
    if (overflowOpen) {
      overflowOpen = false;
      return;
    }
    shortcutsOpen = false;
    overflowStyle = computeFixedPopoverStyle(overflowBtnEl, null, 232, 180);
    overflowOpen = true;
    await tick();
    repositionPopovers();
  }

  async function toggleShortcutsPopover(): Promise<void> {
    if (shortcutsOpen) {
      shortcutsOpen = false;
      return;
    }
    overflowOpen = false;
    shortcutsStyle = computeFixedPopoverStyle(shortcutsBtnEl, null, 276, 250);
    shortcutsOpen = true;
    await tick();
    repositionPopovers();
  }

  async function openTimecodeEditor(): Promise<void> {
    if (!hasVersion) return;
    videoReview.timeEntry = currentTimeStr;
    editingTimecode = true;
    await tick();
    tcInputEl?.focus();
    tcInputEl?.select();
  }

  function submitInlineTimecode(): void {
    const ok = videoReview.submitTimeEntry();
    if (ok) editingTimecode = false;
  }

  function onWindowClick(event: MouseEvent): void {
    const target = event.target instanceof Node ? event.target : null;
    if (
      overflowOpen &&
      target &&
      !overflowBtnEl?.contains(target) &&
      !overflowPopEl?.contains(target)
    ) {
      overflowOpen = false;
    }
    if (
      shortcutsOpen &&
      target &&
      !shortcutsBtnEl?.contains(target) &&
      !shortcutsPopEl?.contains(target)
    ) {
      shortcutsOpen = false;
    }
  }

  // Capture-phase Escape + scroll reposition: consomme Escape AVANT StudioVideoReviewView.
  onMount(() => {
    const onCaptureKeydown = (event: KeyboardEvent): void => {
      if (event.key !== 'Escape') return;
      if (overflowOpen) {
        event.preventDefault();
        event.stopImmediatePropagation();
        overflowOpen = false;
        overflowBtnEl?.focus();
      } else if (shortcutsOpen) {
        event.preventDefault();
        event.stopImmediatePropagation();
        shortcutsOpen = false;
        shortcutsBtnEl?.focus();
      } else if (editingTimecode) {
        event.preventDefault();
        event.stopImmediatePropagation();
        editingTimecode = false;
      }
    };
    const onCaptureScrollOrResize = (): void => {
      if (overflowOpen || shortcutsOpen) repositionPopovers();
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

  function markRangeEnd(): void {
    const curUs =
      videoReview.sourceMode === 'live'
        ? studio.playheadUs
        : Math.round(videoReview.currentTimeSeconds * 1_000_000);
    videoReview.draftEndTimestampUs = curUs;
    if (!videoReview.composing) videoReview.beginComment();
  }

  function toggleAnnotationTool(tool: 'pin' | 'arrow' | 'box' | 'circle' | 'freehand'): void {
    videoReview.setAnnotationTool(videoReview.annotationTool === tool ? 'none' : tool);
  }
</script>

<svelte:window onclick={onWindowClick} />

<div class="vr-controls" class:is-compact={isCompactWidth} class:is-ultra={isUltraCompact}>
  <!-- Rangée 1 : Transport, Timecode inline, Vitesse, Volume, Zoom & Plein écran -->
  <div class="vr-controls-row vr-transport-row">
    <div class="vr-ctrl-group vr-tc-group">
      {#if editingTimecode}
        <div class="vr-tc-inline-form">
          <input
            bind:this={tcInputEl}
            class="vr-time-input mono"
            placeholder="00:12.433"
            aria-label="Aller à un timecode"
            bind:value={videoReview.timeEntry}
            onkeydown={(event) => {
              if (event.key === 'Enter') {
                event.preventDefault();
                submitInlineTimecode();
              } else if (event.key === 'Escape') {
                event.preventDefault();
                editingTimecode = false;
              }
            }}
            onblur={() => (editingTimecode = false)}
          />
          <button
            type="button"
            class="vr-btn vr-btn-xs"
            onmousedown={(e) => e.preventDefault()}
            onclick={submitInlineTimecode}
          >
            Aller
          </button>
        </div>
      {:else}
        <button
          type="button"
          class="vr-tc-btn mono"
          disabled={!hasVersion}
          title="Cliquer pour saisir un timecode exact"
          onclick={() => void openTimecodeEditor()}
        >
          <span class="vr-tc-cur">{currentTimeStr}</span>
          {#if !isUltraCompact}
            <span class="vr-tc-sep">/</span>
            <span class="vr-tc-dur">{durationStr}</span>
          {/if}
          {#if showFrameIndex}
            <span class="vr-tc-frame">· img {currentFrameNumber}</span>
          {/if}
        </button>
      {/if}
    </div>

    <div class="vr-ctrl-group vr-playback-group">
      {#if !isUltraCompact}
        <button
          type="button"
          class="vr-icon-btn"
          disabled={!hasVersion}
          aria-label="Revenir au début"
          title="Revenir au début · Début"
          onclick={() => videoReview.goFirst()}
        >
          <Icon name="skipStart" size={13} />
        </button>
      {/if}
      <button
        type="button"
        class="vr-icon-btn"
        disabled={!hasVersion || !ready}
        aria-label="Image précédente"
        title="Image précédente · ←"
        onclick={() => videoReview.step(-1)}
      >
        <Icon name="stepBack" size={13} />
      </button>
      <button
        type="button"
        class="vr-icon-btn vr-play-btn"
        class:active={videoReview.effectivePlaying}
        disabled={!hasVersion}
        aria-label={videoReview.effectivePlaying ? 'Pause' : 'Lecture'}
        title="Lecture ou pause · Espace"
        onclick={() => videoReview.togglePlay()}
      >
        <Icon name={videoReview.effectivePlaying ? 'pause' : 'play'} size={14} />
      </button>
      <button
        type="button"
        class="vr-icon-btn"
        disabled={!hasVersion || !ready}
        aria-label="Image suivante"
        title="Image suivante · →"
        onclick={() => videoReview.step(1)}
      >
        <Icon name="stepForward" size={13} />
      </button>
      {#if !isUltraCompact}
        <button
          type="button"
          class="vr-icon-btn"
          disabled={!hasVersion}
          aria-label="Aller à la dernière image"
          title="Aller à la dernière image · Fin"
          onclick={() => videoReview.goLast()}
        >
          <Icon name="skipEnd" size={13} />
        </button>
        <span class="vr-divider" aria-hidden="true"></span>
        <button
          type="button"
          class="vr-btn vr-step-sec"
          disabled={!hasVersion}
          title="Reculer d’une seconde · Maj+←"
          onclick={() => videoReview.seekSeconds(videoReview.effectiveTimeSeconds - 1)}
        >
          −1 s
        </button>
        <button
          type="button"
          class="vr-btn vr-step-sec"
          disabled={!hasVersion}
          title="Avancer d’une seconde · Maj+→"
          onclick={() => videoReview.seekSeconds(videoReview.effectiveTimeSeconds + 1)}
        >
          +1 s
        </button>
      {/if}
    </div>

    <div class="vr-ctrl-group vr-right-group">
      {#if !isUltraCompact}
        <button
          type="button"
          class="vr-pill-btn"
          class:active={videoReview.loopMode !== 'off'}
          disabled={!hasVersion}
          aria-label="Mode boucle"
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
      {/if}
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
      <button
        type="button"
        class="vr-icon-btn"
        class:active={videoReview.muted}
        disabled={!hasVersion}
        aria-label={videoReview.muted ? 'Réactiver le son' : 'Muet'}
        title="Muet (M)"
        onclick={() => videoReview.toggleMuted()}
      >
        <Icon name={videoReview.muted ? 'volumeOff' : 'volume'} size={13} />
      </button>
      {#if showVolumeSlider}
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
      {/if}
      {#if !isUltraCompact}
        {#if showFullZoomPair}
          <div class="vr-seg-group" role="group" aria-label="Mise à l’échelle du lecteur">
            <button
              type="button"
              class="vr-seg-btn"
              class:active={videoReview.fitMode === 'fit'}
              disabled={!hasVersion}
              title="Adapter au cadre"
              onclick={() => videoReview.setFitMode('fit')}
            >
              Ajuster
            </button>
            <button
              type="button"
              class="vr-seg-btn"
              class:active={videoReview.fitMode === 'actual'}
              disabled={!hasVersion}
              title="Taille native 100 %"
              onclick={() => videoReview.setFitMode('actual')}
            >
              100 %
            </button>
          </div>
        {:else}
          <button
            type="button"
            class="vr-pill-btn"
            class:active={videoReview.fitMode === 'actual'}
            disabled={!hasVersion}
            title={videoReview.fitMode === 'fit' ? 'Passer en taille native 100 %' : 'Adapter au cadre'}
            onclick={() => videoReview.setFitMode(videoReview.fitMode === 'fit' ? 'actual' : 'fit')}
          >
            {videoReview.fitMode === 'fit' ? 'Ajuster' : '100 %'}
          </button>
        {/if}
      {/if}

      {#if collapseToolsRow}
        <button
          type="button"
          class="vr-pill-btn"
          class:active={showToolsRow || hasActiveReviewTool}
          disabled={!hasVersion}
          aria-expanded={showToolsRow}
          title="Outils d’annotation et plage [A / B]"
          onclick={() => (toolsToggleOpen = !toolsToggleOpen)}
        >
          <Icon name="pen" size={12} />
          {#if !isUltraCompact}
            <span>Outils</span>
          {/if}
        </button>
      {/if}

      {#if isUltraCompact || !showVolumeSlider}
        <div class="vr-pop-wrap">
          <button
            bind:this={overflowBtnEl}
            type="button"
            class="vr-icon-btn"
            class:active={overflowOpen}
            aria-haspopup="dialog"
            aria-expanded={overflowOpen}
            aria-label="Plus de contrôles"
            title="Plus de contrôles"
            onclick={(e) => {
              e.stopPropagation();
              void toggleOverflowMenu();
            }}
          >
            <Icon name="moreHorizontal" size={13} />
          </button>
          {#if overflowOpen}
            <div
              bind:this={overflowPopEl}
              class="vr-popover vr-overflow-pop"
              style={overflowStyle}
              role="dialog"
              aria-label="Contrôles secondaires"
            >
              <div class="vr-pop-head">Contrôles secondaires</div>
              {#if !showVolumeSlider}
                <label class="vr-pop-volume">
                  <span>Volume</span>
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
                </label>
              {/if}
              {#if isUltraCompact}
                <div class="vr-pop-grid">
                  <button type="button" class="vr-btn" disabled={!hasVersion} onclick={() => videoReview.goFirst()}>
                    Début
                  </button>
                  <button type="button" class="vr-btn" disabled={!hasVersion} onclick={() => videoReview.goLast()}>
                    Fin
                  </button>
                  <button
                    type="button"
                    class="vr-btn"
                    disabled={!hasVersion}
                    onclick={() => videoReview.seekSeconds(videoReview.effectiveTimeSeconds - 1)}
                  >
                    −1 s
                  </button>
                  <button
                    type="button"
                    class="vr-btn"
                    disabled={!hasVersion}
                    onclick={() => videoReview.seekSeconds(videoReview.effectiveTimeSeconds + 1)}
                  >
                    +1 s
                  </button>
                </div>
                <button
                  type="button"
                  class="vr-pop-item"
                  disabled={!hasVersion}
                  onclick={() => videoReview.cycleLoopMode()}
                >
                  <Icon name="repeat" size={12} />
                  <span>
                    Boucle : {videoReview.loopMode === 'comment'
                      ? 'Commentaire'
                      : videoReview.loopMode === 'all'
                        ? 'Tout'
                        : 'Désactivée'}
                  </span>
                </button>
                <button
                  type="button"
                  class="vr-pop-item"
                  disabled={!hasVersion}
                  onclick={() =>
                    videoReview.setFitMode(videoReview.fitMode === 'fit' ? 'actual' : 'fit')}
                >
                  <Icon name="fit" size={12} />
                  <span>Échelle : {videoReview.fitMode === 'fit' ? 'Ajuster' : '100 %'}</span>
                </button>
              {/if}
              {#if canShareInstant}
                <button
                  type="button"
                  class="vr-pop-item"
                  onclick={() => {
                    overflowOpen = false;
                    void videoReview.shareInstant();
                  }}
                >
                  <Icon name="share" size={12} />
                  <span>Partager cet instant</span>
                </button>
              {/if}
            </div>
          {/if}
        </div>
      {/if}

      <button
        type="button"
        class="vr-icon-btn"
        class:active={videoReview.stageFullscreen}
        aria-label={videoReview.stageFullscreen ? 'Quitter le plein écran' : 'Plein écran'}
        title="Plein écran (F)"
        onclick={() => videoReview.toggleStageFullscreen()}
      >
        <Icon name={videoReview.stageFullscreen ? 'exitFullscreen' : 'fullscreen'} size={13} />
      </button>
    </div>
  </div>

  <!-- Rangée 2 : Outils d'annotation (SVG uniformes), Plage [A / B], Partage instantané & Raccourcis -->
  {#if showToolsRow}
    <div class="vr-controls-row vr-tools-row">
      <div class="vr-ctrl-group vr-anno-group">
        <button
          type="button"
          class="vr-pill-btn"
          class:active={videoReview.annotationTool === 'pin'}
          disabled={annotationDisabled}
          aria-label="Épingle (1)"
          title="Épingle (1)"
          onclick={() => toggleAnnotationTool('pin')}
        >
          <Icon name="pin" size={12} />
          {#if showToolLabels}<span>Épingle</span>{/if}
        </button>
        <button
          type="button"
          class="vr-pill-btn"
          class:active={videoReview.annotationTool === 'arrow'}
          disabled={annotationDisabled}
          aria-label="Flèche (2)"
          title="Flèche (2)"
          onclick={() => toggleAnnotationTool('arrow')}
        >
          <Icon name="arrowUpRight" size={12} />
          {#if showToolLabels}<span>Flèche</span>{/if}
        </button>
        <button
          type="button"
          class="vr-pill-btn"
          class:active={videoReview.annotationTool === 'box'}
          disabled={annotationDisabled}
          aria-label="Rectangle (3)"
          title="Rectangle (3)"
          onclick={() => toggleAnnotationTool('box')}
        >
          <Icon name="annotationBox" size={12} />
          {#if showToolLabels}<span>Rectangle</span>{/if}
        </button>
        <button
          type="button"
          class="vr-pill-btn"
          class:active={videoReview.annotationTool === 'circle'}
          disabled={annotationDisabled}
          aria-label="Cercle (4)"
          title="Cercle (4)"
          onclick={() => toggleAnnotationTool('circle')}
        >
          <Icon name="circleOutline" size={12} />
          {#if showToolLabels}<span>Cercle</span>{/if}
        </button>
        <button
          type="button"
          class="vr-pill-btn"
          class:active={videoReview.annotationTool === 'freehand'}
          disabled={annotationDisabled}
          aria-label="Dessin libre (5)"
          title="Dessin libre (5)"
          onclick={() => toggleAnnotationTool('freehand')}
        >
          <Icon name="pen" size={12} />
          {#if showToolLabels}<span>Dessin</span>{/if}
        </button>

        {#if videoReview.annotationTool !== 'none' || videoReview.draftShapes.length > 0}
          <span class="vr-divider" aria-hidden="true"></span>
          <div class="vr-color-row" role="group" aria-label="Couleur d’annotation">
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
          </div>
        {/if}

        {#if videoReview.draftShapes.length > 0}
          <button
            type="button"
            class="vr-pill-btn"
            title="Annuler le dernier tracé"
            onclick={() => videoReview.undoLastShape()}
          >
            <Icon name="undo" size={12} />
            {#if showToolLabels}<span>Annuler trait</span>{/if}
          </button>
          <button
            type="button"
            class="vr-icon-btn"
            aria-label="Effacer les annotations brouillon"
            title="Effacer les annotations brouillon"
            onclick={() => videoReview.clearDraftAnnotation()}
          >
            <Icon name="trash" size={12} />
          </button>
        {/if}

        <span class="vr-divider" aria-hidden="true"></span>

        <button
          type="button"
          class="vr-pill-btn mono"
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
          class="vr-pill-btn mono"
          disabled={!hasVersion}
          title="Fin de plage B] (O)"
          onclick={markRangeEnd}
        >
          <span>B]</span>
        </button>
        {#if videoReview.draftEndTimestampUs !== null}
          <button
            type="button"
            class="vr-pill-btn active mono"
            title="Effacer la plage [A → B]"
            onclick={() => (videoReview.draftEndTimestampUs = null)}
          >
            <span>B: {formatTimestamp(videoReview.draftEndTimestampUs / 1_000_000)} ×</span>
          </button>
        {/if}
      </div>

      <div class="vr-ctrl-group vr-tools-right">
        {#if videoReview.composing}
          <button
            type="button"
            class="vr-btn ghost"
            onclick={() => videoReview.cancelComposer()}
          >
            Annuler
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
            <Icon name="comment" size={12} />
            <span>Commenter (C)</span>
          </button>
        {/if}
        {#if canShareInstant && !isUltraCompact}
          <button
            type="button"
            class="vr-pill-btn"
            title="Exporter l’image exacte et copier le résumé"
            onclick={() => void videoReview.shareInstant()}
          >
            <Icon name="share" size={12} />
            {#if showToolLabels}<span>Partager cet instant</span>{/if}
          </button>
        {/if}
        <div class="vr-pop-wrap">
          <button
            bind:this={shortcutsBtnEl}
            type="button"
            class="vr-icon-btn"
            class:active={shortcutsOpen}
            aria-haspopup="dialog"
            aria-expanded={shortcutsOpen}
            aria-label="Raccourcis clavier du lecteur"
            title="Raccourcis clavier"
            onclick={(e) => {
              e.stopPropagation();
              void toggleShortcutsPopover();
            }}
          >
            <Icon name="help" size={13} />
          </button>
          {#if shortcutsOpen}
            <div
              bind:this={shortcutsPopEl}
              class="vr-popover vr-shortcuts-pop"
              style={shortcutsStyle}
              role="dialog"
              aria-label="Raccourcis du lecteur"
            >
              <div class="vr-pop-head">Raccourcis clavier</div>
              <dl class="vr-shortcut-list">
                <div><dt class="mono">Espace</dt><dd>Lecture / Pause</dd></div>
                <div><dt class="mono">J / K / L</dt><dd>Navette arrière / stop / avant</dd></div>
                <div><dt class="mono">← / →</dt><dd>Image par image (Maj : ±1 s)</dd></div>
                <div><dt class="mono">Début / Fin</dt><dd>Première / dernière image</dd></div>
                <div><dt class="mono">C</dt><dd>Commenter à l’instant courant</dd></div>
                <div><dt class="mono">V</dt><dd>Dictée vocale du commentaire</dd></div>
                <div><dt class="mono">1 à 5</dt><dd>Épingle, Flèche, Rectangle, Cercle, Dessin</dd></div>
                <div><dt class="mono">I / O</dt><dd>Plage de commentaire [A → B]</dd></div>
                <div><dt class="mono">M · F · Échap</dt><dd>Muet · Plein écran · Fermer</dd></div>
              </dl>
            </div>
          {/if}
        </div>
      </div>
    </div>
  {/if}

  {#if videoReview.composing && videoReview.draftAnchor}
    <p class="vr-anchor mono">
      Ancrage figé · {formatTimestamp(videoReview.draftAnchor.timestampUs / 1_000_000)} · image {videoReview.draftAnchor.frameIndex + 1}
    </p>
  {/if}
</div>
