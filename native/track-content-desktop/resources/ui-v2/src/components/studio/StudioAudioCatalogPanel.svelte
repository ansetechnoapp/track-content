<script lang="ts">
  import Icon from '../Icon.svelte';
  import StudioCatalogBrowser from './StudioCatalogBrowser.svelte';
  import { app } from '../../lib/state.svelte';
  import { studio } from '../../lib/studio.svelte';
  import { studioX4 } from '../../lib/studio/studioX4.svelte';

  let lastPreviewSlug = $state('whoosh_soft');
</script>

<div class="audio-cat-panel">
  <div class="acp-bar">
    <button
      type="button"
      class="acp-btn"
      onclick={() => void studioX4.previewSfx(lastPreviewSlug)}
      disabled={studioX4.previewingSlug !== null}
    >
      <Icon name="volume" size={13} />
      <span>Aperçu SFX</span>
    </button>
    <button
      type="button"
      class="acp-btn"
      onclick={() => app.openStudioView('audio_workshop')}
    >
      <Icon name="mic" size={13} />
      <span>Voice Studio</span>
    </button>
    <button
      type="button"
      class="acp-btn"
      onclick={() => studio.analyzeClipSilences()}
    >
      <Icon name="scissors" size={13} />
      <span>Silences</span>
    </button>
    <button
      type="button"
      class="acp-btn"
      onclick={() => void studioX4.runCopyrightAudit()}
    >
      <Icon name={studioX4.copyrightReport?.blockerCount ? 'alertTriangle' : 'check'} size={13} />
      <span>
        Audit Droits
        {#if studioX4.copyrightReport}
          ({studioX4.copyrightReport.monetizationScore})
        {/if}
      </span>
    </button>
  </div>

  <div class="acp-browser">
    <StudioCatalogBrowser
      domain="audio_sfx"
      title="Son & SFX CC0"
      subtitle="14 bruitages documentaires 100 % locaux et libres"
      workshopView="audio_workshop"
      workshopLabel="Atelier Audio & Mixage"
      onPreviewItem={(item) => {
        lastPreviewSlug = item.id.replace(/^sfx:/, '');
        void studioX4.previewSfx(lastPreviewSlug);
      }}
    />
  </div>
</div>

<style>
  .audio-cat-panel {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }
  .acp-bar {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
    padding: 8px 10px;
    border-bottom: 1px solid var(--separator);
    background: var(--bg-panel);
  }
  .acp-btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 4px 8px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--separator);
    background: var(--bg-surface);
    color: var(--text-primary);
    font-size: 11px;
    cursor: pointer;
  }
  .acp-btn:hover {
    background: var(--bg-surface-hover);
    border-color: var(--accent-stroke);
  }
  .acp-browser {
    flex: 1;
    min-height: 0;
  }
</style>
