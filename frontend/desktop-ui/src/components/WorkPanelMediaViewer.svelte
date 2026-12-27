<script lang="ts">
  import Icon from './Icon.svelte';
  import { app } from '../lib/state.svelte';
  import { bridge } from '../lib/ipc';

  const media = $derived(app.workPanelMedia);
  const mediaUrl = $derived(media ? bridge.mediaUrl(media.path) : '');

  function kindLabel(kind: string): string {
    switch (kind) {
      case 'video':
        return 'Vidéo';
      case 'image':
        return 'Image';
      case 'audio':
        return 'Audio';
      default:
        return 'Fichier';
    }
  }

  async function openExternal() {
    if (!media) return;
    try {
      await bridge.call('work_panel.open_media_file', { path: media.path, external: true });
    } catch (error) {
      app.notify('error', error instanceof Error ? error.message : 'Ouverture impossible.');
    }
  }
</script>

<div class="wp-media-viewer">
  {#if media}
    <div class="wp-media-header">
      <div class="wp-media-title-row">
        <span class="wp-media-badge">{kindLabel(media.kind)}</span>
        <span class="wp-media-name" title={media.path}>{media.name}</span>
      </div>
      <div class="wp-media-actions">
        <button
          type="button"
          class="btn sm"
          onclick={() => void app.pickAndOpenMediaInWorkPanel()}
        >
          Choisir un fichier…
        </button>
        <button type="button" class="btn sm" onclick={() => void openExternal()}>
          <Icon name="folder" size={13} />
          Explorateur
        </button>
        <button
          type="button"
          class="btn sm"
          onclick={() => {
            app.workPanelMedia = null;
          }}
        >
          Fermer le média
        </button>
      </div>
    </div>

    <div class="wp-media-stage">
      {#if media.kind === 'video'}
        <!-- svelte-ignore a11y_media_has_caption -->
        <video src={mediaUrl} controls class="wp-media-el"></video>
      {:else if media.kind === 'image'}
        <img src={mediaUrl} alt={media.name} class="wp-media-el" />
      {:else if media.kind === 'audio'}
        <audio src={mediaUrl} controls style="width:100%;"></audio>
      {:else}
        <div class="wp-media-empty">
          <div class="muted">Aperçu non disponible pour ce type de fichier.</div>
          <button type="button" class="btn sm" onclick={() => void openExternal()}>
            Ouvrir dans l’Explorateur
          </button>
        </div>
      {/if}
    </div>
  {:else}
    <div class="wp-media-empty">
      <Icon name="film" size={28} />
      <div class="wp-media-empty-title">Aucun média ouvert</div>
      <div class="muted" style="font-size:12px;">
        Inspectez une vidéo, une image ou un fichier audio local directement ici.
      </div>
      <div class="wp-media-empty-actions">
        <button
          type="button"
          class="btn sm primary"
          onclick={() => void app.pickAndOpenMediaInWorkPanel()}
        >
          Ouvrir une image, vidéo ou audio…
        </button>
        <button
          type="button"
          class="btn sm"
          onclick={() => app.openProjectsTab('media')}
        >
          Parcourir la galerie du projet
        </button>
      </div>
    </div>
  {/if}
</div>

<style>
  .wp-media-viewer {
    display: flex;
    flex-direction: column;
    gap: 10px;
    height: 100%;
    min-height: 220px;
  }
  .wp-media-header {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-bottom: 8px;
    border-bottom: 1px solid var(--separator);
  }
  .wp-media-title-row {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .wp-media-badge {
    font-size: 10.5px;
    font-weight: 700;
    padding: 2px 7px;
    border-radius: 999px;
    background: var(--bg-surface-hover);
    color: var(--accent);
    border: 1px solid var(--separator);
    flex-shrink: 0;
  }
  .wp-media-name {
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .wp-media-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .wp-media-stage {
    flex: 1;
    min-height: 160px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--bg-surface);
    border: 1px solid var(--separator);
    border-radius: 8px;
    padding: 8px;
    overflow: hidden;
  }
  .wp-media-el {
    max-width: 100%;
    max-height: 100%;
    object-fit: contain;
    border-radius: 6px;
  }
  .wp-media-empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
    gap: 8px;
    padding: 20px;
    color: var(--text-muted);
  }
  .wp-media-empty-title {
    font-size: 13px;
    font-weight: 700;
    color: var(--text-primary);
  }
  .wp-media-empty-actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 8px;
    margin-top: 4px;
  }
</style>
