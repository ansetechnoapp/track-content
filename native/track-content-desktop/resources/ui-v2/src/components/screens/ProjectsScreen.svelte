<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from '../../lib/state.svelte';
  import { rpc } from '../../lib/ipc';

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

  let search = $state('');
  let kindFilter = $state<'all' | 'video' | 'image' | 'audio'>('all');
  let entries = $state<MediaEntry[]>([]);
  let loading = $state(false);
  let error = $state<string | null>(null);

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
      if (search.trim() && !e.name.toLowerCase().includes(search.trim().toLowerCase())) return false;
      return true;
    }),
  );

  onMount(() => {
    void loadGallery();
  });
</script>

<div class="page-header">
  <div>
    <div class="panel-eyebrow">Registre canonique</div>
    <h1 class="page-title">Projets &amp; Galerie médias</h1>
    <p class="page-sub">
      {app.activeProject.title || 'Aucun projet actif'} · {entries.length} média(s) indexé(s)
    </p>
  </div>
  <div style="display:flex; gap:8px;">
    <button type="button" class="btn sm" onclick={() => app.openCreateModal()}>
      + Nouveau projet
    </button>
    <button type="button" class="btn sm primary" onclick={() => app.openStudioView('montage_video')}>
      Ouvrir le Studio
    </button>
  </div>
</div>

<div class="card" style="margin-bottom:14px;">
  <div style="display:flex; gap:8px; align-items:center; flex-wrap:wrap;">
    <input
      class="text-input"
      style="flex:1; min-width:200px;"
      placeholder="Filtrer les médias du projet…"
      bind:value={search}
    />
    <select class="text-input" bind:value={kindFilter}>
      <option value="all">Tous types</option>
      <option value="video">Vidéo</option>
      <option value="image">Image</option>
      <option value="audio">Audio</option>
    </select>
    <button type="button" class="btn sm" disabled={loading} onclick={() => void loadGallery()}>
      {loading ? 'Chargement…' : 'Actualiser'}
    </button>
  </div>
</div>

{#if error}
  <div class="card" style="border-color:var(--danger); color:var(--danger);">{error}</div>
{:else if filteredEntries.length === 0}
  <div class="card">
    <p class="sec" style="margin:0;">Aucun média correspondant dans ce projet.</p>
  </div>
{:else}
  <div style="display:grid; grid-template-columns:repeat(auto-fill, minmax(240px, 1fr)); gap:10px;">
    {#each filteredEntries as item (item.id)}
      <div class="card" style="display:flex; flex-direction:column; gap:6px;">
        <div style="display:flex; justify-content:space-between; align-items:center;">
          <strong style="font-size:12.5px; overflow:hidden; text-overflow:ellipsis; white-space:nowrap;">
            {item.name}
          </strong>
          <span class="badge">{item.kind}</span>
        </div>
        <div class="sec mono" style="font-size:11px; overflow:hidden; text-overflow:ellipsis; white-space:nowrap;">
          {item.local_path}
        </div>
        <div style="display:flex; gap:6px; margin-top:auto;">
          <button
            type="button"
            class="btn sm"
            onclick={() => void rpc('work_panel.open_media_file', { path: item.local_path })}
          >
            Ouvrir
          </button>
          <span class="sec" style="font-size:11px; margin-left:auto;">
            {item.exists ? 'OK' : 'Manquant'}
          </span>
        </div>
      </div>
    {/each}
  </div>
{/if}
