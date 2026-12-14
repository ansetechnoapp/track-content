<script lang="ts">
  import { bridge } from '../../../lib/ipc';
  import { videoReview, formatTimestamp } from '../../../lib/videoReviewStore.svelte';

  const infoVersion = $derived(
    videoReview.versions.find((version) => version.version_id === videoReview.infoDialogVersionId) ??
      null,
  );

  function proofUrl(path: string): string {
    return path ? bridge.mediaUrl(path) : '';
  }

  function utcTimestamp(timestampMs: number): string {
    if (!Number.isFinite(timestampMs) || timestampMs <= 0) return '—';
    return new Date(timestampMs).toISOString().replace('T', ' ').replace('Z', '');
  }

  function originLabel(origin: string): string {
    return origin === 'user' ? 'Fichier ajouté localement' : 'Agent';
  }
</script>

{#if videoReview.batchDialogOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="vr-modal-scrim" onclick={() => (videoReview.batchDialogOpen = false)}>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="vr-modal wide" onclick={(event) => event.stopPropagation()} role="dialog" aria-modal="true" aria-label="Préparer la demande de corrections" tabindex="-1">
      <h2>Préparer la demande de corrections</h2>
      <p class="vr-caption">
        Version de départ : {videoReview.currentRender?.name ?? 'Rendu'} · Version
        {videoReview.currentVersion?.version_number ?? 0}
      </p>
      <p class="vr-caption">Les remarques sélectionnées et leurs images seront figées dans ce lot.</p>
      <div class="vr-modal-list">
        {#each videoReview.selectedForBatch as comment (comment.comment_id)}
          <div class="vr-modal-item">
            {#if comment.proof_path}
              <img src={proofUrl(comment.proof_path)} alt={`Preuve image ${comment.frame_index + 1}`} />
            {/if}
            <div>
              <p class="mono vr-caption">
                {formatTimestamp(comment.timestamp_us / 1_000_000)} · image {comment.frame_index + 1}
              </p>
              <p>{comment.body}</p>
            </div>
          </div>
        {/each}
      </div>
      <textarea
        rows="3"
        placeholder="Consigne générale (facultative)"
        aria-label="Consigne générale"
        bind:value={videoReview.instructionGeneral}
        disabled={videoReview.mutationPending}
      ></textarea>
      <div class="vr-modal-actions">
        <button
          class="vr-btn primary"
          disabled={videoReview.mutationPending || videoReview.selectedForBatch.length === 0}
          onclick={() => void videoReview.createBatch()}
        >
          Créer la demande
        </button>
        <button class="vr-btn ghost" onclick={() => (videoReview.batchDialogOpen = false)}>Annuler</button>
      </div>
    </div>
  </div>
{/if}

{#if videoReview.importDialogOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="vr-modal-scrim" onclick={() => void videoReview.cancelImport()}>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="vr-modal" onclick={(event) => event.stopPropagation()} role="dialog" aria-modal="true" aria-label="Ajouter un rendu" tabindex="-1">
      <h2>Ajouter un rendu</h2>
      <p class="mono vr-caption">{videoReview.importFileName || 'Fichier MP4'}</p>
      <p class="vr-caption">
        Choisissez explicitement si ce fichier ouvre un nouveau rendu ou ajoute une version.
      </p>
      <label class="vr-radio">
        <input type="radio" checked={videoReview.importTargetNew} onchange={() => (videoReview.importTargetNew = true)} />
        Créer un nouveau rendu
      </label>
      <label class="vr-radio">
        <input type="radio" checked={!videoReview.importTargetNew} onchange={() => (videoReview.importTargetNew = false)} />
        Ajouter une version au rendu sélectionné
      </label>
      {#if videoReview.importTargetNew}
        <input
          class="vr-input"
          placeholder="Nom du rendu"
          aria-label="Nom du rendu"
          bind:value={videoReview.importRenderName}
        />
      {:else}
        <select class="vr-input" aria-label="Rendu cible" bind:value={videoReview.importRenderId}>
          <option value="">Choisir un rendu</option>
          {#each videoReview.renders as render (render.render_id)}
            <option value={render.render_id}>{render.name}</option>
          {/each}
        </select>
      {/if}
      {#if videoReview.importFeedback}
        <p class="vr-caption">{videoReview.importFeedback}</p>
      {/if}
      <div class="vr-modal-actions">
        <button class="vr-btn primary" disabled={videoReview.importBusy} onclick={() => void videoReview.confirmImport()}>
          Présenter la version
        </button>
        <button class="vr-btn ghost" onclick={() => void videoReview.cancelImport()}>Annuler</button>
      </div>
    </div>
  </div>
{/if}

{#if infoVersion}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="vr-modal-scrim" onclick={() => (videoReview.infoDialogVersionId = null)}>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="vr-modal" onclick={(event) => event.stopPropagation()} role="dialog" aria-modal="true" aria-label="Informations de la version" tabindex="-1">
      <h2>Informations de la version</h2>
      <p>Durée : {formatTimestamp(infoVersion.duration_us / 1_000_000)}</p>
      <p>Dimensions : {infoVersion.width} × {infoVersion.height}</p>
      <p>Cadence déclarée : {infoVersion.fps_num}/{infoVersion.fps_den} i/s</p>
      <p>Images indexées : {infoVersion.frame_count}</p>
      <p>Origine : {originLabel(infoVersion.origin)}</p>
      <p>Présentée : {utcTimestamp(infoVersion.created_at_ms)} UTC</p>
      <p class="mono vr-sha">SHA-256 : {infoVersion.sha256}</p>
      <div class="vr-modal-actions">
        <button class="vr-btn" onclick={() => (videoReview.infoDialogVersionId = null)}>Fermer</button>
      </div>
    </div>
  </div>
{/if}

{#if videoReview.historyCommentId}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="vr-modal-scrim" onclick={() => videoReview.closeHistory()}>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="vr-modal" onclick={(event) => event.stopPropagation()} role="dialog" aria-modal="true" aria-label="Historique du commentaire" tabindex="-1">
      <h2>Historique du commentaire</h2>
      {#if videoReview.historyLoading}
        <p class="vr-caption">Chargement de l’historique…</p>
      {:else if videoReview.historyError}
        <p class="vr-error" role="alert">{videoReview.historyError}</p>
      {:else if videoReview.historyRows.length === 0}
        <p class="vr-caption">Aucune révision enregistrée.</p>
      {:else}
        <div class="vr-history">
          {#each videoReview.historyRows as row (row.revision)}
            <div class="vr-history-row">
              <p class="vr-caption">Révision {row.revision} · {utcTimestamp(row.createdAtMs)} UTC</p>
              <p>{row.body}</p>
            </div>
          {/each}
        </div>
      {/if}
      <div class="vr-modal-actions">
        <button class="vr-btn" onclick={() => videoReview.closeHistory()}>Fermer</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .vr-modal-scrim {
    position: fixed;
    inset: 0;
    z-index: 900;
    background: rgba(0, 0, 0, 0.62);
    display: grid;
    place-items: center;
    padding: 30px;
  }
  .vr-modal {
    width: min(460px, 92vw);
    max-height: 82vh;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 16px;
    background: var(--bg-panel);
    border: 1px solid var(--border);
    border-radius: 10px;
  }
  .vr-modal.wide {
    width: min(620px, 92vw);
  }
  .vr-modal h2 {
    margin: 0;
    font-size: 15px;
  }
  .vr-modal p {
    margin: 0;
    font-size: 12px;
  }
  .vr-caption {
    color: var(--text-secondary);
    font-size: 11px;
  }
  .vr-error {
    color: #ff8a8a;
  }
  .vr-modal-list {
    max-height: 220px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .vr-modal-item {
    display: flex;
    gap: 8px;
    border-bottom: 1px solid var(--border);
    padding-bottom: 6px;
  }
  .vr-modal-item img {
    width: 80px;
    height: 54px;
    object-fit: contain;
    border: 1px solid var(--border);
    border-radius: 4px;
    flex: 0 0 auto;
  }
  .vr-modal-actions {
    display: flex;
    gap: 6px;
    justify-content: flex-end;
  }
  .vr-btn {
    min-height: 26px;
    padding: 2px 10px;
    font-size: 12px;
    border: 1px solid var(--border);
    border-radius: 5px;
    background: var(--bg-app);
    color: var(--text-primary);
    cursor: pointer;
  }
  .vr-btn.primary {
    border-color: var(--accent);
    color: var(--accent);
  }
  .vr-btn.ghost {
    background: transparent;
  }
  .vr-btn:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .vr-radio {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 12px;
  }
  .vr-input {
    height: 28px;
    padding: 0 8px;
    background: var(--bg-app);
    color: var(--text-primary);
    border: 1px solid var(--border);
    border-radius: 5px;
    font-size: 12px;
  }
  textarea {
    width: 100%;
    box-sizing: border-box;
    resize: vertical;
    background: var(--bg-app);
    color: var(--text-primary);
    border: 1px solid var(--border);
    border-radius: 5px;
    padding: 6px 7px;
    font-size: 12px;
    font-family: inherit;
  }
  .vr-sha {
    word-break: break-all;
    font-size: 10.5px;
  }
  .vr-history {
    display: flex;
    flex-direction: column;
    gap: 8px;
    max-height: 320px;
    overflow-y: auto;
  }
  .vr-history-row {
    border-bottom: 1px solid var(--border);
    padding-bottom: 6px;
  }
  .mono {
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  }
</style>
