<script lang="ts">
  import { onMount } from 'svelte';
  import { bridge } from '../../../lib/ipc';
  import { audio } from '../../../lib/audio.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { voiceStudio } from '../../../lib/voiceStudio.svelte';
  import VoiceLabModal from './VoiceLabModal.svelte';

  let {
    projectId = '',
    compositionId = '',
    scriptText = '',
  }: {
    projectId?: string;
    compositionId?: string;
    scriptText?: string;
  } = $props();

  let provider = $state<'edge_tts' | 'gemini'>('edge_tts');
  let geminiModel = $state<'gemini-3.8-flash-tts' | 'gemini-3.8-flash-lite-tts'>('gemini-3.8-flash-tts');
  let purpose = $state<'audition' | 'full_narration' | 'segment'>('audition');
  let mode = $state<'solo' | 'duo'>('solo');
  let voiceId = $state('fr-FR-RemyMultilingualNeural');
  let secondaryVoiceId = $state('fr-FR-VivienneMultilingualNeural');
  let stylePrompt = $state('Documentary calm');
  let edgeProfile = $state<'standard' | 'narratif' | 'dynamique'>('narratif');
  let edgeRatePercent = $state(-4);
  let trimSilences = $state(true);
  let normalizeLufs = $state(true);
  let text = $state('');
  let textareaEl = $state<HTMLTextAreaElement | null>(null);
  let insertStatus = $state<string | null>(null);

  let effectiveProjectId = $derived(projectId || studio.activeComp?.project_id || '');
  let effectiveCompositionId = $derived(compositionId || studio.activeComp?.composition_id || '');
  let effectiveScriptText = $derived(
    scriptText || audio.passages.map((p) => p.text).join('\n\n'),
  );
  let selectedVoiceClip = $derived.by(() => {
    if (audio.selectedClip && audio.selectedClip.kind === 'voiceover') {
      return audio.selectedClip;
    }
    const comp = studio.activeComp;
    if (!comp) return null;
    return comp.audio_clips.find((c) => c.kind === 'voiceover') ?? null;
  });
  let estimatedBlocks = $derived.by(() => {
    const len = text.trim().length;
    if (len === 0) return 0;
    return provider === 'gemini' ? Math.max(1, Math.ceil(len / 1800)) : 1;
  });
  let pausedSession = $derived.by(() =>
    voiceStudio.recentSessions.find((s) => s.status === 'paused_quota'),
  );
  let stageLabel = $derived.by(() => {
    switch (voiceStudio.progressStage) {
      case 'started':
        return 'Démarrage';
      case 'resuming':
        return 'Reprise';
      case 'synthesizing':
        return 'Synthèse';
      case 'mastering':
        return 'Mastering';
      default:
        return 'Génération';
    }
  });
  const EXPRESSIVE_TAGS = [
    '<short pause>',
    '<long pause>',
    '<breath>',
    '<sigh>',
    '<laugh>',
    '/IPA/',
  ];

  onMount(() => {
    voiceStudio.initListeners();
    void voiceStudio.refreshStatus();
    void voiceStudio.loadCatalog(false);
  });

  function switchProvider(next: 'edge_tts' | 'gemini') {
    provider = next;
    if (next === 'gemini') {
      voiceId = voiceStudio.status.activeChannelVoiceId || 'Kore';
      secondaryVoiceId = 'Charon';
    } else {
      voiceId = 'fr-FR-RemyMultilingualNeural';
      secondaryVoiceId = 'fr-FR-VivienneMultilingualNeural';
    }
  }

  function insertTagAtCursor(tag: string) {
    if (!textareaEl) {
      text = `${text} ${tag}`.trim();
      return;
    }
    const start = textareaEl.selectionStart ?? text.length;
    const end = textareaEl.selectionEnd ?? text.length;
    text = `${text.slice(0, start)}${tag}${text.slice(end)}`;
    requestAnimationFrame(() => {
      if (textareaEl) {
        textareaEl.focus();
        const pos = start + tag.length;
        textareaEl.setSelectionRange(pos, pos);
      }
    });
  }

  async function runGenerate() {
    insertStatus = null;
    try {
      await voiceStudio.generate({
        projectId: effectiveProjectId,
        compositionId: effectiveCompositionId || undefined,
        provider,
        model: provider === 'gemini' ? geminiModel : 'edge-tts-local',
        mode,
        purpose,
        voiceId,
        secondaryVoiceId: mode === 'duo' ? secondaryVoiceId : undefined,
        text,
        style: provider === 'gemini' ? stylePrompt : undefined,
        edgeProfile: provider === 'edge_tts' ? edgeProfile : undefined,
        edgeRatePercent: provider === 'edge_tts' ? edgeRatePercent : undefined,
        trimSilencesMs: trimSilences ? 400 : 0,
        normalizeLufs,
        userAuthorization: 'demande-explicite',
      });
    } catch (e) {
      voiceStudio.lastError = e instanceof Error ? e.message : String(e);
    }
  }

  async function insertCandidate() {
    if (!voiceStudio.lastResult?.sessionId) return;
    insertStatus = null;
    try {
      await voiceStudio.insertCandidate(
        effectiveProjectId,
        effectiveCompositionId || undefined,
        voiceStudio.lastResult.sessionId,
        selectedVoiceClip?.start_us ?? 0,
      );
      await audio.refresh();
      insertStatus = 'Prise candidate ajoutée sur la piste Voix (À VALIDER).';
    } catch (e) {
      insertStatus = e instanceof Error ? e.message : String(e);
    }
  }
