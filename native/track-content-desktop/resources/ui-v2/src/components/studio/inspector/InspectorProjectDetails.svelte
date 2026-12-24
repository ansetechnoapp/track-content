<script lang="ts">
  import { untrack } from 'svelte';
  import { app } from '../../../lib/state.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { studioProxies } from '../../../lib/studio/studioProxies.svelte';
  import StudioRetentionDashboardCard from '../StudioRetentionDashboardCard.svelte';

  const proxyStatus = $derived(studioProxies.status);
  const proxyBadgeText = $derived.by(() => {
    if (!proxyStatus || proxyStatus.totalVideoCount === 0) return 'Aucune vidéo';
    if (proxyStatus.generating) return 'Génération…';
    return `${proxyStatus.readyCount}/${proxyStatus.totalVideoCount} prêts`;
  });

  const comp = $derived(studio.activeComp);

  const projectId = $derived(app.activeProject.projectId);
  const compositionId = $derived(comp?.composition_id);

  $effect(() => {
    const pid = projectId;
    const cid = compositionId;
    // `refresh` lit puis réécrit `status` : suivi par l'effet, il se relancerait sans fin.
    untrack(() => {
      studioProxies.init();
      if (pid) void studioProxies.refresh(pid, cid);
    });
  });

  const currentAspect = $derived.by<'16:9' | '9:16' | null>(() => {
    if (!comp) return null;
    const ratio = String(comp.aspect_ratio ?? '');
    if (ratio === '16:9' || ratio === '9:16') return ratio;
    if (comp.width === 1920 && comp.height === 1080) return '16:9';
    if (comp.width === 1080 && comp.height === 1920) return '9:16';
    return null;
  });

  const timelineElementCount = $derived.by(() =>
    !comp
      ? 0
      : comp.video_clips.length +
        comp.image_clips.length +
        comp.text_clips.length +
        comp.audio_clips.length +
        comp.quiz_clips.length,
  );

  const usedMediaCount = $derived.by(() => {
    if (!comp) return 0;
    const ids = new Set<string>();
    for (const clip of comp.video_clips) ids.add(clip.asset_id);
    for (const clip of comp.image_clips) ids.add(clip.asset_id);
    for (const clip of comp.audio_clips) ids.add(clip.asset_id);
    return ids.size;
  });

  const totalDuration = $derived.by(() => {
    const seconds = studio.durationUs / 1_000_000;
    const mins = Math.floor(seconds / 60);
    const secs = (seconds % 60).toFixed(3).padStart(6, '0');
    return `${String(mins).padStart(2, '0')}:${secs}`;
  });
</script>

{#if comp}
  <div class="flat-section-title first">Spécifications</div>
  <div class="flat-row">
    <span class="k">Nom</span>
    <span class="v" title={app.activeProject.title || comp.name}>{app.activeProject.title || comp.name}</span>
  </div>
  <div class="flat-row">
    <span class="k">Format &amp; Ratio</span>
    <span class="v" style="display:flex; align-items:center; gap:4px;">
      <button
        class="seg-btn"
        class:active={currentAspect === '16:9'}
        onclick={() => void studio.setAspectRatio('16:9')}
      >16:9</button>
      <button
        class="seg-btn"
        class:active={currentAspect === '9:16'}
        onclick={() => void studio.setAspectRatio('9:16')}
      >9:16</button>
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
  <div class="flat-row"><span class="k">Pistes</span><span class="v mono">{comp.tracks.length}</span></div>
  <div class="flat-row"><span class="k">Éléments</span><span class="v mono">{timelineElementCount}</span></div>
  <div class="flat-row"><span class="k">Médias utilisés</span><span class="v mono">{usedMediaCount}</span></div>
  <div class="flat-row"><span class="k">Durée totale</span><span class="v mono">{totalDuration}</span></div>
  <div class="flat-row">
    <span class="k">Moteur rendu</span>
    <span class="v" title="Moteur natif Studio (WebGL 2)">Studio natif (WebGL 2)</span>
  </div>
  <div class="flat-row">
    <span class="k">Proxy vidéo</span>
    <span class="v proxy-badge mono">{proxyBadgeText}</span>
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
