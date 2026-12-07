<script lang="ts">
  import { studio } from '../../../lib/studio.svelte';
  import { previewLive } from '../preview/previewLiveState.svelte';

  let {
    activeTabLabel,
    selectedId,
    selectedTrackLocked,
    playheadInsideClip,
    localTimeUs,
    currentFrame,
    updateClip,
    updateExtended,
  }: {
    activeTabLabel: string;
    selectedId: string;
    selectedTrackLocked: boolean;
    playheadInsideClip: boolean;
    localTimeUs: number;
    currentFrame: number;
    updateClip: (patch: Record<string, unknown>) => void;
    updateExtended: (patch: Record<string, unknown>) => void;
  } = $props();

  const comp = $derived(studio.activeComp);
  const selectedRef = $derived(studio.allClips.find((c) => c.clipId === selectedId) ?? null);
  const selectedVideo = $derived(comp?.video_clips.find((c) => c.clip_id === selectedId) ?? null);
  const selectedImage = $derived(comp?.image_clips.find((c) => c.clip_id === selectedId) ?? null);
  const selectedAudio = $derived(comp?.audio_clips.find((c) => c.clip_id === selectedId) ?? null);

  const liveDraft = $derived(previewLive.draft?.clipId === selectedId ? previewLive.draft : null);
  const shownScalePct = $derived(
    selectedRef
      ? Math.round((liveDraft?.scaleX ?? studio.evaluateProperty(selectedRef.clipId, 'ScaleX', localTimeUs)) * 100)
      : 100,
  );
  const shownPosX = $derived(
    selectedRef
      ? Math.round(liveDraft?.posX ?? studio.evaluateProperty(selectedRef.clipId, 'PositionX', localTimeUs))
      : 0,
  );
  const shownPosY = $derived(
    selectedRef
      ? Math.round(liveDraft?.posY ?? studio.evaluateProperty(selectedRef.clipId, 'PositionY', localTimeUs))
      : 0,
  );
  const shownRotation = $derived(
    selectedRef
      ? Math.round((liveDraft?.rotationDeg ?? studio.evaluateProperty(selectedRef.clipId, 'RotationDegrees', localTimeUs)) * 10) / 10
      : 0,
  );

  const isSourceMuted = $derived(
    selectedId ? Boolean(comp?.source_audio_muted_clip_ids?.includes(selectedId)) : false,
  );
  const playbackRate = $derived(
    selectedId ? (comp?.video_playback_rates?.[selectedId] ?? 1.0) : 1.0,
  );
  const variations = $derived(
    selectedId ? (comp?.clip_visual_variations?.[selectedId] ?? {}) : {},
  );
  const framingMode = $derived.by<'fit' | 'fill' | 'blur' | 'solid_color'>(() => {
    if (!comp || !selectedId) return 'fit';
    const fit = String(comp.visual_fit_modes?.[selectedId] ?? comp.video_fit_modes?.[selectedId] ?? 'contain').toLowerCase();
    const bg = String(comp.canvas_background_modes?.[selectedId] ?? 'none').toLowerCase();
    if (bg === 'solidcolor' || bg === 'solid_color') return 'solid_color';
    if (fit === 'cover') return 'fill';
    if (bg === 'blur') return 'blur';
    return 'fit';
  });
</script>

