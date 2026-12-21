<script lang="ts">
  import { app } from '../../../lib/state.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { studioProxies } from '../../../lib/studio/studioProxies.svelte';
  import StudioRetentionDashboardCard from '../StudioRetentionDashboardCard.svelte';

  $effect(() => {
    studioProxies.init();
    if (app.activeProject.projectId) {
      void studioProxies.refresh(app.activeProject.projectId, comp?.composition_id);
    }
  });

  const proxyStatus = $derived(studioProxies.status);
  const proxyBadgeText = $derived.by(() => {
    if (!proxyStatus || proxyStatus.totalVideoCount === 0) return 'Aucune vidéo';
    if (proxyStatus.generating) return 'Génération…';
    return `${proxyStatus.readyCount}/${proxyStatus.totalVideoCount} prêts`;
  });

  const comp = $derived(studio.activeComp);

  /** Ratio pris en charge (`CompositionAspectRatio`) ou format personnalisé conservé. */
  const currentAspect = $derived.by<'16:9' | '9:16' | null>(() => {
    if (!comp) return null;
    const ratio = String(comp.aspect_ratio ?? '');
    if (ratio === '16:9' || ratio === '9:16') return ratio;
    if (comp.width === 1920 && comp.height === 1080) return '16:9';
    if (comp.width === 1080 && comp.height === 1920) return '9:16';
    return null;
  });

  /** `flat_ui::project_details` : éléments timeline hors clips graphiques. */
  const timelineElementCount = $derived.by(() =>
    !comp
      ? 0
      : comp.video_clips.length +
        comp.image_clips.length +
        comp.text_clips.length +
        comp.audio_clips.length +
        comp.quiz_clips.length,
  );

  /** Ressources uniques des pistes vidéo, image et audio. */
  const usedMediaCount = $derived.by(() => {
    if (!comp) return 0;
    const ids = new Set<string>();
    for (const clip of comp.video_clips) ids.add(clip.asset_id);
    for (const clip of comp.image_clips) ids.add(clip.asset_id);
    for (const clip of comp.audio_clips) ids.add(clip.asset_id);
    return ids.size;
  });

  /** `Durée totale` au format MM:SS.mmm de `project_details`. */
  const totalDuration = $derived.by(() => {
    const seconds = studio.durationUs / 1_000_000;
    const mins = Math.floor(seconds / 60);
    const secs = (seconds % 60).toFixed(3).padStart(6, '0');
    return `${String(mins).padStart(2, '0')}:${secs}`;
  });
</script>

{#if comp}
  <!-- Vue « Détails » : miroir de `flat_ui::project_details`. -->
  <div class="flat-section-title first">Spécifications</div>
  <div class="flat-row"><span class="k">Nom</span><span class="v">{app.activeProject.title || comp.name}</span></div>
  <div class="flat-row">
    <span class="k">Format &amp; Ratio</span>
    <span class="v" style="display:flex; align-items:center; gap:4px;">
      <button
        class="seg-btn"
        class:active={currentAspect === '16:9'}
        onclick={() => void studio.setAspectRatio('16:9')}
      >16:9 Paysage</button>
      <button
        class="seg-btn"
        class:active={currentAspect === '9:16'}
        onclick={() => void studio.setAspectRatio('9:16')}
      >9:16 Vertical</button>
    </span>
  </div>
  {#if currentAspect === null}
    <div class="insp-hint" title="Le ratio et la résolution existants sont conservés jusqu’au choix d’un format pris en charge.">
      Format personnalisé conservé
    </div>
  {/if}
  <div class="flat-row"><span class="k">Résolution</span><span class="v mono">{comp.width} × {comp.height} px</span></div>
  <div class="flat-row"><span class="k">Cadence</span><span class="v mono">{(comp.fps_num / Math.max(1, comp.fps_den)).toFixed(2)} i/s</span></div>
  <div class="flat-row"><span class="k">Espace couleur</span><span class="v">Rec. 709 SDR</span></div>

  <div class="flat-section-title">Ressources &amp; Structure</div>
  <div class="flat-row"><span class="k">Pistes configurées</span><span class="v">{comp.tracks.length} pistes</span></div>
  <div class="flat-row"><span class="k">Éléments timeline</span><span class="v">{timelineElementCount} éléments</span></div>
  <div class="flat-row"><span class="k">Rushs &amp; Médias</span><span class="v">{usedMediaCount} utilisés</span></div>
  <div class="flat-row"><span class="k">Durée totale</span><span class="v mono">{totalDuration}</span></div>
  <div class="flat-row"><span class="k">Moteur de rendu</span><span class="v">Moteur natif Studio (WebGL 2)</span></div>
  <div class="flat-row">
    <span class="k">Proxy vidéo</span>
    <span class="v proxy-badge">{proxyBadgeText}</span>
  </div>
  <div class="flat-row">
    <span class="k">Lecture proxy</span>
    <div class="seg-group">
      <button
        type="button"
        class="seg-btn"
        class:active={proxyStatus?.enabled === true}
        disabled={studioProxies.busy}
        onclick={() => void studioProxies.setEnabled(true)}
      >Activé</button>
      <button
        type="button"
        class="seg-btn"
        class:active={proxyStatus?.enabled !== true}
        disabled={studioProxies.busy}
        onclick={() => void studioProxies.setEnabled(false)}
      >Désactivé</button>
    </div>
  </div>
  {#if proxyStatus && proxyStatus.totalVideoCount > 0}
    <div class="proxy-actions">
      {#if proxyStatus.generating}
        <button type="button" class="proxy-btn" onclick={() => void studioProxies.cancel()}>Annuler</button>
      {:else if proxyStatus.pendingCount > 0 || proxyStatus.failedCount > 0}
        <button type="button" class="proxy-btn" disabled={studioProxies.busy} onclick={() => void studioProxies.buildAll()}>Générer</button>
      {/if}
      {#if proxyStatus.totalProxyBytes > 0}
        <button type="button" class="proxy-btn" disabled={studioProxies.busy} onclick={() => void studioProxies.clear()}>Vider</button>
      {/if}
    </div>
  {/if}
{/if}

<StudioRetentionDashboardCard />
<style>
  .insp-hint {
    font-size: 10.5px;
    color: var(--text-muted);
    padding: 2px 0 4px;
  }
  .proxy-badge {
    font-size: 11px;
    color: var(--text-muted);
  }
  .proxy-actions {
    display: flex;
    gap: 6px;
    margin-top: 6px;
  }
  .proxy-btn {
    padding: 3px 8px;
    font-size: 11px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    color: var(--text-primary);
    cursor: pointer;
  }
  .proxy-btn:hover:not(:disabled) {
    background: var(--bg-hover);
  }
</style>
