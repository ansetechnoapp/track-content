<script lang="ts">
  import { ARTIFACT_ROLES, ARTIFACT_ZONES } from '../../../lib/codeArtefactsTypes';
  import { app } from '../../../lib/state.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { codeArtefacts as s, artifactZoneOf, formatArtifactBytes } from '../../../lib/codeArtefactsStore.svelte';
  import type { ScannedProjectArtifact } from '../../../lib/codeArtefactsTypes';
  let localRole = $state('');
  let selected = $derived(s.selectedArtifact);
  let linkedPurgeable = $derived.by(() => {
    const paths = new Set(selected?.generated_outputs ?? []);
    return (s.snapshot?.artifacts ?? []).filter((item) => item.purgeable && paths.has(item.absolute_path));
  });
  let aZone = (a: ScannedProjectArtifact) => ARTIFACT_ZONES.find((z)=>z.id===artifactZoneOf(a))!;
  let statusLabel = (a: ScannedProjectArtifact) => ({active_in_timeline:'Sur la timeline',source_recipe:'Code source',superseded_draft:'Rendu obsolète',intermediate_staging:'Temporaire / staging',orphan_unreferenced:'Orphelin',active_job_running:'Calcul en cours',protected_project_file:'Fichier protégé',execution_state_unknown:'État à vérifier'} as Record<string,string>)[a.status.status] ?? a.status.status;
  let zoneRows = $derived(s.zoneTotals);
  let total = $derived(Math.max(1,s.totalBytes));
  function time(us:number) { const ms=Math.floor(Math.max(0,us)/1e3);const hours=Math.floor(ms/3_600_000);const minutes=Math.floor(ms/60_000)%60;const seconds=Math.floor(ms/1_000)%60;return `${String(hours).padStart(2,'0')}:${String(minutes).padStart(2,'0')}:${String(seconds).padStart(2,'0')}.${String(ms%1_000).padStart(3,'0')}`; }
  async function copy(text:string, message:string) { await navigator.clipboard.writeText(text); s.notice=message; }
</script>

