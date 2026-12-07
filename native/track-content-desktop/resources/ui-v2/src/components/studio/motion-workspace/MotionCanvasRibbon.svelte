<script lang="ts">
  import Icon from '../../Icon.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { tooltip } from '../../../lib/tooltip';
  import { motionWorkspace } from '../../../lib/motionWorkspace.svelte';

  const comp = $derived(studio.activeComp);
  const selectedInfo = $derived.by(() => {
    const cid = studio.selectedClipId;
    if (!comp || !cid) return null;
    const v = comp.video_clips.find((c) => c.clip_id === cid);
    if (v) {
      const assetName = comp.assets.find((a) => a.asset_id === v.asset_id)?.name ?? v.asset_id;
      return { id: cid, label: assetName, kind: 'Vidéo' };
    }
    const i = comp.image_clips.find((c) => c.clip_id === cid);
    if (i) {
      const assetName = comp.assets.find((a) => a.asset_id === i.asset_id)?.name ?? i.asset_id;
      return { id: cid, label: assetName, kind: 'Image' };
    }
    const g = comp.graphic_clips.find((c) => c.clip_id === cid);
    if (g) return { id: cid, label: g.label, kind: 'Vecteur' };
    const t = comp.text_clips.find((c) => c.clip_id === cid);
    if (t) return { id: cid, label: t.text || 'Texte', kind: 'Texte' };
    const q = comp.quiz_clips.find((c) => c.clip_id === cid);
    if (q) return { id: cid, label: q.draft?.question || 'Quiz', kind: 'Quiz' };
    return null;
  });

  const hasMask = $derived(
    Boolean(selectedInfo && comp?.clip_masks?.[selectedInfo.id])
  );

  const selectedGraphicCount = $derived.by(() => {
    if (!comp) return 0;
    const gfxIds = new Set(comp.graphic_clips.map((g) => g.clip_id));
    return studio.selectedClipIds.filter((id) => gfxIds.has(id)).length;
  });

  async function toggleQuickMask(): Promise<void> {
    if (!selectedInfo) return;
    if (hasMask) {
      await motionWorkspace.setClipMask(selectedInfo.id, null);
    } else {
      await motionWorkspace.setClipMask(selectedInfo.id, {
        shape: 'rounded_rect',
        x_percent: 50,
        y_percent: 50,
        width_percent: 70,
        height_percent: 70,
        corner_radius_px: 14,
        feather_px: 0,
        invert: false,
      });
    }
  }
</script>

