<script lang="ts">
  import { app } from '../../lib/state.svelte';
  import { bridge, rpc } from '../../lib/ipc';
  import ProjectsImportTab from './ProjectsImportTab.svelte';
  import BulkActionBar from '../studio/BulkActionBar.svelte';

  interface MediaEntry {
    id: string;
    name: string;
    kind: string;
    local_path: string;
    exists: boolean;
    duration_us?: number;
    width?: number;
    height?: number;
  }

  let projectSearch = $state('');
  let showArchived = $state(false);
  let selectedProjectIds = $state<string[]>([]);
  let undoProjectIds = $state<string[]>([]);
  let undoArchiveTarget = $state(true);
  let undoMessage = $state<string | null>(null);
  let undoSecondsLeft = $state(0);

  function startUndoTimer(msg: string, ids: string[], wasArchive: boolean) {
    undoMessage = msg;
    undoProjectIds = ids;
    undoArchiveTarget = wasArchive;
    undoSecondsLeft = 8;
    const iv = setInterval(() => {
      undoSecondsLeft = Math.max(0, undoSecondsLeft - 1);
      if (undoSecondsLeft === 0) {
        clearInterval(iv);
        undoMessage = null;
        undoProjectIds = [];
      }
    }, 1000);
  }

  async function runBulkArchive() {
    const ids = [...selectedProjectIds];
    if (ids.length === 0) return;
    const archive = !showArchived;
    for (const pid of ids) {
      await rpc(archive ? 'projects.archive' : 'projects.unarchive', { projectId: pid });
    }
    selectedProjectIds = [];
    const suffix = ids.length <= 1 ? (archive ? 'projet archivé' : 'projet désarchivé') : (archive ? 'projets archivés' : 'projets désarchivés');
    startUndoTimer(`${ids.length} ${suffix}`, ids, archive);
  }

  async function undoBulkArchive() {
    for (const pid of undoProjectIds) {
      await rpc(undoArchiveTarget ? 'projects.unarchive' : 'projects.archive', { projectId: pid });
    }
    undoSecondsLeft = 0;
    undoMessage = null;
    undoProjectIds = [];
  }

  let mediaSearch = $state('');
  let kindFilter = $state<'all' | 'video' | 'image' | 'audio'>('all');
  let entries = $state<MediaEntry[]>([]);
  let loading = $state(false);
  let error = $state<string | null>(null);

  const visibleProjects = $derived(
    (showArchived ? app.archivedProjects : app.activeProjects).filter((p) => {
      const q = projectSearch.trim().toLowerCase();
      if (!q) return true;
      return (
        p.title.toLowerCase().includes(q) ||
        p.folder_id.toLowerCase().includes(q) ||
        p.project_id.toLowerCase().includes(q)
      );
    }),
  );

  async function loadGallery() {
    const pid = app.activeProject.projectId;
    if (!pid) {
      entries = [];
      return;
    }
    loading = true;
    error = null;
    try {
      const res = await rpc<{ entries: MediaEntry[] }>('project.media_gallery', { projectId: pid });
      entries = res.entries ?? [];
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      loading = false;
    }
  }

  const filteredEntries = $derived(
    entries.filter((e) => {
      if (kindFilter !== 'all' && !e.kind.toLowerCase().includes(kindFilter)) return false;
      if (mediaSearch.trim() && !e.name.toLowerCase().includes(mediaSearch.trim().toLowerCase())) {
        return false;
      }
      return true;
    }),
  );

  $effect(() => {
    const pid = app.activeProject.projectId;
    if (app.projectsScreenTab === 'media' && pid) {
      void loadGallery();
    }
  });

  function mapKind(kind: string): 'video' | 'image' | 'audio' | 'file' {
    const k = kind.toLowerCase();
    if (k.includes('video')) return 'video';
    if (k.includes('image')) return 'image';
    if (k.includes('audio')) return 'audio';
    return 'file';
  }
</script>

