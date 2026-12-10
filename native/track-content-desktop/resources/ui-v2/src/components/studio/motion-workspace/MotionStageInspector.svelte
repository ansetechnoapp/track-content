<script lang="ts">
  import { studio } from '../../../lib/studio.svelte';
  import { motionWorkspace } from '../../../lib/motionWorkspace.svelte';
  import type {
    StageActionKind,
    StageFocusMode,
    StageLightBlendMode,
    StageSemanticRole,
    StageTextureKind,
    StageUnifiedEasing,
  } from '../../../lib/types';
  import { STAGE_LIGHT_PRESETS, evaluateStageLightAt } from './motionStageWorldsHelpers';
  import {
    STAGE_ACTION_CATALOG,
    STAGE_EASING_OPTIONS,
    STAGE_PUPPET_ACTION_KINDS,
    computeStageDofBlurPx,
    evaluateStageCameraAt,
    resolveFocusZ,
    resolveStageClipLabel,
  } from './motionStageHelpers';

  const comp = $derived(studio.activeComp);
  const selectedId = $derived(studio.selectedClipId);
  const selectedMeta = $derived(selectedId ? comp?.clip_stage_meta?.[selectedId] : undefined);
  const isTextSelected = $derived(
    Boolean(selectedId && comp?.text_clips.some((t) => t.clip_id === selectedId)),
  );
  const cam = $derived(
    comp?.stage_camera ?? {
      focus_mode: { mode: 'all_sharp' } as StageFocusMode,
      aperture: 0.45,
      unified_easing: 'smooth' as StageUnifiedEasing,
      keyframes: [],
    },
  );
  const focusZ = $derived(resolveFocusZ(comp));
  const fps = $derived((comp?.fps_num || 30) / Math.max(1, comp?.fps_den || 1));
  const currentFrame = $derived(Math.max(0, Math.round((studio.playheadUs / 1_000_000) * fps)));
  const activeWorld = $derived(comp?.stage_world ?? null);
  const selectedLight = $derived(
    comp?.stage_lights?.find((l) => l.light_id === motionWorkspace.selectedStageLightId) ?? null,
  );
  let includeDefaultLights = $state(true);
  const currentPose = $derived(evaluateStageCameraAt(cam, currentFrame));
  let poseDraft = $state({ pan_x: 0, pan_y: 0, zoom: 1, tilt_deg: 0 });
  $effect(() => {
    poseDraft = {
      pan_x: currentPose.panX,
      pan_y: currentPose.panY,
      zoom: currentPose.zoom,
      tilt_deg: currentPose.tiltDeg ?? 0,
    };
  });

  function updatePoseField(field: 'pan_x' | 'pan_y' | 'zoom' | 'tilt_deg', value: number) {
    poseDraft = { ...poseDraft, [field]: value };
    if (motionWorkspace.cameraRecordArmed) {
      void motionWorkspace.recordCameraPoseAtPlayhead(poseDraft);
    }
  }

  function applyHighlightBanner() {
    if (!selectedId) return;
    void studio.mutate('studio.composition.update_clip', {
      clipId: selectedId,
      backgroundColorHex: '#facc15',
      colorHex: '#111827',
      cornerRadiusPx: 8,
      paddingXPx: 14,
      paddingYPx: 6,
      bold: true,
    });
  }

  function applyWordPop() {
    if (!selectedId) return;
    void studio.mutate('studio.composition.update_clip', {
      clipId: selectedId,
      bold: true,
      fontSizePx: 64,
    });
    const hasScalePop = (comp?.stage_actions ?? []).some(
      (a) => a.target_clip_id === selectedId && a.kind === 'scale_pop',
    );
    if (!hasScalePop) {
      addQuickAction('scale_pop', 450_000);
    }
  }
  const selectedBlurPx = $derived(
    computeStageDofBlurPx(selectedMeta?.z_depth ?? 0, focusZ, cam.aperture),
  );

  const focusValue = $derived.by(() => {
    if (cam.focus_mode.mode === 'clip') return `clip:${cam.focus_mode.clip_id}`;
    if (cam.focus_mode.mode === 'manual_z') return 'manual_z';
    return 'all_sharp';
  });

  function onFocusChange(val: string) {
    if (val === 'all_sharp') {
      void motionWorkspace.setStageCamera({ focusMode: { mode: 'all_sharp' } });
    } else if (val === 'manual_z') {
      void motionWorkspace.setStageCamera({ focusMode: { mode: 'manual_z', z: 0 } });
    } else if (val.startsWith('clip:')) {
      void motionWorkspace.setStageCamera({ focusMode: { mode: 'clip', clip_id: val.slice(5) } });
    }
  }

  const isCharacterSelected = $derived(
    Boolean(selectedId) && (selectedMeta?.role ?? 'prop') === 'character',
  );
  const puppetCatalog = $derived(
    STAGE_ACTION_CATALOG.filter((item) => STAGE_PUPPET_ACTION_KINDS.includes(item.kind)),
  );

  $effect(() => {
    if (motionWorkspace.rigEditClipId && motionWorkspace.rigEditClipId !== selectedId) {
      motionWorkspace.rigEditClipId = null;
    }
  });

  function toggleRigEdit(): void {
    if (!selectedId) return;
    motionWorkspace.rigEditClipId =
      motionWorkspace.rigEditClipId === selectedId ? null : selectedId;
  }

  function addQuickAction(kind: StageActionKind, defaultDurationUs: number) {
    if (!selectedId) return;
    void motionWorkspace.upsertStageAction({
      targetClipId: selectedId,
      kind,
      startUs: Math.max(0, Math.round(studio.playheadUs)),
      durationUs: defaultDurationUs,
      easing: cam.unified_easing,
      intensity: 1.0,
    });
  }
