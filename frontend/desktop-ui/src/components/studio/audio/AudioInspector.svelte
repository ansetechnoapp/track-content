<script lang="ts">
  import AudioMixerConsole from './AudioMixerConsole.svelte';
  import AudioPausesSection from './AudioPausesSection.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import {
    audio,
    formatGainDb,
    formatSeconds,
    gainToDb,
    dbToGain,
  } from '../../../lib/audio.svelte';
  import type { AudioAnchorKind } from '../../../lib/audioTypes';

  let open = $state({
    console: true,
    mix: true,
    anchor: true,
    pauses: false,
  });

  const clip = $derived(audio.selectedClip);
  const treatment = $derived(clip ? audio.treatmentFor(clip.clip_id) : null);
  const metadata = $derived(clip?.voiceover_generation ?? null);
  const isCandidate = $derived(metadata?.status === 'candidate');
  const envelopeCount = $derived(treatment?.envelope?.length ?? 0);

  const anchorKind = $derived<AudioAnchorKind>(treatment?.anchor?.kind ?? 'time');
  const anchorOffset = $derived((treatment?.anchor?.offset_us ?? 0) / 1_000_000);

  const clipAsset = $derived(
    clip ? audio.assets.find((asset) => asset.asset_id === clip.asset_id) ?? null : null,
  );

  function seekToClip(): void {
    if (clip) audio.seek(clip.start_us);
  }

  function updateGain(value: number): void {
    if (!clip) return;
    void audio.updateClip(clip.clip_id, { gain: dbToGain(value) });
  }

  function updateFade(edge: 'in' | 'out', value: number): void {
    if (!clip) return;
    const micros = Math.max(0, Math.round(value * 1_000_000));
    void audio.updateClip(
      clip.clip_id,
      edge === 'in' ? { fadeInUs: micros } : { fadeOutUs: micros },
    );
  }

  function setAnchorKind(kind: AudioAnchorKind): void {
    if (!clip) return;
    void audio.updateClip(clip.clip_id, {
      anchor: {
        kind,
        passage_id: kind === 'passage' ? (audio.passages[0]?.passageId ?? null) : null,
        token_id: null,
        event: null,
        time_us: kind === 'time' ? Math.round(studio.playheadUs) : null,
        offset_us: treatment?.anchor?.offset_us ?? 0,
      },
    });
  }

  function setAnchorOffset(seconds: number): void {
    if (!clip) return;
    const anchor = treatment?.anchor ?? {
      kind: 'time' as AudioAnchorKind,
      time_us: Math.round(studio.playheadUs),
      offset_us: 0,
    };
    void audio.updateClip(clip.clip_id, {
      anchor: { ...anchor, offset_us: Math.round(seconds * 1_000_000) },
    });
  }

  function addEnvelopePoint(): void {
    if (!clip) return;
    void audio.updateClip(clip.clip_id, {
      addEnvelopeAtUs: Math.round(studio.playheadUs),
    });
  }

  const duckingTarget = $derived(treatment?.ducking?.target_gain ?? null);

  let lastClipId = $state<string | null>(null);
  $effect(() => {
    const selectedClipId = clip?.clip_id ?? null;
    if (selectedClipId && selectedClipId !== lastClipId) open.mix = true;
    lastClipId = selectedClipId;
  });

</script>

