<script lang="ts">
  import { untrack } from 'svelte';
  import { app } from '../../../lib/state.svelte';
  import {
    capabilityLab,
    type TechWatchFilterStatus,
    type TechWatchItem,
  } from '../../../lib/capabilityLab.svelte';

  const statusFilters: Array<{ value: TechWatchFilterStatus; label: string }> = [
    { value: 'new', label: 'Nouvelles' },
    { value: 'promoted', label: 'Promues' },
    { value: 'archived', label: 'Archivées' },
    { value: 'ignored', label: 'Ignorées' },
    { value: 'all', label: 'Toutes' },
  ];

  const trackedRepos = ['hyperframes', 'GSAP', 'three.js', 'FFmpeg'];
  let busyId = $state('');

  $effect(() => {
    const status = capabilityLab.filterTechWatchStatus;
    untrack(() => {
      void capabilityLab.loadTechWatch(status).catch((error: unknown) => {
        app.notify('error', error instanceof Error ? error.message : String(error));
      });
    });
  });

  function selectFilter(status: TechWatchFilterStatus): void {
    capabilityLab.filterTechWatchStatus = status;
  }

  async function runCheck(): Promise<void> {
    try {
      const report = await capabilityLab.checkTechWatch();
      if (report.newCount > 0) {
        app.notify('success', `${report.newCount} nouvelle(s) release(s) détectée(s).`);
      } else if (report.errors.length > 0) {
        app.notify('warning', `Vérification terminée avec ${report.errors.length} erreur(s) réseau.`);
      } else {
        app.notify('info', 'Aucune nouvelle release à signaler.');
      }
    } catch (error) {
      app.notify('error', error instanceof Error ? error.message : String(error));
    }
  }

  async function promote(item: TechWatchItem): Promise<void> {
    busyId = item.watchId;
    try {
      const result = await capabilityLab.promoteTechWatch(item.watchId);
      if (!navigator.clipboard?.writeText) {
        throw new Error('Release promue, mais le presse-papiers n’est pas disponible.');
      }
      await navigator.clipboard.writeText(result.integrationPrompt);
      app.notify('success', 'Release promue en manque logiciel et brief copié.');
    } catch (error) {
      app.notify('error', error instanceof Error ? error.message : String(error));
    } finally {
      busyId = '';
    }
  }

  async function setStatus(item: TechWatchItem, status: 'archived' | 'ignored'): Promise<void> {
    busyId = item.watchId;
    try {
      await capabilityLab.updateTechWatchStatus(item.watchId, status);
      app.notify('info', status === 'ignored' ? 'Release ignorée définitivement.' : 'Release archivée.');
    } catch (error) {
      app.notify('error', error instanceof Error ? error.message : String(error));
    } finally {
      busyId = '';
    }
  }

  function formatDate(raw: string): string {
    if (!raw) return 'Date inconnue';
    const d = new Date(raw);
    return Number.isNaN(d.getTime()) ? raw : d.toLocaleDateString('fr-FR');
  }
</script>

