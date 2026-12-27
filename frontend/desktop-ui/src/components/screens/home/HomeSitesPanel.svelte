<script lang="ts">
  import { app } from '../../../lib/state.svelte';
  import { homeStore } from '../../../lib/home.svelte';
  import type { SitesJobEntry, SitesProviderInfo } from '../../../lib/types';

  const projectId = $derived(app.activeProject.projectId);
  const sites = $derived(homeStore.sitesState);
  const providers = $derived<SitesProviderInfo[]>(
    sites?.providers ?? [
      { id: 'meta_ai', label: 'Meta AI', supportsApiKey: false, apiKeySaved: false, supportsSearch: false },
      { id: 'google_flow', label: 'Google Flow', supportsApiKey: false, apiKeySaved: false, supportsSearch: false },
      { id: 'google_vids', label: 'Google Vids', supportsApiKey: false, apiKeySaved: false, supportsSearch: false },
      { id: 'pexels', label: 'Pexels', supportsApiKey: true, apiKeySaved: false, supportsSearch: true },
      { id: 'pixabay', label: 'Pixabay', supportsApiKey: true, apiKeySaved: false, supportsSearch: true },
    ],
  );
  const currentProvider = $derived(
    providers.find((p) => p.id === homeStore.selectedProvider) ?? providers[0],
  );
  const jobs = $derived<SitesJobEntry[]>(sites?.jobs ?? []);
  const favorites = $derived(sites?.bookmarks?.siteContent ?? []);

  const searchResults = $derived.by(() => {
    const searchJob = jobs.find((j) => j.action === 'media.search' && j.status === 'completed');
    const items = (searchJob?.result as { items?: Array<{ title?: string; url?: string; preview_url?: string; media_type?: string }> } | undefined)?.items;
    return Array.isArray(items) ? items.slice(0, 6) : [];
  });

  const hasActiveJob = $derived(jobs.some((j) => j.status === 'queued' || j.status === 'running'));
</script>