<div class="proj-shell">
  <div class="page-header">
    <div>
      <div class="panel-eyebrow">Registre Desktop</div>
      <h1 class="page-title">Projets &amp; Médias</h1>
      <p class="page-sub">
        {app.activeProject.title || 'Aucun projet actif'} — gère tes projets, médias locaux et imports.
      </p>
    </div>
    <div class="proj-head-actions">
      <button type="button" class="btn primary" onclick={() => { app.createModalOpen = true; }}>
        + Nouveau projet
      </button>
    </div>
  </div>

  <div class="proj-tabs seg-group" role="tablist" aria-label="Sections Projets">
    <button
      type="button"
      role="tab"
      aria-selected={app.projectsScreenTab === 'projects'}
      class="seg-btn"
      class:active={app.projectsScreenTab === 'projects'}
      onclick={() => {
        app.projectsScreenTab = 'projects';
      }}
    >
      Projets ({app.activeProjects.length})
    </button>
    <button
      type="button"
      role="tab"
      aria-selected={app.projectsScreenTab === 'media'}
      class="seg-btn"
      class:active={app.projectsScreenTab === 'media'}
      onclick={() => {
        app.projectsScreenTab = 'media';
      }}
    >
      Galerie médias
    </button>
    <button
      type="button"
      role="tab"
      aria-selected={app.projectsScreenTab === 'import'}
      class="seg-btn"
      class:active={app.projectsScreenTab === 'import'}
      onclick={() => {
        app.projectsScreenTab = 'import';
      }}
    >
      Importer
    </button>
  </div>

  {#if app.projectsScreenTab === 'projects'}
    <div class="proj-toolbar">
      <input
        class="text-input proj-search"
        placeholder="Rechercher par titre ou dossier…"
        bind:value={projectSearch}
      />
      <div class="seg-group">
        <button
          type="button"
          class="seg-btn"
          class:active={!showArchived}
          onclick={() => {
            showArchived = false;
          }}
        >
          Actifs ({app.activeProjects.length})
        </button>
        <button
          type="button"
          class="seg-btn"
          class:active={showArchived}
          onclick={() => {
            showArchived = true;
          }}
        >
          Archivés ({app.archivedProjects.length})
        </button>
      </div>
    </div>

    {#if visibleProjects.length === 0}
      <div class="empty-box">Aucun projet correspondant.</div>
    {:else}
      <div class="proj-list">
        {#each visibleProjects as proj (proj.project_id)}
          {@const isActive = app.activeProject.projectId === proj.project_id}
          <div class="proj-row" class:is-active={isActive}>
            <input
              type="checkbox"
              aria-label={`Sélectionner ${proj.title}`}
              checked={selectedProjectIds.includes(proj.project_id)}
              onclick={(e) => e.stopPropagation()}
              onchange={(e) => {
                const checked = (e.currentTarget as HTMLInputElement).checked;
                selectedProjectIds = checked
                  ? [...selectedProjectIds, proj.project_id]
                  : selectedProjectIds.filter((id) => id !== proj.project_id);
              }}
            />
            <button
              type="button"
              class="proj-main-btn"
              disabled={proj.archived}
              onclick={() => {
                if (!proj.archived) {
                  void app.activateProject(proj.project_id);
                  app.openScreen('editing_studio');
                }
              }}
            >
              <div class="proj-title-line">
                <strong class="proj-title">{proj.title}</strong>
                {#if isActive}
                  <span class="badge accent">Actif</span>
                {/if}
                {#if proj.link_status && proj.link_status !== 'none'}
                  <span class="badge">{proj.link_status}</span>
                {/if}
              </div>
              <div class="muted mono proj-sub" title={proj.project_id}>Dossier {proj.folder_id}</div>
            </button>
            <div class="proj-row-actions">
              {#if !proj.archived}
                <button
                  type="button"
                  class="btn sm"
                  class:active={isActive}
                  onclick={() => {
                    void app.activateProject(proj.project_id);
                    app.openScreen('editing_studio');
                  }}
                >
                  {isActive ? 'Studio' : 'Ouvrir'}
                </button>
                <button
                  type="button"
                  class="btn sm proj-sec-btn"
                  onclick={() => {
                    if (!isActive) {
                      void app.activateProject(proj.project_id).then(() => {
                        app.openProjectsTab('media');
                      });
                    } else {
                      app.openProjectsTab('media');
                    }
                  }}
                >
                  Médias
                </button>
              {/if}
              <button
                type="button"
                class="btn sm proj-sec-btn"
                onclick={() => void bridge.call('projects.open_explorer', { folderId: proj.folder_id })}
              >
                Dossier
              </button>
              <button
                type="button"
                class="btn sm proj-sec-btn"
                onclick={() => void app.setProjectArchived(proj.project_id, !proj.archived)}
              >
                {proj.archived ? 'Désarchiver' : 'Archiver'}
              </button>
            </div>
          </div>
        {/each}
      </div>
    {/if}
  {:else if app.projectsScreenTab === 'media'}
    <div class="proj-toolbar">
      <input
        class="text-input proj-search"
        placeholder="Filtrer les médias du projet…"
        bind:value={mediaSearch}
      />
      <div class="seg-group">
        {#each [
          { id: 'all', label: 'Tous' },
          { id: 'video', label: 'Vidéo' },
          { id: 'image', label: 'Image' },
          { id: 'audio', label: 'Audio' },
        ] as opt (opt.id)}
          <button
            type="button"
            class="seg-btn"
            class:active={kindFilter === opt.id}
            onclick={() => {
              kindFilter = opt.id as typeof kindFilter;
            }}
          >
            {opt.label}
          </button>
        {/each}
      </div>
      <button type="button" class="btn sm" onclick={() => void loadGallery()} disabled={loading}>
        {loading ? 'Chargement…' : 'Actualiser'}
      </button>
    </div>

    {#if error}
      <div class="proj-error" role="alert">{error}</div>
    {/if}

    {#if filteredEntries.length === 0}
      <div class="empty-box">
        {loading ? 'Chargement de la galerie…' : 'Aucun média trouvé pour ce projet.'}
      </div>
    {:else}
      <div class="proj-media-grid">
        {#each filteredEntries as item (item.id)}
          <div class="proj-media-card">
            <div class="proj-media-head">
              <strong class="proj-media-name" title={item.name}>{item.name}</strong>
              <span class="badge">{item.kind}</span>
            </div>
            <div class="muted mono proj-media-path" title={item.local_path}>
              {item.local_path}
            </div>
            <div class="proj-media-foot">
              <button
                type="button"
                class="btn sm"
                disabled={!item.exists}
                onclick={() => void app.openMediaInWorkPanel(item.local_path, item.name, mapKind(item.kind))}
              >
                Ouvrir
              </button>
            </div>
          </div>
        {/each}
      </div>
    {/if}
  {:else}
    <ProjectsImportTab />
  {/if}
</div>

<BulkActionBar
  selectedCount={selectedProjectIds.length}
  totalCount={(showArchived ? app.data?.projects?.archived : app.data?.projects?.active)?.length ?? 0}
  actions={[
    {
      id: 'archive',
      label: showArchived ? 'Désarchiver' : 'Archiver',
      tone: 'accent',
      onRun: runBulkArchive,
    },
  ]}
  {undoMessage}
  {undoSecondsLeft}
  onUndo={undoBulkArchive}
  onSelectAll={() => (selectedProjectIds = ((showArchived ? app.data?.projects?.archived : app.data?.projects?.active) ?? []).map((p) => p.project_id))}
  onClearSelection={() => (selectedProjectIds = [])}
/>

<style>
  .proj-shell {
    max-width: 1180px;
    margin: 0 auto;
    display: flex;
    flex-direction: column;
    gap: 12px;
    font-variant-numeric: tabular-nums;
  }
  .proj-head-actions {
    display: flex;
    gap: 8px;
  }
  .proj-tabs {
    align-self: flex-start;
  }
  .proj-toolbar {
    display: flex;
    gap: 8px;
    align-items: center;
    flex-wrap: wrap;
    padding: 8px 10px;
    border-radius: var(--radius-panel);
    background: var(--bg-panel);
    border: 1px solid var(--border-subtle);
  }
  .proj-search {
    flex: 1;
    min-width: 200px;
  }
  .proj-list {
    display: flex;
    flex-direction: column;
    border-radius: var(--radius-panel);
    background: var(--bg-panel);
    border: 1px solid var(--border-subtle);
    overflow: hidden;
  }
  .proj-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 14px;
    border-bottom: 1px solid var(--separator);
    transition: background 110ms ease;
  }
  .proj-row:last-child {
    border-bottom: none;
  }
  .proj-row:hover {
    background: var(--bg-surface);
  }
  .proj-row.is-active {
    background: var(--bg-selection);
    box-shadow: inset 3px 0 0 var(--accent);
  }
  .proj-main-btn {
    flex: 1;
    min-width: 0;
    border: none;
    background: transparent;
    color: inherit;
    text-align: left;
    padding: 0;
    cursor: pointer;
  }
  .proj-main-btn:disabled {
    cursor: default;
  }
  .proj-title-line {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .proj-title {
    font-size: 13px;
    font-weight: 600;
    color: var(--text-primary);
  }
  .proj-sub {
    font-size: 10.5px;
    margin-top: 2px;
  }
  .proj-row-actions {
    display: flex;
    align-items: center;
    gap: 5px;
    flex-shrink: 0;
  }
  .proj-sec-btn {
    background: transparent;
    color: var(--text-secondary);
  }
  .proj-sec-btn:hover {
    background: var(--bg-surface-hover);
    color: var(--text-primary);
  }
  .proj-error {
    padding: 10px 12px;
    border-radius: var(--radius-panel);
    background: var(--error-soft);
    color: var(--error);
    font-size: 12px;
  }
  .proj-media-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
    gap: 10px;
  }
  .proj-media-card {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 11px 12px;
    border-radius: var(--radius-panel);
    background: var(--bg-panel);
    border: 1px solid var(--border-subtle);
  }
  .proj-media-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
  }
  .proj-media-name {
    font-size: 12.5px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .proj-media-path {
    font-size: 10.5px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .proj-media-foot {
    display: flex;
    gap: 6px;
    margin-top: auto;
  }
</style>
