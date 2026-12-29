<script lang="ts">
  import { bridge } from '../../../lib/ipc';
  import { studio } from '../../../lib/studio.svelte';
  import { motionWorkspace } from '../../../lib/motionWorkspace.svelte';
  import { fetchNativeAudioPeaks } from '../audio/audioWaveformFast';
  import {
    motionCraftLive,
    type LiveSceneLayerInfo,
  } from '../../../lib/studio/motionCraftLive.svelte';

  const comp = $derived(studio.activeComp);
  const clipId = $derived(
    motionCraftLive.focusedLiveSceneClipId ??
      motionWorkspace.activeLiveSceneClipId ??
      motionCraftLive.clipId,
  );
  const vclip = $derived(
    comp && clipId ? (comp.video_clips.find((v) => v.clip_id === clipId) ?? null) : null,
  );
  const clipStartUs = $derived(vclip?.start_us ?? 0);
  const clipDurUs = $derived(Math.max(500_000, vclip?.duration_us ?? 3_000_000));
  const clipDurSec = $derived(clipDurUs / 1_000_000);
  const sourceInSec = $derived(
    motionCraftLive.clipId === clipId
      ? Math.max(0, motionCraftLive.sourceInSec)
      : Math.max(0, (vclip?.source_in_us ?? 0) / 1_000_000),
  );
  const sceneDurSec = $derived(
    Math.max(
      clipDurSec,
      sourceInSec + clipDurSec,
      motionCraftLive.clipId === clipId ? motionCraftLive.sceneDurationSec : clipDurSec,
    ),
  );
  const localTimeSec = $derived(
    Math.max(0, Math.min(clipDurSec, (studio.playheadUs - clipStartUs) / 1_000_000)),
  );
  const playheadPct = $derived((localTimeSec / Math.max(0.1, clipDurSec)) * 100);
  const layers = $derived(motionCraftLive.layers);
  const selectedElementId = $derived(motionCraftLive.selectedElementId);
  const hoveredElementId = $derived(motionCraftLive.hoveredElementId);

  let loopScene = $state(true);
  let voicePeaks = $state<number[]>([]);
  let voiceLabel = $state<string>('');
  let trackLaneEl = $state<HTMLElement | null>(null);
  let lastVoiceKey = '';

  interface WavHeaderInfo {
    sampleRate: number;
    channels: number;
    bitsPerSample: number;
    blockAlign: number;
    dataOffset: number;
    dataSize: number;
  }
  const wavHeaderCache = new Map<string, WavHeaderInfo | null>();

  function readAscii(view: DataView, offset: number): string {
    return String.fromCharCode(
      view.getUint8(offset),
      view.getUint8(offset + 1),
      view.getUint8(offset + 2),
      view.getUint8(offset + 3),
    );
  }

  function parseWavHeader(buf: ArrayBuffer): WavHeaderInfo | null {
    if (buf.byteLength < 44) return null;
    const view = new DataView(buf);
    if (readAscii(view, 0) !== 'RIFF' || readAscii(view, 8) !== 'WAVE') return null;
    let offset = 12;
    let format = 0;
    let channels = 0;
    let sampleRate = 0;
    let blockAlign = 0;
    let bitsPerSample = 0;
    let dataOffset = -1;
    let dataSize = 0;
    while (offset + 8 <= view.byteLength) {
      const tag = readAscii(view, offset);
      const size = view.getUint32(offset + 4, true);
      const start = offset + 8;
      if (tag === 'fmt ' && size >= 16 && start + 16 <= view.byteLength) {
        format = view.getUint16(start, true);
        channels = view.getUint16(start + 2, true);
        sampleRate = view.getUint32(start + 4, true);
        blockAlign = view.getUint16(start + 12, true);
        bitsPerSample = view.getUint16(start + 14, true);
      } else if (tag === 'data') {
        dataOffset = start;
        dataSize = size;
        break;
      }
      offset = start + size + (size & 1);
    }
    if (format !== 1 || bitsPerSample !== 16 || channels < 1 || sampleRate < 1 || dataOffset < 0) {
      return null;
    }
    return { sampleRate, channels, bitsPerSample, blockAlign: blockAlign || channels * 2, dataOffset, dataSize };
  }

  async function extractWavSlicePeaks(
    localPath: string,
    srcStartSec: number,
    srcDurSec: number,
    bins = 120,
  ): Promise<number[] | null> {
    if (!localPath.toLowerCase().endsWith('.wav')) return null;
    const url = bridge.mediaUrl(localPath);
    if (!url) return null;

    let info = wavHeaderCache.get(localPath);
    if (info === undefined) {
      try {
        const hdrRes = await fetch(url, { headers: { Range: 'bytes=0-16383' } });
        if (!hdrRes.ok) {
          wavHeaderCache.set(localPath, null);
          return null;
        }
        info = parseWavHeader(await hdrRes.arrayBuffer());
        wavHeaderCache.set(localPath, info);
      } catch {
        wavHeaderCache.set(localPath, null);
        return null;
      }
    }
    if (!info) return null;

    const bytesPerSec = info.sampleRate * info.blockAlign;
    const startByte = Math.max(0, Math.floor(srcStartSec * bytesPerSec / info.blockAlign) * info.blockAlign);
    const lenBytes = Math.min(
      info.dataSize - startByte,
      Math.max(info.blockAlign * bins, Math.ceil(srcDurSec * bytesPerSec / info.blockAlign) * info.blockAlign),
    );
    if (lenBytes <= 0) return null;

    const rangeStart = info.dataOffset + startByte;
    const rangeEnd = rangeStart + lenBytes - 1;
    try {
      const res = await fetch(url, { headers: { Range: `bytes=${rangeStart}-${rangeEnd}` } });
      if (!res.ok) return null;
      const buf = await res.arrayBuffer();
      const pcmStart = res.status === 206 ? 0 : Math.min(buf.byteLength, rangeStart);
      const pcmLen = Math.min(buf.byteLength - pcmStart, lenBytes);
      if (pcmLen < info.blockAlign) return null;

      const view = new DataView(buf, pcmStart, pcmLen);
      const totalFrames = Math.floor(pcmLen / info.blockAlign);
      const framesPerBin = Math.max(1, Math.floor(totalFrames / bins));
      const raw: number[] = [];
      let maxVal = 0.01;
      for (let b = 0; b < bins; b += 1) {
        const fStart = Math.min(totalFrames - 1, b * framesPerBin);
        const fEnd = Math.min(totalFrames, fStart + framesPerBin);
        const step = Math.max(1, Math.floor((fEnd - fStart) / 64));
        let peak = 0;
        for (let f = fStart; f < fEnd; f += step) {
          const bytePos = f * info.blockAlign;
          if (bytePos + 2 <= view.byteLength) {
            const amp = Math.abs(view.getInt16(bytePos, true)) / 32768;
            if (amp > peak) peak = amp;
          }
        }
        raw.push(peak);
        if (peak > maxVal) maxVal = peak;
      }
      return raw.map((v) => Math.max(0.06, Math.min(1, v / maxVal)));
    } catch {
      return null;
    }
  }

  $effect(() => {
    if (!loopScene || !studio.playing || !vclip) return;
    if (studio.playheadUs >= clipStartUs + clipDurUs - 20_000) {
      studio.seek(clipStartUs);
    }
  });

  $effect(() => {
    const c = comp;
    const vc = vclip;
    if (!c || !vc) {
      voicePeaks = [];
      voiceLabel = '';
      return;
    }
    const winStart = vc.start_us;
    const winEnd = vc.start_us + vc.duration_us;
    const voClip =
      c.audio_clips.find(
        (a) =>
          String(a.kind).toLowerCase() === 'voiceover' &&
          a.start_us < winEnd &&
          a.start_us + a.duration_us > winStart,
      ) ??
      c.audio_clips.find((a) => a.start_us < winEnd && a.start_us + a.duration_us > winStart) ??
      null;
    if (!voClip) {
      voicePeaks = [];
      voiceLabel = 'Aucune voix off sur ce créneau';
      lastVoiceKey = '';
      return;
    }
    const asset = c.assets.find((a) => a.asset_id === voClip.asset_id);
    if (!asset?.path) {
      voicePeaks = [];
      voiceLabel = 'Voix off';
      return;
    }
    voiceLabel = asset.name || 'Voix off';
    const key = `${asset.path}::${winStart}::${winEnd}::${voClip.start_us}`;
    if (key === lastVoiceKey) return;
    lastVoiceKey = key;

    const totalAssetDurUs = Math.max(asset.duration_us || voClip.duration_us, 1_000_000);
    const srcStartSec = Math.max(0, (voClip.source_in_us + (winStart - voClip.start_us)) / 1_000_000);
    const srcDurSec = Math.max(0.2, (winEnd - winStart) / 1_000_000);

    void (async () => {
      // 1. Tranche WAV haute résolution (120 barres calées à la syllabe, < 300 Ko)
      const crisp = await extractWavSlicePeaks(asset.path, srcStartSec, srcDurSec, 120);
      if (lastVoiceKey !== key) return;
      if (crisp && crisp.length > 0) {
        voicePeaks = crisp;
        return;
      }
      // 2. Repli natif Rust `studio.audio.peaks` (buckets <= 512) pour MP3/M4A/Opus
      const all = await fetchNativeAudioPeaks(asset.path, 512, totalAssetDurUs);
      if (lastVoiceKey !== key) return;
      if (!all || all.length === 0) {
        voicePeaks = [];
        return;
      }
      const outCount = 120;
      const sliced: number[] = [];
      for (let i = 0; i < outCount; i += 1) {
        const tTimelineUs = winStart + ((i + 0.5) / outCount) * (winEnd - winStart);
        const tSourceUs = voClip.source_in_us + (tTimelineUs - voClip.start_us);
        if (tSourceUs < 0 || tSourceUs > totalAssetDurUs) {
          sliced.push(0.05);
        } else {
          const pos = (tSourceUs / totalAssetDurUs) * (all.length - 1);
          const i0 = Math.floor(pos);
          const i1 = Math.min(all.length - 1, i0 + 1);
          const f = pos - i0;
          const v = all[i0] * (1 - f) + all[i1] * f;
          sliced.push(Math.max(0.06, Math.min(1, v)));
        }
      }
      voicePeaks = sliced;
    })();
  });

  const sfxMarkers = $derived.by(() => {
    if (!comp || !vclip) return [];
    const winStart = vclip.start_us;
    const winEnd = vclip.start_us + vclip.duration_us;
    return comp.audio_clips
      .filter(
        (a) =>
          String(a.kind).toLowerCase() === 'effect' &&
          a.start_us >= winStart - 50_000 &&
          a.start_us <= winEnd,
      )
      .map((a) => {
        const asset = comp.assets.find((as) => as.asset_id === a.asset_id);
        const relSec = Math.max(0, Math.min(clipDurSec, (a.start_us - winStart) / 1_000_000));
        return {
          id: a.clip_id,
          label: asset?.name?.replace(/\.wav$/i, '') ?? 'SFX',
          relSec,
          pct: (relSec / Math.max(0.1, clipDurSec)) * 100,
        };
      });
  });

  const rulerTicks = $derived.by(() => {
    const step = clipDurSec <= 4 ? 0.5 : clipDurSec <= 10 ? 1.0 : 2.0;
    const out: Array<{ sec: number; labelSec: number; pct: number }> = [];
    for (let t = 0; t <= clipDurSec + 0.001; t += step) {
      const clamped = Math.min(t, clipDurSec);
      out.push({
        sec: Number(clamped.toFixed(2)),
        labelSec: Number((sourceInSec + clamped).toFixed(2)),
        pct: (clamped / clipDurSec) * 100,
      });
    }
    return out;
  });

  function seekFromClientX(clientX: number): void {
    if (!trackLaneEl || !vclip) return;
    const r = trackLaneEl.getBoundingClientRect();
    const ratio = Math.max(0, Math.min(1, (clientX - r.left) / Math.max(1, r.width)));
    studio.seek(clipStartUs + Math.round(ratio * clipDurUs));
  }

  function startRulerScrub(e: PointerEvent): void {
    if (e.button !== 0) return;
    e.preventDefault();
    seekFromClientX(e.clientX);
    const onMove = (me: PointerEvent) => seekFromClientX(me.clientX);
    const onUp = () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      window.removeEventListener('pointercancel', onUp);
    };
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
    window.addEventListener('pointercancel', onUp);
  }

  function startBarDrag(
    e: PointerEvent,
    layer: LiveSceneLayerInfo,
    mode: 'move' | 'trim_left' | 'trim_right',
  ): void {
    if (e.button !== 0 || layer.locked || !trackLaneEl) return;
    e.preventDefault();
    e.stopPropagation();
    motionCraftLive.selectElement(layer.id);
    const laneW = Math.max(80, trackLaneEl.getBoundingClientRect().width);
    const startX = e.clientX;
    const origStart = layer.startSec;
    const origDur = layer.durationSec;
    const maxSceneEnd = sceneDurSec;

    const onMove = (me: PointerEvent) => {
      const deltaSec = ((me.clientX - startX) / laneW) * clipDurSec;
      const snap = (v: number) => Math.round(v * 20) / 20;
      let nextStart = origStart;
      let nextDur = origDur;
      if (mode === 'move') {
        nextStart = Math.max(0, Math.min(Math.max(0, maxSceneEnd - origDur), snap(origStart + deltaSec)));
      } else if (mode === 'trim_left') {
        const end = origStart + origDur;
        nextStart = Math.max(0, Math.min(end - 0.15, snap(origStart + deltaSec)));
        nextDur = Math.max(0.15, Number((end - nextStart).toFixed(2)));
      } else {
        nextDur = Math.max(0.15, Math.min(Math.max(0.15, maxSceneEnd - origStart), snap(origDur + deltaSec)));
      }
      motionCraftLive.patchElementOverride(layer.id, { startSec: nextStart, durationSec: nextDur });
    };
    const onUp = () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      window.removeEventListener('pointercancel', onUp);
    };
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
    window.addEventListener('pointercancel', onUp);
  }
