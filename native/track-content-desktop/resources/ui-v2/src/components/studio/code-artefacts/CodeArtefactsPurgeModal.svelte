<script lang="ts">
  import { codeArtefacts as s, formatArtifactBytes } from '../../../lib/codeArtefactsStore.svelte';
  const entries = $derived(s.pendingDeletePaths.map((path) => ({ path, artifact: s.snapshot?.artifacts.find((a)=>a.relative_project_path===path) })).filter((row)=>row.artifact));
  const bytes = $derived(entries.reduce((sum,row)=>sum+(row.artifact?.size_bytes??0),0));
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === 'Escape' && s.pendingDeletePaths.length > 0 && !s.purging) {
      e.preventDefault();
      s.cancelPurge();
    }
  }}
/>

{#if s.pendingDeletePaths.length}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div class="ca-modal-scrim" onclick={() => { if (!s.purging) s.cancelPurge(); }} onkeydown={(e)=>{if(e.key==='Escape' && !s.purging)s.cancelPurge();}}>
    <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
    <div class="ca-modal" role="dialog" aria-modal="true" aria-labelledby="ca-modal-title" tabindex="-1" onclick={(e)=>e.stopPropagation()}>
      <div class="ca-eyebrow">CONFIRMATION</div><h2 id="ca-modal-title">Confirmer le nettoyage</h2>
      <p>Supprimer {entries.length} élément(s) temporaire(s) du disque et libérer {formatArtifactBytes(bytes)} ?</p>
      <div class="ca-modal-guard">Vérification automatique : timeline enregistrée, aucun rendu actif, empreintes SHA-256 contrôlées.</div>
      <div class="ca-modal-rows">{#each entries as row (row.path)}<div><span>{#if entries.length>1}<button class="ca-icon-button" title="Retirer cet élément du lot à purger" onclick={() => s.removePendingPath(row.path)}>×</button>{/if}<code>{row.path}</code></span><b>{formatArtifactBytes(row.artifact?.size_bytes??0)}</b></div>{/each}</div>
      <div class="ca-modal-warning">Cette suppression est définitive.</div>
      <footer><button class="ca-action danger" disabled={!s.canExecutePurge || !entries.length} onclick={() => void s.confirmPurge()}>{s.purging?'Suppression…':'Confirmer la suppression'}</button><button class="ca-action secondary" disabled={s.purging} onclick={() => s.cancelPurge()}>Annuler</button></footer>
    </div>
  </div>
{/if}
