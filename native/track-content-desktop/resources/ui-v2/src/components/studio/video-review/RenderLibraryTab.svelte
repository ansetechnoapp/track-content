<script lang="ts">
  import { bridge } from '../../../lib/ipc';
  import { videoReview, formatTimestamp } from '../../../lib/videoReviewStore.svelte';
  import { VIDEO_REVIEW_VERSION_STATE } from '../../../lib/catalog';
  import type { RenderVersion } from '../../../lib/videoReviewTypes';

  function thumbnailUrl(path: string | undefined): string {
    return path ? bridge.mediaUrl(path) : '';
  }

  /** `version_state_label` de `editing_studio_render_ui.rs`. */
  function versionStateLabel(version: RenderVersion): string {
    const render = videoReview.renders.find((item) => item.render_id === videoReview.renderId);
    const latest = render?.latest_version;
    if (
      version.version_id !== videoReview.versionId &&
      latest?.version_id === version.version_id
    ) {
      return VIDEO_REVIEW_VERSION_STATE.available;
    }
    const versionComments = videoReview.comments.filter(
      (comment) => comment.version_id === version.version_id,
    );
    if (versionComments.some((comment) => comment.status === 'to_verify')) {
      return VIDEO_REVIEW_VERSION_STATE.toVerify;
    }
    if (versionComments.some((comment) => comment.status === 'needs_correction')) {
      return VIDEO_REVIEW_VERSION_STATE.corrections;
    }
    return VIDEO_REVIEW_VERSION_STATE.presented;
  }

  function originLabel(version: RenderVersion): string {
    return version.origin === 'user' ? 'ajout local' : 'agent';
  }
</script>

<div class="render-library">
  <div class="rl-head">
    <h3>Rendus</h3>
    <span class="rl-count">{videoReview.renders.length}</span>
    <button class="rl-btn primary" onclick={() => void videoReview.pickImportFile()}>
      + Ajouter un rendu
    </button>
  </div>
  {#if videoReview.notice}
    <p class="rl-note">{videoReview.notice}</p>
  {/if}
  {#if videoReview.error}
    <p class="rl-error" role="alert">{videoReview.error}</p>
  {/if}

  {#if videoReview.renders.length === 0}
    <p class="rl-empty">Aucun rendu présenté pour ce projet.</p>
    <p class="rl-note">
      Un agent peut présenter une version avec la commande editing-studio present, ou vous pouvez
      ajouter un fichier local.
    </p>
  {:else}
    <div class="rl-list">
      {#each videoReview.renders as render (render.render_id)}
        {@const selected = render.render_id === videoReview.renderId}
        <div class="rl-card" class:selected>
          <button class="rl-name" onclick={() => void videoReview.selectRender(render.render_id)}>
            {render.name}
          </button>
          {#if render.latest_version}
            {#if thumbnailUrl(videoReview.thumbnails[render.latest_version.version_id])}
              <img
                class="rl-thumb"
                src={thumbnailUrl(videoReview.thumbnails[render.latest_version.version_id])}
                alt={`Miniature de ${render.name}`}
              />
            {:else}
              <span class="rl-note">Miniature en préparation…</span>
            {/if}
          {/if}
          <p class="rl-note">
            {render.latest_version?.version_number ?? 0} version(s) · {render.open_comment_count}
            remarque(s) ouverte(s)
          </p>

          {#if selected}
            <div class="rl-versions">
              {#each videoReview.versions as version (version.version_id)}
                <button
                  class="rl-version"
                  class:active={version.version_id === videoReview.versionId}
                  onclick={() => void videoReview.selectVersion(version.version_id)}
                >
                  Version {version.version_number} · {versionStateLabel(version)}
                </button>
                <p class="rl-note">
                  {formatTimestamp(version.duration_us / 1_000_000)} · {version.width} × {version.height}
                  · {originLabel(version)}
                </p>
                <p class="rl-note">
                  Présentée le {new Date(version.created_at_ms).toISOString().slice(0, 19).replace('T', ' ')} UTC
                </p>
              {/each}
              {#if videoReview.currentVersion}
                <div class="rl-actions">
                  <button
                    class="rl-btn"
                    onclick={() => {
                      void videoReview.selectVersion(videoReview.currentVersion!.version_id);
                      videoReview.goFirst();
                    }}
                  >
                    Ouvrir
                  </button>
                  <button class="rl-btn" onclick={() => void videoReview.exportCopy(videoReview.currentVersion!)}>
                    Enregistrer une copie…
                  </button>
                  <button
                    class="rl-btn ghost"
                    onclick={() => (videoReview.infoDialogVersionId = videoReview.currentVersion!.version_id)}
                  >
                    Voir les informations
                  </button>
                </div>
              {/if}
            </div>
          {/if}
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .render-library {
    display: flex;
    flex-direction: column;
    gap: 7px;
    height: 100%;
    min-height: 0;
    color: var(--text-primary);
  }
  .rl-head {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .rl-head h3 {
    margin: 0;
    font-size: 13px;
  }
  .rl-count {
    font-size: 11px;
    color: var(--text-secondary);
  }
  .rl-head .rl-btn {
    margin-left: auto;
  }
  .rl-list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding-right: 2px;
  }
  .rl-card {
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg-app);
    padding: 7px 9px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .rl-card.selected {
    border-color: var(--accent);
  }
  .rl-name {
    align-self: flex-start;
    border: 0;
    background: none;
    padding: 0;
    font-size: 12.5px;
    font-weight: 700;
    color: var(--text-primary);
    cursor: pointer;
  }
  .rl-name:hover {
    color: var(--accent);
  }
  .rl-thumb {
    width: 148px;
    height: 84px;
    object-fit: contain;
    border: 1px solid var(--border);
    border-radius: 4px;
    background: #0f1415;
  }
  .rl-note {
    margin: 0;
    font-size: 10.5px;
    color: var(--text-secondary);
  }
  .rl-empty {
    margin: 0;
    font-size: 12px;
    color: var(--text-secondary);
  }
  .rl-error {
    margin: 0;
    font-size: 11px;
    color: #ff8a8a;
  }
  .rl-versions {
    display: flex;
    flex-direction: column;
    gap: 3px;
    border-top: 1px solid var(--border);
    padding-top: 5px;
  }
  .rl-version {
    align-self: flex-start;
    border: 1px solid transparent;
    background: transparent;
    color: var(--text-primary);
    border-radius: 4px;
    font-size: 11.5px;
    padding: 1px 6px;
    cursor: pointer;
  }
  .rl-version.active {
    border-color: var(--accent);
    color: var(--accent);
  }
  .rl-actions {
    display: flex;
    gap: 5px;
    flex-wrap: wrap;
    margin-top: 3px;
  }
  .rl-btn {
    min-height: 24px;
    padding: 1px 8px;
    font-size: 11px;
    border: 1px solid var(--border);
    border-radius: 5px;
    background: var(--bg-panel);
    color: var(--text-primary);
    cursor: pointer;
  }
  .rl-btn.primary {
    border-color: var(--accent);
    color: var(--accent);
  }
  .rl-btn.ghost {
    background: transparent;
  }
  .rl-btn:hover {
    border-color: var(--accent);
  }
</style>
