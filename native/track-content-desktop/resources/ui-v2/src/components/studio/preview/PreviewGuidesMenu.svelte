<script lang="ts">
  import Icon from '../../Icon.svelte';
  import {
    ZOOM_PRESETS,
    formatZoomLabel,
    type PreviewOverlayPrefs,
    type SocialMaskMode,
    type ViewportZoomValue,
  } from './previewTransformHelpers';

  let {
    prefs,
    zoom,
    panActive,
    hasPanOffset,
    onUpdatePrefs,
    onChangeZoom,
    onTogglePan,
    onResetView,
  }: {
    prefs: PreviewOverlayPrefs;
    zoom: ViewportZoomValue;
    panActive: boolean;
    hasPanOffset: boolean;
    onUpdatePrefs: (patch: Partial<PreviewOverlayPrefs>) => void;
    onChangeZoom: (zoom: ViewportZoomValue) => void;
    onTogglePan: () => void;
    onResetView: () => void;
  } = $props();

  let zoomOpen = $state(false);
  let guidesOpen = $state(false);

  const anyGuideActive = $derived(
    prefs.gridThirds ||
      prefs.safeZones16x9 ||
      prefs.socialMask9x16 !== 'none' ||
      prefs.alphaCheckerboard,
  );

  const socialOptions: Array<{ id: SocialMaskMode; label: string }> = [
    { id: 'none', label: 'Aucun' },
    { id: 'tiktok', label: 'TikTok' },
    { id: 'reels', label: 'Instagram Reels' },
    { id: 'shorts', label: 'YouTube Shorts' },
  ];
</script>

<div class="stage-pop-anchor">
  <button
    type="button"
    class="stage-combo mono"
    title="Zoom de l’aperçu (Ctrl + Molette)"
    onclick={() => {
      zoomOpen = !zoomOpen;
      guidesOpen = false;
    }}
  >
    {formatZoomLabel(zoom)} ▾
  </button>
  {#if zoomOpen}
    <!-- svelte-ignore a11y_no_static_element_interactions a11y_click_events_have_key_events -->
    <div class="popover-backdrop" onclick={() => (zoomOpen = false)}></div>
    <div class="stage-dropdown stage-dropdown-right" style="width: 164px;">
      {#each ZOOM_PRESETS as preset (String(preset))}
        <button
          type="button"
          class="menu-item"
          class:active={zoom === preset}
          onclick={() => {
            zoomOpen = false;
            onChangeZoom(preset);
          }}
        >
          <span>{formatZoomLabel(preset)}</span>
        </button>
      {/each}
      {#if zoom !== 'fit' || hasPanOffset}
        <div class="menu-sep"></div>
        <button
          type="button"
          class="menu-item"
          onclick={() => {
            zoomOpen = false;
            onResetView();
          }}
        >
          <span>Réinitialiser la vue</span>
        </button>
      {/if}
    </div>
  {/if}
</div>

<button
  type="button"
  class="icon-btn"
  class:active={panActive}
  title="Outil Main : déplacer le viewport (ou Clic molette / Alt+Glisser)"
  onclick={onTogglePan}
>
  <Icon name="hand" size={13} />
</button>

<div class="stage-pop-anchor">
  <button
    type="button"
    class="icon-btn"
    class:active={anyGuideActive}
    title="Guides visuels, Safe Zones, gabarits 9:16 et damier alpha"
    onclick={() => {
      guidesOpen = !guidesOpen;
      zoomOpen = false;
    }}
  >
    <Icon name="thirds" size={13} />
  </button>
  {#if guidesOpen}
    <!-- svelte-ignore a11y_no_static_element_interactions a11y_click_events_have_key_events -->
    <div class="popover-backdrop" onclick={() => (guidesOpen = false)}></div>
    <div class="stage-dropdown stage-dropdown-right" style="width: 224px;">
      <div class="menu-section-label">GUIDES & REPÈRES</div>
      <button
        type="button"
        class="menu-item"
        class:active={prefs.gridThirds}
        onclick={() => onUpdatePrefs({ gridThirds: !prefs.gridThirds })}
      >
        <span class="stage-menu-row"><Icon name="thirds" size={12} />Règle des tiers (3×3)</span>
      </button>
      <button
        type="button"
        class="menu-item"
        class:active={prefs.safeZones16x9}
        onclick={() => onUpdatePrefs({ safeZones16x9: !prefs.safeZones16x9 })}
      >
        <span class="stage-menu-row"><Icon name="safeZone" size={12} />Zones de sécurité 16:9</span>
      </button>
      <button
        type="button"
        class="menu-item"
        class:active={prefs.alphaCheckerboard}
        onclick={() => onUpdatePrefs({ alphaCheckerboard: !prefs.alphaCheckerboard })}
      >
        <span class="stage-menu-row"><Icon name="checkerboard" size={12} />Damier transparence (alpha)</span>
      </button>
      <button
        type="button"
        class="menu-item"
        class:active={prefs.snapGuidesEnabled}
        onclick={() => onUpdatePrefs({ snapGuidesEnabled: !prefs.snapGuidesEnabled })}
      >
        <span class="stage-menu-row"><Icon name="magnet" size={12} />Guides magnétiques</span>
      </button>

      <div class="menu-sep"></div>
      <div class="menu-section-label">ZONES MASQUÉES 9:16</div>
      {#each socialOptions as opt (opt.id)}
        <button
          type="button"
          class="menu-item"
          class:active={prefs.socialMask9x16 === opt.id}
          onclick={() => onUpdatePrefs({ socialMask9x16: opt.id })}
        >
          <span class="stage-menu-row"><Icon name="smartphone" size={12} />{opt.label}</span>
        </button>
      {/each}
    </div>
  {/if}
</div>
