<script lang="ts">
  import type { Snippet } from 'svelte';
  import { app } from '../../../lib/state.svelte';
  import { bridge } from '../../../lib/ipc';
  import { formatTimecode, studio, type ExtendedComposition } from '../../../lib/studio.svelte';
  import { retentionRibbon } from '../../../lib/studio/retentionRibbon.svelte';
  import { timelineViewport } from '../../../lib/studio/timelineViewport.svelte';
  import { tooltip } from '../../../lib/tooltip';
  import Icon from '../../Icon.svelte';

  let {
    comp,
    fps,
    durationUs = studio.durationUs,
    canUndo = studio.undoStack.length > 0,
    canRedo = studio.redoStack.length > 0,
    canSplit = Boolean(comp),
    splitLabel = 'Couper au curseur',
    splitDetail = 'Ctrl+Maj+B pour couper toutes les pistes',
    canDeleteSide = studio.canDeleteSide,
    canDelete = Boolean(studio.selectedClipId),
    deleteLabel = 'Supprimer la sélection',
    canRippleDelete = Boolean(studio.selectedClipId),
    canAddMarker = Boolean(comp),
    canLink = Boolean(studio.selectedClipId || studio.linkPendingClipId),
    linkActive = studio.linkedSelected || Boolean(studio.linkPendingClipId),
    micAvailable = true,
    micActive = false,
    micDetail = 'Enregistrer une voix off depuis le curseur',
    showPreviewAxis = true,
    showViewControls = false,
    zoomValue,
    zoomMin,
    zoomMax,
    zoomLabel = '',
    onSplit,
    onDeleteLeft = () => void studio.deleteSide('left'),
    onDeleteRight = () => void studio.deleteSide('right'),
    onDelete,
    onRippleDelete = () => void studio.deleteSelectedClip(true),
    onAddMarker = () => void studio.addMarkerAtPlayhead(),
    onLink,
    onMic,
    onZoomOut,
    onZoomIn,
    onZoomChange,
    onZoomCommit,
    onFit,
    contextualIsland,
  }: {
    comp: ExtendedComposition | null;
    fps: number;
    durationUs?: number;
    canUndo?: boolean;
    canRedo?: boolean;
    canSplit?: boolean;
    splitLabel?: string;
    splitDetail?: string;
    canDeleteSide?: boolean;
    canDelete?: boolean;
    deleteLabel?: string;
    canRippleDelete?: boolean;
    canAddMarker?: boolean;
    canLink?: boolean;
    linkActive?: boolean;
    micAvailable?: boolean;
    micActive?: boolean;
    micDetail?: string;
    showPreviewAxis?: boolean;
    showViewControls?: boolean;
    zoomValue: number;
    zoomMin: number;
    zoomMax: number;
    zoomLabel?: string;
    onSplit: () => void;
    onDeleteLeft?: () => void;
    onDeleteRight?: () => void;
    onDelete: () => void;
    onRippleDelete?: () => void;
    onAddMarker?: () => void;
    onLink?: () => void;
    onMic?: () => void;
    onZoomOut: () => void;
    onZoomIn: () => void;
    onZoomChange: (next: number) => void;
    onZoomCommit?: () => void;
    onFit: () => void;
    contextualIsland?: Snippet;
  } = $props();

  const safeMin = $derived(Math.max(0.001, zoomMin));
  const safeMax = $derived(Math.max(safeMin * 1.01, zoomMax));
  const logRatio = $derived(Math.log(safeMax / safeMin));
  const sliderPos = $derived.by(() => {
    const clamped = Math.max(safeMin, Math.min(safeMax, zoomValue));
    return Math.round((Math.log(clamped / safeMin) / logRatio) * 1000);
  });

  function sliderToZoom(pos: number): number {
    const t = Math.max(0, Math.min(1, pos / 1000));
    return safeMin * Math.exp(t * logRatio);
  }

  async function defaultMicToggle(): Promise<void> {
    try {
      await bridge.call('studio.voiceover.toggle_mic', {});
      app.notify('info', 'Micro voix off activé / basculé.');
    } catch (e) {
      app.notify('error', String(e));
    }
  }
