<script lang="ts">
  import {
    audio,
    faderToGain,
    formatGainShort,
    gainToFader,
  } from '../../../lib/audio.svelte';
  import { DUCK_PRESETS, LOUDNESS_TARGET_PRESETS } from '../../../lib/audio.svelte';
  import type { AudioBusId } from '../../../lib/audioTypes';

  let duckMenuOpen = $state(false);
  let loudnessTarget = $state<'youtube' | 'podcast' | 'ebu_r128'>('youtube');

  interface StripSpec {
    id: AudioBusId;
    label: string;
    ducking?: boolean;
  }

  const STRIPS: StripSpec[] = [
    { id: 'voice', label: 'Voix' },
    { id: 'music', label: 'Musique', ducking: true },
    { id: 'effects', label: 'Effets', ducking: true },
    { id: 'master', label: 'Master' },
  ];

  const meter = $derived(audio.meter);
  const target = $derived(LOUDNESS_TARGET_PRESETS.find((item) => item.id === loudnessTarget)!);

  function gainOf(bus: AudioBusId): number {
    return audio.buses[bus];
  }

  function setFader(bus: AudioBusId, position: number): void {
    void audio.setBusGain(bus, faderToGain(position));
  }

  function resetBus(bus: AudioBusId): void {
    void audio.setBusGain(bus, 1);
  }

  function meterLevel(bus: AudioBusId): number {
    if (!meter?.available) return 0;
    const entry = meter[bus];
    if (!entry) return 0;
    const peak = Math.max(entry.peakLeft, entry.peakRight);
    return Math.min(1, Math.max(0, (20 * Math.log10(Math.max(peak, 0.0001)) + 60) / 66));
  }

  function peakHold(bus: string): number {
    return audio.meterPeaks[bus] ?? 0;
  }

  const duckActive = $derived(
    audio.ducking.music || audio.ducking.effects,
  );

  const duckLevelLabel = $derived.by(() => {
    const gain = audio.ducking.music ? audio.treatmentFor(audio.musicClips[0]?.clip_id ?? '').ducking?.target_gain : undefined;
    return gain !== undefined ? formatGainShort(gain) : '−11.0';
  });

  function loudnessWarning(value: number | null | undefined, comparator: 'max' | 'deviation'): boolean {
    if (value === null || value === undefined) return false;
    if (comparator === 'max') return value > target.maxTruePeak;
    return Math.abs(value - target.targetLufs) > 1;
  }

  function onWindowKeydown(event: KeyboardEvent): void {
    if (event.key === 'Escape' && duckMenuOpen) duckMenuOpen = false;
  }
</script>

<svelte:window
  onkeydown={onWindowKeydown}
  onclick={() => {
    if (duckMenuOpen) duckMenuOpen = false;
  }}
/>