<section class="home-panel">
  <div class="panel-eyebrow">SOURCES EXTERNES</div>
  <h2 class="panel-h2">Sites et médias</h2>
  <p class="home-sub-meta">Recherche API, favoris Chromium et suivi des téléchargements.</p>

  {#if !projectId}
    <div class="home-warn-box">Sélectionne un projet actif pour lancer une recherche ou un téléchargement.</div>
  {/if}

  {#if homeStore.sitesError}
    <div class="home-err-box">{homeStore.sitesError}</div>
  {/if}
  {#if homeStore.sitesNotice}
    <div class="home-ok-box">{homeStore.sitesNotice}</div>
  {/if}

  <div class="home-subblock">
    <div class="panel-eyebrow">API &amp; FOURNISSEURS</div>
    <h3 class="home-h3">Recherche de médias</h3>

    <label class="home-field">
      <span>Fournisseur d’agent</span>
      <select class="select" bind:value={homeStore.selectedProvider}>
        {#each providers as prov (prov.id)}
          <option value={prov.id}>{prov.label}</option>
        {/each}
      </select>
    </label>

    {#if currentProvider?.supportsApiKey}
      <div class="home-api-key-box">
        <div class="home-api-key-status">
          Clé API Windows :
          <strong>{currentProvider.apiKeySaved ? 'Enregistrée' : 'Absente'}</strong>
        </div>
        <div class="home-inline-row">
          <input
            class="input"
            type="password"
            placeholder="Coller la clé API…"
            bind:value={homeStore.apiKeyInput}
          />
          <button
            class="btn sm"
            disabled={homeStore.sitesBusy || !homeStore.apiKeyInput.trim()}
            onclick={() => void homeStore.saveApiKey(projectId)}
          >
            Enregistrer
          </button>
          {#if currentProvider.apiKeySaved}
            <button
              class="btn sm"
              disabled={homeStore.sitesBusy}
              onclick={() => void homeStore.deleteApiKey(projectId)}
            >
              Supprimer
            </button>
          {/if}
        </div>
      </div>

      <div class="home-inline-row">
        <select class="select" bind:value={homeStore.searchMediaType}>
          <option value="video">Vidéos</option>
          <option value="image">Images</option>
        </select>
        <input
          class="input"
          type="text"
          placeholder="termes de recherche"
          bind:value={homeStore.searchQuery}
        />
      </div>
      <button
        class="btn primary"
        disabled={!projectId || homeStore.sitesBusy || !homeStore.searchQuery.trim()}
        onclick={() => void homeStore.searchMedia(projectId)}
      >
        Rechercher via l’API
      </button>
    {:else}
      <div class="empty-box">
        {currentProvider?.label} s’utilise directement dans l’onglet <strong>Navigateur</strong> intégré.
        <div style="margin-top:8px;">
          <button class="btn sm" onclick={() => app.openScreen('browser')}>Ouvrir le Navigateur</button>
        </div>
      </div>
    {/if}
  </div>

  <div class="home-subblock">
    <div class="home-subblock-head">
      <div>
        <div class="panel-eyebrow">CHROMIUM · SITE CONTENT</div>
        <h3 class="home-h3">Sites favoris</h3>
      </div>
      <div class="home-inline-row">
        <button class="btn sm" onclick={() => (homeStore.addFavoriteOpen = !homeStore.addFavoriteOpen)}>
          Ajouter une URL
        </button>
        <button class="btn sm" onclick={() => app.openScreen('browser')}>Gérer les favoris</button>
        <button class="btn sm" onclick={() => void homeStore.retryBookmarks(projectId)}>Réessayer</button>
      </div>
    </div>

    {#if homeStore.addFavoriteOpen}
      <div class="home-fav-form">
        <input class="input" type="text" placeholder="Titre du site" bind:value={homeStore.addFavoriteTitle} />
        <input class="input" type="url" placeholder="https://…" bind:value={homeStore.addFavoriteUrl} />
        <div class="home-inline-row">
          <button
            class="btn sm primary"
            disabled={homeStore.sitesBusy || !homeStore.addFavoriteUrl.trim()}
            onclick={() => void homeStore.addBookmark(projectId)}
          >
            Enregistrer
          </button>
          <button class="btn sm" onclick={() => (homeStore.addFavoriteOpen = false)}>Annuler</button>
        </div>
      </div>
    {/if}

    {#if favorites.length === 0}
      <div class="empty-box">Aucun favori dans « Autres favoris → site content ».</div>
    {:else}
      <div class="home-fav-grid">
        {#each favorites as fav (fav.url)}
          <div class="home-fav-card">
            <div class="home-fav-title" title={fav.title}>{fav.title || fav.url}</div>
            <div class="home-fav-url" title={fav.url}>{fav.url}</div>
            <button class="btn sm" onclick={() => void homeStore.openBookmark(fav.url)}>Ouvrir</button>
          </div>
        {/each}
      </div>
    {/if}
  </div>

  <div class="home-subblock">
    <div class="home-subblock-head">
      <h3 class="home-h3">Tâches</h3>
      {#if hasActiveJob}
        <span class="badge accent">En cours…</span>
      {/if}
    </div>

    {#if searchResults.length > 0}
      <div class="home-results-list">
        {#each searchResults as item (item.url ?? item.title)}
          <div class="home-result-row">
            <span class="home-result-title">{item.title || item.url}</span>
            {#if item.url}
              <button
                class="btn sm"
                disabled={!projectId || homeStore.sitesBusy}
                onclick={() =>
                  void homeStore.downloadMedia(
                    projectId,
                    homeStore.selectedProvider,
                    item.url!,
                    item.media_type ?? homeStore.searchMediaType,
                    item.title ?? '',
                  )}
              >
                Télécharger l’original
              </button>
            {/if}
          </div>
        {/each}
      </div>
    {/if}

    {#if jobs.length === 0}
      <div class="empty-box">Aucune tâche Sites et médias.</div>
    {:else}
      <div class="home-jobs-list">
        {#each jobs.slice(0, 6) as job (job.job_id)}
          <div class="home-job-card">
            <div class="home-mini-main">
              <span class="home-mini-title">{job.provider_id} · {job.action}</span>
              <span class="badge">{job.status}</span>
            </div>
            {#if job.message}<div class="home-sub-meta">{job.message}</div>{/if}
            {#if job.error}<div class="home-err-text">{job.error}</div>{/if}
            {#if job.status === 'running' || job.status === 'queued'}
              <div class="home-inline-row">
                <button class="btn sm" onclick={() => void homeStore.transitionJob(projectId, job.job_id, 'pause')}>
                  Pause
                </button>
                <button class="btn sm" onclick={() => void homeStore.transitionJob(projectId, job.job_id, 'cancel')}>
                  Annuler
                </button>
              </div>
            {:else if job.status === 'paused'}
              <div class="home-inline-row">
                <button class="btn sm" onclick={() => void homeStore.transitionJob(projectId, job.job_id, 'resume')}>
                  Reprendre
                </button>
                <button class="btn sm" onclick={() => void homeStore.transitionJob(projectId, job.job_id, 'cancel')}>
                  Annuler
                </button>
              </div>
            {/if}
          </div>
        {/each}
      </div>
    {/if}
  </div>
</section>
