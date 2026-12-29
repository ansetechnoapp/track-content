<script lang="ts">
  import { onDestroy } from 'svelte';
  import AsyncView from '../AsyncView.svelte';
  import Icon from '../Icon.svelte';
  import StudioPreviewStage from './StudioPreviewStage.svelte';
  import ReferenceSlotCard from './ReferenceSlotCard.svelte';
  import StudioTimelineStrip from './StudioTimelineStrip.svelte';
  import VisionMissionQueuePanel from '../vision/VisionMissionQueuePanel.svelte';
  import '../../styles/studio-comparison.css';
  import { comparison } from '../../lib/comparison.svelte';
  import { capabilityLab } from '../../lib/capabilityLab.svelte';
  import { app } from '../../lib/state.svelte';
  import { studio } from '../../lib/studio.svelte';
  import { tooltip } from '../../lib/tooltip';
  import { visionMissions } from '../../lib/visionMissions.svelte';

  let rootEl = $state<HTMLElement | null>(null);
  let rootHeight = $state(900);
  let verdictOpen = $state(false);
  let verticalDrag = $state<{ startX: number; startRatio: number } | null>(null);
  let horizontalDrag = $state<{ startY: number; startHeight: number } | null>(null);

  const loadCapabilityGapDrawer = () => import('./CapabilityGapDrawer.svelte');

  const effectiveTimelineHeight = $derived.by(() => {
    const maxForViewport = Math.max(175, Math.min(440, rootHeight - 260));
    return Math.max(175, Math.min(maxForViewport, Math.round(comparison.timelineHeight)));
  });

  const projectVisionMissions = $derived(
    visionMissions.missions.filter((m) => m.projectId === app.activeProject.projectId),
  );

  $effect(() => {
    if (!rootEl) return;
    const observer = new ResizeObserver((entries) => {
      const height = entries[0]?.contentRect.height;
      if (height && height > 0) rootHeight = height;
    });
    observer.observe(rootEl);
    return () => observer.disconnect();
  });

  $effect(() => {
    const pid = app.activeProject.projectId;
    void studio.activeCompId;
    void comparison.refreshCatalog();
    if (pid) void visionMissions.refresh({ projectId: pid });
  });

  onDestroy(() => {
    comparison.deactivateView();
  });

  function startVertical(event: PointerEvent): void {
    if (event.button !== 0) return;
    event.preventDefault();
    verticalDrag = { startX: event.clientX, startRatio: comparison.splitRatio };
    try {
      (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    } catch {
      // ignore
    }
  }

  function moveVertical(event: PointerEvent): void {
    if (!verticalDrag || !rootEl) return;
    const width = Math.max(1, rootEl.getBoundingClientRect().width - 10);
    const delta = (event.clientX - verticalDrag.startX) / width;
    comparison.splitRatio = Math.max(0.30, Math.min(0.70, verticalDrag.startRatio + delta));
  }

  function stopVertical(event?: PointerEvent): void {
    if (event) {
      try {
        (event.currentTarget as HTMLElement).releasePointerCapture(event.pointerId);
      } catch {
        // ignore
      }
    }
    verticalDrag = null;
  }

  function startHorizontal(event: PointerEvent): void {
    if (event.button !== 0) return;
    event.preventDefault();
    horizontalDrag = { startY: event.clientY, startHeight: effectiveTimelineHeight };
    try {
      (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    } catch {
      // ignore
    }
  }

  function moveHorizontal(event: PointerEvent): void {
    if (!horizontalDrag) return;
    const delta = horizontalDrag.startY - event.clientY;
    const maxForViewport = Math.max(175, Math.min(440, rootHeight - 260));
    comparison.timelineHeight = Math.max(175, Math.min(maxForViewport, horizontalDrag.startHeight + delta));
  }

  function stopHorizontal(event?: PointerEvent): void {
    if (event) {
      try {
        (event.currentTarget as HTMLElement).releasePointerCapture(event.pointerId);
      } catch {
        // ignore
      }
    }
    horizontalDrag = null;
  }

  function setVisibleCount(count: number): void {
    comparison.setVisibleCount(count);
  }

  function launchFullVideoAudit(): void {
    verdictOpen = true;
    void visionMissions.auditCurrentProject('final_ab_audit');
  }
</script>

<svelte:window
  onblur={() => {
    verticalDrag = null;
    horizontalDrag = null;
  }}
/>

<div class="cmp-root" bind:this={rootEl}>
  <div class="cmp-bar">
    <div class="cmp-bar-group">
      <div class="cmp-visible-count" aria-label="Nombre de lecteurs exemples">
        <span>EXEMPLES</span>
        {#each [1, 2, 3, 4] as count (count)}
          <button
            type="button"
            class:active={comparison.visibleCount === count}
            use:tooltip={`Afficher ${count} lecteur${count > 1 ? 's' : ''} exemple${count > 1 ? 's' : ''}`}
            onclick={() => setVisibleCount(count)}
          >
            {count}
          </button>
        {/each}
      </div>
      <button
        type="button"
        class="cmp-action"
        disabled={comparison.catalogLoading}
        use:tooltip={'Actualiser la liste des vidéos de référence et du montage'}
        onclick={() => void comparison.refreshCatalog()}
      >
        <Icon name="refresh" size={12} />
        <span class="cmp-hide-narrow">Médias</span>
      </button>
    </div>

    <span class="cmp-sep" aria-hidden="true"></span>

    <div class="cmp-bar-group">
      <button
        type="button"
        class="cmp-action"
        class:active={comparison.montageArmed}
        use:tooltip={{
          label: 'Lier le lecteur Montage',
          detail: 'Pilote aussi le Montage avec Lire sélection et ±1 image',
        }}
        onclick={() => (comparison.montageArmed = !comparison.montageArmed)}
      >
        <Icon name="link" size={12} />
        <span>Montage</span>
      </button>
      <button
        type="button"
        class="cmp-action icon-only"
        class:active={comparison.muteMontageOnExampleAudio}
        aria-label="Couper le son du Montage en solo"
        use:tooltip={'Coupe automatiquement le son du Montage dès qu’un exemple est écouté'}
        onclick={() => {
          comparison.muteMontageOnExampleAudio = !comparison.muteMontageOnExampleAudio;
          comparison.syncAudioMuteState();
        }}
      >
        <Icon name={comparison.muteMontageOnExampleAudio ? 'volumeOff' : 'volume'} size={12} />
      </button>
    </div>

    <span class="cmp-sep" aria-hidden="true"></span>

    <div class="cmp-bar-group">
      <button
        type="button"
        class="cmp-action"
        class:active={comparison.anyArmedPlaying}
        disabled={!comparison.anyArmed}
        use:tooltip={comparison.anyArmed
          ? 'Lire ou mettre en pause les lecteurs liés'
          : 'Clique sur Montage ou Lier sur un exemple pour piloter la sélection'}
        onclick={() => void comparison.playPauseArmed()}
      >
        <Icon name={comparison.anyArmedPlaying ? 'pause' : 'play'} size={12} />
        <span class="cmp-hide-narrow">{comparison.anyArmedPlaying ? 'Pause' : 'Lire sél.'}</span>
      </button>
      <button
        type="button"
        class="cmp-action icon-only"
        disabled={!comparison.anyArmed}
        use:tooltip={'Reculer d’une image sur chaque lecteur lié'}
        onclick={() => comparison.stepArmedFrames(-1)}
      >
        <Icon name="stepBack" size={12} />
      </button>
      <button
        type="button"
        class="cmp-action icon-only"
        disabled={!comparison.anyArmed}
        use:tooltip={'Avancer d’une image sur chaque lecteur lié'}
        onclick={() => comparison.stepArmedFrames(1)}
      >
        <Icon name="stepForward" size={12} />
      </button>
    </div>

    <span class="cmp-sep" aria-hidden="true"></span>

    <div class="cmp-bar-group">
      <button
        type="button"
        class="cmp-action"
        class:active={comparison.allPlaying}
        disabled={!comparison.canPlayAll}
        use:tooltip={comparison.allPlaying
          ? 'Mettre en pause le Montage et tous les exemples'
          : 'Lire ensemble le Montage et tous les exemples chargés'}
        onclick={() => {
          if (comparison.allPlaying) comparison.pauseAll();
          else void comparison.playAllLoaded();
        }}
      >
        <Icon name={comparison.allPlaying ? 'pause' : 'play'} size={12} />
        <span class="cmp-hide-narrow">{comparison.allPlaying ? 'Tout pause' : 'Tout lire'}</span>
      </button>
      <button
        type="button"
        class="cmp-action"
        disabled={comparison.top3ReferenceIds.length === 0}
        use:tooltip={'Charger les 3 vidéos de référence récentes de la niche'}
        onclick={() => comparison.loadTop3NicheReferences()}
      >
        Top 3 Niche
      </button>
    </div>

    <div class="cmp-bar-spacer"></div>

    <button
      type="button"
      class="cmp-action"
      disabled={!app.activeProject.projectId || visionMissions.busyAction !== null}
      use:tooltip={'Rend l’aperçu 360p complet (NativeUnified + bande 24 px) et lance l’audit Vision (API gratuite → relais File Cloud)'}
      onclick={launchFullVideoAudit}
    >
      <Icon name="sparkles" size={12} />
      <span>{visionMissions.busyAction === 'final_ab_audit' ? 'Audit…' : '✦ Audit vidéo complet'}</span>
    </button>

    <button
      type="button"
      class="cmp-action"
      class:active={verdictOpen}
      aria-expanded={verdictOpen}
      use:tooltip={'Ouvrir le panneau Verdict & File Cloud du projet'}
      onclick={() => (verdictOpen = !verdictOpen)}
    >
      Verdict{projectVisionMissions.length > 0 ? ` (${projectVisionMissions.length})` : ''}
    </button>

    <button
      type="button"
      class="cmp-action"
      class:active={capabilityLab.drawerOpen}
      aria-expanded={capabilityLab.drawerOpen}
      use:tooltip={'Ouvrir le Banc d’essai des capacités (Capability Lab)'}
      onclick={() => (capabilityLab.drawerOpen = !capabilityLab.drawerOpen)}
    >
      Banc d’essai
    </button>

    <button
      type="button"
      class="cmp-action cmp-share-btn"
      disabled={!comparison.anyLocalLoaded || comparison.sharingBusy}
      use:tooltip={comparison.anyLocalLoaded
        ? 'Capturer l’image fixe du Montage et des vidéos locales chargées pour l’agent'
        : 'Charge au moins une vidéo locale pour Capturer A/B (les références YouTube utilisent l’Audit vidéo complet)'}
      onclick={() => void comparison.shareComparison()}
    >
      <Icon name="camera" size={13} />
      <span>{comparison.sharingBusy ? 'Capture…' : 'Capturer A/B'}</span>
    </button>
  </div>

  {#if comparison.catalogError}
    <div class="cmp-share-feedback error" role="alert">
      <span>Catalogue indisponible : {comparison.catalogError}</span>
      <button type="button" class="btn xs" onclick={() => (comparison.catalogError = null)}>
        Fermer
      </button>
    </div>
  {/if}

  {#if comparison.shareReceipt || comparison.shareError}
    <div class="cmp-share-feedback" class:error={!!comparison.shareError} role="status">
      <span class="cmp-share-text">
        {#if comparison.shareError}
          {comparison.shareError}
        {:else}
          Dossier créé : {comparison.shareReceipt?.folder}
        {/if}
      </span>
      <div class="cmp-bar-group">
        {#if comparison.shareReceipt}
          <button type="button" class="btn xs" onclick={() => void comparison.shareComparison()}>
            Copier à nouveau
          </button>
        {/if}
        <button
          type="button"
          class="btn xs"
          onclick={() => {
            comparison.shareReceipt = null;
            comparison.shareError = null;
          }}
        >
          Fermer
        </button>
      </div>
    </div>
  {/if}

  <div class="cmp-workspace">
    <div class="cmp-main">
      <div
        class="cmp-upper"
        style="grid-template-columns: minmax(280px, {comparison.splitRatio}fr) 10px minmax(260px, {1 - comparison.splitRatio}fr);"
      >
        <section class="cmp-montage cmp-montage-fill">
          <StudioPreviewStage compactMode={true} />
        </section>

        <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
        <div
          class="cmp-v-resizer"
          role="separator"
          tabindex="0"
          aria-orientation="vertical"
          aria-label="Redimensionner le lecteur Montage et les exemples"
          title="Glisser pour redimensionner · Double-clic pour réinitialiser"
          onpointerdown={startVertical}
          onpointermove={moveVertical}
          onpointerup={stopVertical}
          onpointercancel={stopVertical}
          ondblclick={() => (comparison.splitRatio = 0.48)}
          onkeydown={(e) => {
            if (e.key === 'ArrowLeft') comparison.splitRatio = Math.max(0.3, comparison.splitRatio - 0.04);
            if (e.key === 'ArrowRight') comparison.splitRatio = Math.min(0.7, comparison.splitRatio + 0.04);
          }}
        ></div>

        <section class="cmp-examples">
          <div
            class="cmp-grid"
            class:focused={comparison.focusedSlot !== null || comparison.visibleCount === 1}
            class:multi-grid={comparison.focusedSlot === null && comparison.visibleCount >= 3}
          >
            {#if comparison.focusedSlot !== null}
              <ReferenceSlotCard index={comparison.focusedSlot} />
            {:else}
              {#each Array.from({ length: comparison.visibleCount }, (_, i) => i) as index (index)}
                <ReferenceSlotCard {index} />
              {/each}
              {#if comparison.visibleCount === 3}
                <button
                  type="button"
                  class="cmp-slot-empty"
                  onclick={() => setVisibleCount(4)}
                >
                  Emplacement 4 · passer à 4 lecteurs
                </button>
              {/if}
            {/if}
          </div>
        </section>
      </div>

      <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
      <div
        class="cmp-h-resizer"
        role="separator"
        tabindex="0"
        aria-orientation="horizontal"
        aria-label="Redimensionner la hauteur de la timeline"
        title="Glisser pour redimensionner · Double-clic pour réinitialiser"
        onpointerdown={startHorizontal}
        onpointermove={moveHorizontal}
        onpointerup={stopHorizontal}
        onpointercancel={stopHorizontal}
        ondblclick={() => (comparison.timelineHeight = 232)}
        onkeydown={(e) => {
          if (e.key === 'ArrowUp') comparison.timelineHeight = Math.min(440, comparison.timelineHeight + 16);
          if (e.key === 'ArrowDown') comparison.timelineHeight = Math.max(175, comparison.timelineHeight - 16);
        }}
      ></div>

      <div class="cmp-timeline" style="height:{effectiveTimelineHeight}px">
        <StudioTimelineStrip timelineHeightPx={effectiveTimelineHeight} />
      </div>
    </div>

    {#if verdictOpen}
      <aside class="cmp-capability-drawer cmp-vision-drawer">
        <VisionMissionQueuePanel
          scope="project"
          projectId={app.activeProject.projectId}
          compact={true}
        />
      </aside>
    {/if}

    {#if capabilityLab.drawerOpen}
      <aside class="cmp-capability-drawer">
        <AsyncView loader={loadCapabilityGapDrawer} />
      </aside>
    {/if}
  </div>
</div>

<style>
  .cmp-workspace { display:flex; flex:1; min-width:0; min-height:0; gap:8px; overflow:hidden; }
  .cmp-main { display:flex; flex:1; min-width:0; min-height:0; flex-direction:column; gap:6px; }
  .cmp-montage-fill { display:flex; flex-direction:column; min-height:0; height:100%; }
  .cmp-capability-drawer { flex:0 0 min(360px, 32vw); min-width:280px; min-height:0; overflow:hidden; }
  .cmp-vision-drawer { overflow-y:auto; }
  @media (max-width:1120px) { .cmp-hide-narrow { display:none; } }
  @media (max-width:1050px) { .cmp-capability-drawer { flex-basis:300px; min-width:260px; } }
  @media (max-width:760px) { .cmp-workspace { flex-direction:column; overflow:auto; } .cmp-main { min-height:500px; } .cmp-capability-drawer { flex:0 0 auto; min-width:0; min-height:320px; } }
</style>