<div class="mc-wrap">
  <div class="mc-strips" class:compact={!audio.composition}>
    {#each STRIPS as strip (strip.id)}
      {@const gain = gainOf(strip.id)}
      <div class={`strip strip-${strip.id}`}>
        <div class="strip-label">{strip.label}</div>
        <button
          type="button"
          class="strip-db mono"
          title="Double-clic pour revenir à 0.0 dB"
          ondblclick={() => resetBus(strip.id)}
        >{formatGainShort(gain)} dB</button>
        <div class="fader-zone">
          <div class="db-markers mono" aria-hidden="true">
            <span class="marker-top">+6</span>
            <span style="top: 9.09%">0</span>
            <span style="top: 27.27%">-12</span>
            <span style="top: 63.64%">-36</span>
          </div>
          <div class="vu">
            <div class="vu-fill" style={`height:${meterLevel(strip.id) * 100}%`}></div>
            <div class="vu-peak" style={`bottom:${meterLevel(strip.id) * 100}%`}></div>
            {#if peakHold(strip.id) > 0}
              <div class="vu-hold" style={`bottom:${peakHold(strip.id) * 100}%`}></div>
            {/if}
          </div>
          <input
            class="fader"
            type="range"
            min="0"
            max="1"
            step="0.001"
            aria-label={`Volume ${strip.label}`}
            value={gainToFader(gain)}
            oninput={(event) => setFader(strip.id, Number(event.currentTarget.value))}
          />
        </div>
        <div class="strip-flags">
          {#if strip.id !== 'master'}
            <button
              type="button"
              class="flag"
              class:on={audio.rowFlags?.[strip.id === 'voice' ? 'voice' : strip.id === 'music' ? 'music' : 'effects']?.muted}
              title="Couper cette piste (Muet)"
              onclick={() => {
                const key = strip.id === 'voice' ? 'voice' : strip.id === 'music' ? 'music' : 'effects';
                void audio.setTrackFlags(key, {
                  muted: !audio.rowFlags?.[key]?.muted,
                });
              }}
            >M</button>
            <button
              type="button"
              class="flag"
              class:on={audio.rowFlags?.[strip.id === 'voice' ? 'voice' : strip.id === 'music' ? 'music' : 'effects']?.solo}
              title="Solo de cette piste"
              onclick={() => {
                const key = strip.id === 'voice' ? 'voice' : strip.id === 'music' ? 'music' : 'effects';
                void audio.setTrackFlags(key, {
                  solo: !audio.rowFlags?.[key]?.solo,
                });
              }}
            >S</button>
          {:else}
            <span class="flag-spacer"></span>
          {/if}
        </div>
        <div class="strip-foot">
          {#if strip.ducking}
            {@const duckEnabled = strip.id === 'music' ? audio.ducking.music : audio.ducking.effects}
            <button
              type="button"
              class="duck-pill"
              class:on={duckEnabled}
              title="S'efface sous la voix — clic droit pour choisir le palier"
              onclick={() =>
                void audio.duckTrack(
                  strip.id === 'music' ? 'music' : 'effects',
                  !duckEnabled,
                )}
              oncontextmenu={(event) => {
                event.preventDefault();
                event.stopPropagation();
                duckMenuOpen = true;
              }}
            >{duckEnabled ? 'Duck ON' : 'Duck'}</button>
          {/if}
        </div>
      </div>
    {/each}

    {#if duckMenuOpen}
      <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
      <div class="duck-menu" role="menu" tabindex="-1" onclick={(event) => event.stopPropagation()}>
        <div class="duck-title">Atténuation sous la voix</div>
        {#each DUCK_PRESETS as preset (preset.id)}
          <button
            type="button"
            class="duck-item"
            onclick={() => {
              duckMenuOpen = false;
              void audio.duckTrack('music', true, preset.gain);
              void audio.duckTrack('effects', true, preset.gain);
            }}
          >{preset.label}</button>
        {/each}
        <button
          type="button"
          class="duck-item danger"
          onclick={() => {
            duckMenuOpen = false;
            void audio.duckTrack('music', false);
            void audio.duckTrack('effects', false);
          }}
        >Couper l’atténuation</button>
      </div>
    {/if}

    <div class="measures">
      <div class="measures-head">MESURES &amp; ÉCOUTE</div>
      <div class="target-row">
        {#each LOUDNESS_TARGET_PRESETS as preset (preset.id)}
          <button
            type="button"
            class="target-chip"
            class:active={loudnessTarget === preset.id}
            onclick={() => (loudnessTarget = preset.id)}
          >{preset.label} {preset.targetLufs}</button>
        {/each}
      </div>
      <div class="measure-grid mono">
        <span>Instantanée</span>
        <span class:warn={loudnessWarning(meter?.momentaryLufs, 'deviation')}>
          {meter?.available && meter.momentaryLufs !== null && meter.momentaryLufs !== undefined
            ? `${meter.momentaryLufs.toFixed(1)} LUFS`
            : '—'}
        </span>
        <span>Court terme</span>
        <span class:warn={loudnessWarning(meter?.shortTermLufs, 'deviation')}>
          {meter?.available && meter.shortTermLufs !== null && meter.shortTermLufs !== undefined
            ? `${meter.shortTermLufs.toFixed(1)} LUFS`
            : '—'}
        </span>
        <span>Intégrée</span>
        <span>{meter?.available && meter.integratedLufs !== null && meter.integratedLufs !== undefined
          ? `${meter.integratedLufs.toFixed(1)} LUFS`
          : '—'}</span>
        <span>Plage</span>
        <span>{meter?.available && meter.loudnessRangeLu !== null && meter.loudnessRangeLu !== undefined
          ? `${meter.loudnessRangeLu.toFixed(1)} LU`
          : '—'}</span>
        <span>Crête vraie</span>
        <span class:warn={loudnessWarning(meter?.truePeakDbtp, 'max')}>
          {meter?.available && meter.truePeakDbtp !== null && meter.truePeakDbtp !== undefined
            ? `${meter.truePeakDbtp.toFixed(1)} dBTP`
            : '—'}
        </span>
        <span>Cible</span>
        <span>{target.targetLufs} LUFS · ≤ {target.maxTruePeak} dBTP</span>
      </div>
      <div class="phase">
        <span class="muted">Phase</span>
        <div class="phase-scale">
          <div class="phase-labels mono"><span>-1</span><span>0</span><span>+1</span></div>
          <div class="phase-track">
            <div
              class="phase-dot"
              style={`left:${((meter?.available ? (meter.phaseCorrelation ?? 0) : 0) + 1) * 50}%`}
            ></div>
          </div>
        </div>
        <span class="mono">
          {meter?.available && meter.phaseCorrelation !== null && meter.phaseCorrelation !== undefined
            ? meter.phaseCorrelation.toFixed(2)
            : '—'}
        </span>
      </div>
      <div class="monitor-row">
        <button
          type="button"
          class="mono-btn"
          class:on={audio.monitor.mono}
          onclick={() => void audio.setMonitor({ mono: !audio.monitor.mono })}
        >Mono</button>
        <button
          type="button"
          class="mono-btn"
          class:on={audio.monitor.dim}
          onclick={() => void audio.setMonitor({ dim: !audio.monitor.dim })}
        >−12 dB</button>
        <label class="listen">
          <span class="muted mono">Écoute {Math.round(audio.monitor.listenLevel * 100)} %</span>
          <input
            type="range"
            min="0"
            max="1"
            step="0.01"
            value={audio.monitor.listenLevel}
            oninput={(event) =>
              void audio.setMonitor({ listenLevel: Number(event.currentTarget.value) })}
          />
        </label>
      </div>
      {#if !meter?.available}
        <div class="measure-note muted">Lance la lecture pour mesurer le mix.</div>
      {/if}
      {#if duckActive}
        <div class="measure-note muted">
          Ducking actif sur {audio.ducking.music ? 'Musique' : ''}{audio.ducking.music && audio.ducking.effects ? ' + ' : ''}{audio.ducking.effects ? 'Effets' : ''} · {duckLevelLabel} dB
        </div>
      {/if}
    </div>
  </div>
</div>

<style>
  .mc-wrap {
    position: relative;
    padding: 8px;
    font-variant-numeric: tabular-nums;
  }
  .mc-strips {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 6px;
  }
  .strip {
    min-width: 0;
    height: 202px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    padding: 5px 2px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
  }
  .strip-label {
    font-size: 9.5px;
    font-weight: 700;
    letter-spacing: 0.04em;
    line-height: 13px;
  }
  .strip.strip-voice .strip-label {
    color: var(--success);
  }
  .strip.strip-music .strip-label {
    color: var(--accent);
  }
  .strip.strip-effects .strip-label {
    color: var(--warning);
  }
  .strip.strip-master .strip-label {
    color: var(--text-secondary);
  }
  .strip-db {
    font-size: 9px;
    line-height: 12px;
    background: none;
    border: none;
    color: var(--text-secondary);
    cursor: pointer;
    padding: 0;
    white-space: nowrap;
  }
  .strip-db:hover {
    color: var(--text-primary);
  }
  .fader-zone {
    flex: 0 0 112px;
    display: flex;
    width: 100%;
    height: 112px;
    gap: 2px;
    align-items: stretch;
    justify-content: center;
  }
  .db-markers {
    position: relative;
    flex: 0 0 14px;
    width: 14px;
    color: var(--text-muted);
    font-size: 6.5px;
    line-height: 1;
  }
  .db-markers span {
    position: absolute;
    left: 0;
    transform: translateY(-50%);
  }
  .db-markers .marker-top {
    top: 0;
    transform: none;
  }
  .vu {
    position: relative;
    flex: 0 0 6px;
    border-radius: 3px;
    background: var(--bg-surface-hover);
    overflow: hidden;
  }
  .vu-fill {
    position: absolute;
    bottom: 0;
    left: 0;
    right: 0;
    background: linear-gradient(to top, var(--success) 60%, var(--warning) 85%, var(--error));
    transition: height 80ms linear;
  }
  .vu-peak {
    position: absolute;
    left: 0;
    right: 0;
    height: 2px;
    background: var(--warning);
  }
  .vu-hold {
    position: absolute;
    left: 0;
    right: 0;
    height: 1px;
    background: var(--text-primary);
  }
  .fader {
    writing-mode: vertical-lr;
    direction: rtl;
    width: 14px;
    height: 100%;
    accent-color: var(--accent);
    margin: 0;
  }
  .strip-flags {
    display: flex;
    flex: 0 0 20px;
    align-items: center;
    gap: 3px;
    height: 20px;
  }
  .flag,
  .mono-btn {
    font-size: 9px;
    width: 18px;
    height: 17px;
    border-radius: 4px;
    border: 1px solid var(--border-subtle);
    background: none;
    color: var(--text-secondary);
    cursor: pointer;
  }
  .flag.on,
  .mono-btn.on {
    color: var(--accent-fg);
    background: var(--accent);
    border-color: transparent;
  }
  .flag-spacer {
    width: 39px;
  }
  .strip-foot {
    display: flex;
    flex: 0 0 22px;
    align-items: center;
    width: 100%;
    height: 22px;
  }
  .duck-pill {
    font-size: 8px;
    line-height: 1.1;
    width: 100%;
    min-width: 0;
    padding: 3px 1px;
    border-radius: 4px;
    border: 1px solid var(--border-subtle);
    background: none;
    color: var(--text-secondary);
    cursor: pointer;
    text-align: center;
    white-space: nowrap;
  }
  .duck-pill.on {
    color: var(--accent-fg);
    background: var(--accent);
    border-color: transparent;
  }
  .duck-menu {
    position: absolute;
    z-index: 40;
    top: 170px;
    right: 10px;
    padding: 5px;
    min-width: 168px;
    border-radius: 7px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-panel);
    box-shadow: var(--shadow-popup);
  }
  .duck-title {
    padding: 3px 7px;
    font-size: 9.5px;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-muted);
  }
  .duck-item {
    display: block;
    width: 100%;
    text-align: left;
    background: none;
    border: none;
    color: var(--text-primary);
    font-size: 11px;
    padding: 5px 7px;
    border-radius: 5px;
    cursor: pointer;
  }
  .duck-item:hover {
    background: var(--bg-surface-hover);
  }
  .duck-item.danger {
    color: var(--error);
  }
  .measures {
    grid-column: 1 / -1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
  }
  .measures-head {
    font-size: 9.5px;
    font-weight: 700;
    letter-spacing: 0.06em;
    color: var(--text-muted);
  }
  .target-row {
    display: flex;
    gap: 3px;
    flex-wrap: wrap;
  }
  .target-chip {
    font-size: 9px;
    padding: 2px 6px;
    border-radius: 999px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-panel);
    color: var(--text-secondary);
    cursor: pointer;
  }
  .target-chip.active {
    color: var(--accent);
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .measure-grid {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 2px 8px;
    font-size: 10px;
  }
  .measure-grid .warn {
    color: var(--warning);
  }
  .phase {
    display: flex;
    align-items: center;
    gap: 5px;
    font-size: 9.5px;
  }
  .phase-scale {
    flex: 1 1 auto;
    min-width: 44px;
  }
  .phase-labels {
    display: flex;
    justify-content: space-between;
    color: var(--text-muted);
    font-size: 8px;
    line-height: 1;
    margin-bottom: 2px;
  }
  .phase-track {
    position: relative;
    height: 5px;
    border-radius: 3px;
    background: linear-gradient(to right, var(--error), var(--success), var(--error));
    opacity: 0.7;
  }
  .phase-dot {
    position: absolute;
    top: -2px;
    width: 3px;
    height: 9px;
    background: var(--text-primary);
    transform: translateX(-50%);
  }
  .monitor-row {
    display: flex;
    align-items: center;
    gap: 5px;
  }
  .mono-btn {
    width: auto;
    padding: 0 6px;
    font-size: 9.5px;
    height: 19px;
    accent-color: var(--accent);
  }
  .listen {
    display: flex;
    align-items: center;
    gap: 4px;
    flex: 1 1 auto;
    font-size: 9.5px;
  }
  .listen input {
    flex: 1 1 auto;
    min-width: 40px;
  }
  .measure-note {
    font-size: 9.5px;
    line-height: 1.4;
  }
</style>
