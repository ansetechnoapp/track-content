<script lang="ts">
  import { onMount } from 'svelte';
  import '../../styles/assisted-queue.css';
  import {
    assistedGeneration,
    type AssistedPromptJob,
  } from '../../lib/assistedGeneration.svelte';

  onMount(() => {
    void assistedGeneration.refresh();
  });

  function kindLabel(kind: AssistedPromptJob['kind']): string {
    if (kind === 'ai_video_clip') return 'Vidéo IA';
    if (kind === 'ai_image_escalated') return 'Image Flow';
    if (kind === 'ai_video_upscale') return 'Upscale 1080p';
    return 'Audio externe';
  }

  function stateLabel(state: AssistedPromptJob['state']): string {
    if (state === 'armed') return 'Armé · capture CEF';
    if (state === 'queued') return 'En attente';
    if (state === 'completed') return 'Livré';
    return 'Annulé';
  }
</script>

<div class="asq-wrap">
  <div class="asq-toolbar">
    <div class="asq-filters" role="group" aria-label="Filtres de la File Prompts Assistés">
      <button
        type="button"
        class="asq-chip"
        class:active={assistedGeneration.filterScope === 'all'}
        onclick={() => (assistedGeneration.filterScope = 'all')}
      >
        Tous les projets ({assistedGeneration.summary.pendingCount})
      </button>
      <button
        type="button"
        class="asq-chip"
        class:active={assistedGeneration.filterScope === 'project'}
        onclick={() => (assistedGeneration.filterScope = 'project')}
      >
        Projet actif
      </button>
      {#each assistedGeneration.availableProviders as prov (prov.id)}
        <button
          type="button"
          class="asq-chip"
          class:active={assistedGeneration.filterProvider === prov.id}
          onclick={() =>
            (assistedGeneration.filterProvider =
              assistedGeneration.filterProvider === prov.id ? 'all' : prov.id)}
        >
          <span>{prov.label}</span>
          {#if prov.pending > 0}
            <span class="mono">{prov.pending}</span>
          {/if}
        </button>
      {/each}
    </div>

    <div class="asq-actions">
      <label class="asq-chip" style="cursor:pointer;">
        <input type="checkbox" bind:checked={assistedGeneration.showCompleted} />
        <span>Afficher livrés ({assistedGeneration.summary.completedCount})</span>
      </label>
      <button
        type="button"
        class="btn sm"
        disabled={assistedGeneration.pendingJobs.length === 0}
        onclick={() => void assistedGeneration.copyBatch(assistedGeneration.filterProvider)}
      >
        Copier le lot
      </button>
      <button
        type="button"
        class="btn sm"
        disabled={assistedGeneration.polling}
        title="Vérifier les fichiers déposés dans Google Drive _assisted_inbox/"
        onclick={() => void assistedGeneration.pollInboxNow()}
      >
        {assistedGeneration.polling ? 'Vérification…' : 'Vérifier _assisted_inbox'}
      </button>
    </div>
  </div>

  <p class="asq-boundary-note">
    <strong>Générations IA externes uniquement :</strong> les agents effectuent seuls toutes les
    recherches d’informations, archives, B-roll stock et API 0 €. Seules les générations externes
    (Google Flow, LoreMotion, HF ZeroGPU, Vheer, TAAFT, ZSky, Upsampler) arrivent ici, avec
    routage garanti vers le bon projet.
  </p>

  {#if assistedGeneration.error}
    <div class="gov-banner error" role="alert">{assistedGeneration.error}</div>
  {/if}

  {#if assistedGeneration.filteredJobs.length === 0}
    <div class="asq-empty">
      Aucun prompt IA en attente pour ce filtre.<br />
      Dès qu’un agent planifie un clip vidéo IA, un upscale 480p → 1080p ou une image Flow
      escaladée, sa carte apparaît ici prête en 1 clic.
    </div>
  {:else}
    <div class="asq-list">
      {#each assistedGeneration.filteredJobs as job (job.jobId)}
        {@const busy = assistedGeneration.busyJobId === job.jobId}
        <article
          class="asq-card"
          class:is-armed={job.state === 'armed'}
          class:is-done={job.state === 'completed' || job.state === 'cancelled'}
        >
          <div class="asq-card-head">
            <div class="asq-meta-pills">
              <span class="asq-pill">{job.projectTitle}</span>
              <span class="asq-pill">{kindLabel(job.kind)}</span>
              <span class="asq-pill">{job.providerLabel}</span>
              <span class="asq-pill mono">{job.aspectRatio}</span>
              {#if job.dispatchStrategy === 'background_batch'}
                <span class="asq-pill is-warn">Lot anticipé (file)</span>
              {/if}
              {#if job.needsUpscale}
                <span class="asq-pill is-warn">
                  480p → {job.recommendedUpscaler ?? 'Upscale'}
                </span>
              {/if}
              {#if job.needsEndcardTrimMs > 0}
                <span class="asq-pill">Rognage -{job.needsEndcardTrimMs} ms</span>
              {/if}
            </div>
            <span
              class="asq-pill"
              class:is-armed={job.state === 'armed'}
              class:is-done={job.state === 'completed'}
            >
              {stateLabel(job.state)}
            </span>
          </div>

          <pre class="asq-prompt-box">{job.promptText}</pre>

          <div class="asq-subline">
            <span class="mono">
              {job.jobId}{job.passageId ? ` · passage ${job.passageId}` : ''}{job.modelHint ? ` · ${job.modelHint}` : ''}
            </span>
            {#if job.state === 'completed' && job.deliveredPath}
              <span class="mono" title={job.deliveredPath}>
                Livré ({job.deliveryOrigin ?? 'local'}) · {job.deliveredSha256?.slice(0, 8) ?? ''}
              </span>
            {:else}
              <span class="mono" title="Nom attendu si déposé dans Google Drive _assisted_inbox/">
                Drive : {job.jobId}__clip.mp4
              </span>
            {/if}
          </div>

          {#if job.anchorImagePath}
            <div class="asq-subline">
              <span>Image ancre I2V : <strong class="mono">{job.anchorImagePath}</strong></span>
            </div>
          {/if}

          {#if job.notes}
            <div class="asq-subline"><span>{job.notes}</span></div>
          {/if}

          {#if job.state === 'queued' || job.state === 'armed'}
            <div class="asq-card-actions">
              <button
                type="button"
                class="btn primary sm"
                disabled={busy}
                onclick={() => void assistedGeneration.openAndArmInBrowser(job)}
              >
                {job.state === 'armed' ? 'Rouvrir onglet armé' : 'Ouvrir & Armer (CEF)'}
              </button>
              <button
                type="button"
                class="btn sm"
                disabled={busy}
                onclick={() => void assistedGeneration.copyPrompt(job)}
              >
                Copier prompt
              </button>
              <button
                type="button"
                class="btn sm"
                disabled={busy}
                onclick={() => void assistedGeneration.pickAndDeliver(job)}
              >
                Livrer un fichier…
              </button>
              {#if job.state === 'armed'}
                <button
                  type="button"
                  class="btn sm"
                  disabled={busy}
                  onclick={() => void assistedGeneration.disarm(job.jobId)}
                >
                  Désarmer
                </button>
              {/if}
              <button
                type="button"
                class="btn sm"
                disabled={busy}
                style="margin-left:auto;"
                onclick={() => void assistedGeneration.cancel(job.jobId)}
              >
                Annuler
              </button>
            </div>
          {/if}
        </article>
      {/each}
    </div>
  {/if}
</div>