<header class="motion-canvas-ribbon">
  <div class="motion-ribbon-left">
    {#if motionWorkspace.isolationContext}
      {@const iso = motionWorkspace.isolationContext}
      <button type="button" class="motion-crumb-btn" onclick={() => motionWorkspace.exitIsolation()}>
        {comp?.name ?? 'Chronologie active'}
      </button>
      <span class="motion-crumb-sep">›</span>
      <span class="motion-isolation-pill">
        {iso.kind === 'template' ? 'Pré-comp' : 'Null'} · {iso.label}
        <button type="button" class="motion-mini-btn" onclick={() => motionWorkspace.exitIsolation()}>Quitter (Échap)</button>
      </span>
    {:else}
      <span class="motion-crumb-root">{comp?.name ?? 'Chronologie active'}</span>
      <span class="motion-crumb-sep">›</span>
      {#if selectedInfo}
        <span class="motion-crumb-clip">{selectedInfo.label}</span>
        <span class="motion-type-badge">{selectedInfo.kind}</span>
      {:else}
        <span class="motion-crumb-empty">Aucun calque sélectionné</span>
      {/if}
    {/if}
  </div>

  {#if selectedInfo}
    {@const isoTarget = !motionWorkspace.isolationContext ? motionWorkspace.findIsolationTargetForClip(selectedInfo.id) : null}
    <div class="motion-ribbon-center">
      {#if isoTarget}
        <button
          type="button"
          class="motion-mini-btn"
          use:tooltip={`Isoler ${isoTarget.label}`}
          onclick={() => {
            if (isoTarget.kind === 'template') {
              void motionWorkspace.enterTemplateIsolation(isoTarget.id);
            } else {
              motionWorkspace.enterGroupIsolation(isoTarget.id);
            }
          }}
        >
          Isoler
        </button>
      {/if}
      <button
        type="button"
        class="motion-ribbon-btn"
        use:tooltip={'Aligner à gauche'}
        onclick={() => motionWorkspace.alignSelectedClips('left')}
      >
        <Icon name="alignLeft" size={14} />
      </button>
      <button
        type="button"
        class="motion-ribbon-btn"
        use:tooltip={'Centrer horizontalement'}
        onclick={() => motionWorkspace.alignSelectedClips('center_h')}
      >
        <Icon name="alignCenterH" size={14} />
      </button>
      <button
        type="button"
        class="motion-ribbon-btn"
        use:tooltip={'Aligner à droite'}
        onclick={() => motionWorkspace.alignSelectedClips('right')}
      >
        <Icon name="alignRight" size={14} />
      </button>
      <button
        type="button"
        class="motion-ribbon-btn"
        use:tooltip={'Aligner en haut'}
        onclick={() => motionWorkspace.alignSelectedClips('top')}
      >
        <Icon name="alignTop" size={14} />
      </button>
      <button
        type="button"
        class="motion-ribbon-btn"
        use:tooltip={'Centrer verticalement'}
        onclick={() => motionWorkspace.alignSelectedClips('center_v')}
      >
        <Icon name="alignCenterV" size={14} />
      </button>
      <button
        type="button"
        class="motion-ribbon-btn"
        use:tooltip={'Aligner en bas'}
        onclick={() => motionWorkspace.alignSelectedClips('bottom')}
      >
        <Icon name="alignBottom" size={14} />
      </button>
      <span class="motion-ribbon-sep"></span>
      <button
        type="button"
        class="motion-ribbon-btn"
        use:tooltip={'Réinitialiser la transformation'}
        onclick={() => void motionWorkspace.resetSelectedTransformations()}
      >
        <Icon name="restore" size={14} />
      </button>
      <button
        type="button"
        class="motion-ribbon-btn"
        class:active={hasMask}
        use:tooltip={hasMask ? 'Supprimer le masque' : 'Ajouter un masque'}
        onclick={toggleQuickMask}
      >
        <Icon name="mask" size={14} />
      </button>
      {#if selectedInfo?.kind === 'Vecteur'}
        <button
          type="button"
          class="motion-mini-btn"
          class:active={motionWorkspace.activeTool === 'node'}
          onclick={() => (motionWorkspace.activeTool = 'node')}
        >
          Nœuds
        </button>
      {/if}
      {#if selectedGraphicCount >= 2}
        <button
          type="button"
          class="motion-mini-btn"
          onclick={() => void motionWorkspace.combineSelectedGraphics('merge')}
        >
          Fusionner
        </button>
        <button
          type="button"
          class="motion-mini-btn"
          onclick={() => void motionWorkspace.combineSelectedGraphics('subtract')}
        >
          Soustraire
        </button>
      {/if}
    </div>
  {/if}

  <div class="motion-ribbon-right">
    {#if motionWorkspace.soloTrackIds.length > 0}
      <button
        type="button"
        class="motion-solo-pill"
        onclick={() => motionWorkspace.clearSoloTracks()}
      >
        Solo ({motionWorkspace.soloTrackIds.length}) · Quitter
      </button>
    {/if}
    <button
      type="button"
      class="motion-ribbon-btn"
      class:active={motionWorkspace.showMotionPath}
      use:tooltip={'Afficher / Masquer la trajectoire spatiale (Motion Path)'}
      onclick={() => (motionWorkspace.showMotionPath = !motionWorkspace.showMotionPath)}
    >
      <Icon name="node" size={14} />
    </button>
    <button
      type="button"
      class="motion-ribbon-btn"
      class:active={motionWorkspace.wireframeMode}
      use:tooltip={'Fil de fer (Alt+W)'}
      onclick={() => (motionWorkspace.wireframeMode = !motionWorkspace.wireframeMode)}
    >
      <Icon name="wireframe" size={14} />
    </button>
    <button
      type="button"
      class="motion-ribbon-btn"
      class:active={motionWorkspace.rightInspectorOpen}
      use:tooltip={'Afficher / Masquer l’inspecteur'}
      onclick={() => (motionWorkspace.rightInspectorOpen = !motionWorkspace.rightInspectorOpen)}
    >
      <Icon name="rightPanel" size={14} />
    </button>
  </div>
</header>
