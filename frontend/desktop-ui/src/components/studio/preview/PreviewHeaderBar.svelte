<script lang="ts">
  import Icon from '../../Icon.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { app } from '../../../lib/state.svelte';
  import { frameReview } from '../../../lib/frameReviewStore.svelte';
  import { frameDesign } from '../../../lib/frameDesignStore.svelte';
  import { studioLiveSync } from '../../../lib/studioLiveSync.svelte';
  import {
    framingModeForClip,
    isClipTrackLocked,
    resolveFramingTargetIds,
    type FramingMode,
  } from './previewHelpers';
  import PreviewActivityMenu from './PreviewActivityMenu.svelte';
  import PreviewGuidesMenu from './PreviewGuidesMenu.svelte';
  import {
    DEFAULT_PREVIEW_OVERLAY_PREFS,
    type PreviewOverlayPrefs,
    type ViewportZoomValue,
  } from './previewTransformHelpers';

  let {
    compactMode = false,
    expandedMode = false,
    rhythmView = false,
    motionWorkspaceMode = false,
    stageWidthPx = 640,
    onSnapshot,
    overlayPrefs = DEFAULT_PREVIEW_OVERLAY_PREFS,
    zoom = 'fit',
    panActive = false,
    hasPanOffset = false,
    onUpdateOverlayPrefs,
    onChangeZoom,
    onTogglePan,
    onResetView,
  }: {
    compactMode?: boolean;
    expandedMode?: boolean;
    rhythmView?: boolean;
    motionWorkspaceMode?: boolean;
    stageWidthPx?: number;
    onSnapshot: () => void;
    overlayPrefs?: PreviewOverlayPrefs;
    zoom?: ViewportZoomValue;
    panActive?: boolean;
    hasPanOffset?: boolean;
    onUpdateOverlayPrefs?: (patch: Partial<PreviewOverlayPrefs>) => void;
    onChangeZoom?: (zoom: ViewportZoomValue) => void;
    onTogglePan?: () => void;
    onResetView?: () => void;
  } = $props();

  let headerEl = $state<HTMLElement | null>(null);
  let headerWidthPx = $state(640);
  let framingOpen = $state(false);
  let formatOpen = $state(false);
  let overflowOpen = $state(false);
  let solidColor = $state('#0b2030');
  let customW = $state(1920);
  let customH = $state(1080);
  let sharingSelection = $state(false);

  const comp = $derived(studio.activeComp);

  $effect(() => {
    if (!headerEl) return;
    const ro = new ResizeObserver((entries) => {
      const w = entries[0]?.contentRect.width;
      if (w && w > 0) headerWidthPx = w;
    });
    ro.observe(headerEl);
    return () => ro.disconnect();
  });

  $effect(() => {
    if (comp) {
      customW = comp.width;
      customH = comp.height;
    }
  });

  const FORMAT_CHOICES: Array<'16:9' | '9:16'> = ['16:9', '9:16'];
  const FRAMING_CHOICES = [
    { mode: 'fit', label: 'Entier', menuLabel: 'Entier (tout afficher)' },
    { mode: 'fill', label: 'Remplir', menuLabel: 'Remplir' },
    { mode: 'blur', label: 'Flou', menuLabel: 'Flou d’arrière-plan' },
    { mode: 'solid_color', label: 'Fond uni', menuLabel: 'Couleur unie' },
  ] as const;

  const formatLabel = $derived.by(() => {
    if (!comp) return 'Perso.';
    const ratio = String(comp.aspect_ratio ?? '');
    if (ratio === '16:9' || ratio === '9:16') return ratio;
    if (comp.width === 1920 && comp.height === 1080) return '16:9';
    if (comp.width === 1080 && comp.height === 1920) return '9:16';
    return 'Perso.';
  });

  const effectiveBarWidth = $derived(headerWidthPx || stageWidthPx);
  const isMediumBar = $derived(!expandedMode && effectiveBarWidth < 800);
  const isNarrowBar = $derived(!expandedMode && effectiveBarWidth < 620);
  const isCompactBar = $derived(!expandedMode && effectiveBarWidth < 460);

  const showResolutionInFormat = $derived(
    Boolean(comp) && !isNarrowBar && (expandedMode || effectiveBarWidth >= 660),
  );

  const formatTooltip = $derived(
    comp
      ? `Résolution actuelle : ${comp.width} × ${comp.height} px · Change le canevas, les gabarits et le rendu final.`
      : 'Change le canevas, les gabarits et le rendu final.',
  );

  const previewTitle = $derived.by(() => {
    if (!comp) return 'Aperçu du montage';
    if (compactMode) return 'Montage';
    const named = studio.compositions.length > 1 || comp.name.startsWith('Chronologie');
    return named ? `Lecteur · ${comp.name}` : 'Aperçu du montage';
  });

  const framingTargetIds = $derived(resolveFramingTargetIds(comp, studio.selectedClipId));

  const framingMode = $derived.by<FramingMode | null>(() => {
    if (!comp || framingTargetIds.length === 0) return null;
    const modes = framingTargetIds.map((id) => framingModeForClip(comp, id));
    return modes.every((mode) => mode === modes[0]) ? modes[0] : null;
  });

  const framingLabel = $derived(
    framingMode ? (FRAMING_CHOICES.find((c) => c.mode === framingMode)?.label ?? 'Mixte') : 'Mixte',
  );

  const framingScopeClipId = $derived(
    comp && studio.selectedClipId && framingTargetIds.length === 1 ? studio.selectedClipId : null,
  );

  const anyTargetTrackLocked = $derived(
    framingTargetIds.some((id) => isClipTrackLocked(comp, id)),
  );

  const framingTooltip = $derived.by(() => {
    if (framingTargetIds.length === 0) {
      return 'Ajoute une vidéo, une image ou un Quiz pour choisir son adaptation au cadre.';
    }
    if (anyTargetTrackLocked) {
      return 'Déverrouille les pistes vidéo ciblées pour modifier le cadrage.';
    }
    if (framingScopeClipId) {
      return 'Entier conserve toute l’image. Remplir recadre uniformément. Flou remplit le cadre avec une copie floutée ; Fond uni utilise la couleur choisie.';
    }
    return 'Applique le cadrage à toutes les vidéos, images et clips Quiz. Sélectionne un élément pour ne modifier que celui-ci.';
  });

  $effect(() => {
    const clipId = framingScopeClipId;
    if (!clipId) return;
    const value = comp?.canvas_background_colors?.[clipId];
    if (value) solidColor = value;
  });

  const shareSelectionLabel = $derived.by(() => {
    const count = studio.shareSelectionEnabled ? 0 : studio.shareTargets.length;
    return count > 0 ? `Partager cette sélection · ${count}` : 'Partager cette sélection';
  });

  const canShareSelection = $derived(
    Boolean(comp) &&
      (studio.shareTargets.length > 0 || Boolean(studio.selectedClipId)) &&
      !sharingSelection,
  );

  async function applyCustomFormat(): Promise<void> {
    const w = Math.max(360, Math.min(3840, Math.round(Number(customW) || 1920) & ~1));
    const h = Math.max(360, Math.min(3840, Math.round(Number(customH) || 1080) & ~1));
    formatOpen = false;
    await studio.setAspectRatio('custom', w, h);
  }

  async function handleShareSelection(): Promise<void> {
    if (!canShareSelection) return;
    sharingSelection = true;
    try {
      await studio.shareSelection();
    } finally {
      sharingSelection = false;
    }
  }

  function openInstantDesign(): void {
    if (studio.playing) studio.togglePlay();
    const pid = app.activeProject.projectId;
    const cid = studio.activeCompId || 'main';
    if (pid) {
      void frameDesign.openAtTimecode(pid, cid, studio.playheadUs / 1_000_000);
    }
    frameReview.designMode = true;
    overflowOpen = false;
    app.openStudioView('frame_review');
  }

  function handleWindowKeydown(event: KeyboardEvent): void {
    if (event.key === 'Escape' && (formatOpen || framingOpen || overflowOpen)) {
      formatOpen = false;
      framingOpen = false;
      overflowOpen = false;
    }
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

<header
  class="stage-head"
  class:is-motion-compact={(motionWorkspaceMode || expandedMode) && !compactMode}
  class:is-narrow={isNarrowBar}
  class:is-compact={isCompactBar}
  bind:this={headerEl}
>
  <div class="stage-head-group">
    {#if !motionWorkspaceMode && !expandedMode && !isNarrowBar}
      <span class="stage-title" title={previewTitle}>{previewTitle}</span>
    {/if}

    <div class="stage-pop-anchor">
      <button
        type="button"
        class="stage-combo stage-format-btn"
        title={formatTooltip}
        disabled={!comp}
        onclick={() => {
          formatOpen = !formatOpen;
          framingOpen = false;
          overflowOpen = false;
        }}
      >
        {#if comp && showResolutionInFormat}
          {#if formatLabel !== 'Perso.'}
            <span class="stage-format-ratio">{formatLabel}</span>
            <span class="stage-format-sep" aria-hidden="true">·</span>
          {/if}
          <span class="stage-format-res mono">{comp.width}×{comp.height}</span>
        {:else}
          <span>{formatLabel}</span>
        {/if}
        <span aria-hidden="true">▾</span>
      </button>
      {#if formatOpen}
        <button type="button" class="popover-backdrop" aria-label="Fermer" onclick={() => (formatOpen = false)}></button>
        <div class="stage-dropdown" style="width:236px;">
          {#each FORMAT_CHOICES as choice (choice)}
            <button
              type="button"
              class="menu-item"
              class:active={formatLabel === choice}
              onclick={() => {
                formatOpen = false;
                if (formatLabel !== choice) void studio.setAspectRatio(choice);
              }}
            >
              <span>{choice}</span>
            </button>
          {/each}
          <div class="menu-sep"></div>
          <div class="menu-section-label">Dimensions personnalisées</div>
          <div class="stage-custom-format-row">
            <input
              type="number"
              min="360"
              max="3840"
              step="2"
              aria-label="Largeur"
              bind:value={customW}
            />
            <span class="muted">×</span>
            <input
              type="number"
              min="360"
              max="3840"
              step="2"
              aria-label="Hauteur"
              bind:value={customH}
            />
            <button
              type="button"
              class="stage-custom-apply"
              onclick={() => void applyCustomFormat()}
            >
              Appliquer
            </button>
          </div>
          <div class="menu-sep"></div>
          <div class="menu-section-label">Change le canevas, les gabarits et le rendu final.</div>
        </div>
      {/if}
    </div>

    {#if !isCompactBar}
      <button
        type="button"
        class="stage-combo"
        title="Figer l'instant t courant et ouvrir Frame & Design"
        onclick={openInstantDesign}
      >
        {isMediumBar ? 'Design' : 'Instant t → Design'}
      </button>
    {/if}

    <div class="stage-pop-anchor">
      <button
        type="button"
        class="stage-combo"
        aria-label="Cadrage du média dans le cadre"
        title={framingTooltip}
        disabled={framingTargetIds.length === 0 || anyTargetTrackLocked}
        onclick={() => {
          framingOpen = !framingOpen;
          formatOpen = false;
          overflowOpen = false;
        }}
      >
        {framingLabel} ▾
      </button>
      {#if framingOpen}
        <button type="button" class="popover-backdrop" aria-label="Fermer" onclick={() => (framingOpen = false)}></button>
        <div class="stage-dropdown" style="width:214px;">
          {#each FRAMING_CHOICES as choice (choice.mode)}
            <button
              type="button"
              class="menu-item"
              class:active={framingMode === choice.mode}
              onclick={() => {
                framingOpen = false;
                if (framingMode !== choice.mode && !anyTargetTrackLocked) {
                  void studio.setFraming(
                    choice.mode,
                    choice.mode === 'solid_color' ? solidColor : undefined,
                  );
                }
              }}
            >
              <span>{choice.menuLabel}</span>
            </button>
          {/each}
        </div>
      {/if}
    </div>

    {#if framingScopeClipId && framingMode === 'solid_color'}
      <input
        type="color"
        class="stage-color"
        title="Couleur du fond uni"
        disabled={anyTargetTrackLocked}
        bind:value={solidColor}
        onchange={() => void studio.setFraming('solid_color', solidColor)}
      />
    {/if}
  </div>

  <div class="stage-head-group">
    {#if rhythmView && !expandedMode}
      <button
        type="button"
        class="btn xs"
        disabled={!canShareSelection}
        title="Créer un dossier local dans agent-context-shares/ et copier ses références"
        onclick={() => void handleShareSelection()}
      >
        {sharingSelection ? 'Partage…' : shareSelectionLabel}
      </button>
    {/if}

    {#if !compactMode && onUpdateOverlayPrefs && onChangeZoom && onTogglePan && onResetView}
      <PreviewGuidesMenu
        prefs={overlayPrefs}
        {zoom}
        {panActive}
        {hasPanOffset}
        onUpdatePrefs={onUpdateOverlayPrefs}
        {onChangeZoom}
        {onTogglePan}
        {onResetView}
      />
    {/if}

    {#if !compactMode && !isCompactBar}
      <button
        type="button"
        class="stage-follow-btn"
        class:active={studioLiveSync.isActivelyFollowing}
        class:paused={studioLiveSync.pausedByUser && Boolean(studioLiveSync.recentActivityForActiveComp)}
        aria-pressed={studioLiveSync.isActivelyFollowing}
        title={studioLiveSync.isActivelyFollowing
          ? 'Suit automatiquement les modifications de l’agent (cliquer pour désactiver)'
          : 'Activer le suivi automatique des modifications de l’agent'}
        onclick={() => studioLiveSync.toggleFollow()}
      >
        {isNarrowBar ? '◎' : '◎ Suivre l’agent'}
      </button>
      <PreviewActivityMenu narrow={isNarrowBar} />
      <div
        class="stage-quality-wrap"
        title="Qualité d’aperçu (n’affecte pas l’export final)"
      >
        <Icon name="gauge" size={13} />
        <select
          class="stage-quality-select"
          aria-label="Qualité d’aperçu"
          bind:value={studio.previewQuality}
        >
          <option value="full">100%</option>
          <option value="half">1/2</option>
          <option value="quarter">1/4</option>
        </select>
      </div>
    {/if}

    {#if isCompactBar}
      <div class="stage-pop-anchor">
        <button
          type="button"
          class="icon-btn"
          aria-label="Plus d’actions d’aperçu"
          title="Design, Suivi agent, Qualité et Capture"
          onclick={() => {
            overflowOpen = !overflowOpen;
            formatOpen = false;
            framingOpen = false;
          }}
        >
          <Icon name="moreHorizontal" size={14} />
        </button>
        {#if overflowOpen}
          <button type="button" class="popover-backdrop" aria-label="Fermer" onclick={() => (overflowOpen = false)}></button>
          <div class="stage-dropdown stage-dropdown-right" style="width:210px;">
            <button type="button" class="menu-item" onclick={openInstantDesign}>
              <span>Design (Instant t)</span>
            </button>
            <button
              type="button"
              class="menu-item"
              class:active={studioLiveSync.isActivelyFollowing}
              onclick={() => {
                studioLiveSync.toggleFollow();
                overflowOpen = false;
              }}
            >
              <span>{studioLiveSync.isActivelyFollowing ? '◎ Suivi agent actif' : '◎ Suivre l’agent'}</span>
            </button>
            <div class="menu-sep"></div>
            <div class="menu-section-label">Qualité d’aperçu</div>
            <div class="stage-overflow-quality">
              {#each [
                { id: 'full', label: '100%' },
                { id: 'half', label: '1/2' },
                { id: 'quarter', label: '1/4' },
              ] as q (q.id)}
                <button
                  type="button"
                  class="stage-combo"
                  class:active={studio.previewQuality === q.id}
                  onclick={() => {
                    studio.previewQuality = q.id as 'full' | 'half' | 'quarter';
                    overflowOpen = false;
                  }}
                >{q.label}</button>
              {/each}
            </div>
            <div class="menu-sep"></div>
            <button
              type="button"
              class="menu-item"
              disabled={!comp}
              onclick={() => {
                overflowOpen = false;
                onSnapshot();
              }}
            >
              <span>Capture PNG</span>
            </button>
          </div>
        {/if}
      </div>
      {#if !expandedMode}
        <button
          type="button"
          class="icon-btn"
          disabled={!comp}
          title="Agrandir l’aperçu"
          aria-label="Agrandir l’aperçu"
          onclick={() => (studio.expandedPreviewOpen = true)}
        >
          <Icon name="expand" size={14} />
        </button>
      {/if}
    {:else}
      <button
        type="button"
        class="icon-btn"
        disabled={!comp}
        title="Capturer l’image courante en PNG"
        onclick={onSnapshot}
      >
        <Icon name="camera" size={14} />
      </button>
    {/if}
  </div>
</header>