<div class="insp-wrap">
  <section class="insp-section">
    <button class="insp-head" onclick={() => (open.console = !open.console)}>
      {open.console ? '▾' : '▸'} Console &amp; Mesures (Bus Audio)
    </button>
    {#if open.console}
      <div class="insp-body no-pad"><AudioMixerConsole /></div>
    {/if}
  </section>

  {#if clip}
    <section class="insp-section">
      <div class="clip-summary">
        <div class="clip-title-row">
          <strong class="clip-title">{clipAsset?.name ?? clip.clip_id}</strong>
          <button class="link-btn mono" onclick={seekToClip}>
            {formatSeconds(clip.start_us)} s
          </button>
        </div>
        <div class="clip-meta muted">
          {clip.kind} · {formatGainDb(clip.gain)} · fondu {formatSeconds(clip.fade_in_us, 1)}s /
          {formatSeconds(clip.fade_out_us, 1)}s
        </div>
      </div>

      {#if isCandidate && metadata}
        <div class="candidate-band">
          <div class="candidate-head">
            <span class="candidate-badge">À VALIDER</span>
            <span class="muted">Prise {metadata.take}</span>
          </div>
          <div class="candidate-actions">
            <button
              class="btn xs"
              onclick={() => void audio.candidateAction(clip.clip_id, 'validate')}
            >Valider la prise</button>
            <button
              class="btn xs"
              title="Ouvrir l’onglet Voix pour retoucher ce segment"
              onclick={() => audio.setLeftTab('voice')}
            >Régénérer…</button>
            <button
              class="btn xs"
              onclick={() => void audio.candidateAction(clip.clip_id, 'reject')}
            >Rejeter</button>
            <button
              class="btn xs"
              onclick={() => void audio.candidateAction(clip.clip_id, 'solo_toggle')}
            >{treatment?.solo ? 'Arrêter solo Voix' : 'Solo piste Voix'}</button>
          </div>
          <div class="candidate-meta muted">
            {metadata.provider === 'gemini' ? 'Google Gemini' : 'Edge TTS'} · {metadata.voice}
          </div>
          <textarea class="text-area" rows="2" readonly value={metadata.source_text}></textarea>
          <label class="insp-field">
            <span>Cadence Edge ({audio.voiceRate >= 0 ? '+' : ''}{audio.voiceRate} %)</span>
            <input type="range" min="-30" max="30" step="1" bind:value={audio.voiceRate} />
          </label>
          <div class="insp-note muted">
            Ces retouches s’appliqueront à la prochaine génération ; la prise actuelle garde ses
            réglages d’origine.
          </div>
        </div>
      {/if}
    </section>
  {/if}

  <section class="insp-section">
    <button class="insp-head" onclick={() => (open.mix = !open.mix)}>
      {open.mix ? '▾' : '▸'} Mixage &amp; Dynamique
    </button>
    {#if open.mix}
      <div class="insp-body">
        {#if !clip}
          <div class="insp-note muted">Sélectionne un clip audio pour régler le mixage.</div>
        {:else}
          <div class="insp-row">
            <label class="insp-field">
              <span>Gain (dB)</span>
              <div class="field-row">
                <input
                  class="text-input"
                  type="number"
                  step="0.5"
                  min="-60"
                  max="6"
                  value={gainToDb(clip.gain).toFixed(1)}
                  onchange={(event) => updateGain(Number(event.currentTarget.value))}
                />
                <button
                  class="reset-btn"
                  title="Réinitialiser à 0 dB"
                  onclick={() => void audio.updateClip(clip.clip_id, { gain: 1 })}
                >↺</button>
              </div>
            </label>
            <label class="insp-field">
              <span>Fondu entrée (s)</span>
              <div class="field-row">
                <input
                  class="text-input"
                  type="number"
                  step="0.05"
                  min="0"
                  value={formatSeconds(clip.fade_in_us, 2)}
                  onchange={(event) => updateFade('in', Number(event.currentTarget.value))}
                />
                <button
                  class="reset-btn"
                  title="Retirer le fondu d’entrée"
                  onclick={() => void audio.updateClip(clip.clip_id, { fadeInUs: 0 })}
                >↺</button>
              </div>
            </label>
          </div>
          <div class="insp-row">
            <label class="insp-field">
              <span>Fondu sortie (s)</span>
              <div class="field-row">
                <input
                  class="text-input"
                  type="number"
                  step="0.05"
                  min="0"
                  value={formatSeconds(clip.fade_out_us, 2)}
                  onchange={(event) => updateFade('out', Number(event.currentTarget.value))}
                />
                <button
                  class="reset-btn"
                  title="Retirer le fondu de sortie"
                  onclick={() => void audio.updateClip(clip.clip_id, { fadeOutUs: 0 })}
                >↺</button>
              </div>
            </label>
            <label class="insp-field">
              <span>Atténuer sous la voix</span>
              <div class="field-row">
                <input
                  type="checkbox"
                  disabled={clip.kind === 'voiceover'}
                  checked={Boolean(duckingTarget)}
                  onchange={(event) => {
                    const enabled = event.currentTarget.checked;
                    const key = clip.kind === 'music' ? 'music' : 'effects';
                    void audio.duckTrack(key, enabled, treatment?.ducking?.target_gain);
                  }}
                />
                <span class="muted">
                  {duckingTarget !== null ? formatGainDb(duckingTarget) : '—'}
                </span>
              </div>
            </label>
          </div>
          <div class="insp-row">
            {#each [
              { label: 'Discret', gain: 0.5 },
              { label: 'Standard', gain: 0.28 },
              { label: 'Fort', gain: 0.158 },
            ] as preset (preset.label)}
              <button
                class="btn xs"
                disabled={clip.kind === 'voiceover'}
                onclick={() => {
                  void audio.duckTrack(clip.kind === 'music' ? 'music' : 'effects', true, preset.gain);
                }}
              >{preset.label}</button>
            {/each}
          </div>
          <div class="insp-block">
            <div class="field-row">
              <span>Enveloppe : {envelopeCount} point(s)</span>
              <button class="btn xs" onclick={addEnvelopePoint}>
                + Point au curseur
              </button>
            </div>
          </div>
        {/if}
      </div>
    {/if}
  </section>

  <section class="insp-section">
    <button class="insp-head" onclick={() => (open.anchor = !open.anchor)}>
      {open.anchor ? '▾' : '▸'} Ancrage temporel &amp; Script
    </button>
    {#if open.anchor}
      <div class="insp-body">
        {#if !clip}
          <div class="insp-note muted">Sélectionne un clip audio pour configurer l’ancrage.</div>
        {:else}
          <label class="insp-field">
            <span>Type d’ancrage</span>
            <select
              class="text-input"
              value={anchorKind}
              onchange={(event) => setAnchorKind(event.currentTarget.value as AudioAnchorKind)}
            >
              <option value="time">Libre</option>
              <option value="passage">Passage</option>
              <option value="token">Mot</option>
            </select>
          </label>
          <label class="insp-field">
            <span>Décalage ({anchorOffset.toFixed(2)} s)</span>
            <div class="field-row">
              <input
                type="range"
                min="-1.5"
                max="1.5"
                step="0.01"
                value={anchorOffset}
                oninput={(event) => setAnchorOffset(Number(event.currentTarget.value))}
              />
              <button
                class="reset-btn"
                title="Décalage à zéro"
                onclick={() => setAnchorOffset(0)}
              >↺</button>
            </div>
          </label>
          <div class="insp-note muted">
            {#if treatment?.anchor?.passage_id}
              Passage #{treatment.anchor.passage_id.slice(0, 8)} · décalage
              {anchorOffset.toFixed(2)} s
            {:else if treatment?.anchor?.kind === 'time'}
              Temps libre {formatSeconds(treatment.anchor.time_us ?? 0, 2)} s · décalage
              {anchorOffset.toFixed(2)} s
            {:else}
              Aucun ancrage : le clip reste libre sur la timeline.
            {/if}
          </div>
        {/if}
      </div>
    {/if}
  </section>

  <section class="insp-section">
    <button class="insp-head" onclick={() => (open.pauses = !open.pauses)}>
      {open.pauses ? '▾' : '▸'} Pauses, Silences &amp; Rythme vocal
    </button>
    {#if open.pauses}
      <div class="insp-body"><AudioPausesSection /></div>
    {/if}
  </section>
</div>

<style>
  .insp-wrap {
    display: flex;
    flex-direction: column;
    font-size: 12px;
    overflow: auto;
    height: 100%;
  }
  .insp-section {
    border-bottom: 1px solid var(--separator);
  }
  .insp-head {
    width: 100%;
    text-align: left;
    padding: 9px 10px;
    background: none;
    border: none;
    color: var(--text-primary);
    font-size: 11.5px;
    font-weight: 700;
    letter-spacing: 0.03em;
    cursor: pointer;
  }
  .insp-body {
    padding: 0 10px 10px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .insp-body.no-pad {
    padding: 0;
  }
  .insp-field {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 11px;
    min-width: 0;
  }
  .insp-row {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .insp-row > * {
    flex: 1 1 120px;
  }
  .insp-block {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 11.5px;
  }
  .insp-note {
    font-size: 10.5px;
    line-height: 1.45;
  }
  .field-row {
    display: flex;
    align-items: center;
    gap: 5px;
  }
  .field-row input[type='number'],
  .field-row .text-input {
    flex: 1 1 auto;
    min-width: 0;
  }
  .field-row input[type='range'] {
    flex: 1 1 auto;
  }
  .reset-btn {
    flex: 0 0 auto;
    width: 22px;
    height: 22px;
    border-radius: 5px;
    border: 1px solid var(--border);
    background: var(--bg-surface);
    color: var(--text-secondary);
    cursor: pointer;
    font-size: 11px;
  }
  .clip-summary {
    padding: 9px 10px 4px;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .clip-title-row {
    display: flex;
    justify-content: space-between;
    gap: 8px;
    align-items: baseline;
  }
  .clip-title {
    font-size: 12px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .link-btn {
    background: none;
    border: none;
    color: var(--accent);
    cursor: pointer;
    font-size: 10.5px;
    padding: 0;
  }
  .clip-meta {
    font-size: 10.5px;
  }
  .candidate-band {
    margin: 4px 10px 10px;
    padding: 8px;
    border-radius: 7px;
    border: 1px dashed var(--warning);
    background: color-mix(in srgb, var(--warning) 8%, transparent);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .candidate-head {
    display: flex;
    align-items: center;
    gap: 7px;
  }
  .candidate-badge {
    font-size: 9.5px;
    font-weight: 700;
    letter-spacing: 0.06em;
    color: var(--warning);
  }
  .candidate-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .candidate-meta {
    font-size: 10.5px;
  }
</style>
