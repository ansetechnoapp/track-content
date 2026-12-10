<script lang="ts">
  import { onDestroy } from 'svelte';
  import { app } from '../../../lib/state.svelte';
  import { motionWorkspace } from '../../../lib/motionWorkspace.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import {
    CAMERA_25D_PRESETS,
    parseAndCheckMotionScenePatch,
  } from './motionSuperpowersHelpers';

  const comp = $derived(studio.activeComp);
  const audioClips = $derived(comp?.audio_clips ?? []);
  const visualTracks = $derived(
    (comp?.tracks ?? []).filter(
      (t) => !(comp?.audio_clips ?? []).some((a) => a.track_id === t.track_id),
    ),
  );
  const targetClipId = $derived(
    motionWorkspace.selectedGroupId ?? studio.selectedClipId ?? null,
  );
  const targetLabel = $derived.by(() => {
    if (motionWorkspace.selectedGroupId) {
      const g = (comp?.transform_groups ?? []).find(
        (x) => x.group_id === motionWorkspace.selectedGroupId,
      );
      return g ? `Groupe : ${g.name}` : motionWorkspace.selectedGroupId;
    }
    return studio.selectedClip?.label ?? 'Aucun calque sélectionné';
  });

  function formatDepthTrackLabel(rawName: string): string {
    const trimmed = rawName.trim();
    const cleaned = trimmed.replace(/^!?\s*template\//i, '');
    return cleaned || trimmed;
  }

  // 1. Audio-Réactivité
  let selectedAudioClipId = $state<string>('');
  let audioProp = $state<
    'ScaleXY' | 'ScaleX' | 'ScaleY' | 'PositionY' | 'PositionX' | 'RotationDegrees' | 'Opacity'
  >('ScaleXY');
  let audioAmplitude = $state<number>(0.25);
  let audioThreshold = $state<number>(0.15);
  let audioSmoothing = $state<number>(0.65);
  let audioStepFrames = $state<number>(2);
  let audioStatus = $state<string>('');
  let audioBusy = $state<boolean>(false);

  function audioClipLabel(ac: (typeof audioClips)[number]): string {
    const assetName = comp?.assets.find((a) => a.asset_id === ac.asset_id)?.name?.trim();
    if (assetName) return assetName;
    const narr = ac.narration_text?.trim();
    if (narr) return narr;
    return ac.clip_id;
  }

  $effect(() => {
    if (audioClips.length === 0) {
      selectedAudioClipId = '';
    } else if (!audioClips.some((c) => c.clip_id === selectedAudioClipId)) {
      selectedAudioClipId = audioClips[0].clip_id;
    }
  });

  async function runBakeAudioReactive(): Promise<void> {
    if (!targetClipId || !selectedAudioClipId) return;
    audioBusy = true;
    audioStatus = '';
    try {
      const res = await motionWorkspace.bakeAudioReactive({
        targetClipId,
        audioClipId: selectedAudioClipId,
        property: audioProp,
        amplitude: audioAmplitude,
        threshold: audioThreshold,
        smoothing: audioSmoothing,
        stepFrames: audioStepFrames,
        replaceExisting: true,
      });
      const count = typeof res?.generatedKeyframesCount === 'number' ? res.generatedKeyframesCount : 0;
      audioStatus = `${count} clés générées sur ${audioProp}.`;
      app.notify('success', audioStatus);
    } catch (err) {
      audioStatus = err instanceof Error ? err.message : String(err);
      app.notify('error', audioStatus);
    } finally {
      audioBusy = false;
    }
  }

  // 2. Caméra 2.5D
  let panX = $state<number>(-60);
  let panY = $state<number>(0);
  let zoom = $state<number>(1.08);
  let tiltDeg = $state<number>(0);
  let durationSec = $state<number>(3);
  let easing = $state<'linear' | 'ease' | 'ease_out_expo'>('ease');
  let livePreview = $state<boolean>(false);
  let camStatus = $state<string>('');
  let camBusy = $state<boolean>(false);

  function syncLiveCamera(): void {
    if (!livePreview) {
      motionWorkspace.liveCamera25d = null;
      return;
    }
    motionWorkspace.liveCamera25d = {
      enabled: true,
      panX,
      panY,
      zoom,
      tiltDeg,
      trackDepths: { ...$state.snapshot(motionWorkspace.trackDepthZ) },
    };
  }

  $effect(() => {
    void panX;
    void panY;
    void zoom;
    void tiltDeg;
    void livePreview;
    void motionWorkspace.trackDepthZ;
    syncLiveCamera();
  });

  onDestroy(() => {
    motionWorkspace.liveCamera25d = null;
  });

  function applyPreset(p: (typeof CAMERA_25D_PRESETS)[number]): void {
    panX = p.panX;
    panY = p.panY;
    zoom = p.zoom;
    tiltDeg = p.tiltDeg;
  }

  function resetCamera(): void {
    panX = 0;
    panY = 0;
    zoom = 1;
    tiltDeg = 0;
    livePreview = false;
    motionWorkspace.liveCamera25d = null;
    camStatus = '';
  }

  async function commitCamera25d(): Promise<void> {
    camBusy = true;
    camStatus = '';
    try {
      const res = await motionWorkspace.applyCamera25d({
        startUs: Math.max(0, Math.round(studio.playheadUs)),
        durationUs: Math.max(100_000, Math.round(durationSec * 1_000_000)),
        panX,
        panY,
        zoom,
        tiltDeg,
        easing,
        trackDepths: { ...$state.snapshot(motionWorkspace.trackDepthZ) },
      });
      livePreview = false;
      const affected = typeof res?.affectedClips === 'number' ? res.affectedClips : 0;
      camStatus = `Caméra 2.5D appliquée sur ${affected} calque(s).`;
      app.notify('success', camStatus);
    } catch (err) {
      camStatus = err instanceof Error ? err.message : String(err);
      app.notify('error', camStatus);
    } finally {
      camBusy = false;
    }
  }

  // 3. Co-édition JSON Agent-First
  let jsonText = $state<string>('');
  let jsonStatus = $state<string>('');
  let jsonBusy = $state<boolean>(false);

  async function handleExportJson(): Promise<void> {
    jsonBusy = true;
    jsonStatus = '';
    try {
      const scene = await motionWorkspace.exportMotionSceneJson();
      jsonText = JSON.stringify(scene, null, 2);
      if (typeof navigator !== 'undefined' && navigator.clipboard?.writeText) {
        void navigator.clipboard.writeText(jsonText).catch(() => {});
      }
      jsonStatus = 'Scène exportée (motion-scene-patch.v1).';
      app.notify('success', jsonStatus);
    } catch (err) {
      jsonStatus = err instanceof Error ? err.message : String(err);
      app.notify('error', jsonStatus);
    } finally {
      jsonBusy = false;
    }
  }

  async function handleApplyJson(): Promise<void> {
    const check = parseAndCheckMotionScenePatch(jsonText);
    if (!check.ok) {
      jsonStatus = check.error;
      return;
    }
    jsonBusy = true;
    jsonStatus = '';
    try {
      const res = await motionWorkspace.applyMotionSceneJson(check.patch);
      const s = res?.appliedSummary as Record<string, number> | undefined;
      jsonStatus = s
        ? `Appliqué : ${s.graphicsApplied ?? 0} gfx, ${s.masksApplied ?? 0} masques, ${s.groupsApplied ?? 0} groupes, ${s.keyframesBatchesApplied ?? 0} lots clés.`
        : 'Patch JSON appliqué.';
      app.notify('success', jsonStatus);
    } catch (err) {
      jsonStatus = err instanceof Error ? err.message : String(err);
      app.notify('error', jsonStatus);
    } finally {
      jsonBusy = false;
    }
  }
</script>

<div class="motion-superpowers-stack">
  <section class="motion-card">
    <div class="motion-card-title">Audio-Réactivité (peak_profile)</div>
    <div class="motion-muted" style="font-size:11px; margin-bottom:6px;">Cible : {targetLabel}</div>
    {#if audioClips.length === 0}
      <div class="motion-muted" style="font-size:11px;">Ajoutez un clip audio à la composition pour activer l'audio-réactivité.</div>
    {:else}
      <div class="motion-form-grid">
        <label>
          <span>Audio</span>
          <select class="motion-input" bind:value={selectedAudioClipId}>
            {#each audioClips as ac (ac.clip_id)}
              <option value={ac.clip_id}>{audioClipLabel(ac)}</option>
            {/each}
          </select>
        </label>
        <label>
          <span>Propriété</span>
          <select class="motion-input" bind:value={audioProp}>
            <option value="ScaleXY">ScaleXY</option>
            <option value="ScaleX">ScaleX</option>
            <option value="ScaleY">ScaleY</option>
            <option value="PositionY">PositionY</option>
            <option value="PositionX">PositionX</option>
            <option value="RotationDegrees">RotationDegrees</option>
            <option value="Opacity">Opacity</option>
          </select>
        </label>
        <label>
          <span>Amplitude</span>
          <input class="motion-input" type="number" step="0.05" bind:value={audioAmplitude} />
        </label>
        <label>
          <span>Seuil (0..0.95)</span>
          <input class="motion-input" type="number" min="0" max="0.95" step="0.05" bind:value={audioThreshold} />
        </label>
        <label>
          <span>Lissage (0..0.95)</span>
          <input class="motion-input" type="number" min="0" max="0.95" step="0.05" bind:value={audioSmoothing} />
        </label>
        <label>
          <span>Pas (img)</span>
          <input class="motion-input" type="number" min="1" max="30" step="1" bind:value={audioStepFrames} />
        </label>
      </div>
      <button
        type="button"
        class="motion-primary-btn"
        disabled={!targetClipId || !selectedAudioClipId || audioBusy}
        onclick={runBakeAudioReactive}
      >
        {audioBusy ? 'Génération…' : 'Générer les clés audio-réactives'}
      </button>
      {#if audioStatus}
        <div class="motion-status-note">{audioStatus}</div>
      {/if}
    {/if}
  </section>

  <section class="motion-card">
    <div class="motion-card-title">Caméra 2.5D virtuelle & Parallaxe</div>
    <div class="motion-preset-row">
      {#each CAMERA_25D_PRESETS as p (p.id)}
        <button type="button" class="motion-mini-btn" onclick={() => applyPreset(p)}>
          {p.label}
        </button>
      {/each}
    </div>
    <div class="motion-form-grid">
      <label>
        <span>Pan X ({panX})</span>
        <input type="range" min="-400" max="400" step="5" bind:value={panX} />
      </label>
      <label>
        <span>Pan Y ({panY})</span>
        <input type="range" min="-400" max="400" step="5" bind:value={panY} />
      </label>
      <label>
        <span>Zoom ({zoom.toFixed(2)}×)</span>
        <input type="range" min="0.6" max="2.0" step="0.02" bind:value={zoom} />
      </label>
      <label>
        <span>Inclinaison ({tiltDeg.toFixed(1)}°)</span>
        <input type="range" min="-15" max="15" step="0.5" bind:value={tiltDeg} />
      </label>
      <label>
        <span>Durée (s)</span>
        <input class="motion-input" type="number" min="0.2" max="60" step="0.5" bind:value={durationSec} />
      </label>
      <label>
        <span>Easing</span>
        <select class="motion-input" bind:value={easing}>
          <option value="ease">Ease</option>
          <option value="ease_out_expo">Ease Out Expo</option>
          <option value="linear">Linear</option>
        </select>
      </label>
    </div>

    <label class="motion-toggle-row">
      <input type="checkbox" bind:checked={livePreview} />
      <span>Aperçu 2.5D en direct</span>
    </label>

    {#if visualTracks.length > 0}
      <div class="motion-depth-list">
        <div class="motion-muted" style="font-size:10.5px;">Profondeur Z (-1.0 fond .. +1.0 avant)</div>
        {#each visualTracks as tr (tr.track_id)}
          {@const zVal = motionWorkspace.trackDepthZ[tr.track_id] ?? 0}
          <div class="motion-depth-row">
            <span class="motion-depth-name" title={tr.name}>{formatDepthTrackLabel(tr.name)}</span>
            <input
              type="range"
              min="-1"
              max="1"
              step="0.1"
              value={zVal}
              oninput={(e) => {
                const v = Number((e.currentTarget as HTMLInputElement).value);
                motionWorkspace.trackDepthZ = { ...motionWorkspace.trackDepthZ, [tr.track_id]: v };
              }}
            />
            <span class="motion-depth-val">{zVal.toFixed(1)}</span>
          </div>
        {/each}
      </div>
    {/if}

    <div class="motion-btn-row">
      <button type="button" class="motion-primary-btn" disabled={camBusy} onclick={commitCamera25d}>
        {camBusy ? 'Application…' : 'Appliquer Caméra 2.5D'}
      </button>
      <button type="button" class="motion-mini-btn" onclick={resetCamera}>Réinitialiser</button>
    </div>
    {#if camStatus}
      <div class="motion-status-note">{camStatus}</div>
    {/if}
  </section>

  <section class="motion-card">
    <div class="motion-card-title">Co-édition JSON Agent-First</div>
    <div class="motion-btn-row" style="margin-bottom:6px;">
      <button type="button" class="motion-mini-btn" disabled={jsonBusy} onclick={handleExportJson}>
        Exporter JSON scène
      </button>
      <button type="button" class="motion-primary-btn" disabled={jsonBusy} onclick={handleApplyJson}>
        Appliquer patch JSON
      </button>
    </div>
    <textarea
      class="motion-json-area"
      rows="7"
      placeholder={'{"schema_version":"motion-scene-patch.v1", ...}'}
      bind:value={jsonText}
    ></textarea>
    {#if jsonStatus}
      <div class="motion-status-note">{jsonStatus}</div>
    {/if}
  </section>
</div>