</script>

<aside class="stage-inspector-panel" aria-label="Inspecteur Plateau">
  <section class="stage-card">
    <div class="stage-card-title">
      <span>Caméra &amp; Focus Optique</span>
      <span>{cam.keyframes.length} clé(s)</span>
    </div>
    <label class="stage-field">
      <span>Focus sur</span>
      <select
        class="stage-focus-select"
        value={focusValue}
        onchange={(e) => onFocusChange((e.currentTarget as HTMLSelectElement).value)}
      >
        <option value="all_sharp">Tout net</option>
        {#if comp}
          {#each [...comp.video_clips, ...comp.image_clips, ...comp.graphic_clips] as c (c.clip_id)}
            <option value={`clip:${c.clip_id}`}>{resolveStageClipLabel(comp, c.clip_id)}</option>
          {/each}
        {/if}
        <option value="manual_z">Profondeur Z manuelle</option>
      </select>
    </label>
    {#if cam.focus_mode.mode === 'manual_z'}
      <label class="stage-field">
        <span>Plan de netteté Z (-1.0 .. +1.0) : {cam.focus_mode.z.toFixed(2)}</span>
        <input
          type="range"
          min="-1"
          max="1"
          step="0.05"
          value={cam.focus_mode.z}
          onchange={(e) =>
            void motionWorkspace.setStageCamera({
              focusMode: { mode: 'manual_z', z: Number((e.currentTarget as HTMLInputElement).value) },
            })}
        />
      </label>
    {/if}
    <label class="stage-field">
      <span>Flou arrière-plan (Ouverture) : {Math.round(cam.aperture * 100)} %</span>
      <input
        type="range"
        min="0"
        max="1"
        step="0.05"
        value={cam.aperture}
        onchange={(e) =>
          void motionWorkspace.setStageCamera({
            aperture: Number((e.currentTarget as HTMLInputElement).value),
          })}
      />
    </label>
    <label class="stage-field">
      <span>Courbe caméra unifiée (1 courbe globale)</span>
      <select
        class="stage-focus-select"
        value={cam.unified_easing}
        onchange={(e) =>
          void motionWorkspace.setStageCamera({
            unifiedEasing: (e.currentTarget as HTMLSelectElement).value,
          })}
      >
        {#each STAGE_EASING_OPTIONS as opt (opt.id)}
          <option value={opt.id}>{opt.label}</option>
        {/each}
      </select>
    </label>
    <div class="stage-btn-grid">
      <label class="stage-field">
        <span>Pan X : {poseDraft.pan_x.toFixed(0)} px</span>
        <input
          type="range"
          min="-400"
          max="400"
          step="5"
          value={poseDraft.pan_x}
          oninput={(e) => updatePoseField('pan_x', Number((e.currentTarget as HTMLInputElement).value))}
        />
      </label>
      <label class="stage-field">
        <span>Pan Y : {poseDraft.pan_y.toFixed(0)} px</span>
        <input
          type="range"
          min="-250"
          max="250"
          step="5"
          value={poseDraft.pan_y}
          oninput={(e) => updatePoseField('pan_y', Number((e.currentTarget as HTMLInputElement).value))}
        />
      </label>
      <label class="stage-field">
        <span>Zoom : {poseDraft.zoom.toFixed(2)}×</span>
        <input
          type="range"
          min="0.6"
          max="2.2"
          step="0.02"
          value={poseDraft.zoom}
          oninput={(e) => updatePoseField('zoom', Number((e.currentTarget as HTMLInputElement).value))}
        />
      </label>
      <label class="stage-field">
        <span>Inclinaison : {poseDraft.tilt_deg.toFixed(1)}°</span>
        <input
          type="range"
          min="-15"
          max="15"
          step="0.5"
          value={poseDraft.tilt_deg}
          oninput={(e) => updatePoseField('tilt_deg', Number((e.currentTarget as HTMLInputElement).value))}
        />
      </label>
    </div>
    <div class="stage-btn-grid">
      <button
        type="button"
        class="stage-btn is-primary"
        onclick={() => void motionWorkspace.recordCameraPoseAtPlayhead(poseDraft)}
      >
        ● Poser clé ici
      </button>
      <button
        type="button"
        class="stage-btn"
        onclick={() => void motionWorkspace.setStageCamera({ clearKeys: true })}
      >
        Réinitialiser caméra
      </button>
    </div>
  </section>

  {#if selectedId}
    <section class="stage-card">
      <div class="stage-card-title">
        <span>Élément sélectionné</span>
        <span class="stage-role-pill">
          {selectedBlurPx < 0.4 ? 'Net' : `Flou ${selectedBlurPx.toFixed(1)} px`}
        </span>
      </div>
      {#if !isTextSelected}
        <div class="stage-btn-grid">
          {#each [['character', 'Personnage'], ['prop', 'Objet'], ['background', 'Décor']] as [role, label] (role)}
            <button
              type="button"
              class="stage-btn"
              class:is-primary={(selectedMeta?.role ?? 'prop') === role}
              onclick={() =>
                void motionWorkspace.setClipStageMeta({
                  clipId: selectedId,
                  role: role as StageSemanticRole,
                })}
            >
              {label}
            </button>
          {/each}
        </div>
      {/if}
      <label class="stage-field">
        <span>Profondeur Z (Loin -1.0 ↔ +1.0 Près) : {(selectedMeta?.z_depth ?? 0).toFixed(2)}</span>
        <input
          type="range"
          min="-1"
          max="1"
          step="0.05"
          value={selectedMeta?.z_depth ?? 0}
          onchange={(e) =>
            void motionWorkspace.setClipStageMeta({
              clipId: selectedId,
              zDepth: Number((e.currentTarget as HTMLInputElement).value),
            })}
        />
      </label>
      {#if isTextSelected}
        <label class="stage-toggle-row">
          <span>Derrière les personnages</span>
          <input
            type="checkbox"
            checked={selectedMeta?.behind_characters ?? false}
            onchange={(e) =>
              void motionWorkspace.setClipStageMeta({
                clipId: selectedId,
                behindCharacters: (e.currentTarget as HTMLInputElement).checked,
              })}
          />
        </label>
        <div class="stage-btn-grid">
          <button type="button" class="stage-btn" onclick={applyHighlightBanner}>
            Bandeau surligné
          </button>
          <button type="button" class="stage-btn" onclick={applyWordPop}>
            Word Pop
          </button>
        </div>
      {/if}
    </section>

    {#if isCharacterSelected}
      <section class="stage-card">
        <div class="stage-card-title">
          <span>Mouvement du personnage (Puppet)</span>
          {#if selectedMeta?.body_rig?.auto_fitted}
            <span class="stage-rig-badge">Calibré</span>
          {/if}
        </div>
        <div class="stage-rig-btn-row">
          <button
            type="button"
            class="stage-btn"
            onclick={() => void motionWorkspace.autoFitStageRig(selectedId)}
          >
            Ajuster au corps
          </button>
          <button
            type="button"
            class="stage-btn"
            class:is-primary={motionWorkspace.rigEditClipId === selectedId}
            onclick={toggleRigEdit}
          >
            Éditer les repères
          </button>
        </div>
        <div class="stage-btn-grid">
          {#each puppetCatalog as item (item.kind)}
            <button
              type="button"
              class="stage-btn"
              style={`--stage-accent:${item.color};`}
              onclick={() => addQuickAction(item.kind, item.defaultDurationUs)}
            >
              {item.label}
            </button>
          {/each}
        </div>
      </section>
    {/if}

    <section class="stage-card">
      <div class="stage-card-title"><span>Mouvements rapides (+ Action)</span></div>
      <div class="stage-btn-grid">
        {#each STAGE_ACTION_CATALOG.filter((item) => !STAGE_PUPPET_ACTION_KINDS.includes(item.kind)) as item (item.kind)}
          <button
            type="button"
            class="stage-btn"
            onclick={() => addQuickAction(item.kind, item.defaultDurationUs)}
          >
            {item.shortLabel}
          </button>
        {/each}
      </div>
    </section>
  {/if}

  <div class="stage-card">
    <div class="stage-card-title">Ambiance (World)</div>
    <select
      value={activeWorld?.world_id ?? ''}
      onchange={(e) => {
        const val = (e.currentTarget as HTMLSelectElement).value;
        void motionWorkspace.applyStageWorld({
          worldId: val || null,
          includeDefaultLights,
          clearLights: !val,
        });
      }}
    >
      <option value="">Aucune ambiance</option>
      {#each motionWorkspace.worldCatalog as w (w.world_id)}
        <option value={w.world_id}>{w.title}</option>
      {/each}
    </select>
    <label class="stage-check-row">
      <input type="checkbox" bind:checked={includeDefaultLights} />
      <span>Inclure les lumières par défaut</span>
    </label>
    {#if activeWorld}
      <div class="stage-field">
        <div class="stage-field-head"><span>Fusion fond</span><span>{Math.round(activeWorld.blend_with_original * 100)}%</span></div>
        <input type="range" min="0" max="1" step="0.02" value={activeWorld.blend_with_original}
          onchange={(e) => void motionWorkspace.applyStageWorld({ worldId: activeWorld.world_id, includeDefaultLights: false, overrides: { blendWithOriginal: Number((e.currentTarget as HTMLInputElement).value) } })} />
      </div>
      <div class="stage-field">
        <div class="stage-field-head"><span>Grain</span><span>{Math.round(activeWorld.grain * 100)}%</span></div>
        <input type="range" min="0" max="1" step="0.02" value={activeWorld.grain}
          onchange={(e) => void motionWorkspace.applyStageWorld({ worldId: activeWorld.world_id, includeDefaultLights: false, overrides: { grain: Number((e.currentTarget as HTMLInputElement).value) } })} />
      </div>
      <div class="stage-field">
        <div class="stage-field-head"><span>Vignettage</span><span>{Math.round(activeWorld.vignette * 100)}%</span></div>
        <input type="range" min="0" max="1" step="0.02" value={activeWorld.vignette}
          onchange={(e) => void motionWorkspace.applyStageWorld({ worldId: activeWorld.world_id, includeDefaultLights: false, overrides: { vignette: Number((e.currentTarget as HTMLInputElement).value) } })} />
      </div>
      <div class="stage-field">
        <div class="stage-field-head"><span>Chaleur</span><span>{activeWorld.warmth.toFixed(2)}</span></div>
        <input type="range" min="-1" max="1" step="0.05" value={activeWorld.warmth}
          onchange={(e) => void motionWorkspace.applyStageWorld({ worldId: activeWorld.world_id, includeDefaultLights: false, overrides: { warmth: Number((e.currentTarget as HTMLInputElement).value) } })} />
      </div>
      <div class="stage-field">
        <span>Texture</span>
        <select value={activeWorld.texture_kind}
          onchange={(e) => void motionWorkspace.applyStageWorld({ worldId: activeWorld.world_id, includeDefaultLights: false, overrides: { textureKind: (e.currentTarget as HTMLSelectElement).value as StageTextureKind } })}>
          <option value="none">Aucune</option>
          <option value="paper_grain">Grain papier</option>
          <option value="film_grain">Grain film</option>
          <option value="subtle_grid">Grille subtile</option>
          <option value="halftone">Trame halftone</option>
          <option value="scanlines">Scanlines CRT</option>
        </select>
      </div>
      <button type="button" class="stage-btn" onclick={() => void motionWorkspace.applyStageWorld({ worldId: null, clearLights: false })}>
        Retirer
      </button>
    {/if}
  </div>

  {#if selectedLight}
    {@const [lx, ly] = evaluateStageLightAt(selectedLight, currentFrame)}
    <div class="stage-card">
      <div class="stage-card-title">Lumière · {selectedLight.name}</div>
      <div class="stage-preset-row">
        {#each STAGE_LIGHT_PRESETS as p (p.id)}
          <button
            type="button"
            class="stage-btn sm"
            class:is-primary={selectedLight.preset === p.id}
            onclick={() => void motionWorkspace.upsertStageLight({
              lightId: selectedLight.light_id,
              preset: p.id,
              colorHex: p.color_hex,
              intensity: p.intensity,
              radiusPercent: p.radius_percent,
              softness: p.softness,
              blendMode: p.blend_mode,
            })}
          >
            {p.label}
          </button>
        {/each}
      </div>
      <div class="stage-field">
        <div class="stage-field-head"><span>Couleur</span><span>{selectedLight.color_hex}</span></div>
        <input type="color" value={selectedLight.color_hex}
          onchange={(e) => void motionWorkspace.upsertStageLight({ lightId: selectedLight.light_id, colorHex: (e.currentTarget as HTMLInputElement).value })} />
      </div>
      <div class="stage-field">
        <div class="stage-field-head"><span>Intensité</span><span>{Math.round(selectedLight.intensity * 100)}%</span></div>
        <input type="range" min="0" max="1.5" step="0.02" value={selectedLight.intensity}
          onchange={(e) => void motionWorkspace.upsertStageLight({ lightId: selectedLight.light_id, intensity: Number((e.currentTarget as HTMLInputElement).value) })} />
      </div>
      <div class="stage-field">
        <div class="stage-field-head"><span>Rayon</span><span>{Math.round(selectedLight.radius_percent)}%</span></div>
        <input type="range" min="8" max="120" step="1" value={selectedLight.radius_percent}
          onchange={(e) => void motionWorkspace.upsertStageLight({ lightId: selectedLight.light_id, radiusPercent: Number((e.currentTarget as HTMLInputElement).value) })} />
      </div>
      <div class="stage-field">
        <div class="stage-field-head"><span>Douceur</span><span>{Math.round(selectedLight.softness * 100)}%</span></div>
        <input type="range" min="0" max="1" step="0.02" value={selectedLight.softness}
          onchange={(e) => void motionWorkspace.upsertStageLight({ lightId: selectedLight.light_id, softness: Number((e.currentTarget as HTMLInputElement).value) })} />
      </div>
      <div class="stage-field">
        <span>Mode de fusion</span>
        <select value={selectedLight.blend_mode}
          onchange={(e) => void motionWorkspace.upsertStageLight({ lightId: selectedLight.light_id, blendMode: (e.currentTarget as HTMLSelectElement).value as StageLightBlendMode })}>
          <option value="screen">Screen</option>
          <option value="overlay">Overlay</option>
          <option value="soft_light">Soft Light</option>
          <option value="add">Add</option>
        </select>
      </div>
      <div class="stage-field">
        <span>Courbe unifiée</span>
        <select value={selectedLight.unified_easing}
          onchange={(e) => void motionWorkspace.upsertStageLight({ lightId: selectedLight.light_id, unifiedEasing: (e.currentTarget as HTMLSelectElement).value as StageUnifiedEasing })}>
          {#each STAGE_EASING_OPTIONS as opt (opt.id)}
            <option value={opt.id}>{opt.label}</option>
          {/each}
        </select>
      </div>
      <div class="stage-preset-row">
        <button type="button" class="stage-btn sm is-primary"
          onclick={() => void motionWorkspace.recordLightPoseAtPlayhead(selectedLight.light_id, lx, ly)}>
          ● Poser clé ici
        </button>
        <button type="button" class="stage-btn sm"
          onclick={() => void motionWorkspace.deleteStageLight(selectedLight.light_id)}>
          Supprimer
        </button>
      </div>
    </div>
  {/if}
</aside>
