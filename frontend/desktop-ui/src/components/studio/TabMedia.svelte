<script lang="ts">
  import Icon from '../Icon.svelte';
  import MediaHoverScrubThumb from './MediaHoverScrubThumb.svelte';
  import TabMediaSubprojects from './TabMediaSubprojects.svelte';
  import BulkActionBar from './BulkActionBar.svelte';
  import { bridge } from '../../lib/ipc';
  import { createDragEntity, setDragEntity } from '../../lib/dragEntity';
  import { memoryIndex } from '../../lib/memoryIndex.svelte';
  import { app } from '../../lib/state.svelte';
  import { workspaceHub } from '../../lib/workspaceHub.svelte';
  import { formatDurationShort, studio, type MediaSortOrder, type MediaTypeFilter } from '../../lib/studio.svelte';

  let importMenuOpen = $state(false);
  let osFileDropActive = $state(false);
  let usageFilter = $state<'all' | 'unused' | 'used'>('all');
  let selectedMediaIds = $state<string[]>([]);
  let undoMediaMsg = $state<string | null>(null);
  let undoMediaSec = $state(0);
  let memoryMediaQuery = $state('');

  async function runBulkInsert() {
    const ids = [...selectedMediaIds];
    if (ids.length === 0) return;
    const created = await studio.insertMediaBatch(
      ids.map((aid) => ({ assetId: aid })),
      { startUs: studio.playheadUs },
    );
    if (created.length === 0) return;
    selectedMediaIds = [];
    undoMediaMsg = `${created.length} média(s) inséré(s)`;
    undoMediaSec = 8;
    const iv = setInterval(() => {
      undoMediaSec = Math.max(0, undoMediaSec - 1);
      if (undoMediaSec === 0) {
        clearInterval(iv);
        undoMediaMsg = null;
      }
    }, 1000);
  }
  let contextAsset = $state<{ x: number; y: number; assetId?: string; path?: string; kind: string; name: string } | null>(null);

  const comp = $derived(studio.activeComp);
  const compAssets = $derived(comp?.assets ?? []);
  const hubMedia = $derived(studio.data?.hubMedia ?? []);
  const usageCounts = $derived(studio.assetUsageCounts);

  const typeCounts = $derived.by(() => {
    let video = 0;
    let image = 0;
    let audioCount = 0;
    for (const a of compAssets) {
      if (a.kind === 'video') video += 1;
      else if (a.kind === 'image') image += 1;
      else if (a.kind === 'audio') audioCount += 1;
    }
    return { all: compAssets.length, video, image, audio: audioCount };
  });

  const usageFilterCounts = $derived.by(() => {
    let unused = 0;
    let used = 0;
    for (const a of compAssets) {
      if ((usageCounts[a.asset_id] ?? 0) > 0) used += 1;
      else unused += 1;
    }
    return { unused, used };
  });

  const filteredCompAssets = $derived.by(() => {
    const q = studio.mediaSearch.trim().toLowerCase();
    let list = compAssets.filter((a) => {
      if (studio.mediaFilter !== 'all' && a.kind !== studio.mediaFilter) return false;
      const count = usageCounts[a.asset_id] ?? 0;
      if (usageFilter === 'unused' && count !== 0) return false;
      if (usageFilter === 'used' && count === 0) return false;
      if (q && !(a.name ?? '').toLowerCase().includes(q)) return false;
      return true;
    });
    if (studio.mediaSort === 'name_asc') {
      list = [...list].sort((a, b) => (a.name ?? '').localeCompare(b.name ?? ''));
    } else if (studio.mediaSort === 'duration_desc') {
      list = [...list].sort((a, b) => (b.duration_us ?? 0) - (a.duration_us ?? 0));
    } else if (studio.mediaSort === 'unused_first') {
      list = [...list].sort((a, b) => (usageCounts[a.asset_id] ?? 0) - (usageCounts[b.asset_id] ?? 0));
    }
    return list;
  });

  const filteredHubMedia = $derived.by(() => {
    const q = studio.mediaSearch.trim().toLowerCase();
    return hubMedia.filter((m) => {
      if (studio.mediaFilter !== 'all' && m.kind !== studio.mediaFilter) return false;
      if (q && !m.name.toLowerCase().includes(q) && !m.category.toLowerCase().includes(q)) return false;
      return true;
    });
  });

  function toggleImageSelect(assetId: string): void {
    if (studio.selectedImageAssetIds.includes(assetId)) {
      studio.selectedImageAssetIds = studio.selectedImageAssetIds.filter((id) => id !== assetId);
    } else {
      studio.selectedImageAssetIds = [...studio.selectedImageAssetIds, assetId];
    }
  }

  function startDragMedia(
    event: DragEvent,
    payload: { assetId?: string; sourcePath?: string; kind: string; name?: string },
  ): void {
    if (!event.dataTransfer) return;
    event.dataTransfer.effectAllowed = 'copy';
    event.dataTransfer.setData('application/x-tc-media', JSON.stringify(payload));
    setDragEntity(
      event.dataTransfer,
      createDragEntity({
        kind: 'media_asset',
        id: payload.assetId ?? payload.sourcePath ?? 'media',
        label: payload.name ?? 'Média',
        path: payload.sourcePath,
        detail: `Média ${payload.kind}`,
        projectId: app.activeProject.projectId || undefined,
      }),
    );
  }

  function openMediaMenu(
    event: MouseEvent,
    info: { assetId?: string; path?: string; kind: string; name: string },
  ): void {
    event.preventDefault();
    contextAsset = {
      x: Math.min(event.clientX, window.innerWidth - 220),
      y: Math.min(event.clientY, window.innerHeight - 120),
      ...info,
    };
  }

  function providerKeySaved(provider: 'pixabay' | 'pexels'): boolean {
    return studio.data?.sourcingProviders?.[provider]?.keySaved ?? false;
  }

  function formatBytes(n: number): string {
    if (n < 1024) return `${n} o`;
    if (n < 1024 * 1024) return `${(n / 1024).toFixed(0)} Ko`;
    return `${(n / (1024 * 1024)).toFixed(1)} Mo`;
  }

  function memoryHitPath(meta: Record<string, unknown>): string {
    return typeof meta?.path === 'string' ? meta.path : '';
  }

  function memoryHitKind(meta: Record<string, unknown>): string {
    const raw = typeof meta?.assetKind === 'string' ? meta.assetKind.toLowerCase() : '';
    if (raw.includes('audio')) return 'audio';
    if (raw.includes('image')) return 'image';
    return 'video';
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="media-wrap"
  class:os-drop-active={osFileDropActive}
  ondragover={(e) => {
    if (e.dataTransfer?.types && Array.from(e.dataTransfer.types).includes('Files')) {
      e.preventDefault();
      e.dataTransfer.dropEffect = 'copy';
      osFileDropActive = true;
    }
  }}
  ondragleave={(e) => {
    if (e.currentTarget === e.target) osFileDropActive = false;
  }}
  ondrop={(e) => {
    if (e.dataTransfer?.files && e.dataTransfer.files.length > 0) {
      e.preventDefault();
      e.stopPropagation();
      osFileDropActive = false;
      void studio.importDroppedFiles(e.dataTransfer.files, { insertOnTimeline: false });
    }
  }}
>
  <div class="media-top-bar">
    <div class="seg-group media-subtabs">
      <button
        type="button"
        class="seg-btn"
        class:active={studio.mediaSubTab === 'project'}
        onclick={() => (studio.mediaSubTab = 'project')}
      >
        Projet ({compAssets.length})
      </button>
      <button
        type="button"
        class="seg-btn"
        class:active={(studio.mediaSubTab as string) === 'subprojects'}
        title="Sous-projets"
        onclick={() => (studio.mediaSubTab = 'subprojects' as typeof studio.mediaSubTab)}
      >
        Sous-proj.
      </button>
      <button
        type="button"
        class="seg-btn"
        class:active={(studio.mediaSubTab as string) === 'generate'}
        title="Générer IA"
        onclick={() => (studio.mediaSubTab = 'generate' as typeof studio.mediaSubTab)}
      >
        IA
      </button>
      <button
        type="button"
        class="seg-btn"
        class:active={studio.mediaSubTab === 'stock'}
        title="Banques libres"
        onclick={() => (studio.mediaSubTab = 'stock')}
      >
        Banques
      </button>
      <button
        type="button"
        class="seg-btn"
        class:active={(studio.mediaSubTab as string) === 'memory'}
        title="Médiathèque cross-projets (memory_index.db)"
        onclick={() => (studio.mediaSubTab = 'memory' as typeof studio.mediaSubTab)}
      >
        Mémoire
      </button>
    </div>

    <div class="import-menu-wrap">
      <button
        type="button"
        class="btn sm primary"
        disabled={studio.importingMedia}
        onclick={() => (importMenuOpen = !importMenuOpen)}
      >
        <Icon name="plus" size={12} />
        <span>{studio.importingMedia ? 'Import…' : 'Importer ▾'}</span>
      </button>
      {#if importMenuOpen}
        <button type="button" class="popover-backdrop" aria-label="Fermer" onclick={() => (importMenuOpen = false)}></button>
        <div class="import-dropdown">
          <button
            type="button"
            class="menu-item"
            onclick={() => {
              importMenuOpen = false;
              void studio.pickImportMedia();
            }}
          >
            <span>Importer des médias…</span>
          </button>
          <div class="menu-sep"></div>
          <div class="menu-section-label">Animation OpenToonz ▸</div>
          <button
            type="button"
            class="menu-item"
            onclick={() => {
              importMenuOpen = false;
              app.openScreen('agent_scripts');
              app.notify('info', 'Ouvrez le runner OpenToonz dans Scripts agents pour précontrôler la scène.');
            }}
          >
            <span>Précontrôler la scène…</span>
          </button>
          <button
            type="button"
            class="menu-item"
            onclick={() => {
              importMenuOpen = false;
              app.openScreen('agent_scripts');
              app.notify('info', 'Lancez le rendu VP9 alpha dans Scripts agents.');
            }}
          >
            <span>Rendre la scène (VP9 alpha)…</span>
          </button>
          <button
            type="button"
            class="menu-item"
            onclick={() => {
              importMenuOpen = false;
              void studio.pickImportMedia();
            }}
          >
            <span>Importer le rendu WebM…</span>
          </button>
        </div>
      {/if}
    </div>
  </div>

  {#if (studio.mediaSubTab as string) === 'memory'}
    <form
      class="stock-search-form"
      onsubmit={(e) => {
        e.preventDefault();
        void memoryIndex.searchMedia(
          memoryMediaQuery,
          workspaceHub.activeChannel?.channelId,
          app.activeProject.projectId || undefined,
        );
      }}
    >
      <input
        class="text-input"
        style="flex:1; min-width:0;"
        placeholder="Chercher un média réutilisable dans tous les projets…"
        bind:value={memoryMediaQuery}
      />
      <button class="btn sm primary" type="submit" disabled={memoryIndex.mediaSearching}>
        {memoryIndex.mediaSearching ? '…' : 'Chercher'}
      </button>
    </form>

    {#if memoryIndex.mediaHits.length === 0}
      <div class="empty-box">
        Saisis un mot-clé (ex. <strong>usine</strong>, <strong>drone</strong>, <strong>graphique</strong>) pour retrouver des B-rolls commerciaux déjà sourcés dans tes projets.
      </div>
    {:else}
      <div style="display:flex; flex-direction:column; gap:5px;">
        {#each memoryIndex.mediaHits as hit (hit.docId)}
          {@const path = memoryHitPath(hit.metadataJson)}
          {@const kind = memoryHitKind(hit.metadataJson)}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div
            class="media-list-row"
            draggable={Boolean(path)}
            ondragstart={(e) => {
              if (path) startDragMedia(e, { sourcePath: path, kind, name: hit.title });
            }}
          >
            <Icon name={kind === 'audio' ? 'mic' : kind === 'video' ? 'play' : 'media'} size={14} />
            <div style="flex:1; min-width:0;">
              <div class="media-name">{hit.title}</div>
              <div class="muted" style="font-size:10px; overflow:hidden; text-overflow:ellipsis; white-space:nowrap;">
                {hit.projectId || 'Global'} · {hit.snippet}
              </div>
            </div>
            {#if hit.usedRecentlyOnChannel}
              <span class="badge warn" title="Déjà utilisé sur cette chaîne il y a moins de 30 jours">30 j</span>
            {/if}
            {#if path}
              <button
                type="button"
                class="btn xs primary"
                onclick={() => void studio.insertMediaAsset({ sourcePath: path, kind })}
              >
                +
              </button>
            {/if}
          </div>
        {/each}
      </div>
    {/if}
  {:else if (studio.mediaSubTab as string) === 'subprojects' || (studio.mediaSubTab as string) === 'generate'}
    <TabMediaSubprojects mode={studio.mediaSubTab as 'subprojects' | 'generate'} />
  {:else if studio.mediaSubTab === 'project'}
    <div class="media-filters-row">
      <input
        class="text-input media-search-input"
        placeholder="Filtrer les médias…"
        bind:value={studio.mediaSearch}
      />
      <div class="media-sort-view-group">
        <select
          class="text-select media-sort-select"
          value={studio.mediaSort}
          onchange={(e) => (studio.mediaSort = e.currentTarget.value as MediaSortOrder)}
        >
          <option value="default">Tri import</option>
          <option value="name_asc">Nom (A–Z)</option>
          <option value="duration_desc">Durée ↓</option>
          <option value="unused_first">Non util.</option>
        </select>
        <button
          type="button"
          class="icon-btn"
          title="Actualiser le hub média du projet"
          onclick={() => void studio.refreshHubMedia()}
        >
          <Icon name="refresh" size={13} />
        </button>
        <button
          type="button"
          class="icon-btn"
          class:active={studio.effectiveMediaView === 'grid'}
          title="Vue Grille"
          onclick={() => (studio.mediaViewMode = 'grid')}
        >
          <Icon name="grid" size={13} />
        </button>
        <button
          type="button"
          class="icon-btn"
          class:active={studio.effectiveMediaView === 'list'}
          title="Vue Liste"
          onclick={() => (studio.mediaViewMode = 'list')}
        >
          <Icon name="list" size={13} />
        </button>
      </div>
    </div>

    <div class="media-filter-bar">
      <div class="type-pills">
        {#each [
          ['all', `Tous (${typeCounts.all})`],
          ['video', `Vidéo (${typeCounts.video})`],
          ['image', `Images (${typeCounts.image})`],
          ['audio', `Audio (${typeCounts.audio})`],
        ] as [key, label]}
          <button
            type="button"
            class="btn xs"
            class:active={studio.mediaFilter === key}
            onclick={() => (studio.mediaFilter = key as MediaTypeFilter)}
          >
            {label}
          </button>
        {/each}
      </div>
      <span class="filter-sep" aria-hidden="true"></span>
      <button
        type="button"
        class="btn xs"
        class:active={usageFilter === 'unused'}
        title="Filtrer uniquement les médias non encore posés sur la timeline"
        onclick={() => (usageFilter = usageFilter === 'unused' ? 'all' : 'unused')}
      >
        Non utilisés ({usageFilterCounts.unused})
      </button>
    </div>

    {#if studio.selectedImageAssetIds.length > 0}
      <div class="seq-selection-bar">
        <span>{studio.selectedImageAssetIds.length} image(s) sélectionnée(s)</span>
        <div style="display:flex; gap:4px;">
          <button
            type="button"
            class="btn xs primary"
            onclick={() => {
              void bridge
                .call('studio.sequencer.create', { assetIds: studio.selectedImageAssetIds })
                .then(() => studio.bootstrap())
                .catch((err) => app.notify('error', String(err)));
            }}
          >
            Séquenceur
          </button>
          <button type="button" class="btn xs" onclick={() => (studio.selectedImageAssetIds = [])}>Effacer</button>
        </div>
      </div>
    {/if}

    {#if filteredCompAssets.length > 0}
      <div class="flat-section-title first">Sources du montage ({filteredCompAssets.length})</div>
      {#if studio.effectiveMediaView === 'grid'}
        <div class="media-grid" class:has-selection={selectedMediaIds.length > 0}>
          {#each filteredCompAssets as asset (asset.asset_id)}
            {@const count = usageCounts[asset.asset_id] ?? 0}
            <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
            <div
              class="media-card"
              class:selected={studio.selectedImageAssetIds.includes(asset.asset_id)}
              class:missing={asset.missing}
              draggable="true"
              ondragstart={(e) => startDragMedia(e, { assetId: asset.asset_id, kind: asset.kind, name: asset.name, sourcePath: asset.path || undefined })}
              oncontextmenu={(e) =>
                openMediaMenu(e, { assetId: asset.asset_id, kind: asset.kind, name: asset.name })}
              onclick={() => {
                if (asset.kind === 'image') toggleImageSelect(asset.asset_id);
              }}
            >
              <div class="media-thumb" class:audio-thumb={asset.kind === 'audio'}>
                <input
                  type="checkbox"
                  class="media-select-cb"
                  aria-label="Sélectionner"
                  checked={selectedMediaIds.includes(asset.asset_id)}
                  onclick={(e) => e.stopPropagation()}
                  onchange={(e) => {
                    const checked = (e.currentTarget as HTMLInputElement).checked;
                    selectedMediaIds = checked
                      ? [...selectedMediaIds, asset.asset_id]
                      : selectedMediaIds.filter((id) => id !== asset.asset_id);
                  }}
                />
                {#if asset.kind === 'image' && asset.path}
                  <img src={bridge.mediaUrl(asset.path, asset.sha256 ? asset.sha256.slice(0, 12) : comp?.revision)} alt={asset.name} loading="lazy" draggable="false" />
                {:else if asset.kind === 'video' && asset.path}
                  <MediaHoverScrubThumb
                    path={asset.path}
                    cacheKey={asset.sha256 ? asset.sha256.slice(0, 12) : comp?.revision}
                    durationUs={asset.duration_us}
                    alt={asset.name}
                  />
                {:else if asset.kind === 'video'}
                  <Icon name="play" size={20} />
                {:else}
                  <div class="audio-wave-glyph" aria-hidden="true">
                    <span style="height:28%"></span>
                    <span style="height:55%"></span>
                    <span style="height:82%"></span>
                    <span style="height:44%"></span>
                    <span style="height:92%"></span>
                    <span style="height:64%"></span>
                    <span style="height:36%"></span>
                    <span style="height:74%"></span>
                    <span style="height:48%"></span>
                    <span style="height:26%"></span>
                    <strong class="audio-glyph-label">AUDIO</strong>
                  </div>
                {/if}
                {#if count > 0}
                  <span
                    class="media-badge-tl added"
                    title={count === 1 ? 'Utilisé 1 fois sur la timeline' : `Utilisé ${count} fois sur la timeline`}
                  >{count === 1 ? '✓' : `×${count}`}</span>
                {/if}
                {#if asset.kind !== 'image' && asset.duration_us > 0}
                  <span class="media-badge-br">{formatDurationShort(asset.duration_us)}</span>
                {/if}
                <button
                  type="button"
                  class="media-insert-fab"
                  title="Ajouter à la tête de lecture"
                  onclick={(e) => {
                    e.stopPropagation();
                    void studio.insertMediaAsset({ assetId: asset.asset_id, kind: asset.kind });
                  }}
                >
                  <Icon name="plus" size={12} />
                </button>
              </div>
              <div class="media-meta">
                <span class="media-name" title={asset.name}>{asset.name}</span>
                <span class="media-sub">
                  <span>{asset.missing ? 'Introuvable' : asset.kind}</span>
                  {#if asset.missing}
                    <button
                      type="button"
                      class="btn xs"
                      onclick={(e) => {
                        e.stopPropagation();
                        void studio.pickReplaceAsset(asset.asset_id);
                      }}
                    >
                      Relocaliser
                    </button>
                  {:else if asset.width > 0 && asset.height > 0}
                    <span class="mono">{asset.width}×{asset.height}</span>
                  {/if}
                </span>
              </div>
            </div>
          {/each}
        </div>
      {:else}
        <div style="display:flex; flex-direction:column; gap:4px;">
          {#each filteredCompAssets as asset (asset.asset_id)}
            {@const count = usageCounts[asset.asset_id] ?? 0}
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <div
              class="media-list-row"
              draggable="true"
              ondragstart={(e) => startDragMedia(e, { assetId: asset.asset_id, kind: asset.kind, name: asset.name, sourcePath: asset.path || undefined })}
              oncontextmenu={(e) =>
                openMediaMenu(e, { assetId: asset.asset_id, kind: asset.kind, name: asset.name })}
            >
              <input
                type="checkbox"
                aria-label="Sélectionner"
                checked={selectedMediaIds.includes(asset.asset_id)}
                onclick={(e) => e.stopPropagation()}
                onchange={(e) => {
                  const checked = (e.currentTarget as HTMLInputElement).checked;
                  selectedMediaIds = checked
                    ? [...selectedMediaIds, asset.asset_id]
                    : selectedMediaIds.filter((id) => id !== asset.asset_id);
                }}
              />
              <Icon name={asset.kind === 'audio' ? 'mic' : asset.kind === 'video' ? 'play' : 'media'} size={14} />
              <span class="media-name" style="flex:1;">{asset.name}</span>
              {#if asset.missing}
                <button
                  type="button"
                  class="btn xs"
                  onclick={(e) => {
                    e.stopPropagation();
                    void studio.pickReplaceAsset(asset.asset_id);
                  }}
                >
                  Relocaliser
                </button>
              {/if}
              {#if count > 0}<span class="badge accent">{count === 1 ? 'Ajouté' : `Ajouté ×${count}`}</span>{/if}
              {#if asset.kind !== 'image' && asset.duration_us > 0}
                <span class="mono muted" style="font-size:10.5px;">{formatDurationShort(asset.duration_us)}</span>
              {/if}
              <button
                type="button"
                class="btn xs primary"
                onclick={() => void studio.insertMediaAsset({ assetId: asset.asset_id, kind: asset.kind })}
              >
                +
              </button>
            </div>
          {/each}
        </div>
      {/if}
    {/if}

    <div class="flat-section-title" style="display:flex; align-items:center; justify-content:space-between; gap:6px;">
      <span>Hub média du projet ({filteredHubMedia.length})</span>
      {#if compAssets.some((a) => a.missing)}
        <button
          type="button"
          class="btn xs"
          title="Tenter de retrouver automatiquement les médias manquants par nom"
          onclick={() => void studio.syncMissingAssetsByName()}
        >
          Auto-resynchroniser
        </button>
      {/if}
    </div>
    {#if filteredHubMedia.length === 0}
      <div class="empty-box">
        Aucun média trouvé dans le hub du projet. Utilisez <strong>+ Importer</strong>, glissez un fichier Windows ici, ou utilisez <strong>Banques libres</strong>.
      </div>
    {:else if studio.effectiveMediaView === 'grid'}
      <div class="media-grid">
        {#each filteredHubMedia as item (item.path)}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div
            class="media-card"
            draggable="true"
            ondragstart={(e) => startDragMedia(e, { sourcePath: item.path, kind: item.kind, name: item.name })}
            oncontextmenu={(e) =>
              openMediaMenu(e, { path: item.path, kind: item.kind, name: item.name })}
          >
            <div class="media-thumb" class:audio-thumb={item.kind === 'audio'}>
              {#if item.kind === 'image'}
                <img src={bridge.mediaUrl(item.path)} alt={item.name} loading="lazy" draggable="false" />
              {:else if item.kind === 'video'}
                <MediaHoverScrubThumb path={item.path} alt={item.name} />
              {:else}
                <div class="audio-wave-glyph" aria-hidden="true">
                  <span style="height:32%"></span>
                  <span style="height:68%"></span>
                  <span style="height:90%"></span>
                  <span style="height:52%"></span>
                  <span style="height:76%"></span>
                  <span style="height:40%"></span>
                  <strong class="audio-glyph-label">AUDIO</strong>
                </div>
              {/if}
              <span class="media-badge-tl">{item.category}</span>
              <button
                type="button"
                class="media-insert-fab"
                title="Importer et ajouter à la tête de lecture"
                onclick={(e) => {
                  e.stopPropagation();
                  void studio.insertMediaAsset({ sourcePath: item.path, kind: item.kind });
                }}
              >
                <Icon name="plus" size={12} />
              </button>
            </div>
            <div class="media-meta">
              <span class="media-name" title={item.name}>{item.name}</span>
              <span class="media-sub">
                <span>{item.kind}</span>
                <span class="mono">{formatBytes(item.sizeBytes)}</span>
              </span>
            </div>
          </div>
        {/each}
      </div>
    {:else}
      <div style="display:flex; flex-direction:column; gap:4px;">
        {#each filteredHubMedia as item (item.path)}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div
            class="media-list-row"
            draggable="true"
            ondragstart={(e) => startDragMedia(e, { sourcePath: item.path, kind: item.kind, name: item.name })}
            oncontextmenu={(e) =>
              openMediaMenu(e, { path: item.path, kind: item.kind, name: item.name })}
          >
            <Icon name={item.kind === 'audio' ? 'mic' : item.kind === 'video' ? 'play' : 'media'} size={14} />
            <span class="media-name" style="flex:1;">{item.name}</span>
            <span class="badge">{item.category}</span>
            <span class="mono muted" style="font-size:10px;">{formatBytes(item.sizeBytes)}</span>
            <button
              type="button"
              class="btn xs primary"
              onclick={() => void studio.insertMediaAsset({ sourcePath: item.path, kind: item.kind })}
            >
              +
            </button>
          </div>
        {/each}
      </div>
    {/if}
  {:else}
    <div class="stock-controls">
      <div class="seg-group">
        <button
          type="button"
          class="seg-btn"
          class:active={studio.sourcingProvider === 'pixabay'}
          onclick={() => {
            if (studio.sourcingProvider !== 'pixabay') {
              studio.sourcingProvider = 'pixabay';
              studio.sourcingItems = [];
              studio.sourcingStatusMsg = '';
            }
          }}
        >
          Pixabay
        </button>
        <button
          type="button"
          class="seg-btn"
          class:active={studio.sourcingProvider === 'pexels'}
          onclick={() => {
            if (studio.sourcingProvider !== 'pexels') {
              studio.sourcingProvider = 'pexels';
              studio.sourcingItems = [];
              studio.sourcingStatusMsg = '';
            }
          }}
        >
          Pexels
        </button>
      </div>
      <div class="seg-group">
        <button
          type="button"
          class="seg-btn"
          class:active={studio.sourcingMediaType === 'videos'}
          onclick={() => {
            if (studio.sourcingMediaType !== 'videos') {
              studio.sourcingMediaType = 'videos';
              studio.sourcingItems = [];
              studio.sourcingStatusMsg = '';
            }
          }}
        >
          Vidéos
        </button>
        <button
          type="button"
          class="seg-btn"
          class:active={studio.sourcingMediaType === 'photos'}
          onclick={() => {
            if (studio.sourcingMediaType !== 'photos') {
              studio.sourcingMediaType = 'photos';
              studio.sourcingItems = [];
              studio.sourcingStatusMsg = '';
            }
          }}
        >
          Photos
        </button>
      </div>
    </div>

    {#if !providerKeySaved(studio.sourcingProvider)}
      <div class="empty-box" style="display:flex; align-items:center; justify-content:space-between; gap:8px; flex-wrap:wrap;">
        <span>Aucune clé API enregistrée pour <strong>{studio.sourcingProvider}</strong>.</span>
        <button type="button" class="btn xs primary" onclick={() => app.openScreen('settings')}>
          Configurer la clé API
        </button>
      </div>
    {/if}

    <form
      class="stock-search-form"
      onsubmit={(e) => {
        e.preventDefault();
        void studio.searchSourcing();
      }}
    >
      <input
        class="text-input"
        style="flex:1; min-width:0;"
        placeholder="Rechercher un B-roll ou une photo libre…"
        bind:value={studio.sourcingQuery}
      />
      <button class="btn sm primary" type="submit" disabled={studio.sourcingBusy}>
        {studio.sourcingBusy ? '…' : 'Chercher'}
      </button>
    </form>

    {#if studio.sourcingStatusMsg}
      <div class="muted" style="font-size:11px;">{studio.sourcingStatusMsg}</div>
    {/if}

    <div class="media-grid">
      {#each studio.sourcingItems as item (item.mediaId)}
        {@const itemKind = studio.sourcingMediaType === 'photos' ? 'image' : 'video'}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          class="media-card"
          draggable={Boolean(item.localPath)}
          ondragstart={(e) => {
            if (item.localPath) startDragMedia(e, { sourcePath: item.localPath, kind: itemKind, name: item.title || item.mediaId });
          }}
        >
          <div class="media-thumb">
            {#if item.thumbnailUrl}
              <img src={item.thumbnailUrl} alt={item.title} loading="lazy" draggable="false" />
            {:else}
              <Icon name="media" size={20} />
            {/if}
            {#if item.durationSeconds}
              <span class="media-badge-br">{item.durationSeconds}s</span>
            {/if}
          </div>
          <div class="media-meta">
            <span class="media-name" title={item.title || item.mediaId}>{item.title || item.mediaId}</span>
            <div style="display:flex; gap:4px; margin-top:3px;">
              {#if item.localPath}
                <button
                  type="button"
                  class="btn xs primary"
                  style="flex:1;"
                  onclick={() => void studio.insertMediaAsset({ sourcePath: item.localPath, kind: itemKind })}
                >
                  Insérer
                </button>
              {:else}
                <button
                  type="button"
                  class="btn xs"
                  style="flex:1;"
                  disabled={item.dlStatus === 'running' || item.dlStatus === 'queued'}
                  onclick={() => void studio.downloadSourcingItem(item.mediaId)}
                >
                  {item.dlStatus === 'running' ? 'Téléch…' : 'Télécharger'}
                </button>
              {/if}
            </div>
          </div>
        </div>
      {/each}
    </div>
  {/if}
</div>

{#if contextAsset}
  <button type="button" class="popover-backdrop" aria-label="Fermer" onclick={() => (contextAsset = null)}></button>
  <div class="popover" style="left:{contextAsset.x}px; top:{contextAsset.y}px;">
    <div class="menu-section-label">{contextAsset.name}</div>
    <button
      type="button"
      class="menu-item"
      onclick={() => {
        const target = contextAsset!;
        contextAsset = null;
        void studio.insertMediaAsset({
          assetId: target.assetId,
          sourcePath: target.path,
          kind: target.kind,
        });
      }}
    >
      <span>Ajouter à la tête de lecture</span>
    </button>
  </div>
{/if}

<BulkActionBar
  selectedCount={selectedMediaIds.length}
  totalCount={compAssets.length}
  actions={[
    {
      id: 'insert_batch',
      label: 'Insérer en lot sur timeline',
      tone: 'accent',
      onRun: runBulkInsert,
    },
  ]}
  undoMessage={undoMediaMsg}
  undoSecondsLeft={undoMediaSec}
  onUndo={async () => {
    await studio.undo();
    undoMediaSec = 0;
    undoMediaMsg = null;
  }}
  onSelectAll={() => (selectedMediaIds = compAssets.map((a) => a.asset_id))}
  onClearSelection={() => (selectedMediaIds = [])}
/>
<style>
  .media-wrap {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-height: 100%;
    border-radius: 8px;
    container-type: inline-size;
    transition: box-shadow 120ms ease, background 120ms ease;
  }
  .media-wrap.os-drop-active { box-shadow: inset 0 0 0 2px var(--accent); background: var(--accent-soft); }
  .media-top-bar { display: flex; flex-direction: column; align-items: stretch; gap: 6px; }
  .media-subtabs {
    display: flex;
    flex-wrap: nowrap;
    width: 100%;
    min-width: 0;
    gap: 2px;
  }
  .media-subtabs .seg-btn {
    flex: 1 0 auto;
    white-space: nowrap;
    padding: 0 5px;
    font-size: 10.5px;
    text-align: center;
  }
  @container (max-width: 280px) {
    .media-subtabs {
      display: grid;
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }
    .media-subtabs .seg-btn {
      padding: 0 4px;
    }
  }
  .import-menu-wrap { position: relative; flex-shrink: 0; display: flex; }
  .import-menu-wrap > .btn { width: 100%; padding: 0 8px; height: 26px; white-space: nowrap; }
  .import-dropdown {
    position: absolute;
    right: 0;
    top: calc(100% + 4px);
    z-index: 95;
    width: 228px;
    background: var(--bg-panel);
    border-radius: var(--radius-panel);
    box-shadow: var(--shadow-popup);
    padding: 6px;
  }
  .media-filters-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 5px;
  }
  .media-search-input {
    flex: 1 1 160px;
    min-width: 145px;
    width: 100%;
    height: 26px;
  }
  .media-sort-view-group {
    display: flex;
    align-items: center;
    gap: 3px;
    flex: 1 0 auto;
    min-width: 0;
  }
  .media-sort-select {
    flex: 1 1 88px;
    min-width: 84px;
    height: 26px;
  }
  .media-filter-bar { display: flex; align-items: center; justify-content: space-between; gap: 6px; flex-wrap: wrap; }
  .type-pills { display: flex; gap: 4px; flex-wrap: wrap; }
  .filter-sep { width: 1px; height: 14px; background: var(--separator); margin: 0 2px; }
  .media-badge-tl.added {
    background: var(--accent-soft);
    color: var(--accent);
    border: 1px solid var(--accent-stroke);
  }
  .seq-selection-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    padding: 6px 8px;
    border-radius: 7px;
    background: var(--accent-soft);
    color: var(--accent);
    font-size: 11px;
    font-weight: 600;
  }
  .stock-controls { display: flex; align-items: center; justify-content: space-between; gap: 6px; flex-wrap: wrap; }
  .stock-search-form { display: flex; gap: 6px; }
  .audio-wave-glyph {
    position: relative;
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 3px;
    padding: 14px 16px;
  }
  .audio-wave-glyph span {
    width: 3px;
    border-radius: 99px;
    background: var(--accent);
    opacity: 0.45;
  }
  .audio-glyph-label {
    position: absolute;
    font-size: 9.5px;
    letter-spacing: 0.08em;
    color: var(--accent);
    background: color-mix(in srgb, var(--bg-panel) 82%, transparent);
    padding: 1px 6px;
    border-radius: 4px;
  }
</style>