{#if (selectedVideo || selectedImage) && (activeTabLabel === 'Vidéo' || activeTabLabel === 'Image') && selectedRef}
  <div class="flat-section-title first" style="color:var(--accent);">CADRAGE &amp; TRANSFORMATION</div>
  <div class="flat-row">
    <span class="k">Adaptation</span>
    <select
      class="text-select"
      style="height:24px;"
      value={framingMode}
      disabled={selectedTrackLocked}
      onchange={(e) =>
        void studio.setFraming(e.currentTarget.value as 'fit' | 'fill' | 'blur' | 'solid_color')}
    >
      <option value="fit">Ajuster (Contain)</option>
      <option value="fill">Remplir (Cover)</option>
      <option value="blur">Flou d’arrière-plan</option>
      <option value="solid_color">Couleur unie</option>
    </select>
  </div>
  <div class="flat-row">
    <span class="k">Échelle (%)</span>
    <input
      class="text-input mono"
      style="height:24px;"
      type="number"
      step="1"
      min="0"
      max="1000"
      disabled={selectedTrackLocked || !playheadInsideClip}
      value={shownScalePct}
      onchange={(e) => {
        const factor = Number(e.currentTarget.value) / 100;
        updateExtended({
          setKeyframes: [
            { property: 'ScaleX', frame: currentFrame, value: factor, interpolation: 'Linear' },
            { property: 'ScaleY', frame: currentFrame, value: factor, interpolation: 'Linear' },
          ],
        });
      }}
    />
  </div>
  <div class="flat-row">
    <span class="k">Position X / Y</span>
    <div style="display:flex; gap:4px;">
      <input
        class="text-input mono"
        style="height:24px; width:64px;"
        type="number"
        step="1"
        disabled={selectedTrackLocked || !playheadInsideClip}
        value={shownPosX}
        onchange={(e) =>
          updateExtended({
            setKeyframe: {
              property: 'PositionX',
              frame: currentFrame,
              value: Number(e.currentTarget.value),
              interpolation: 'Linear',
            },
          })}
      />
      <input
        class="text-input mono"
        style="height:24px; width:64px;"
        type="number"
        step="1"
        disabled={selectedTrackLocked || !playheadInsideClip}
        value={shownPosY}
        onchange={(e) =>
          updateExtended({
            setKeyframe: {
              property: 'PositionY',
              frame: currentFrame,
              value: Number(e.currentTarget.value),
              interpolation: 'Linear',
            },
          })}
      />
    </div>
  </div>
  <div class="flat-row">
    <span class="k">Rotation (°)</span>
    <input
      class="text-input mono"
      style="height:24px;"
      type="number"
      step="1"
      min="-3600"
      max="3600"
      disabled={selectedTrackLocked || !playheadInsideClip}
      value={shownRotation}
      onchange={(e) =>
        updateExtended({
          setKeyframe: {
            property: 'RotationDegrees',
            frame: currentFrame,
            value: Number(e.currentTarget.value),
            interpolation: 'Linear',
          },
        })}
    />
  </div>
  <div class="flat-row">
    <span class="k">Opacité (%)</span>
    <input
      class="text-input mono"
      style="height:24px;"
      type="number"
      step="1"
      min="0"
      max="100"
      disabled={selectedTrackLocked || !playheadInsideClip}
      value={Math.round(studio.evaluateProperty(selectedRef.clipId, 'Opacity', localTimeUs) * 100)}
      onchange={(e) =>
        updateExtended({
          setKeyframe: {
            property: 'Opacity',
            frame: currentFrame,
            value: Math.min(1, Math.max(0, Number(e.currentTarget.value) / 100)),
            interpolation: 'Linear',
          },
        })}
    />
  </div>

  {#if selectedVideo}
    <div class="flat-section-title">Variations &amp; Transform</div>
    <div class="insp-pills">
      {#each [
        ['FlipHorizontal', 'Miroir H', Boolean(variations.flip_horizontal)],
        ['ReframeCrop', 'Recadrage +4 %', Boolean(variations.reframe_crop)],
        ['SlowZoom', 'Zoom lent', Boolean(variations.slow_zoom)],
        ['SubtleLook', 'Look doux', Boolean(variations.subtle_look)],
      ] as [kind, label, active]}
        <button
          class="seg-btn"
          class:active={Boolean(active)}
          disabled={selectedTrackLocked}
          onclick={() =>
            updateExtended({ variation: { kind, enabled: !Boolean(active) } })}
        >
          {label}
        </button>
      {/each}
    </div>
  {/if}
  <button
    class="btn xs"
    style="margin-top:4px;"
    disabled={selectedTrackLocked}
    onclick={() => updateExtended({ resetTransformations: true })}
  >
    Réinitialiser les transformations
  </button>

{:else if activeTabLabel === 'Vitesse' && (selectedVideo || selectedAudio) && selectedRef}
  {#if selectedVideo}
    <div class="flat-section-title first" style="color:var(--accent);">LECTURE VIDÉO</div>
    <div class="flat-row">
      <span class="k">Vitesse (×)</span>
      <input
        class="text-input mono"
        style="height:24px;"
        type="number"
        step="0.05"
        min="0.25"
        max="4"
        disabled={selectedTrackLocked}
        value={playbackRate.toFixed(2)}
        onchange={(e) => updateExtended({ playbackRate: Number(e.currentTarget.value) })}
      />
    </div>
    <div class="insp-pills">
      {#each [0.5, 1.0, 1.5, 2.0] as rate (rate)}
        <button
          class="seg-btn"
          class:active={Math.abs(playbackRate - rate) < 0.01}
          disabled={selectedTrackLocked}
          onclick={() => updateExtended({ playbackRate: rate })}
        >
          {String(rate).replace('.', ',')}×
        </button>
      {/each}
    </div>
  {/if}

  <div class="flat-section-title">Bornes temporelles</div>
  <div class="flat-row">
    <span class="k">Début (s)</span>
    <input
      class="text-input mono"
      style="height:24px;"
      type="number"
      step="0.05"
      min="0"
      disabled={selectedTrackLocked}
      value={(selectedRef.startUs / 1_000_000).toFixed(3)}
      onchange={(e) =>
        updateClip({ startUs: Math.max(0, Math.round(Number(e.currentTarget.value) * 1_000_000)) })}
    />
  </div>
  <div class="flat-row">
    <span class="k">Entrée source (s)</span>
    <input
      class="text-input mono"
      style="height:24px;"
      type="number"
      step="0.05"
      min="0"
      disabled={selectedTrackLocked}
      value={(((selectedVideo?.source_in_us ?? selectedAudio?.source_in_us) ?? 0) / 1_000_000).toFixed(3)}
      onchange={(e) =>
        updateExtended({ sourceInUs: Math.max(0, Math.round(Number(e.currentTarget.value) * 1_000_000)) })}
    />
  </div>
  <div class="flat-row">
    <span class="k">Durée (s)</span>
    <input
      class="text-input mono"
      style="height:24px;"
      type="number"
      step="0.05"
      min="0.1"
      disabled={selectedTrackLocked}
      value={(selectedRef.durationUs / 1_000_000).toFixed(3)}
      onchange={(e) =>
        updateClip({ durationUs: Math.max(100_000, Math.round(Number(e.currentTarget.value) * 1_000_000)) })}
    />
  </div>

{:else if activeTabLabel === 'Audio'}
  {#if selectedVideo}
    <div class="flat-section-title first" style="color:var(--accent);">FLUX AUDIO ASSOCIÉ</div>
    <div class="flat-row">
      <span class="k">Audio source</span>
      <button
        class="seg-btn"
        class:active={isSourceMuted}
        disabled={selectedTrackLocked}
        onclick={() => void studio.toggleClipMuteSource(selectedVideo.clip_id)}
      >
        {isSourceMuted ? 'Rétablir l’audio source' : 'Couper l’audio source'}
      </button>
    </div>
    <div class="insp-hint">
      Le flux audio de ce rush est synchronisé nativement avec le flux vidéo.
    </div>
  {:else if selectedAudio}
    <div class="flat-section-title first" style="color:var(--accent);">AUDIO &amp; FONDUS</div>
    <div class="flat-row">
      <span class="k">Gain ({selectedAudio.gain.toFixed(2)}×)</span>
      <input
        type="range"
        min="0"
        max="2"
        step="0.05"
        disabled={selectedTrackLocked}
        value={selectedAudio.gain}
        onchange={(e) => updateClip({ gain: Number(e.currentTarget.value) })}
      />
    </div>
    <div class="flat-row">
      <span class="k">Fondu entrée (s)</span>
      <input
        class="text-input mono"
        style="height:24px;"
        type="number"
        step="0.05"
        min="0"
        max="10"
        disabled={selectedTrackLocked}
        value={(selectedAudio.fade_in_us / 1_000_000).toFixed(2)}
        onchange={(e) =>
          updateExtended({ fadeInUs: Math.max(0, Math.round(Number(e.currentTarget.value) * 1_000_000)) })}
      />
    </div>
    <div class="flat-row">
      <span class="k">Fondu sortie (s)</span>
      <input
        class="text-input mono"
        style="height:24px;"
        type="number"
        step="0.05"
        min="0"
        max="10"
        disabled={selectedTrackLocked}
        value={(selectedAudio.fade_out_us / 1_000_000).toFixed(2)}
        onchange={(e) =>
          updateExtended({ fadeOutUs: Math.max(0, Math.round(Number(e.currentTarget.value) * 1_000_000)) })}
      />
    </div>
    <div class="flat-row">
      <span class="k">Entrée source (s)</span>
      <input
        class="text-input mono"
        style="height:24px;"
        type="number"
        step="0.05"
        min="0"
        disabled={selectedTrackLocked}
        value={(selectedAudio.source_in_us / 1_000_000).toFixed(2)}
        onchange={(e) =>
          updateExtended({ sourceInUs: Math.max(0, Math.round(Number(e.currentTarget.value) * 1_000_000)) })}
      />
    </div>
    {#if selectedAudio.narration_text !== undefined}
      <div class="flat-section-title">Texte de narration</div>
      <textarea
        class="text-area"
        rows="2"
        disabled={selectedTrackLocked}
        value={selectedAudio.narration_text}
        onchange={(e) => updateExtended({ narrationText: e.currentTarget.value })}
      ></textarea>
    {/if}
  {/if}
{/if}

<style>
  .insp-pills {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: 4px;
  }
  .insp-hint {
    font-size: 10.5px;
    color: var(--text-muted);
    padding: 2px 0 4px;
  }
</style>