<div class="ca-panel ca-inspector">
  {#if !selected}
    <div class="ca-eyebrow">SANTÉ & MAINTENANCE</div>
    {#if !s.snapshot}<div class="ca-empty ca-inspector-empty">{s.projectId?'Analyse du stockage…':'Sélectionnez un projet actif.'}</div>
    {:else}
      <div class="ca-total"><strong>{formatArtifactBytes(s.totalBytes)}</strong><span>· {s.snapshot.artifacts.length} éléments</span></div>
      <div class="ca-kpis"><div><span>Sur timeline</span><strong>{s.snapshot.timeline_verified?formatArtifactBytes(s.snapshot.metrics.active_timeline_bytes):'Calcul…'}</strong></div><div><span>Libérable</span><strong>{formatArtifactBytes(s.snapshot.metrics.total_purgeable_bytes)}</strong></div></div>
      <div class="ca-zonebar" aria-label="Stockage par zone">{#each zoneRows as row}{#if row.bytes}<i title={`${ARTIFACT_ZONES.find((z)=>z.id===row.zone)?.label}: ${formatArtifactBytes(row.bytes)}`} style={`width:${Math.max(1,row.bytes/total*100)}%;background:${ARTIFACT_ZONES.find((z)=>z.id===row.zone)?.color}`}></i>{/if}{/each}</div>
      <div class="ca-eyebrow ca-section-title">RÉPARTITION PAR ZONE</div>
      {#each zoneRows as row}
        {@const zone=ARTIFACT_ZONES.find((z)=>z.id===row.zone)!}
        <button class="ca-zone-row" class:active={s.zoneFilter===row.zone} onclick={() => {s.zoneFilter=s.zoneFilter===row.zone?null:row.zone;s.onlyUnusedOnTimeline=false;s.category='all';}}>
          <i style={`background:${zone.color}`}></i><span>{zone.label}</span><b>{row.count}</b><span>{formatArtifactBytes(row.bytes)}</span><small>{Math.round(row.bytes/total*100)}%</small>
        </button>
      {/each}
      {#if s.topFive.length}<div class="ca-eyebrow ca-section-title">PLUS VOLUMINEUX</div>
        {#each s.topFive as item}<button class="ca-top-row" onclick={() => s.select(item.id)}><span>{item.file_name}</span><b>{formatArtifactBytes(item.size_bytes)}</b></button>{/each}
      {/if}
      <div class="ca-eyebrow ca-section-title">MAINTENANCE & NETTOYAGE</div>
      <div class="ca-safety" class:ready={s.canExecutePurge}>
        {s.canExecutePurge?'● Garde-fous vérifiés · nettoyage autorisé':studio.dirty||studio.saving?'● Enregistrez la timeline avant toute purge':(app.renderStatus.running||(s.snapshot.render_lock_files.length>0))?'● Rendu actif · purge suspendue':'● Vérification requise avant purge'}
      </div>
      {#if s.purgeableArtifacts.length}
        <button class="ca-action" disabled={!s.canExecutePurge} onclick={() => s.requestPurge(s.purgeableArtifacts.map((a)=>a.relative_project_path))}>Nettoyer {s.purgeableArtifacts.length} temporaire(s) · {formatArtifactBytes(s.snapshot.metrics.total_purgeable_bytes)}</button>
        {#if s.orphanArtifacts.length && s.orphanArtifacts.length<s.purgeableArtifacts.length}<button class="ca-action secondary" disabled={!s.canExecutePurge} onclick={() => s.requestPurge(s.orphanArtifacts.map((a)=>a.relative_project_path))}>Purger uniquement {s.orphanArtifacts.length} orphelin(s) · {formatArtifactBytes(s.snapshot.metrics.purgeable_orphan_bytes)}</button>{/if}
      {:else}<p class="ca-small">Temporaires & caches automatiques : 0 o (propre). Les sources, générations, recettes de code et médias sur timeline restent protégés.</p>{/if}
      <div class="ca-maint-footer">
        <span>{s.heavyUnusedArtifacts.length?`Allègement manuel : ${s.heavyUnusedArtifacts.length} élément(s) ≥ 1 Mo hors timeline (${formatArtifactBytes(s.heavyUnusedArtifacts.reduce((n,a)=>n+a.size_bytes,0))})`:'Aucun gros élément hors timeline.'}</span>
        <div><button class="ca-link" onclick={() => {s.onlyUnusedOnTimeline=true;s.hideProtected=false;s.zoneFilter=null;s.kindFilter='all';s.sortOrder='size_desc';s.category='all';s.roleFilter='all';}}>Auditer hors timeline</button><button class="ca-link" disabled={s.isScanning} onclick={() => s.scan(true)}>Vérifier le disque</button></div>
      </div>
    {/if}
  {:else}
    <div class="ca-detail-head"><div><div class="ca-eyebrow">INSPECTEUR & ACTIONS</div><h2>{selected.file_name}</h2><span class="ca-status">{statusLabel(selected)} · {aZone(selected).label} · {ARTIFACT_ROLES.find((r)=>r.id===selected.creative_role)?.label}</span></div><button class="ca-link" onclick={() => s.select(null)}>‹ Vue globale</button></div>
    <div class="ca-path" title={selected.relative_project_path}>{selected.relative_project_path}</div>
    <div class="ca-button-row"><button class="ca-action secondary" onclick={() => s.revealInExplorer(selected.relative_project_path)}>Ouvrir dans l’Explorateur</button><button class="ca-action secondary" onclick={() => void copy(selected.relative_project_path,'Chemin relatif copié.')}>Copier chemin relatif</button></div>
    <dl class="ca-meta"><dt>Type</dt><dd>{selected.is_code?'Code / ':selected.is_directory?'Dossier · ':''}{selected.extension}</dd><dt>Taille</dt><dd>{formatArtifactBytes(selected.size_bytes)}</dd><dt>Modifié</dt><dd>{new Date(selected.modified_ms).toLocaleString('fr-FR')}</dd>{#if selected.sha256}<dt>SHA-256</dt><dd><button class="ca-hash" title={selected.sha256} onclick={() => void copy(selected.sha256!,'Empreinte SHA-256 copiée.')}>{selected.sha256.slice(0,16)}… · Copier</button></dd>{/if}</dl>
    <label class="ca-role-select">Rôle<select class="ca-select" value={selected.creative_role} disabled={s.classifying} onchange={(event)=>{const role=(event.currentTarget.value as typeof selected.creative_role);localRole=role;void s.classifyRole(selected.relative_project_path,role);}}>{#each ARTIFACT_ROLES as role}<option value={role.id}>{role.label}</option>{/each}</select></label>
    {#if selected.timeline_usages.length}<div class="ca-eyebrow ca-section-title">UTILISATION SUR LA TIMELINE ({selected.timeline_usages.length})</div><div class="ca-usages">{#each selected.timeline_usages as usage}<button onclick={() => s.focusTimelineUsage(usage)}>{usage.chronology_name} · {usage.track_name} · {time(usage.time_us)}</button>{/each}</div>{/if}
    {#if selected.purge_block_reason}<div class="ca-block-reason">{selected.purge_block_reason}</div>{/if}
    {#if selected.produced_by_code}<div class="ca-eyebrow ca-section-title">PRODUIT PAR</div>{@const source=s.snapshot?.artifacts.find((item)=>item.absolute_path===selected.produced_by_code)}{#if source}<button class="ca-related" onclick={() => s.select(source.id)}>{source.relative_project_path}</button>{:else}<div class="ca-small">{selected.produced_by_code}</div>{/if}{/if}
    {#if selected.generated_outputs.length}<div class="ca-eyebrow ca-section-title">SORTIES ASSOCIÉES ({selected.generated_outputs.length})</div>{#each selected.generated_outputs as output}{@const item=s.snapshot?.artifacts.find((candidate)=>candidate.absolute_path===output)}{#if item}<button class="ca-related" onclick={() => s.select(item.id)}>{item.relative_project_path}</button>{/if}{/each}{/if}
    {#if selected.is_code}<div class="ca-code-head"><div class="ca-eyebrow ca-section-title">APERÇU DU CODE SOURCE</div>{#if s.previewContents}<button class="ca-link" onclick={() => void copy(s.previewContents!,'Code copié.')}>Copier</button>{/if}</div><pre class="ca-code">{s.previewLoading?'Chargement…':s.previewTooLarge?'Le fichier dépasse la limite de prévisualisation (512 Kio).':s.previewContents??''}</pre>{/if}
    {#if selected.purgeable}<button class="ca-action ca-delete" disabled={!s.canExecutePurge} onclick={() => s.requestPurge([selected.relative_project_path])}>Supprimer définitivement · libère {formatArtifactBytes(selected.size_bytes)}</button>
    {:else if selected.is_code && linkedPurgeable.length}<button class="ca-action ca-delete" disabled={!s.canExecutePurge} onclick={() => s.requestPurge(linkedPurgeable.map((item)=>item.relative_project_path))}>Purger {linkedPurgeable.length} sortie(s) temporaire(s) liée(s)</button>{/if}
  {/if}
</div>