</script>

<div class="ls-tl-shell">
  <div class="ls-tl-toolbar">
    <div class="ls-tl-left">
      <button type="button" class="btn xs primary" onclick={() => studio.togglePlay()}>
        {studio.playing ? '❚❚ Pause' : '▶ Lire'}
      </button>
      <span class="mono ls-tl-tc">
        {(sourceInSec + localTimeSec).toFixed(2)}s / {(sourceInSec + clipDurSec).toFixed(2)}s
      </span>
      {#if sourceInSec > 0.01}
        <span class="ls-split-pill mono" title="Extrait coupé de la scène d'origine (Ctrl+B)">
          Fenêtre {sourceInSec.toFixed(2)}–{(sourceInSec + clipDurSec).toFixed(2)}s
        </span>
      {/if}
      <label class="ls-loop-toggle">
        <input type="checkbox" bind:checked={loopScene} />
        <span>Boucler la scène</span>
      </label>
    </div>
    <span class="ls-tl-hint">
      Glisse le centre ou les bords des barres pour caler chaque élément sur la voix off
    </span>
  </div>

  <div class="ls-tl-body">
    <div class="ls-tl-row ls-ruler-row">
      <div class="ls-row-head">Temps</div>
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="ls-row-lane ls-ruler-lane" bind:this={trackLaneEl} onpointerdown={startRulerScrub}>
        {#each rulerTicks as tk (tk.sec)}
          <span class="ls-tick mono" style="left:{tk.pct}%;">{tk.labelSec}s</span>
        {/each}
        {#each sfxMarkers as sfx (sfx.id)}
          <span class="ls-sfx-pin" style="left:{sfx.pct}%;" title={`SFX : ${sfx.label} (${sfx.relSec.toFixed(2)}s)`}>◆</span>
        {/each}
        <div class="ls-playhead-cap" style="left:{playheadPct}%;"></div>
      </div>
    </div>

    <div class="ls-tl-row ls-voice-row">
      <div class="ls-row-head" title={voiceLabel}>
        <span class="ls-voice-tag">Voix off</span>
      </div>
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="ls-row-lane ls-voice-lane" onpointerdown={startRulerScrub}>
        {#if voicePeaks.length > 0}
          <div class="ls-wave-bars">
            {#each voicePeaks as pk, idx (idx)}
              <span class="ls-wave-bar" style="height:{Math.max(10, Math.round(pk * 100))}%;"></span>
            {/each}
          </div>
        {:else}
          <span class="ls-voice-empty">{voiceLabel || 'Voix off'}</span>
        {/if}
        <div class="ls-playhead-line" style="left:{playheadPct}%;"></div>
      </div>
    </div>

    <div class="ls-tl-tracks-scroll">
      {#each layers as layer (layer.id)}
        {@const relStart = layer.startSec - sourceInSec}
        {@const relEnd = layer.startSec + layer.durationSec - sourceInSec}
        {@const outOfWindow = relEnd <= 0.02 || relStart >= clipDurSec - 0.02}
        {@const visStart = Math.max(0, Math.min(clipDurSec, relStart))}
        {@const visEnd = Math.max(visStart, Math.min(clipDurSec, relEnd))}
        {@const leftPct = (visStart / clipDurSec) * 100}
        {@const widthPct = outOfWindow ? 0 : Math.max(4, ((visEnd - visStart) / clipDurSec) * 100)}
        {@const endSec = Math.min(sceneDurSec, layer.startSec + layer.durationSec)}
        {@const isSel = selectedElementId === layer.id}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          class="ls-tl-row"
          class:is-selected={isSel}
          class:is-hovered={hoveredElementId === layer.id}
          onpointerenter={() => motionCraftLive.hoverElement(layer.id)}
          onpointerleave={() => motionCraftLive.hoverElement(null)}
        >
          <button
            type="button"
            class="ls-row-head ls-row-head-btn"
            class:is-hidden={layer.hidden || outOfWindow}
            onclick={() => motionCraftLive.selectElement(layer.id)}
            title={layer.label}
          >
            <span class="ls-head-label">{layer.label}</span>
          </button>
          <div class="ls-row-lane">
            {#if !outOfWindow}
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <div
                class="ls-el-bar"
                class:is-selected={isSel}
                class:is-hidden={layer.hidden}
                class:is-locked={layer.locked}
                style="left:{leftPct}%; width:{widthPct}%;"
                onpointerdown={(e) => startBarDrag(e, layer, 'move')}
              >
                <div class="ls-trim-handle left" onpointerdown={(e) => startBarDrag(e, layer, 'trim_left')}></div>
                <span class="ls-bar-label">{layer.label}</span>
                <span class="ls-bar-time mono">{layer.startSec.toFixed(2)}–{endSec.toFixed(2)}s</span>
                <div class="ls-trim-handle right" onpointerdown={(e) => startBarDrag(e, layer, 'trim_right')}></div>
              </div>
            {:else}
              <span class="ls-out-hint mono">Hors fenêtre ({layer.startSec.toFixed(2)}–{endSec.toFixed(2)}s)</span>
            {/if}
            <div class="ls-playhead-line" style="left:{playheadPct}%;"></div>
          </div>
        </div>
      {/each}
    </div>
  </div>
</div>

<style>
  .ls-tl-shell { display: flex; flex-direction: column; height: 100%; min-height: 0; background: var(--bg-panel); border-radius: var(--radius-panel); overflow: hidden; }
  .ls-tl-toolbar { display: flex; align-items: center; justify-content: space-between; gap: 10px; padding: 5px 10px; background: var(--bg-surface); border-bottom: 1px solid var(--separator); font-size: 11px; }
  .ls-tl-left { display: inline-flex; align-items: center; gap: 10px; }
  .ls-tl-tc { font-size: 11px; color: var(--text-primary); font-weight: 700; }
  .ls-split-pill { font-size: 10px; padding: 1px 6px; border-radius: var(--radius-pill); background: var(--accent-soft); color: var(--accent); border: 1px solid var(--accent-stroke); }
  .ls-loop-toggle { display: inline-flex; align-items: center; gap: 5px; color: var(--text-muted); font-size: 11px; cursor: pointer; }
  .ls-tl-hint { font-size: 10.5px; color: var(--text-muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .ls-tl-body { flex: 1 1 0; min-height: 0; display: flex; flex-direction: column; }
  .ls-tl-tracks-scroll { flex: 1 1 0; min-height: 0; overflow-y: auto; }
  .ls-tl-row { display: flex; align-items: stretch; height: 28px; border-bottom: 1px solid var(--separator); }
  .ls-tl-row.is-hovered { background: var(--bg-hover); }
  .ls-tl-row.is-selected { background: var(--accent-soft); }
  .ls-ruler-row { height: 24px; background: var(--bg-surface); }
  .ls-voice-row { height: 42px; background: var(--bg-app); }
  .ls-row-head { width: 170px; flex: 0 0 170px; padding: 0 8px; display: flex; align-items: center; font-size: 10.5px; color: var(--text-muted); border-right: 1px solid var(--separator); overflow: hidden; }
  .ls-row-head-btn { border: none; background: transparent; text-align: left; cursor: pointer; color: var(--text-primary); }
  .ls-row-head-btn.is-hidden { opacity: 0.45; }
  .ls-head-label { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ls-voice-tag { color: var(--accent); font-weight: 700; }
  .ls-row-lane { flex: 1 1 0; position: relative; overflow: hidden; }
  .ls-ruler-lane, .ls-voice-lane { cursor: ew-resize; }
  .ls-tick { position: absolute; top: 4px; transform: translateX(-50%); font-size: 9.5px; color: var(--text-muted); pointer-events: none; }
  .ls-sfx-pin { position: absolute; bottom: 2px; transform: translateX(-50%); font-size: 10px; color: var(--warning); pointer-events: auto; }
  .ls-wave-bars { position: absolute; inset: 4px 2px; display: flex; align-items: center; gap: 1px; pointer-events: none; }
  .ls-wave-bar { flex: 1 1 0; background: var(--accent); opacity: 0.72; border-radius: 1px; }
  .ls-voice-empty { position: absolute; left: 10px; top: 50%; transform: translateY(-50%); font-size: 10px; color: var(--text-muted); pointer-events: none; }
  .ls-out-hint { position: absolute; left: 10px; top: 50%; transform: translateY(-50%); font-size: 10px; color: var(--text-muted); font-style: italic; pointer-events: none; }
  .ls-el-bar { position: absolute; top: 3px; bottom: 3px; border-radius: 5px; background: var(--bg-surface); border: 1.5px solid var(--accent); display: flex; align-items: center; justify-content: space-between; padding: 0 11px; gap: 6px; cursor: grab; user-select: none; overflow: hidden; }
  .ls-el-bar.is-selected { background: var(--accent-soft); }
  .ls-el-bar.is-hidden { opacity: 0.38; }
  .ls-el-bar.is-locked { cursor: not-allowed; border-style: dashed; }
  .ls-bar-label { font-size: 10.5px; font-weight: 600; color: var(--text-primary); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ls-bar-time { font-size: 9.5px; color: var(--text-muted); flex-shrink: 0; }
  .ls-trim-handle { position: absolute; top: 0; bottom: 0; width: 9px; cursor: ew-resize; background: transparent; }
  .ls-trim-handle:hover { background: var(--accent); opacity: 0.45; }
  .ls-trim-handle.left { left: 0; }
  .ls-trim-handle.right { right: 0; }
  .ls-playhead-cap { position: absolute; top: 0; bottom: 0; width: 2px; background: var(--danger); pointer-events: none; }
  .ls-playhead-line { position: absolute; top: 0; bottom: 0; width: 1.5px; background: var(--danger); pointer-events: none; z-index: 4; }
</style>
