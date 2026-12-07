<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { app } from '../../../lib/state.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { codeArtefacts as s } from '../../../lib/codeArtefactsStore.svelte';
  import StudioTimelineStrip from '../StudioTimelineStrip.svelte';
  import CodeArtefactsFiltersPanel from './CodeArtefactsFiltersPanel.svelte';
  import CodeArtefactsListPanel from './CodeArtefactsListPanel.svelte';
  import CodeArtefactsInspectorPanel from './CodeArtefactsInspectorPanel.svelte';
  import CodeArtefactsPurgeModal from './CodeArtefactsPurgeModal.svelte';
  let root = $state<HTMLElement | null>(null);
  let width = $state(1100);
  let currentProject = '';
  let timelineHeight = 250;
  onMount(() => {
    s.start();
    const observer=new ResizeObserver((entries)=>{width=entries[0]?.contentRect.width??width;});
    if(root)observer.observe(root);
    return ()=>{observer.disconnect();s.stop();};
  });
  $effect(() => {
    const project=app.activeProject.projectId;
    if(project!==currentProject){currentProject=project;s.snapshot=null;s.selectedArtifactId=null;s.error=null;s.notice=null;void s.scan(true);}
  });
  onDestroy(()=>s.stop());
</script>

<div class="ca-root" bind:this={root} class:ca-stacked={width<780}>
  <header class="ca-header">
    <div class="ca-header-title"><div class="ca-eyebrow">CODE & ARTEFACTS</div><h1>Stockage & cycle de vie</h1></div>
    {#if s.snapshot}
      <span class="ca-status-pill" class:warning={!s.snapshot.timeline_verified || studio.dirty || studio.saving || studio.importingMedia}>
        {!s.snapshot.timeline_verified?'● Timeline non vérifiée · purge bloquée':studio.dirty||studio.saving||studio.importingMedia?'● Timeline modifiée · enregistrez avant de purger':'● Timeline synchronisée'}
      </span>
      <span class="ca-status-pill" class:warning={!s.snapshot.render_state_verified||!!app.renderStatus.running||s.snapshot.render_lock_files.length>0}>
        {!s.snapshot.render_state_verified?'État des rendus non vérifié · purge bloquée':app.renderStatus.running||s.snapshot.render_lock_files.length?'Rendu actif · purge bloquée':'Aucun rendu actif'}
      </span>
      {#if s.snapshot.warnings.length}<span class="ca-alert" title={s.snapshot.warnings.join('\n')}>{s.snapshot.warnings.length} alerte(s)</span>{/if}
    {/if}
    {#if s.isScanning}<span class="ca-scanning"><i></i>Analyse…</span>{/if}
    <div class="ca-header-actions">
      {#if s.selectedArtifact}<button class="ca-header-button" onclick={()=>s.select(null)}>Maintenance</button>{/if}
      <button class="ca-header-button" disabled={s.isScanning||s.purging||s.classifying} title="Actualisation automatique toutes les 30 s" onclick={()=>s.scan(true)}>Actualiser</button>
      <button class="ca-header-button" onclick={()=>s.setShowTimeline(!s.showTimeline)}>{s.showTimeline?'Masquer':'Afficher'} la timeline</button>
    </div>
  </header>
  {#if s.error}<div class="ca-message error">{s.error}<button onclick={()=>s.error=null}>×</button></div>{/if}
  {#if s.notice}<div class="ca-message notice">{s.notice}<button onclick={()=>s.notice=null}>×</button></div>{/if}
  <div class="ca-columns" class:with-timeline={s.showTimeline}>
    <CodeArtefactsFiltersPanel />
    <CodeArtefactsListPanel />
    <CodeArtefactsInspectorPanel />
  </div>
  {#if s.showTimeline}
    <div class="ca-timeline-label"><span class="ca-eyebrow">TIMELINE DU PROJET</span><span>{s.purging?'Timeline désactivée pendant la purge':'Cliquer sur un usage sélectionne la chronologie, le clip et le timecode.'}</span></div>
    <div class="ca-timeline" class:disabled={s.purging} aria-disabled={s.purging} inert={s.purging} style={`height:${timelineHeight}px`}>
      <StudioTimelineStrip expandedTimeline={false} timelineHeightPx={timelineHeight} />
    </div>
  {/if}
</div>
<CodeArtefactsPurgeModal />


