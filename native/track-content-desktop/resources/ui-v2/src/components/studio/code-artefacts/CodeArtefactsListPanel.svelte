<script lang="ts">
  import { ARTIFACT_CATEGORIES, ARTIFACT_KINDS, ARTIFACT_SORTS, ARTIFACT_ZONES, type ScannedProjectArtifact } from '../../../lib/codeArtefactsTypes';
  import { codeArtefacts as s, artifactKindOf, artifactRoleLabel, artifactZoneOf, formatArtifactBytes } from '../../../lib/codeArtefactsStore.svelte';
  const statusLabels: Record<string,string> = { active_in_timeline:'Sur la timeline', source_recipe:'Code source', superseded_draft:'Rendu obsolète', intermediate_staging:'Temporaire / staging', orphan_unreferenced:'Orphelin', active_job_running:'Calcul en cours', protected_project_file:'Fichier protégé', execution_state_unknown:'État à vérifier' };
  function clearFilters() { s.category='all'; s.zoneFilter=null; s.onlyUnusedOnTimeline=false; s.kindFilter='all'; s.roleFilter='all'; s.hideProtected=false; s.searchQuery=''; }
  function status(a: ScannedProjectArtifact) { return statusLabels[a.status.status] ?? a.status.status; }
  function badge(a: ScannedProjectArtifact) {
    if (a.is_directory) return 'DIR';
    if (a.is_code) return 'CODE';
    const ext=a.extension.toLowerCase();
    if (['mp3','wav','ogg','flac','m4a','aac','opus'].includes(ext)) return 'AUD';
    if (['mp4','mov','mkv','webm','avi'].includes(ext)) return 'VID';
    if (['png','jpg','jpeg','webp','gif','bmp'].includes(ext)) return 'IMG';
    if (['json','md','txt','csv','srt','vtt'].includes(ext)) return 'DOC';
    return 'FILE';
  }
  function scope() {
    if (s.zoneFilter) return ARTIFACT_ZONES.find((z)=>z.id===s.zoneFilter)?.label.toUpperCase() ?? 'ZONE';
    if (s.category==='unused'||s.onlyUnusedOnTimeline) return 'HORS TIMELINE';
    if (s.category!=='all') return (ARTIFACT_CATEGORIES.find((c) => c.id === s.category)?.label ?? s.category).toUpperCase();
    return 'INVENTAIRE';
  }
</script>

<div class="ca-panel ca-inventory">
  <div class="ca-inventory-head">
    <div><div class="ca-eyebrow">{scope()} · {s.filteredArtifacts.length} ({formatArtifactBytes(s.filteredArtifacts.reduce((n,a)=>n+a.size_bytes,0))})</div>
      <button class="ca-clean-cta" disabled={!s.canExecutePurge || !s.purgeableArtifacts.length} onclick={() => s.requestPurge(s.purgeableArtifacts.map((a)=>a.relative_project_path))}>
        Purger {s.purgeableArtifacts.length} temporaire(s) · {formatArtifactBytes(s.snapshot?.metrics.total_purgeable_bytes ?? 0)}
      </button>
    </div>
    {#if !s.purgeableArtifacts.length}<span class="ca-clean">● Stockage propre</span>{/if}
  </div>
  <div class="ca-search-row"><input class="ca-search" bind:value={s.searchQuery} placeholder="Rechercher un fichier, chemin, zone ou rôle" aria-label="Rechercher dans les artefacts" />
    {#if s.searchQuery}<button class="ca-icon-button" title="Effacer la recherche" onclick={()=>(s.searchQuery='')}>×</button>{/if}
    <select class="ca-select ca-sort" bind:value={s.sortOrder} onchange={() => s.setSort(s.sortOrder)} aria-label="Ordre de tri">{#each ARTIFACT_SORTS as sort}<option value={sort.id}>{sort.label}</option>{/each}</select>
  </div>
  {#if s.zoneFilter || s.onlyUnusedOnTimeline || s.category!=='all' || s.kindFilter!=='all' || s.roleFilter!=='all' || s.hideProtected}
    <div class="ca-chips">
      {#if s.zoneFilter}<button onclick={()=>(s.zoneFilter=null)}>Zone : {ARTIFACT_ZONES.find((z)=>z.id===s.zoneFilter)?.short} ×</button>{/if}
      {#if s.onlyUnusedOnTimeline}<button onclick={()=>(s.onlyUnusedOnTimeline=false)}>Hors timeline ×</button>{/if}
      {#if s.category!=='all'}<button onclick={()=>(s.category='all')}>Statut : {ARTIFACT_CATEGORIES.find((c) => c.id === s.category)?.label ?? s.category} ×</button>{/if}
      {#if s.kindFilter!=='all'}<button onclick={()=>(s.kindFilter='all')}>Type : {ARTIFACT_KINDS.find((k) => k.id === s.kindFilter)?.label ?? s.kindFilter} ×</button>{/if}
      {#if s.roleFilter!=='all'}<button onclick={()=>(s.roleFilter='all')}>Rôle : {artifactRoleLabel(s.roleFilter)} ×</button>{/if}
      {#if s.hideProtected}<button onclick={()=>(s.hideProtected=false)}>Protégés masqués ×</button>{/if}
      <button class="ca-clear" onclick={clearFilters}>Tout réinitialiser</button>
    </div>
  {/if}
  <div class="ca-rows" aria-label="Inventaire des artefacts">
    {#if s.isScanning && !s.snapshot}<div class="ca-empty">Analyse du stockage…</div>
    {:else if !s.projectId}<div class="ca-empty">Sélectionnez un projet pour inventorier son stockage.</div>
    {:else if !s.filteredArtifacts.length}<div class="ca-empty">Aucun artefact ne correspond aux filtres actuels.</div>
    {:else}
      {#each s.filteredArtifacts as a (a.id)}
        {@const zone=ARTIFACT_ZONES.find((z)=>z.id===artifactZoneOf(a))!}
        <button class="ca-row" class:selected={s.selectedArtifactId===a.id} onclick={() => s.select(a.id)}>
          <span class="ca-badge" style={`--badge-color:${zone.color}`}>{badge(a)}</span>
          <span class="ca-row-main"><span class="ca-row-top"><strong title={a.file_name}>{a.file_name}</strong><span>{formatArtifactBytes(a.size_bytes)}</span></span>
            <span class="ca-weight"><i style={`width:${Math.max(2,Math.min(100,s.totalBytes?100*a.size_bytes/s.totalBytes:2))}%;--zone-color:${zone.color}`}></i></span>
            <span class="ca-row-sub"><span>{status(a)} · {a.timeline_usages.length} clip(s)</span><span title={`${zone.label} · ${a.relative_project_path}`}>{zone.short} · {a.relative_project_path}</span></span>
          </span>
        </button>
      {/each}
    {/if}
  </div>
  {#if s.hiddenProtectedArtifacts.length}
    <div class="ca-hidden-note">{s.hiddenProtectedArtifacts.length} élément(s) protégé(s) masqué(s) ({formatArtifactBytes(s.hiddenProtectedArtifacts.reduce((n,a)=>n+a.size_bytes,0))}) <button onclick={()=>(s.hideProtected=false)}>Tout afficher</button></div>
  {/if}
</div>
