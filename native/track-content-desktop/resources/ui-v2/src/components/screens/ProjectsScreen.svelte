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
    startUndoTimer(`${ids.length} projet(s) ${archive ? 'archivé(s)' : 'désarchivé(s)'}`, ids, archive);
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

<div class="page-header">
  <div>
    <div class="panel-eyebrow">Registre Desktop</div>
    <h1 class="page-title">Projets &amp; Médias</h1>
    <p class="page-sub">
      {app.activeProject.title || 'Aucun projet actif'} — gérez vos projets, médias locaux et imports.
    </p>
  </div>
  <div style="display:flex; gap:8px;">
    <button type="button" class="btn primary" onclick={() => { app.createModalOpen = true; }}>
      + Nouveau projet
    </button>
  </div>
</div>

<div class="proj-tabs" role="tablist">
  <button
    type="button"
    role="tab"
    aria-selected={app.projectsScreenTab === 'projects'}
    class="btn sm"
    class:primary={app.projectsScreenTab === 'projects'}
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
    class="btn sm"
    class:primary={app.projectsScreenTab === 'media'}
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
    class="btn sm"
    class:primary={app.projectsScreenTab === 'import'}
    onclick={() => {
      app.projectsScreenTab = 'import';
    }}
  >
    Importer
  </button>
</div>

{#if app.projectsScreenTab === 'projects'}
  <div class="card" style="margin-bottom:12px;">
    <div style="display:flex; gap:8px; align-items:center; flex-wrap:wrap;">
      <input
        class="text-input"
        style="flex:1; min-width:200px;"
        placeholder="Rechercher par titre ou dossier…"
        bind:value={projectSearch}
      />
      <button
        type="button"
        class="btn sm"
        class:primary={!showArchived}
        onclick={() => {
          showArchived = false;
        }}
      >
        Actifs ({app.activeProjects.length})
      </button>
      <button
        type="button"
        class="btn sm"
        class:primary={showArchived}
        onclick={() => {
          showArchived = true;
        }}
      >
        Archivés ({app.archivedProjects.length})
      </button>
    </div>
  </div>

  {#if visibleProjects.length === 0}
    <div class="card">
      <div class="muted">Aucun projet correspondant.</div>
    </div>
  {:else}
    <div style="display:flex; flex-direction:column; gap:8px;">
      {#each visibleProjects as proj (proj.project_id)}
        <div class="card proj-row">
          <input
            type="checkbox"
            aria-label="Sélectionner"
            checked={selectedProjectIds.includes(proj.project_id)}
            onclick={(e) => e.stopPropagation()}
            onchange={(e) => {
              const checked = (e.currentTarget as HTMLInputElement).checked;
              selectedProjectIds = checked
                ? [...selectedProjectIds, proj.project_id]
                : selectedProjectIds.filter((id) => id !== proj.project_id);
            }}
          />
          <div style="min-width:0; flex:1;">
            <div style="display:flex; align-items:center; gap:8px; flex-wrap:wrap;">
              <strong style="font-size:13.5px;">{proj.title}</strong>
              <span class="badge">{proj.link_status}</span>
              {#if app.activeProject.projectId === proj.project_id}
                <span class="badge" style="color:var(--accent);">Actif</span>
              {/if}
            </div>
            <div class="muted mono" style="font-size:11px; margin-top:2px;">{proj.folder_id}</div>
          </div>
          <div style="display:flex; gap:6px; flex-wrap:wrap;">
            {#if !proj.archived}
              <button
                type="button"
                class="btn sm primary"
                onclick={() => void app.activateProject(proj.project_id)}
              >
                Activer dans le Studio
              </button>
              <button
                type="button"
                class="btn sm"
                onclick={() => {
                  if (app.activeProject.projectId !== proj.project_id) {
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
              class="btn sm"
              onclick={() => void bridge.call('projects.open_explorer', { folderId: proj.folder_id })}
            >
              Dossier
            </button>
            <button
              type="button"
              class="btn sm"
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
  <div class="card" style="margin-bottom:12px;">
    <div style="display:flex; gap:8px; align-items:center; flex-wrap:wrap;">
      <input
        class="text-input"
        style="flex:1; min-width:200px;"
        placeholder="Filtrer les médias du projet…"
        bind:value={mediaSearch}
      />
      {#each [
        { id: 'all', label: 'Tous' },
        { id: 'video', label: 'Vidéo' },
        { id: 'image', label: 'Image' },
        { id: 'audio', label: 'Audio' },
      ] as opt (opt.id)}
        <button
          type="button"
          class="btn sm"
          class:primary={kindFilter === opt.id}
          onclick={() => {
            kindFilter = opt.id as typeof kindFilter;
          }}
        >
          {opt.label}
        </button>
      {/each}
      <button type="button" class="btn sm" onclick={() => void loadGallery()} disabled={loading}>
        {loading ? 'Chargement…' : 'Actualiser'}
      </button>
    </div>
  </div>

  {#if error}
    <div class="card" style="color:var(--error); margin-bottom:12px;">{error}</div>
  {/if}

  {#if filteredEntries.length === 0}
    <div class="card">
      <div class="muted">
        {loading ? 'Chargement de la galerie…' : 'Aucun média trouvé pour ce projet.'}
      </div>
    </div>
  {:else}
    <div style="display:grid; grid-template-columns:repeat(auto-fill, minmax(240px, 1fr)); gap:10px;">
      {#each filteredEntries as item (item.id)}
        <div class="card" style="display:flex; flex-direction:column; gap:6px;">
          <div style="display:flex; justify-content:space-between; gap:8px;">
            <strong style="font-size:12.5px; overflow:hidden; text-overflow:ellipsis; white-space:nowrap;">
              {item.name}
            </strong>
            <span class="badge">{item.kind}</span>
          </div>
          <div class="muted mono" style="font-size:10.5px; overflow:hidden; text-overflow:ellipsis; white-space:nowrap;">
            {item.local_path}
          </div>
          <div style="display:flex; gap:6px; margin-top:auto;">
            <button
              type="button"
              class="btn sm primary"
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
  .proj-tabs {
    display: flex;
    gap: 8px;
    margin-bottom: 14px;
    flex-wrap: wrap;
  }
  .proj-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
  }
</style>
