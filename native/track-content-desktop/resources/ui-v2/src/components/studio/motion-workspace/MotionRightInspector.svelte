<script lang="ts">
  import Icon from '../../Icon.svelte';
  import StudioInspector from '../StudioInspector.svelte';
  import MotionVectorAppearanceCard from './MotionVectorAppearanceCard.svelte';
  import MotionSuperpowersCard from './MotionSuperpowersCard.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { motionWorkspace } from '../../../lib/motionWorkspace.svelte';
  import type { ClipMaskShape, CompositionClipMask } from '../../../lib/types';

  const comp = $derived(studio.activeComp);
  const selectedClipId = $derived(studio.selectedClipId);
  const selectedGraphic = $derived(
    comp?.graphic_clips.find((g) => g.clip_id === selectedClipId) ?? null
  );
  const selectedImage = $derived(
    comp?.image_clips.find((im) => im.clip_id === selectedClipId) ?? null
  );
  const selectedImageSvgAsset = $derived.by(() => {
    if (!comp || !selectedImage) return null;
    const asset = comp.assets.find((a) => a.asset_id === selectedImage.asset_id);
    if (!asset || !asset.path.toLowerCase().endsWith('.svg')) return null;
    return asset;
  });
  const isVisualClip = $derived(
    Boolean(
      comp &&
        selectedClipId &&
        (comp.video_clips.some((c) => c.clip_id === selectedClipId) ||
          comp.image_clips.some((c) => c.clip_id === selectedClipId) ||
          comp.text_clips.some((c) => c.clip_id === selectedClipId) ||
          comp.graphic_clips.some((c) => c.clip_id === selectedClipId) ||
          comp.quiz_clips.some((c) => c.clip_id === selectedClipId))
    )
  );
  const currentMask = $derived<CompositionClipMask | null>(
    comp && selectedClipId ? (comp.clip_masks?.[selectedClipId] ?? null) : null
  );

  function updateMaskField(patch: Partial<CompositionClipMask>): void {
    if (!selectedClipId) return;
    const base: CompositionClipMask = currentMask ?? {
      shape: 'rounded_rect',
      x_percent: 50,
      y_percent: 50,
      width_percent: 70,
      height_percent: 70,
      corner_radius_px: 14,
      feather_px: 0,
      invert: false,
    };
    void motionWorkspace.setClipMask(selectedClipId, { ...base, ...patch });
  }

  const blendModes = $derived(
    studio.data?.blendModes?.length
      ? studio.data.blendModes
      : [{ mode: 'normal', label: 'Normal' }],
  );

  function findFirstActiveVisualClipOnTrack(trackId: string): string | null {
    if (!comp) return null;
    const t = studio.playheadUs;
    const found =
      comp.video_clips.find((c) => c.track_id === trackId && t >= c.start_us && t < c.start_us + c.duration_us) ??
      comp.image_clips.find((c) => c.track_id === trackId && t >= c.start_us && t < c.start_us + c.duration_us) ??
      comp.graphic_clips.find((c) => c.track_id === trackId && t >= c.start_us && t < c.start_us + c.duration_us) ??
      comp.text_clips.find((c) => c.track_id === trackId && t >= c.start_us && t < c.start_us + c.duration_us) ??
      comp.quiz_clips.find((c) => c.track_id === trackId && t >= c.start_us && t < c.start_us + c.duration_us);
    return found?.clip_id ?? null;
  }

  async function createNullFromSelection(): Promise<void> {
    const members =
      studio.selectedClipIds.length > 0
        ? studio.selectedClipIds
        : studio.selectedClipId
          ? [studio.selectedClipId]
          : [];
    if (members.length === 0) return;
    const count = (comp?.transform_groups?.length ?? 0) + 1;
    const gid = await motionWorkspace.upsertTransformGroup({
      name: `Null ${count}`,
      memberClipIds: members,
    });
    if (gid) {
      motionWorkspace.selectedGroupId = gid;
    }
  }

  function selectFirstActiveClipOnTrack(trackId: string): void {
    if (!comp) return;
    const t = studio.playheadUs;
    const active =
      comp.video_clips.find((c) => c.track_id === trackId && t >= c.start_us && t < c.start_us + c.duration_us) ??
      comp.image_clips.find((c) => c.track_id === trackId && t >= c.start_us && t < c.start_us + c.duration_us) ??
      comp.graphic_clips.find((c) => c.track_id === trackId && t >= c.start_us && t < c.start_us + c.duration_us) ??
      comp.text_clips.find((c) => c.track_id === trackId && t >= c.start_us && t < c.start_us + c.duration_us) ??
      comp.quiz_clips.find((c) => c.track_id === trackId && t >= c.start_us && t < c.start_us + c.duration_us) ??
      comp.video_clips.find((c) => c.track_id === trackId) ??
      comp.graphic_clips.find((c) => c.track_id === trackId) ??
      comp.text_clips.find((c) => c.track_id === trackId);
    if (active) {
      studio.selectClip(active.clip_id);
    }
  }
</script>

