<script lang="ts">
  import Icon from '../../Icon.svelte';
  import { audioEngine } from '../../../lib/audioEngine';
  import { app } from '../../../lib/state.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { studioLiveSync } from '../../../lib/studioLiveSync.svelte';
  import { formatTimecodeDisplay, parseTimecodeToUs } from './previewHelpers';
  import { formatZoomLabel, type ViewportZoomValue } from './previewTransformHelpers';

  let {
    expandedMode = false,
    expandedTimeline = false,
    compactMode = false,
    fps = 30,
    viewportZoom = 'fit',
    hasPanOffset = false,
    onResetView,
  }: {
    expandedMode?: boolean;
    expandedTimeline?: boolean;
    compactMode?: boolean;
    fps?: number;
    viewportZoom?: ViewportZoomValue;
    hasPanOffset?: boolean;
    onResetView?: () => void;
  } = $props();

  let editingTc = $state(false);
  let tcDraft = $state('');
  let panelMenuOpen = $state(false);
  let panelAnchorEl = $state<HTMLElement | null>(null);
  let footerEl = $state<HTMLElement | null>(null);
  let footerWidth = $state(640);
  let vuLevel = $state(0);

  $effect(() => {
    if (!footerEl) return;
    const ro = new ResizeObserver((entries) => {
      const w = entries[0]?.contentRect.width;
      if (w && w > 0) footerWidth = w;
    });
    ro.observe(footerEl);
    return () => ro.disconnect();
  });

  function formatCompactClock(us: number): string {
    const total = Math.max(0, Math.floor(us / 1_000_000));
    const min = Math.floor(total / 60);
    const sec = total % 60;
    return `${String(min).padStart(2, '0')}:${String(sec).padStart(2, '0')}`;
  }

  const compactTc = $derived(footerWidth < 420 && studio.timecodeDisplayMode === 'timecode');

  const PANEL_MENU_ITEMS = [
    { tab: 'Médias', label: 'Médias', hint: 'Afficher ou masquer les médias de la composition' },
    { tab: 'Son', label: 'Son', hint: 'Afficher ou masquer les musiques, bruitages et voix off' },
    { tab: 'Texte', label: 'Texte', hint: 'Afficher ou masquer les textes de la composition' },
    { tab: 'Légendes', label: 'Légendes', hint: 'Afficher ou masquer les sous-titres et légendes' },
    { tab: 'Transitions', label: 'Transitions', hint: 'Afficher ou masquer les transitions vidéo' },
    { tab: 'Effets', label: 'Effets', hint: 'Afficher ou masquer les effets vidéo de la composition' },
    { tab: 'Filtres', label: 'Filtres', hint: 'Afficher ou masquer les filtres colorimétriques' },
    { tab: 'Ajustement', label: 'Ajustement', hint: 'Afficher ou masquer les réglages colorimétriques' },
    { tab: 'Modèles & Worlds', label: 'Modèles & Worlds', hint: 'Afficher ou masquer les gabarits motion, titres, quiz et mondes' },
    { tab: 'Skills', label: 'Skills', hint: 'Afficher ou masquer le catalogue des skills motion design' },
    { tab: 'Séquences', label: 'Séquences', hint: 'Afficher ou masquer les séquences narratives et les calques du montage' },
  ] as const;

  function isTimelinePanelSelected(tab: string): boolean {
    return studio.timelineWorkspaceOpen && studio.leftTab === tab;
  }

  function focusSelect(node: HTMLInputElement) {
    node.focus();
    node.select();
  }

  $effect(() => {
    if (!studio.playing) {
      vuLevel = 0;
      return;
    }
    const id = window.setInterval(() => {
      vuLevel = audioEngine.getMasterLevel();
    }, 62);
    return () => window.clearInterval(id);
  });

  function startEditTc() {
    tcDraft = formatTimecodeDisplay(studio.playheadUs, fps, studio.timecodeDisplayMode);
    editingTc = true;
  }

  function commitTc() {
    if (!editingTc) return;
    editingTc = false;
    const parsed = parseTimecodeToUs(tcDraft, fps);
    if (parsed === null) {
      app.notify('error', `Timecode invalide : ${tcDraft}`);
      return;
    }
    studioLiveSync.pauseByUser();
    studio.seek(parsed);
  }

  function cancelTc() {
    editingTc = false;
  }

  const loopTooltip = $derived(
    studio.loopMode === 'work_area'
      ? 'Boucle : zone In/Out'
      : studio.loopMode === 'all'
        ? 'Boucle : tout le montage'
        : 'Boucle désactivée',
  );

  function cycleSpeed() {
    const r = studio.playbackRate;
    if (r === 1) studio.setPlaybackRate(1.5);
    else if (r === 1.5) studio.setPlaybackRate(2);
    else if (r === 2) studio.setPlaybackRate(0.5);
    else studio.setPlaybackRate(1);
  }

  const vuColorClass = $derived(
    vuLevel > 0.94 ? 'is-error' : vuLevel > 0.78 ? 'is-warning' : '',
  );

  function handleWindowPointerDown(event: PointerEvent): void {
    if (!panelMenuOpen) return;
    const target = event.target as Node | null;
    if (target && panelAnchorEl?.contains(target)) return;
    panelMenuOpen = false;
  }

  function handleWindowKeydown(event: KeyboardEvent): void {
    if (event.key === 'Escape' && panelMenuOpen) {
      panelMenuOpen = false;
    }
  }