</script>

<div class="vg-root">
  <div class="vg-engines">
    <button
      type="button"
      class="vg-engine-btn"
      class:active={provider === 'edge_tts'}
      onclick={() => switchProvider('edge_tts')}
    >
      <span class="vg-dot" class:ok={voiceStudio.status.edgeAvailable}></span>
      Edge TTS · Gratuit illimité
    </button>
    <button
      type="button"
      class="vg-engine-btn"
      class:active={provider === 'gemini'}
      onclick={() => switchProvider('gemini')}
    >
      <span class="vg-dot" class:ok={voiceStudio.status.geminiKeyConfigured}></span>
      Google Gemini 3.8 · Gratuit AI Studio
    </button>
    <span class="vg-quota-badge">
      {voiceStudio.status.dailyGeminiRequests} req aujourd'hui · 0 €
    </span>
    <button type="button" class="vg-lab-btn" onclick={() => (voiceStudio.labOpen = true)}>
      Studio Voix (2 000+ & Créer)
    </button>
  </div>

  {#if provider === 'gemini' && !voiceStudio.status.geminiKeyConfigured}
    <div class="vg-banner">
      <span>Clé Google AI Studio non configurée.</span>
      <button type="button" onclick={() => (voiceStudio.labOpen = true)}>
        Configurer clé gratuite (0 €)
      </button>
    </div>
  {/if}

  <div class="vg-steps">
    <button type="button" class:active={purpose === 'audition'} onclick={() => (purpose = 'audition')}>
      1 · Tester la voix
    </button>
    <button type="button" class:active={purpose === 'full_narration'} onclick={() => (purpose = 'full_narration')}>
      2 · Narration complète
    </button>
    <button type="button" class:active={purpose === 'segment'} onclick={() => (purpose = 'segment')}>
      3 · Timeline / Segment
    </button>
  </div>

  <div class="vg-controls">
    <label class="vg-field">
      <span>Voix</span>
      <select bind:value={voiceId}>
        {#if provider === 'edge_tts'}
          {#each voiceStudio.edgeVoices as v}
            <option value={v.id}>{v.label} ({v.language})</option>
          {/each}
        {:else}
          {#if voiceStudio.customProfiles.length > 0}
            <optgroup label="Mes voix conçues / chaîne">
              {#each voiceStudio.customProfiles as p}
                <option value={p.voiceId}>{p.displayName} {p.isChannelDefault ? '★' : ''}</option>
              {/each}
            </optgroup>
          {/if}
          <optgroup label="30 Voix Studio Gemini 3.8">
            {#each voiceStudio.geminiStudioVoices as v}
              <option value={v.id}>{v.name} ({v.gender}) · {v.tone}</option>
            {/each}
          </optgroup>
        {/if}
      </select>
    </label>

    {#if provider === 'gemini'}
      <label class="vg-field">
        <span>Modèle</span>
        <select bind:value={geminiModel}>
          <option value="gemini-3.8-flash-tts">Flash 3.8</option>
          <option value="gemini-3.8-flash-lite-tts">Flash-Lite 3.8</option>
        </select>
      </label>
    {:else}
      <label class="vg-field">
        <span>Profil Edge</span>
        <select bind:value={edgeProfile}>
          <option value="standard">Standard (0%)</option>
          <option value="narratif">Narratif (-4%)</option>
          <option value="dynamique">Dynamique (+6%)</option>
        </select>
      </label>
      <label class="vg-field">
        <span>Débit ({edgeRatePercent}%)</span>
        <input type="range" min="-30" max="30" bind:value={edgeRatePercent} />
      </label>
    {/if}

    <label class="vg-field">
      <span>Mode</span>
      <select bind:value={mode}>
        <option value="solo">Solo</option>
        <option value="duo">Duo (Locuteur 1 / 2)</option>
      </select>
    </label>

    {#if mode === 'duo'}
      <label class="vg-field">
        <span>Locuteur 2</span>
        <select bind:value={secondaryVoiceId}>
          {#if provider === 'edge_tts'}
            {#each voiceStudio.edgeVoices as v}
              <option value={v.id}>{v.label} ({v.language})</option>
            {/each}
          {:else}
            {#each voiceStudio.geminiStudioVoices as v}
              <option value={v.id}>{v.name} ({v.gender})</option>
            {/each}
          {/if}
        </select>
      </label>
    {/if}
  </div>

  {#if provider === 'gemini'}
    <div class="vg-style-bar">
      <input type="text" bind:value={stylePrompt} placeholder="Consigne de jeu (en anglais)…" />
      {#each voiceStudio.stylePresets as preset}
        <button type="button" class="vg-chip" onclick={() => (stylePrompt = preset.label)}>
          {preset.label}
        </button>
      {/each}
    </div>
    <div class="vg-tags-bar">
      {#each EXPRESSIVE_TAGS as tag}
        <button type="button" class="vg-chip" onclick={() => insertTagAtCursor(tag)}>{tag}</button>
      {/each}
    </div>
  {/if}

  {#if purpose === 'full_narration'}
    <div class="vg-banner">
      <span>Découpage Quota-Safe : {estimatedBlocks} bloc(s)</span>
      {#if effectiveScriptText}
        <button type="button" class="vg-secondary" onclick={() => (text = effectiveScriptText)}>
          Charger le script de l'onglet Texte
        </button>
      {/if}
    </div>
  {/if}
  {#if purpose === 'segment' && selectedVoiceClip}
    <div class="vg-banner">
      <span>Segment sélectionné : {selectedVoiceClip.clip_id}</span>
      {#if selectedVoiceClip.narration_text}
        <button type="button" class="vg-secondary" onclick={() => (text = selectedVoiceClip.narration_text)}>
          Charger texte du clip
        </button>
      {/if}
    </div>
  {/if}
  {#if pausedSession}
    <div class="vg-banner">
      <span>Session en pause quota ({pausedSession.completedChunks}/{pausedSession.totalChunks} blocs)</span>
      <button type="button" class="vg-secondary" onclick={() => void voiceStudio.resumeSession(pausedSession.sessionId)}>
        Reprendre
      </button>
    </div>
  {/if}

  <textarea
    bind:this={textareaEl}
    bind:value={text}
    rows="6"
    placeholder={mode === 'duo'
      ? 'Locuteur 1: Bonjour.\nLocuteur 2: Salut !'
      : 'Saisis ou colle ton texte de narration ici…'}
  ></textarea>

  <div class="vg-options">
    <label><input type="checkbox" bind:checked={trimSilences} /> Nettoyer silences &gt; 400 ms</label>
    <label><input type="checkbox" bind:checked={normalizeLufs} /> Master -14.0 LUFS</label>
    {#if voiceStudio.generating}
      <button
        type="button"
        class="vg-secondary"
        onclick={() => void voiceStudio.resetTrackingAndRefresh()}
      >
        Actualiser
      </button>
    {/if}
    <button
      type="button"
      class="vg-primary"
      onclick={runGenerate}
      disabled={voiceStudio.generating || !text.trim()}
    >
      {voiceStudio.generating
        ? `${stageLabel} (${voiceStudio.progressCurrent}/${voiceStudio.progressTotal})…`
        : 'Générer la voix (0 €)'}
    </button>
  </div>

  {#if voiceStudio.lastError}
    <p class="vg-err">{voiceStudio.lastError}</p>
  {/if}

  {#if voiceStudio.lastResult?.outputWavPath}
    <div class="vg-result">
      <div class="vg-metrics">
        <strong>{voiceStudio.lastResult.voiceId || voiceStudio.lastResult.provider}</strong>
        <span>{voiceStudio.lastResult.model}</span>
      </div>
      <audio controls src={bridge.mediaUrl(voiceStudio.lastResult.outputWavPath)}></audio>
      <div class="vg-metrics">
        <span>Durée : {voiceStudio.lastResult.durationSec?.toFixed(1) ?? '-'} s</span>
        <span>LUFS : {voiceStudio.lastResult.measuredLufs?.toFixed(1) ?? '-'}</span>
        <span>True Peak : {voiceStudio.lastResult.truePeakDb?.toFixed(1) ?? '-'} dBTP</span>
      </div>
      <button type="button" class="vg-primary" onclick={insertCandidate}>
        Insérer la prise candidate
      </button>
      {#if insertStatus}
        <p class="vg-info">{insertStatus}</p>
      {/if}
    </div>
  {/if}
  <VoiceLabModal
    bind:open={voiceStudio.labOpen}
    onSelectVoice={(id) => {
      provider = 'gemini';
      voiceId = id;
    }}
  />
</div>

<style>
  .vg-root {
    display: flex;
    flex-direction: column;
    gap: 10px;
    color: var(--text-primary);
  }
  .vg-engines,
  .vg-steps,
  .vg-controls,
  .vg-style-bar,
  .vg-tags-bar,
  .vg-options {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
  }
  .vg-engine-btn,
  .vg-steps button,
  .vg-chip,
  .vg-lab-btn,
  .vg-secondary {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 6px 10px;
    border-radius: var(--radius-sm, 6px);
    border: 1px solid var(--separator);
    background: var(--bg-panel);
    color: var(--text-primary);
    cursor: pointer;
    font-size: 0.82rem;
  }
  .vg-engine-btn.active,
  .vg-steps button.active {
    border-color: var(--accent);
    background: var(--bg-surface);
  }
  .vg-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--text-secondary);
  }
  .vg-dot.ok {
    background: var(--success);
  }
  .vg-quota-badge {
    font-size: 0.78rem;
    color: var(--text-secondary);
    margin-left: auto;
  }
  .vg-banner {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 8px 12px;
    border: 1px solid var(--separator);
    border-radius: var(--radius-sm, 6px);
    background: var(--bg-panel);
    font-size: 0.82rem;
  }
  .vg-field {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 0.78rem;
  }
  select,
  input[type='text'],
  textarea {
    background: var(--bg-panel);
    color: var(--text-primary);
    border: 1px solid var(--separator);
    border-radius: var(--radius-sm, 6px);
    padding: 6px 10px;
    font-size: 0.85rem;
  }
  .vg-primary {
    background: var(--accent);
    color: var(--bg-surface);
    border: none;
    border-radius: var(--radius-sm, 6px);
    padding: 7px 14px;
    cursor: pointer;
    margin-left: auto;
  }
  .vg-result {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px;
    border: 1px solid var(--separator);
    border-radius: var(--radius-sm, 6px);
    background: var(--bg-panel);
  }
  .vg-metrics {
    display: flex;
    gap: 14px;
    font-size: 0.8rem;
    color: var(--text-secondary);
  }
  .vg-err {
    color: var(--error);
    font-size: 0.82rem;
  }
  .vg-info {
    color: var(--accent);
    font-size: 0.82rem;
  }
</style>