<aside class="motion-right-inspector" aria-label="Inspecteur Design & Calques">
  <div class="motion-inspector-tabs">
    <button
      type="button"
      class="motion-tab-btn"
      class:active={motionWorkspace.rightInspectorTab === 'design'}
      onclick={() => (motionWorkspace.rightInspectorTab = 'design')}
    >
      Design & Propriétés
    </button>
    <button
      type="button"
      class="motion-tab-btn"
      class:active={motionWorkspace.rightInspectorTab === 'layers'}
      onclick={() => (motionWorkspace.rightInspectorTab = 'layers')}
    >
      Pile Calques (Z)
    </button>
    <button
      type="button"
      class="motion-tab-btn"
      class:active={motionWorkspace.rightInspectorTab === 'superpowers'}
      onclick={() => (motionWorkspace.rightInspectorTab = 'superpowers')}
    >
      Studio+
    </button>
  </div>

  <div class="motion-inspector-body">
    {#if motionWorkspace.rightInspectorTab === 'superpowers'}
      <MotionSuperpowersCard />
    {:else if motionWorkspace.rightInspectorTab === 'design'}
      {#if selectedGraphic}
        <MotionVectorAppearanceCard {selectedGraphic} />
      {/if}

      {#if selectedImage && selectedImageSvgAsset}
        <section class="motion-card">
          <div class="motion-card-title">Source SVG / VTracer</div>
          <button
            type="button"
            class="motion-mini-btn active"
            onclick={() =>
              void motionWorkspace.importSvgGraphic({
                svgPath: selectedImageSvgAsset.path,
                label: selectedImageSvgAsset.name,
                startUs: selectedImage.start_us,
                durationUs: selectedImage.duration_us,
              })}
          >
            Convertir en Calque Vectoriel modifiable
          </button>
        </section>
      {/if}

      {#if isVisualClip && selectedClipId}
        <section class="motion-card">
          <div class="motion-card-head">
            <span class="motion-card-title">Masque du calque</span>
            <button
              type="button"
              class="motion-mini-btn"
              onclick={() =>
                currentMask
                  ? motionWorkspace.setClipMask(selectedClipId, null)
                  : updateMaskField({})}
            >
              {currentMask ? 'Supprimer' : 'Activer'}
            </button>
          </div>
          {#if currentMask}
            <div class="motion-field-row">
              <label class="motion-field">
                <span>Forme</span>
                <select
                  value={currentMask.shape}
                  onchange={(e) =>
                    updateMaskField({
                      shape: (e.currentTarget as HTMLSelectElement).value as ClipMaskShape,
                    })}
                >
                  <option value="rectangle">Rectangle</option>
                  <option value="rounded_rect">Arrondi</option>
                  <option value="ellipse">Ellipse</option>
                </select>
              </label>
              <label class="motion-field">
                <span>Inverser</span>
                <input
                  type="checkbox"
                  checked={currentMask.invert}
                  onchange={(e) =>
                    updateMaskField({ invert: (e.currentTarget as HTMLInputElement).checked })}
                />
              </label>
            </div>
            <div class="motion-field-row">
              <label class="motion-field">
                <span>X %</span>
                <input
                  type="number"
                  min="0"
                  max="100"
                  value={currentMask.x_percent}
                  onchange={(e) =>
                    updateMaskField({ x_percent: Number((e.currentTarget as HTMLInputElement).value) })}
                />
              </label>
              <label class="motion-field">
                <span>Y %</span>
                <input
                  type="number"
                  min="0"
                  max="100"
                  value={currentMask.y_percent}
                  onchange={(e) =>
                    updateMaskField({ y_percent: Number((e.currentTarget as HTMLInputElement).value) })}
                />
              </label>
              <label class="motion-field">
                <span>L %</span>
                <input
                  type="number"
                  min="1"
                  max="100"
                  value={currentMask.width_percent}
                  onchange={(e) =>
                    updateMaskField({
                      width_percent: Number((e.currentTarget as HTMLInputElement).value),
                    })}
                />
              </label>
              <label class="motion-field">
                <span>H %</span>
                <input
                  type="number"
                  min="1"
                  max="100"
                  value={currentMask.height_percent}
                  onchange={(e) =>
                    updateMaskField({
                      height_percent: Number((e.currentTarget as HTMLInputElement).value),
                    })}
                />
              </label>
            </div>
            <div class="motion-field-row">
              <label class="motion-field">
                <span>Rayon</span>
                <input
                  type="number"
                  min="0"
                  max="200"
                  value={currentMask.corner_radius_px}
                  onchange={(e) =>
                    updateMaskField({
                      corner_radius_px: Number((e.currentTarget as HTMLInputElement).value),
                    })}
                />
              </label>
              <label class="motion-field">
                <span>Adoucir</span>
                <input
                  type="number"
                  min="0"
                  max="60"
                  value={currentMask.feather_px}
                  onchange={(e) =>
                    updateMaskField({ feather_px: Number((e.currentTarget as HTMLInputElement).value) })}
                />
              </label>
            </div>
          {/if}
        </section>
      {/if}

      <div class="motion-inspector-legacy">
        <StudioInspector />
      </div>
    {:else if comp}
      <div class="motion-card-head">
        <button
          type="button"
          class="motion-mini-btn"
          disabled={!studio.selectedClipId && studio.selectedClipIds.length === 0}
          onclick={createNullFromSelection}
        >
          + Null
        </button>
        <button
          type="button"
          class="motion-mini-btn"
          class:active={motionWorkspace.hideShyTracks}
          onclick={() => (motionWorkspace.hideShyTracks = !motionWorkspace.hideShyTracks)}
        >
          Shy ({motionWorkspace.shyTrackIds.length})
        </button>
      </div>

      {#if (comp.transform_groups?.length ?? 0) > 0}
        <section class="motion-card">
          <div class="motion-card-title">Groupes Parents (Null)</div>
          {#each comp.transform_groups ?? [] as grp (grp.group_id)}
            <div class="motion-layer-row">
              <span class="motion-null-badge">NULL</span>
              <span class="motion-layer-name">{grp.name} ({grp.member_clip_ids.length})</span>
              <button
                type="button"
                class="motion-mini-btn"
                onclick={() => {
                  motionWorkspace.selectedGroupId = grp.group_id;
                  motionWorkspace.timelineMode = 'dopesheet';
                }}
              >
                Animer
              </button>
              <button
                type="button"
                class="motion-mini-btn"
                onclick={() => motionWorkspace.enterGroupIsolation(grp.group_id)}
              >
                Isoler
              </button>
              <button
                type="button"
                class="motion-mini-btn"
                onclick={() => void motionWorkspace.deleteTransformGroup(grp.group_id)}
              >
                ×
              </button>
            </div>
          {/each}
        </section>
      {/if}

      <div class="motion-layers-list">
        {#each comp.tracks as track, idx (track.track_id)}
          {@const isSolo = motionWorkspace.soloTrackIds.includes(track.track_id)}
          {@const isShy = motionWorkspace.isTrackShy(track.track_id)}
          {@const activeVisId = findFirstActiveVisualClipOnTrack(track.track_id)}
          {@const parentGroup = activeVisId ? (comp.transform_groups ?? []).find((g) => g.member_clip_ids.includes(activeVisId)) : null}
          <div class="motion-layer-row">
            <span class="motion-layer-z">Z{idx + 1}</span>
            <button
              type="button"
              class="motion-layer-name"
              onclick={() => selectFirstActiveClipOnTrack(track.track_id)}
            >
              {track.name}
            </button>
            <button
              type="button"
              class="motion-mini-btn"
              class:active={isShy}
              onclick={() => motionWorkspace.toggleShyTrack(track.track_id)}
            >
              H
            </button>
            <button
              type="button"
              class="motion-mini-btn"
              class:active={isSolo}
              onclick={() => motionWorkspace.toggleSoloTrack(track.track_id)}
            >
              S
            </button>
            <button
              type="button"
              class="motion-mini-btn"
              class:active={!track.visible}
              onclick={() => void studio.toggleTrackField(track.track_id, 'visible')}
            >
              <Icon name="eye" size={12} />
            </button>
            <button
              type="button"
              class="motion-mini-btn"
              class:active={track.locked}
              onclick={() => void studio.toggleTrackField(track.track_id, 'locked')}
            >
              <Icon name="lock" size={12} />
            </button>
            <button
              type="button"
              class="motion-mini-btn"
              disabled={idx === 0}
              onclick={() => studio.moveTrack(track.track_id, idx - 1)}
            >
              ↑
            </button>
            <button
              type="button"
              class="motion-mini-btn"
              disabled={idx === comp.tracks.length - 1}
              onclick={() => studio.moveTrack(track.track_id, idx + 1)}
            >
              ↓
            </button>
          </div>
          {#if activeVisId}
            <div class="motion-field-row" style="padding: 0 6px 4px;">
              <select
                class="motion-curve-prop-select"
                value={parentGroup?.group_id ?? ''}
                onchange={(e) =>
                  void motionWorkspace.setClipParentGroup(
                    activeVisId,
                    (e.currentTarget as HTMLSelectElement).value || null,
                  )}
              >
                <option value="">Parent : Aucun</option>
                {#each comp.transform_groups ?? [] as grp (grp.group_id)}
                  <option value={grp.group_id}>{grp.name}</option>
                {/each}
              </select>
              <select
                class="motion-curve-prop-select"
                value={comp.clip_blend_modes?.[activeVisId] ?? blendModes[0]?.mode ?? 'normal'}
                onchange={(e) =>
                  void studio.mutate('studio.composition.update_clip', {
                    clipId: activeVisId,
                    blendMode: (e.currentTarget as HTMLSelectElement).value,
                  })}
              >
                {#each blendModes as bm (bm.mode)}
                  <option value={bm.mode}>{bm.label}</option>
                {/each}
              </select>
            </div>
          {/if}
        {/each}
      </div>
    {/if}
  </div>
</aside>