<div class="tech-watch">
  <div class="tw-toolbar">
    <div class="tw-filters" role="tablist" aria-label="Filtrer la veille tech">
      {#each statusFilters as filter}
        <button
          type="button"
          class="tw-chip"
          class:active={capabilityLab.filterTechWatchStatus === filter.value}
          onclick={() => selectFilter(filter.value)}
        >
          {filter.label}
        </button>
      {/each}
    </div>
    <button
      type="button"
      class="btn small primary"
      disabled={capabilityLab.checkingTechWatch}
      onclick={() => void runCheck()}
    >
      {capabilityLab.checkingTechWatch ? 'Vérification…' : 'Vérifier les nouveautés'}
    </button>
  </div>

  <p class="tw-repos">
    Dépôts suivis : {trackedRepos.join(' · ')}
  </p>

  {#if capabilityLab.techWatchItems.length === 0}
    <div class="tw-empty">
      Aucune release dans cet onglet. Cliquez sur « Vérifier les nouveautés » pour interroger GitHub Releases.
    </div>
  {:else}
    <div class="tw-list">
      {#each capabilityLab.techWatchItems as item (item.watchId)}
        <article class="tw-card">
          <header class="tw-card-head">
            <div class="tw-meta">
              <span class="tw-repo">{item.sourceRepo}</span>
              <code class="tw-tag">{item.releaseTag}</code>
              <span class="tw-date">{formatDate(item.publishedAt)}</span>
            </div>
            {#if item.releaseUrl}
              <a class="tw-link" href={item.releaseUrl} target="_blank" rel="noreferrer">
                Voir sur GitHub ↗
              </a>
            {/if}
          </header>

          <h3 class="tw-title">{item.title}</h3>
          {#if item.summary}
            <p class="tw-summary">{item.summary}</p>
          {/if}
          {#if item.highlights.length > 0}
            <ul class="tw-highlights">
              {#each item.highlights as point}
                <li>{point}</li>
              {/each}
            </ul>
          {/if}

          <footer class="tw-actions">
            {#if !item.promotedGapId}
              <button
                type="button"
                class="btn small primary"
                disabled={busyId === item.watchId}
                onclick={() => void promote(item)}
              >
                Intégrer via agent
              </button>
            {:else}
              <span class="tw-promoted">Promue ({item.promotedGapId})</span>
            {/if}
            {#if item.status !== 'archived'}
              <button
                type="button"
                class="btn small"
                disabled={busyId === item.watchId}
                onclick={() => void setStatus(item, 'archived')}
              >
                Archiver
              </button>
            {/if}
            {#if item.status !== 'ignored'}
              <button
                type="button"
                class="btn small"
                disabled={busyId === item.watchId}
                onclick={() => void setStatus(item, 'ignored')}
              >
                Ignorer
              </button>
            {/if}
          </footer>
        </article>
      {/each}
    </div>
  {/if}
</div>

<style>
  .tech-watch { display: flex; flex-direction: column; gap: 10px; }
  .tw-toolbar { display: flex; align-items: center; justify-content: space-between; gap: 8px; flex-wrap: wrap; }
  .tw-filters { display: flex; gap: 6px; flex-wrap: wrap; }
  .tw-chip {
    padding: 4px 10px;
    border-radius: var(--r-pill, 999px);
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text-dim);
    font-size: 12px;
    cursor: pointer;
  }
  .tw-chip.active {
    background: var(--accent-soft, var(--surface-2));
    border-color: var(--accent);
    color: var(--text);
  }
  .tw-repos { margin: 0; font-size: 12px; color: var(--text-dim); }
  .tw-empty {
    padding: 16px;
    border: 1px dashed var(--border);
    border-radius: var(--r-md, 8px);
    color: var(--text-dim);
    font-size: 13px;
  }
  .tw-list { display: flex; flex-direction: column; gap: 10px; }
  .tw-card {
    padding: 12px;
    border: 1px solid var(--border);
    border-radius: var(--r-md, 8px);
    background: var(--surface);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .tw-card-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; flex-wrap: wrap; }
  .tw-meta { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; font-size: 12px; }
  .tw-repo { font-weight: 600; color: var(--text); }
  .tw-tag {
    padding: 1px 6px;
    border-radius: var(--r-sm, 4px);
    background: var(--surface-2);
    border: 1px solid var(--border);
    font-family: var(--font-mono, monospace);
    font-size: 11px;
    color: var(--text);
  }
  .tw-date { color: var(--text-dim); }
  .tw-link { font-size: 12px; color: var(--accent); text-decoration: none; }
  .tw-title { margin: 0; font-size: 14px; color: var(--text); }
  .tw-summary { margin: 0; font-size: 12px; color: var(--text-dim); line-height: 1.45; }
  .tw-highlights { margin: 0; padding-left: 18px; font-size: 12px; color: var(--text); display: flex; flex-direction: column; gap: 2px; }
  .tw-actions { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .tw-promoted { font-size: 12px; color: var(--accent); font-weight: 600; }
</style>