</script>

<svelte:window onpointerdown={handleWindowPointerDown} onkeydown={handleWindowKeydown} />

<footer class="stage-transport" class:is-compact={compactMode} bind:this={footerEl}>
  <div class="stage-transport-inner">
    <div class="transport-controls stage-tc-group">
      {#if editingTc}
        <input
          use:focusSelect
          type="text"
          class="stage-tc-input mono"
          aria-label="Saisir un timecode"
          bind:value={tcDraft}
          onkeydown={(e) => {
            if (e.key === 'Enter') {
              e.preventDefault();
              commitTc();
            } else if (e.key === 'Escape') {
              e.preventDefault();
              cancelTc();
            }
          }}
          onblur={cancelTc}
        />
      {:else}
        <button
          type="button"
          class="stage-tc-btn mono"
          title="Cliquer pour saisir un timecode"
          onclick={startEditTc}
        >
          {compactTc
            ? formatCompactClock(studio.playheadUs)
            : formatTimecodeDisplay(studio.playheadUs, fps, studio.timecodeDisplayMode)}
        </button>
      {/if}
      <button
        type="button"
        class="stage-tc-mode-btn mono"
        title="Basculer Timecode / Images"
        onclick={() => studio.toggleTimecodeDisplayMode()}
      >
        {studio.timecodeDisplayMode === 'timecode' ? 'TC' : 'Img'}
      </button>
      <span class="stage-tc-dur mono muted">
        / {compactTc
          ? formatCompactClock(studio.durationUs)
          : formatTimecodeDisplay(studio.durationUs, fps, studio.timecodeDisplayMode)}
      </span>
    </div>

    <div class="transport-controls">
      <button type="button" class="icon-btn stage-btn-secondary" title="Début (Home)" onclick={() => { studioLiveSync.pauseByUser(); studio.seek(0); }}>
        <Icon name="skipStart" size={13} />
      </button>
      <button type="button" class="icon-btn stage-btn-secondary" title="Image précédente (←)" onclick={() => { studioLiveSync.pauseByUser(); studio.stepFrame(-1); }}>
        <Icon name="stepBack" size={13} />
      </button>
      <button
        type="button"
        class="icon-btn"
        class:active={studio.playing}
        title={studio.playing ? 'Mettre en pause (Espace)' : 'Lire (Espace)'}
        onclick={() => studio.togglePlay()}
      >
        <Icon name={studio.playing ? 'pause' : 'play'} size={13} />
      </button>
      <button type="button" class="icon-btn stage-btn-secondary" title="Image suivante (→)" onclick={() => { studioLiveSync.pauseByUser(); studio.stepFrame(1); }}>
        <Icon name="stepForward" size={13} />
      </button>
      <button type="button" class="icon-btn stage-btn-secondary" title="Arrêter et revenir au début" onclick={() => { studioLiveSync.pauseByUser(); studio.stop(); }}>
        <Icon name="stop" size={12} />
      </button>

      <span class="stage-transport-sep" aria-hidden="true"></span>

      <button
        type="button"
        class="icon-btn stage-loop-btn stage-loop-wrap"
        class:active={studio.loopMode !== 'off'}
        title={loopTooltip}
        onclick={() => studio.cycleLoopMode()}
      >
        <Icon name="repeat" size={13} />
        {#if studio.loopMode === 'work_area'}
          <span class="stage-loop-badge">I/O</span>
        {/if}
      </button>

      <button
        type="button"
        class="stage-speed-btn mono"
        class:active={studio.playbackRate !== 1}
        title="Vitesse de lecture (J / K / L)"
        onclick={cycleSpeed}
      >
        {studio.playbackRate}×
      </button>
    </div>

    <div class="transport-controls stage-transport-right">
      {#if (viewportZoom !== 'fit' || hasPanOffset) && onResetView}
        <button
          type="button"
          class="stage-transport-zoom-reset mono"
          title="Réinitialiser le zoom et le cadrage de la vue"
          onclick={onResetView}
        >
          {formatZoomLabel(viewportZoom)} ↺
        </button>
      {/if}

      <button
        type="button"
        class="icon-btn"
        class:active={studio.montageSoloMuted}
        title="Couper / activer le son de l’aperçu (Maj+M)"
        onclick={() => studio.toggleMasterMuted()}
      >
        <Icon name={studio.montageSoloMuted ? 'volumeOff' : 'volume'} size={13} />
      </button>

      {#if !compactMode}
        <input
          type="range"
          class="stage-vol-slider"
          min="0"
          max="1"
          step="0.05"
          aria-label="Volume d’aperçu"
          value={studio.masterVolume}
          oninput={(e) => studio.setMasterVolume(Number(e.currentTarget.value))}
        />
        <div class="stage-vu-meter" title="Niveau audio master">
          <div
            class="stage-vu-fill {vuColorClass}"
            style="width: {Math.round(vuLevel * 100)}%"
          ></div>
        </div>
        <button
          type="button"
          class="stage-mon-pill"
          class:active={studio.monitorMono}
          title="Écoute mono"
          onclick={() => studio.toggleMonitorMono()}
        >
          M
        </button>
        <button
          type="button"
          class="stage-mon-pill"
          class:active={studio.monitorDim}
          title="Atténuation d’écoute (−12 dB)"
          onclick={() => studio.toggleMonitorDim()}
        >
          Dim
        </button>
      {/if}

      {#if !expandedMode && expandedTimeline}
        <div class="stage-pop-anchor" bind:this={panelAnchorEl}>
          <button
            type="button"
            class="icon-btn"
            title="Choisir les panneaux du montage"
            onclick={() => (panelMenuOpen = !panelMenuOpen)}
          >
            <Icon name="views" size={13} />
          </button>
          {#if panelMenuOpen}
            <div class="stage-dropdown stage-dropdown-up" style="width:196px;">
              <div class="menu-section-label">Panneaux</div>
              <div class="menu-sep"></div>
              {#each PANEL_MENU_ITEMS as item (item.tab)}
                <button
                  type="button"
                  class="menu-item"
                  class:active={isTimelinePanelSelected(item.tab)}
                  title={item.hint}
                  onclick={() => {
                    studio.toggleTimelineWorkspacePanel(
                      item.tab as Parameters<typeof studio.toggleTimelineWorkspacePanel>[0],
                    );
                    panelMenuOpen = false;
                  }}
                >
                  <span>{item.label}</span>
                </button>
              {/each}
              <button
                type="button"
                class="menu-item"
                class:active={studio.timelineInspectorOpen}
                title="Afficher ou masquer les propriétés de l’élément sélectionné"
                onclick={() => {
                  studio.toggleTimelineInspectorPanel();
                  panelMenuOpen = false;
                }}
              >
                <span>Inspecteur</span>
              </button>
              <button
                type="button"
                class="menu-item"
                class:active={studio.libraryDrawerOpen}
                title={studio.libraryDrawerOpen ? 'Fermer la bibliothèque du projet' : 'Ouvrir la bibliothèque du projet'}
                onclick={() => {
                  studio.libraryDrawerOpen = !studio.libraryDrawerOpen;
                  panelMenuOpen = false;
                }}
              >
                <span>Bibliothèque</span>
              </button>
            </div>
          {/if}
        </div>
      {/if}

      {#if !expandedMode}
        <button
          type="button"
          class="icon-btn"
          title={studio.nativeFullscreen ? 'Quitter le plein écran' : 'Passer en plein écran'}
          aria-label={studio.nativeFullscreen ? 'Quitter le plein écran' : 'Passer en plein écran'}
          onclick={() => void studio.setNativeFullscreen(!studio.nativeFullscreen)}
        >
          <Icon name={studio.nativeFullscreen ? 'exitFullscreen' : 'fullscreen'} size={13} />
        </button>
        <button
          type="button"
          class="icon-btn"
          title="Agrandir l’aperçu du montage"
          disabled={!studio.activeComp}
          onclick={() => (studio.expandedPreviewOpen = true)}
        >
          <Icon name="expand" size={13} />
        </button>
      {/if}
    </div>
  </div>
</footer>