</script>

<div class="tl-toolbar" role="toolbar" aria-label="Outils de la timeline">
  <!-- Zone 1 : Bloc gauche fixe -->
  <div class="tl-tool-group">
    <button
      type="button"
      class="tl-tool-btn icon-only"
      class:active={studio.toolMode === 'pointer' && !studio.linkPendingClipId}
      use:tooltip={{
        label: 'Outil Sélection',
        shortcut: 'A',
        detail: studio.linkPendingClipId ? 'Annule la liaison en attente' : 'Sélectionner et déplacer les clips',
      }}
      onclick={() => {
        studio.toolMode = 'pointer';
        studio.linkPendingClipId = null;
      }}
    >
      <Icon name="pointer" size={13} />
    </button>

    <button
      type="button"
      class="tl-tool-btn icon-only"
      class:active={studio.toolMode === 'split'}
      disabled={!comp}
      use:tooltip={{
        label: 'Outil Lame',
        shortcut: 'B',
        detail: 'Cliquer sur un clip pour couper à cet endroit',
      }}
      onclick={() => {
        studio.toolMode = studio.toolMode === 'split' ? 'pointer' : 'split';
        studio.linkPendingClipId = null;
      }}
    >
      <Icon name="razor" size={13} />
    </button>

    <div class="tl-tool-sep"></div>

    <button
      type="button"
      class="tl-tool-btn icon-only"
      disabled={!canUndo}
      use:tooltip={{ label: 'Annuler', shortcut: 'Ctrl+Z' }}
      onclick={() => void studio.undo()}
    >
      <Icon name="undo" size={13} />
    </button>

    <button
      type="button"
      class="tl-tool-btn icon-only"
      disabled={!canRedo}
      use:tooltip={{ label: 'Rétablir', shortcut: 'Ctrl+Y' }}
      onclick={() => void studio.redo()}
    >
      <Icon name="redo" size={13} />
    </button>

    <div class="tl-tool-sep"></div>

    <button
      type="button"
      class="tl-tool-btn icon-only"
      disabled={!canSplit}
      use:tooltip={{ label: splitLabel, shortcut: 'Ctrl+B', detail: splitDetail }}
      onclick={() => onSplit()}
    >
      <Icon name="splitPlayhead" size={13} />
    </button>

    <button
      type="button"
      class="tl-tool-btn icon-only"
      disabled={!canDeleteSide}
      use:tooltip={{ label: 'Supprimer à gauche du curseur', shortcut: 'Q' }}
      onclick={() => onDeleteLeft()}
    >
      <Icon name="deleteLeft" size={13} />
    </button>

    <button
      type="button"
      class="tl-tool-btn icon-only"
      disabled={!canDeleteSide}
      use:tooltip={{ label: 'Supprimer à droite du curseur', shortcut: 'W' }}
      onclick={() => onDeleteRight()}
    >
      <Icon name="deleteRight" size={13} />
    </button>

    <button
      type="button"
      class="tl-tool-btn icon-only danger"
      disabled={!canDelete}
      use:tooltip={{ label: deleteLabel, shortcut: 'Suppr' }}
      onclick={() => onDelete()}
    >
      <Icon name="trash" size={13} />
    </button>

    <button
      type="button"
      class="tl-tool-btn icon-only danger"
      disabled={!canRippleDelete}
      use:tooltip={{
        label: 'Supprimer et raccorder',
        shortcut: 'Maj+Suppr',
        detail: 'Décale les clips suivants pour fermer l’espace',
      }}
      onclick={() => onRippleDelete()}
    >
      <Icon name="ripple" size={13} />
    </button>

    <button
      type="button"
      class="tl-tool-btn icon-only"
      disabled={!canAddMarker}
      use:tooltip={{ label: 'Ajouter un repère au curseur', shortcut: 'M' }}
      onclick={() => onAddMarker()}
    >
      <Icon name="flag" size={13} />
    </button>
  </div>

  <!-- Zone 2 : Îlot contextuel métier (optionnel) -->
  {#if contextualIsland}
    <div class="tl-tool-sep"></div>
    <div class="tl-tool-island">
      {@render contextualIsland()}
    </div>
  {/if}

  <!-- Zone 3 : Bloc droit fixe -->
  <div class="tl-tool-group tl-tool-right">
    <button
      type="button"
      class="tl-tool-btn icon-only"
      class:active={studio.mainTrackMagnet}
      use:tooltip={{
        label: 'Aimant piste principale',
        shortcut: 'P',
        detail: studio.mainTrackMagnet
          ? 'Activé · Conserve les plans contigus'
          : 'Désactivé · Laisse les espaces vides',
      }}
      onclick={() => {
        studio.mainTrackMagnet = !studio.mainTrackMagnet;
      }}
    >
      <Icon name="mainTrackMagnet" size={13} />
    </button>

    <button
      type="button"
      class="tl-tool-btn icon-only"
      class:active={studio.autoSnap}
      use:tooltip={{
        label: 'Aimantation automatique',
        shortcut: 'N',
        detail: studio.autoSnap
          ? 'Activée · Maintenir Ctrl pour ignorer'
          : 'Désactivée · Déplacement libre',
      }}
      onclick={() => {
        studio.autoSnap = !studio.autoSnap;
      }}
    >
      <Icon name="magnet" size={13} />
    </button>

    {#if showPreviewAxis}
      <button
        type="button"
        class="tl-tool-btn icon-only"
        class:active={studio.previewAxisEnabled}
        use:tooltip={{
          label: 'Axe de prévisualisation au survol',
          shortcut: 'S',
          detail: studio.previewAxisEnabled ? 'Activé' : 'Désactivé',
        }}
        onclick={() => {
          studio.previewAxisEnabled = !studio.previewAxisEnabled;
        }}
      >
        <Icon name="previewAxis" size={13} />
      </button>
    {/if}

    <button
      type="button"
      class="tl-tool-btn icon-only"
      class:active={linkActive}
      disabled={!canLink}
      use:tooltip={{
        label: studio.linkPendingClipId
          ? 'Annuler la liaison'
          : studio.linkedSelected
            ? 'Délier le clip sélectionné'
            : 'Lier deux clips',
        detail: studio.linkPendingClipId
          ? 'Cliquer un second clip ou annuler'
          : 'Déplacement synchronisé entre pistes',
      }}
      onclick={() => {
        if (onLink) onLink();
        else void studio.toggleLinkSelection();
      }}
    >
      <Icon name={linkActive ? 'unlink' : 'link'} size={13} />
    </button>

    <button
      type="button"
      class="tl-tool-btn icon-only"
      class:recording={micActive}
      disabled={!micAvailable}
      use:tooltip={{
        label: micActive ? 'Arrêter l’enregistrement micro' : 'Enregistrer une voix off',
        detail: micDetail,
      }}
      onclick={() => {
        if (onMic) onMic();
        else void defaultMicToggle();
      }}
    >
      <Icon name="mic" size={13} />
    </button>

    <button
      type="button"
      class="tl-tool-btn icon-only"
      class:active={timelineViewport.followPlayhead}
      use:tooltip={{
        label: timelineViewport.followPlayhead
          ? 'Suivi automatique de la tête actif'
          : 'Suivi automatique de la tête coupé',
        detail: 'Fait défiler la timeline automatiquement pendant la lecture',
      }}
      onclick={() => timelineViewport.toggleFollowPlayhead()}
    >
      <Icon name="play" size={12} />
    </button>

    {#if showViewControls}
      <button
        type="button"
        class="tl-tool-btn icon-only"
        class:active={timelineViewport.showOverviewBar}
        use:tooltip={{
          label: timelineViewport.showOverviewBar
            ? 'Masquer la vue d’ensemble'
            : 'Afficher la vue d’ensemble',
          detail: 'Minimap de navigation rapide sur toute la durée',
        }}
        onclick={() => timelineViewport.toggleShowOverviewBar()}
      >
        <Icon name="film" size={12} />
      </button>

      <button
        type="button"
        class="tl-tool-btn icon-only"
        class:active={timelineViewport.trackDensity !== 'standard'}
        use:tooltip={{
          label: `Hauteur des pistes : ${timelineViewport.trackDensity === 'compact' ? 'Compact (28 px)' : timelineViewport.trackDensity === 'comfort' ? 'Confort (52 px)' : 'Standard (36 px)'}`,
          detail: 'Cliquer pour alterner Compact / Standard / Confort',
        }}
        onclick={() => timelineViewport.cycleTrackDensity()}
      >
        <Icon name="rowDensity" size={13} />
      </button>

      <button
        type="button"
        class="tl-tool-btn icon-only"
        class:active={timelineViewport.hideEmptyTracks}
        use:tooltip={{
          label: timelineViewport.hideEmptyTracks
            ? 'Afficher toutes les pistes (y compris vides)'
            : 'Masquer les pistes vides',
          detail: 'Allège l’affichage sur les montages denses',
        }}
        onclick={() => timelineViewport.toggleHideEmptyTracks()}
      >
        <Icon name="layers" size={12} />
      </button>

      <button
        type="button"
        class="tl-tool-btn icon-only"
        class:active={retentionRibbon.curve !== null}
        aria-pressed={retentionRibbon.curve !== null}
        disabled={!comp || retentionRibbon.loading}
        use:tooltip={{
          label: retentionRibbon.curve ? 'Masquer la courbe de rétention' : 'Courbe de rétention',
          detail: 'Rétention de la vidéo publiée, au-dessus des pistes',
        }}
        onclick={() => comp && void retentionRibbon.toggle(app.activeProject.projectId, comp.composition_id)}
      >
        <Icon name="retention" size={13} />
      </button>
    {/if}

    <button
      type="button"
      class="tl-tool-btn icon-only"
      class:active={timelineViewport.compactTrackHeaders}
      use:tooltip={{
        label: timelineViewport.compactTrackHeaders
          ? 'En-têtes de pistes standard'
          : 'En-têtes de pistes compacts',
        detail: 'Réduit la colonne de gauche à 104 px pour agrandir la timeline',
      }}
      onclick={() => timelineViewport.toggleCompactTrackHeaders()}
    >
      <Icon name="sidebar" size={13} />
    </button>

    <div class="tl-tool-sep"></div>

    <span
      class="tl-tc mono"
      use:tooltip={{
        label: 'Position de la tête de lecture',
        detail: `${formatTimecode(studio.playheadUs, fps)} / ${formatTimecode(durationUs, fps)}`,
      }}
    >
      {formatTimecode(studio.playheadUs, fps)}
    </span>

    <button
      type="button"
      class="tl-tool-btn icon-only"
      disabled={!comp || zoomValue <= zoomMin + 1e-4}
      use:tooltip={{ label: 'Dézoomer la timeline', detail: 'Ctrl ou Maj + molette' }}
      onclick={() => onZoomOut()}
    >
      <Icon name="zoomOut" size={13} />
    </button>

    <input
      type="range"
      class="tl-zoom-slider"
      min="0"
      max="1000"
      step="1"
      disabled={!comp}
      value={sliderPos}
      use:tooltip={{
        label: zoomLabel ? `Zoom timeline · ${zoomLabel}` : 'Zoom timeline',
        detail: 'Pincement, Ctrl ou Maj + molette · Alt + molette pour défiler',
      }}
      oninput={(e) => onZoomChange(sliderToZoom(Number(e.currentTarget.value)))}
      onchange={() => onZoomCommit?.()}
    />

    <button
      type="button"
      class="tl-tool-btn icon-only"
      disabled={!comp || zoomValue >= zoomMax - 1e-4}
      use:tooltip={{ label: 'Zoomer la timeline', detail: 'Ctrl ou Maj + molette' }}
      onclick={() => onZoomIn()}
    >
      <Icon name="zoomIn" size={13} />
    </button>

    <button
      type="button"
      class="tl-tool-btn icon-only"
      disabled={!comp}
      use:tooltip={{ label: 'Ajuster tout le montage à la fenêtre', shortcut: 'Maj+Z' }}
      onclick={() => onFit()}
    >
      <Icon name="fit" size={12} />
    </button>
  </div>
</div>
