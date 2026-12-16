<script lang="ts">
  import Icon from '../Icon.svelte';
  import ReferenceYoutubeEmbed from './ReferenceYoutubeEmbed.svelte';
  import { bridge } from '../../lib/ipc';
  import { app } from '../../lib/state.svelte';
  import { comparison } from '../../lib/comparison.svelte';
  import { clampToViewport, portalToBody, type FloatingClampOptions } from '../../lib/layoutGuards';
  import { formatTimecode } from '../../lib/studio.svelte';
  import { tooltip } from '../../lib/tooltip';

  let { index }: { index: number } = $props();
  const slot = $derived(comparison.slots[index]);
  const loopValid = $derived(comparison.isLoopValid(index));
  const nicheYoutubeCandidates = $derived(
    comparison.catalog.filter((candidate) => candidate.origin === 'niche_youtube_references'),
  );
  const projectCandidates = $derived(
    comparison.catalog.filter((candidate) => candidate.origin === 'project_references'),
  );
  const compositionCandidates = $derived(
    comparison.catalog.filter((candidate) => candidate.origin === 'composition_assets'),
  );
  const showFocusButton = $derived(
    comparison.visibleCount > 1 || comparison.focusedSlot === index,
  );

  let mediaMenuOpen = $state(false);
  let mediaTriggerEl = $state<HTMLButtonElement | null>(null);
  let mediaMenuAnchor = $state<FloatingClampOptions | null>(null);
  let videoEl = $state<HTMLVideoElement | null>(null);

  $effect(() => {
    const currentVideo = videoEl;
    slot.video = currentVideo;
    if (currentVideo) currentVideo.muted = slot.muted;
    return () => {
      if (slot.video === currentVideo) {
        slot.video = null;
      }
    };
  });

  function toggleMediaMenu(): void {
    if (mediaMenuOpen) {
      mediaMenuOpen = false;
      return;
    }
    const rect = mediaTriggerEl?.getBoundingClientRect();
    if (rect) {
      mediaMenuAnchor = {
        x: rect.right,
        y: rect.bottom + 4,
        anchorTop: rect.top,
        anchorBottom: rect.bottom,
        anchorLeft: rect.left,
        anchorRight: rect.right,
        align: 'end',
        margin: 8,
        gap: 4,
      };
    }
    mediaMenuOpen = true;
  }

  function onTimeUpdate(): void {
    if (!videoEl) return;
    slot.playheadUs = Math.round(videoEl.currentTime * 1_000_000);
    if (
      slot.loopEnabled &&
      loopValid &&
      slot.loopInUs !== null &&
      slot.loopOutUs !== null &&
      slot.playheadUs >= slot.loopOutUs
    ) {
      videoEl.currentTime = slot.loopInUs / 1_000_000;
    }
  }

  function onEnded(): void {
    if (slot.loopEnabled && loopValid && slot.loopInUs !== null && videoEl) {
      videoEl.currentTime = slot.loopInUs / 1_000_000;
      void videoEl.play().catch(() => {
        slot.playing = false;
        comparison.syncAudioMuteState();
      });
      return;
    }
    slot.playing = false;
    comparison.syncAudioMuteState();
  }

  function togglePlay(): void {
    if (!slot.source) return;
    if (slot.playing) comparison.pauseSlot(index);
    else void comparison.playSlot(index);
  }

  function handleWindowKeydown(event: KeyboardEvent): void {
    if (event.key === 'Escape' && mediaMenuOpen) {
      mediaMenuOpen = false;
    }
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

<section class="cmp-slot-card">
  <header class="cmp-slot-header">
    <span class="cmp-slot-badge">Ex {index + 1}</span>
    <div class="cmp-slot-name" title={slot.source?.label ?? 'Aucune vidéo'}>
      <strong>{slot.source?.label ?? 'Aucune vidéo'}</strong>
      {#if slot.source}
        <span class="mono">
          {slot.source.width}×{slot.source.height} · {Math.round(slot.source.fpsNum / Math.max(1, slot.source.fpsDen))} fps
        </span>
      {/if}
    </div>

    <div class="cmp-media-anchor">
      <button
        bind:this={mediaTriggerEl}
        type="button"
        class="cmp-media-trigger"
        class:active={mediaMenuOpen}
        use:tooltip={{ label: 'Choisir ou importer une vidéo exemple' }}
        onclick={toggleMediaMenu}
      >
        <span>Médias</span>
        <Icon name="chevronDown" size={11} />
      </button>
      {#if mediaMenuOpen && mediaMenuAnchor}
        <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
        <div class="cmp-media-backdrop" use:portalToBody onclick={() => (mediaMenuOpen = false)}></div>
        <div class="cmp-media-popover" use:portalToBody use:clampToViewport={mediaMenuAnchor}>
          <button
            type="button"
            class="cmp-media-import-btn"
            onclick={() => {
              mediaMenuOpen = false;
              void comparison.pickImportSlot(index);
            }}
          >
            <Icon name="plus" size={12} />
            <span>Importer une vidéo exemple…</span>
          </button>

          <div class="cmp-menu-label">Références récentes de la niche (YouTube · sans téléchargement)</div>
          {#if nicheYoutubeCandidates.length === 0}
            <div class="cmp-menu-empty">Aucune référence YouTube récente</div>
          {:else}
            {#each nicheYoutubeCandidates as candidate (candidate.id)}
              <button
                type="button"
                class:active={slot.source?.id === candidate.id}
                title={candidate.path}
                onclick={() => {
                  comparison.setSlotSource(index, candidate);
                  mediaMenuOpen = false;
                }}
              >
                {#if candidate.recommendedRank}#{candidate.recommendedRank} · {/if}
                {#if candidate.referenceTier === 'local_leaders'}FR{:else if candidate.referenceTier === 'us_vanguard'}US{:else}↗{/if}
                {#if typeof candidate.outlierRatio === 'number' && candidate.outlierRatio > 0} · ×{candidate.outlierRatio.toFixed(1)}{/if}
                — {candidate.label}
              </button>
            {/each}
          {/if}

          <div class="cmp-menu-label">Références du projet</div>
          {#if projectCandidates.length === 0}
            <div class="cmp-menu-empty">Aucune vidéo dans references/</div>
          {:else}
            {#each projectCandidates as candidate (candidate.id)}
              <button
                type="button"
                class:active={slot.source?.id === candidate.id}
                title={candidate.path}
                onclick={() => {
                  comparison.setSlotSource(index, candidate);
                  mediaMenuOpen = false;
                }}
              >
                {candidate.label}
              </button>
            {/each}
          {/if}

          <div class="cmp-menu-label">Vidéos du montage</div>
          {#if compositionCandidates.length === 0}
            <div class="cmp-menu-empty">Aucune vidéo importée au montage</div>
          {:else}
            {#each compositionCandidates as candidate (candidate.id)}
              <button
                type="button"
                class:active={slot.source?.id === candidate.id}
                title={candidate.path}
                onclick={() => {
                  comparison.setSlotSource(index, candidate);
                  mediaMenuOpen = false;
                }}
              >
                {candidate.label}
              </button>
            {/each}
          {/if}
        </div>
      {/if}
    </div>

    {#if showFocusButton}
      <button
        type="button"
        class="icon-btn compact"
        use:tooltip={comparison.focusedSlot === index ? 'Revenir à la grille' : 'Afficher cet exemple en grand'}
        onclick={() => comparison.setFocusedSlot(comparison.focusedSlot === index ? null : index)}
      >
        <Icon name={comparison.focusedSlot === index ? 'grid' : 'expand'} size={13} />
      </button>
    {/if}
  </header>

  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div class="cmp-video-box" class:has-source={Boolean(slot.source)} onclick={togglePlay}>
    {#if slot.source}
      {#if slot.source.sourceType === 'youtube'}
        <ReferenceYoutubeEmbed
          source={slot.source}
          playing={slot.playing}
          muted={slot.muted}
          seekNonce={slot.youtubeSeekNonce}
          seekSec={slot.playheadUs / 1_000_000}
          onOpenInBrowser={() => {
            if (slot.source?.path) {
              void bridge.call('browser.open_url', { url: slot.source.path });
              app.openScreen('browser');
            }
          }}
        />
      {:else}
      <video
        bind:this={videoEl}
        src={bridge.mediaUrl(slot.source.path)}
        crossorigin="anonymous"
        preload="auto"
        playsinline
        muted={slot.muted}
        onloadstart={() => {
          slot.loading = true;
        }}
        onloadedmetadata={(event) => {
          slot.loading = false;
          slot.error = null;
          const el = event.currentTarget;
          if (slot.playheadUs > 0 && Math.abs(el.currentTime - slot.playheadUs / 1_000_000) > 0.05) {
            try {
              el.currentTime = slot.playheadUs / 1_000_000;
            } catch {
              // ignore
            }
          }
        }}
        oncanplay={() => {
          slot.loading = false;
        }}
        onwaiting={() => {
          slot.loading = true;
        }}
        ontimeupdate={onTimeUpdate}
        onended={onEnded}
        onerror={() => {
          slot.loading = false;
          slot.playing = false;
          slot.error = `Vidéo introuvable ou illisible : ${slot.source?.label ?? 'exemple'}`;
          comparison.syncAudioMuteState();
        }}
      ></video>
      {/if}
      {#if slot.loading}
        <div class="cmp-loading-pill">Chargement…</div>
      {/if}
      {#if slot.loopEnabled && loopValid && slot.loopInUs !== null && slot.loopOutUs !== null}
        <div class="cmp-loop-pill mono">
          A {formatTimecode(slot.loopInUs)} → B {formatTimecode(slot.loopOutUs)}
        </div>
      {/if}
    {:else}
      <div class="cmp-video-placeholder">
        <span>Charger depuis <strong>Médias</strong> ou importer une vidéo exemple</span>
        <button
          type="button"
          class="cmp-placeholder-btn"
          onclick={(e) => {
            e.stopPropagation();
            void comparison.pickImportSlot(index);
          }}
        >
          <Icon name="plus" size={12} />
          <span>Importer une vidéo</span>
        </button>
        {#if nicheYoutubeCandidates.length > 0}
          <button
            type="button"
            class="cmp-placeholder-btn"
            onclick={(e) => {
              e.stopPropagation();
              const pick = nicheYoutubeCandidates[index] ?? nicheYoutubeCandidates[0];
              if (pick) comparison.setSlotSource(index, pick);
            }}
          >
            <span>Charger une réf. YouTube</span>
          </button>
        {/if}
      </div>
    {/if}
  </div>

  {#if slot.source}
    <input
      class="cmp-scrub"
      type="range"
      min="0"
      max={Math.max(1, slot.source.durationUs)}
      value={slot.playheadUs}
      aria-label="Position de lecture de l’exemple"
      oninput={(event) => {
        const value = Number(event.currentTarget.value);
        slot.playheadUs = value;
        if (slot.source?.sourceType === 'youtube') {
          slot.youtubeSeekNonce += 1;
        }
        if (videoEl) {
          try {
            videoEl.currentTime = value / 1_000_000;
          } catch {
            // ignore
          }
        }
      }}
    />
    <div class="cmp-slot-controls">
      <button
        type="button"
        class="cmp-ctrl-btn icon-only"
        class:active={slot.playing}
        use:tooltip={slot.playing ? 'Mettre en pause' : 'Lire'}
        onclick={togglePlay}
      >
        <Icon name={slot.playing ? 'pause' : 'play'} size={12} />
      </button>
      <button
        type="button"
        class="cmp-ctrl-btn icon-only"
        use:tooltip={'Image précédente (−1 image)'}
        onclick={() => comparison.stepSlotFrames(index, -1)}
      >
        <Icon name="stepBack" size={12} />
      </button>
      <button
        type="button"
        class="cmp-ctrl-btn icon-only"
        use:tooltip={'Image suivante (+1 image)'}
        onclick={() => comparison.stepSlotFrames(index, 1)}
      >
        <Icon name="stepForward" size={12} />
      </button>

      <span class="cmp-ctrl-sep" aria-hidden="true"></span>

      <button
        type="button"
        class="cmp-ctrl-btn"
        class:active={slot.armedForGroup}
        use:tooltip={{
          label: 'Lier à la sélection',
          detail: 'Inclut cet exemple dans Lire sélection et ±1 image',
        }}
        onclick={() => (slot.armedForGroup = !slot.armedForGroup)}
      >
        <Icon name="link" size={11} />
        <span>Lier</span>
      </button>
      <button
        type="button"
        class="cmp-ctrl-btn icon-only"
        class:active={!slot.muted}
        use:tooltip={slot.muted ? 'Écouter cet exemple en solo' : 'Couper le son de cet exemple'}
        onclick={() => comparison.toggleSlotAudioSolo(index)}
      >
        <Icon name={slot.muted ? 'volumeOff' : 'volume'} size={12} />
      </button>

      <span class="cmp-ctrl-sep" aria-hidden="true"></span>

      <button
        type="button"
        class="cmp-ctrl-btn mono"
        class:active={slot.loopInUs !== null}
        use:tooltip={'Poser le point A (début de boucle)'}
        onclick={() => comparison.setLoopIn(index)}
      >
        [A
      </button>
      <button
        type="button"
        class="cmp-ctrl-btn mono"
        class:active={slot.loopOutUs !== null}
        use:tooltip={'Poser le point B (fin de boucle)'}
        onclick={() => comparison.setLoopOut(index)}
      >
        B]
      </button>
      <button
        type="button"
        class="cmp-ctrl-btn icon-only"
        class:active={slot.loopEnabled && loopValid}
        disabled={!loopValid}
        use:tooltip={loopValid ? 'Activer / désactiver la boucle A–B' : 'Définis d’abord A puis B (B > A)'}
        onclick={() => comparison.toggleLoopEnabled(index)}
      >
        <Icon name="repeat" size={12} />
      </button>
      <button
        type="button"
        class="cmp-ctrl-btn icon-only"
        disabled={comparison.sharingBusy}
        use:tooltip={'Copier le montage avec cet exemple'}
        onclick={() => void comparison.shareComparison(index)}
      >
        <Icon name="camera" size={12} />
      </button>

      <span class="cmp-timecode">
        {formatTimecode(slot.playheadUs)} / {formatTimecode(slot.source.durationUs)}
      </span>
    </div>
  {/if}
  {#if slot.error}
    <div class="cmp-slot-error" role="alert">{slot.error}</div>
  {/if}
</section>
