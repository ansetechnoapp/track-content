<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { audio } from '../../../lib/audio.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { textAudio } from '../../../lib/textAudio.svelte';
  import { app } from '../../../lib/state.svelte';
  import { voiceStudio } from '../../../lib/voiceStudio.svelte';
  import type {
    ChannelVoicePreset,
    VoiceGenerationPlan,
    VoiceMasteringProfile,
    VoiceSessionSummary,
  } from '../../../lib/voiceStudioTypes';
  import VoiceLabModal from './VoiceLabModal.svelte';
  import VoiceMultiSelector from './VoiceMultiSelector.svelte';
  import VoiceNicheRosterBar from './VoiceNicheRosterBar.svelte';
  import VoiceTakeBinPanel from './VoiceTakeBinPanel.svelte';

  let {
    projectId = '',
    compositionId = '',
    scriptText = '',
  }: {
    projectId?: string;
    compositionId?: string;
    scriptText?: string;
  } = $props();

  type Purpose = 'audition' | 'full_narration' | 'segment';

  let provider = $state<'edge_tts' | 'gemini'>(voiceStudio.resolveDefaultProvider());
  let geminiModel = $state<'gemini-3.8-flash-tts' | 'gemini-3.8-flash-lite-tts'>('gemini-3.8-flash-tts');
  let purpose = $state<Purpose>('audition');
  let mode = $state<'solo' | 'duo'>('solo');
  let voiceIds = $state<string[]>(defaultVoiceIds(voiceStudio.resolveDefaultProvider()));
  let secondaryVoiceId = $state(defaultSecondaryVoiceId(voiceStudio.resolveDefaultProvider()));
  let stylePrompt = $state('');
  let masteringProfile = $state<VoiceMasteringProfile>('documentary_warm');
  let edgeProfile = $state<'standard' | 'narratif' | 'dynamique'>('narratif');
  let edgeRatePercent = $state(-4);
  let trimSilences = $state(true);
  let normalizeLufs = $state(true);
  let skipDuplicates = $state(true);
  let text = $state('');
  let userEditedText = $state(false);
  let textareaEl = $state<HTMLTextAreaElement | null>(null);
  let spellcheckToggle = $state<boolean | null>(null);
  let submitting = $state(false);
  let submitError = $state<string | null>(null);
  let serverPlan = $state<VoiceGenerationPlan | null>(null);

  let effectiveProjectId = $derived(
    projectId || studio.data?.projectId || app.activeProject.projectId || '',
  );
  let effectiveCompositionId = $derived(compositionId || studio.activeComp?.composition_id || '');
  let effectiveScriptText = $derived(
    scriptText.trim() ||
      audio.passages
        .map((passage) => passage.text)
        .join('\n\n')
        .trim() ||
      textAudio.scriptText.trim(),
  );
  let selectedVoiceClip = $derived.by(() => {
    if (audio.selectedClip && audio.selectedClip.kind === 'voiceover') return audio.selectedClip;
    const comp = studio.activeComp;
    if (!comp) return null;
    return comp.audio_clips.find((clip) => clip.kind === 'voiceover') ?? null;
  });
  let containsMarkers = $derived(/[<]/.test(text));
  let spellcheckEnabled = $derived(spellcheckToggle ?? !containsMarkers);
  let charCount = $derived(text.trim().length);
  let fallbackVoiceId = $derived(
    provider === 'gemini' ? voiceStudio.status.activeChannelVoiceId || 'Kore' : 'fr-FR-RemyMultilingualNeural',
  );
  let effectiveVoiceIds = $derived(voiceIds.length > 0 ? voiceIds : [fallbackVoiceId]);
  let voiceCount = $derived(Math.max(1, effectiveVoiceIds.length));

  const EXPRESSIVE_TAGS = [
    '<short pause>',
    '<long pause>',
    '<breath>',
    '<sigh>',
    '<chuckle>',
    '<gasp>',
  ];

  let localEstimate = $derived.by(() => {
    const seconds = charCount === 0 ? 0 : Math.max(1, Math.round(charCount / 15.5));
    const voiceLabel = voiceCount <= 1 ? '1 voix sélectionnée' : `${voiceCount} voix sélectionnées`;
    if (provider === 'gemini') {
      const chunks = charCount === 0 ? 0 : Math.max(1, Math.ceil(charCount / 1_800));
      const requests = chunks * voiceCount;
      const wait = requests * 6 + Math.max(0, requests - 1) * 4;
      return `${charCount} car. · ~${seconds} s · ${voiceLabel} = ${requests} req Gemini (~${wait} s · 0 €)`;
    }
    return `Edge TTS · ${voiceCount} voix (parallèle ×2 · gratuit illimité · ~${seconds} s)`;
  });

  let projectTakesCount = $derived(
    voiceStudio.sessions.filter(
      (session) =>
        session.status === 'completed' &&
        Boolean(session.outputWavPath) &&
        (!effectiveProjectId || session.projectId === effectiveProjectId),
    ).length,
  );
  let defaultProvider = $derived(voiceStudio.resolveDefaultProvider());
  let auditionTooLong = $derived(purpose === 'audition' && charCount > 600);

  function extractFirstTwoSentences(raw: string): string {
    const sentences = raw.match(/[^.!?]+[.!?]+/g) ?? [];
    const kept = sentences.slice(0, 2).join(' ').trim();
    return kept || raw.slice(0, 280).trim();
  }

  onMount(() => {
    voiceStudio.initListeners();
    void voiceStudio.refreshStatus();
    void voiceStudio.loadCatalog(false);
    if (!textAudio.dataInitialized && effectiveProjectId) {
      void textAudio.refresh();
    }
    void voiceStudio.loadSessions().then(() => {
      if (!voiceStudio.userPickedSubTab && projectTakesCount > 0) voiceStudio.activeSubTab = 'takes';
    });
    const selected = audio.selectedClip;
    if (selected?.voiceover_generation?.status === 'candidate') {
      purpose = 'segment';
      text = selected.voiceover_generation.source_text ?? selected.narration_text ?? '';
      userEditedText = text.trim().length > 0;
    }
  });

  let lastHydratedProject = '';
  $effect(() => {
    if (!effectiveProjectId) return;
    voiceStudio.activeProjectId = effectiveProjectId;
    if (effectiveProjectId !== lastHydratedProject) {
      lastHydratedProject = effectiveProjectId;
      untrack(() => {
        userEditedText = false;
        text = '';
      });
    }
  });

  // Synchronisation SSOT Texte -> Audio Voix : pré-remplit automatiquement si le champ est vierge.
  $effect(() => {
    const src = effectiveScriptText;
    if (!src) return;
    untrack(() => {
      if (userEditedText || text.trim().length > 0) return;
      text = purpose === 'audition' && src.length > 520 ? extractFirstTwoSentences(src) : src;
    });
  });

  $effect(() => {
    const next = defaultProvider;
    untrack(() => {
      if (next !== provider) applyProvider(next);
    });
  });

  let nichePrefillDone = false;

  function isPristineRecipe(): boolean {
    return (
      voiceStudio.preferredProvider === null &&
      mode === 'solo' &&
      stylePrompt === '' &&
      masteringProfile === 'documentary_warm' &&
      voiceIds.join() === defaultVoiceIds(provider).join()
    );
  }

  $effect(() => {
    const top = voiceStudio.channelVoicePrimary[0];
    if (!top || !voiceStudio.status.geminiKeyConfigured || nichePrefillDone) return;
    nichePrefillDone = true;
    untrack(() => {
      if (isPristineRecipe()) applyRecipe(top);
    });
  });

  function applyRecipe(preset: ChannelVoicePreset) {
    provider = preset.provider;
    if (preset.model === 'gemini-3.8-flash-tts' || preset.model === 'gemini-3.8-flash-lite-tts') {
      geminiModel = preset.model;
    }
    mode = preset.mode;
    voiceIds = [preset.voiceId];
    secondaryVoiceId = preset.secondaryVoiceId ?? defaultSecondaryVoiceId(preset.provider);
    stylePrompt = preset.defaultStyle;
    masteringProfile = preset.masteringProfile;
    trimSilences = preset.trimSilencesMs > 0;
    if (preset.edgeProfile) edgeProfile = preset.edgeProfile;
    if (preset.edgeRatePercent != null) edgeRatePercent = preset.edgeRatePercent;
  }

  function pickNicheRecipe(preset: ChannelVoicePreset) {
    nichePrefillDone = true;
    voiceStudio.preferredProvider = preset.provider;
    applyRecipe(preset);
  }

  $effect(() => {
    if (charCount === 0) {
      serverPlan = null;
      return;
    }
    const planRequest = {
      provider,
      model: provider === 'gemini' ? geminiModel : undefined,
      mode,
      purpose,
      text,
      voiceIds: effectiveVoiceIds,
      style: provider === 'gemini' ? stylePrompt || undefined : undefined,
      cleanMarkdown: true,
    };
    const timer = setTimeout(() => {
      void voiceStudio
        .planGeneration(planRequest)
        .then((plan) => {
          serverPlan = plan;
        })
        .catch(() => {
          serverPlan = null;
        });
    }, 450);
    return () => clearTimeout(timer);
  });

  function insertTagAtCursor(tag: string) {
    userEditedText = true;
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
        const position = start + tag.length;
        textareaEl.setSelectionRange(position, position);
      }
    });
  }

  function keepFirstTwoSentences() {
    userEditedText = true;
    text = extractFirstTwoSentences(text);
  }

  function loadFullScript() {
    if (!effectiveScriptText) return;
    userEditedText = true;
    text = effectiveScriptText;
    if (effectiveScriptText.length > 600 && purpose === 'audition') {
      purpose = 'full_narration';
    }
  }

  function defaultVoiceIds(next: 'edge_tts' | 'gemini'): string[] {
    return [next === 'gemini' ? voiceStudio.status.activeChannelVoiceId || 'Kore' : 'fr-FR-RemyMultilingualNeural'];
  }

  function defaultSecondaryVoiceId(next: 'edge_tts' | 'gemini'): string {
    return next === 'gemini' ? 'Charon' : 'fr-FR-VivienneMultilingualNeural';
  }

  function applyProvider(next: 'edge_tts' | 'gemini') {
    provider = next;
    voiceIds = defaultVoiceIds(next);
    secondaryVoiceId = defaultSecondaryVoiceId(next);
  }

  function switchProvider(next: 'edge_tts' | 'gemini') {
    voiceStudio.preferredProvider = next;
    applyProvider(next);
  }

  function pickSubTab(next: 'generate' | 'takes') {
    voiceStudio.userPickedSubTab = true;
    voiceStudio.activeSubTab = next;
  }

  function reuseParams(session: VoiceSessionSummary) {
    stylePrompt = session.style ?? '';
    const profile = session.masteringProfile;
    if (
      profile === 'documentary_warm' ||
      profile === 'podcast_close' ||
      profile === 'clean_broadcast' ||
      profile === 'raw'
    ) {
      masteringProfile = profile;
    }
    if (session.provider === 'gemini') {
      provider = 'gemini';
      if (
        session.model === 'gemini-3.8-flash-tts' ||
        session.model === 'gemini-3.8-flash-lite-tts'
      ) {
        geminiModel = session.model;
      }
    } else {
      provider = 'edge_tts';
    }
    if (
      session.purpose === 'audition' ||
      session.purpose === 'full_narration' ||
      session.purpose === 'segment'
    ) {
      purpose = session.purpose;
    }
    voiceIds = [session.voiceId];
    if (session.sourceText && session.sourceText.trim().length > 0) {
      userEditedText = true;
      text = session.sourceText;
    }
    if (session.mode === 'duo') {
      mode = 'duo';
      if (session.secondaryVoiceId && session.secondaryVoiceId.trim().length > 0) {
        secondaryVoiceId = session.secondaryVoiceId;
      }
    } else {
      mode = 'solo';
    }
    voiceStudio.preferredProvider = provider;
    pickSubTab('generate');
  }

  async function runBatch() {
    if (text.trim().length === 0) return;
    submitting = true;
    submitError = null;
    try {
      await voiceStudio.generateBatch({
        projectId: effectiveProjectId,
        compositionId: effectiveCompositionId || undefined,
        provider,
        model: provider === 'gemini' ? geminiModel : undefined,
        mode,
        purpose,
        voiceIds: effectiveVoiceIds,
        secondaryVoiceId: mode === 'duo' ? secondaryVoiceId : undefined,
        text,
        style: provider === 'gemini' ? stylePrompt || undefined : undefined,
        edgeProfile: provider === 'edge_tts' ? edgeProfile : undefined,
        edgeRatePercent: provider === 'edge_tts' ? edgeRatePercent : undefined,
        trimSilencesMs: trimSilences ? 400 : 0,
        normalizeLufs,
        skipDuplicates,
        masteringProfile,
        userAuthorization: 'demande-explicite',
      });
      pickSubTab('takes');
    } catch (error) {
      submitError = error instanceof Error ? error.message : String(error);
    } finally {
      submitting = false;
    }
  }
</script>

<div class="vg-root">
  <div class="vg-subtabs" role="tablist" aria-label="Voix">
    <button
      type="button"
      role="tab"
      aria-selected={voiceStudio.activeSubTab === 'generate'}
      class:active={voiceStudio.activeSubTab === 'generate'}
      onclick={() => pickSubTab('generate')}
    >Générer</button>
    <button
      type="button"
      role="tab"
      aria-selected={voiceStudio.activeSubTab === 'takes'}
      class:active={voiceStudio.activeSubTab === 'takes'}
      onclick={() => pickSubTab('takes')}
    >Prises ({projectTakesCount})</button>
  </div>

  <div class="vg-scroll" class:vg-off={voiceStudio.activeSubTab !== 'generate'}>
    <VoiceNicheRosterBar onApply={pickNicheRecipe} />

    <div class="vg-engines">
      <div class="vg-engine-seg" role="tablist" aria-label="Moteur vocal">
        <button
          type="button"
          role="tab"
          aria-selected={provider === 'edge_tts'}
          class="vg-engine-btn"
          class:active={provider === 'edge_tts'}
          onclick={() => switchProvider('edge_tts')}
        >
          <span class="vg-dot" class:ok={voiceStudio.status.edgeAvailable}></span>
          <span>Edge TTS</span>
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={provider === 'gemini'}
          class="vg-engine-btn"
          class:active={provider === 'gemini'}
          onclick={() => switchProvider('gemini')}
        >
          <span class="vg-dot" class:ok={voiceStudio.status.geminiKeyConfigured}></span>
          <span>Gemini TTS</span>
        </button>
      </div>
      <div class="vg-engine-meta">
        <span class="vg-quota-badge mono">
          {provider === 'edge_tts'
            ? 'Gratuit illimité'
            : `${Math.max(0, voiceStudio.status.dailyGeminiRequests ?? 0)} req aujourd’hui · 0 €`}
        </span>
        <button type="button" class="vg-lab-btn" onclick={() => (voiceStudio.labOpen = true)}>
          Studio Voix
        </button>
      </div>
    </div>

    {#if provider === 'gemini' && !voiceStudio.status.geminiKeyConfigured}
      <div class="vg-banner">
        <span>Clé Google AI Studio non configurée.</span>
        <button type="button" class="vg-secondary" onclick={() => (voiceStudio.labOpen = true)}>Configurer clé gratuite (0 €)</button>
      </div>
    {/if}

    <div class="vg-steps">
      <button
        type="button"
        title="Écouter un extrait court avant de lancer une narration complète"
        class:active={purpose === 'audition'}
        onclick={() => (purpose = 'audition')}
      >1 · Audition</button>
      <button
        type="button"
        title="Générer une narration complète avec découpage automatique"
        class:active={purpose === 'full_narration'}
        onclick={() => {
          purpose = 'full_narration';
          if (effectiveScriptText && (!userEditedText || text.trim().length < effectiveScriptText.length)) {
            text = effectiveScriptText;
          }
        }}
      >2 · Complet</button>
      <button
        type="button"
        title="Retoucher la voix d’un segment sélectionné"
        class:active={purpose === 'segment'}
        onclick={() => (purpose = 'segment')}
      >3 · Segment</button>
    </div>

    <div class="vg-controls">
      <VoiceMultiSelector
        bind:selected={voiceIds}
        {provider}
        {purpose}
        maxVoices={10}
      />
      {#if provider === 'gemini'}
        <label class="vg-field">
          <span>Modèle</span>
          <select bind:value={geminiModel}>
            <option value="gemini-3.8-flash-tts">Gemini Flash (Recommandé)</option>
            <option value="gemini-3.8-flash-lite-tts">Gemini Flash-Lite (Rapide)</option>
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
          <span class="mono">Débit ({edgeRatePercent}%)</span>
          <input type="range" min="-30" max="30" bind:value={edgeRatePercent} />
        </label>
      {/if}
      <label class="vg-field">
        <span>Mastering Studio</span>
        <select bind:value={masteringProfile}>
          <option value="documentary_warm">Documentaire Chaud</option>
          <option value="podcast_close">Podcast Proche</option>
          <option value="clean_broadcast">Neutre</option>
          <option value="raw">Brut</option>
        </select>
      </label>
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
              {#each voiceStudio.edgeVoices as voice}
                <option value={voice.id}>{voice.label} ({voice.language})</option>
              {/each}
            {:else}
              {#each voiceStudio.geminiStudioVoices as voice}
                <option value={voice.id}>{voice.name} ({voice.gender})</option>
              {/each}
            {/if}
          </select>
        </label>
      {/if}
    </div>

    {#if provider === 'gemini'}
      <label class="vg-field vg-field-wide">
        <span>Consigne de jeu (optionnelle)</span>
        <input
          type="text"
          bind:value={stylePrompt}
          placeholder="Vide = naturel pur (recommandé) · ou 3–6 mots en anglais"
        />
      </label>
      <div class="vg-chips">
        {#each voiceStudio.stylePresets as preset}
          <button
            type="button"
            class="vg-chip"
            class:active={stylePrompt === preset.prompt || stylePrompt === preset.label}
            onclick={() => (stylePrompt = preset.prompt)}
          >
            {preset.label}
          </button>
        {/each}
      </div>
      <div class="vg-chips">
        {#each EXPRESSIVE_TAGS as tag}
          <button type="button" class="vg-chip" onclick={() => insertTagAtCursor(tag)}>{tag}</button>
        {/each}
      </div>
    {/if}

    {#if effectiveScriptText && text.trim() !== effectiveScriptText}
      <div class="vg-banner">
        <span>Script de l'onglet Texte disponible ({effectiveScriptText.length} car.).</span>
        <button type="button" class="vg-secondary" onclick={loadFullScript}>
          Charger le script complet
        </button>
      </div>
    {/if}
    {#if purpose === 'segment' && selectedVoiceClip?.narration_text}
      <div class="vg-banner">
        <span>Segment sélectionné : {selectedVoiceClip.clip_id}</span>
        <button
          type="button"
          class="vg-secondary"
          onclick={() => {
            userEditedText = true;
            text = selectedVoiceClip?.narration_text ?? '';
          }}
        >
          Charger texte du clip
        </button>
      </div>
    {/if}

    <textarea
      bind:this={textareaEl}
      bind:value={text}
      oninput={() => (userEditedText = true)}
      lang="fr"
      spellcheck={spellcheckEnabled}
      rows="6"
      placeholder={mode === 'duo'
        ? 'Locuteur 1: Bonjour.\nLocuteur 2: Salut !'
        : 'Saisis ou colle ton texte de narration ici…'}
    ></textarea>

    <div class="vg-estimate">
      <span class="vg-estimate-main">{localEstimate}</span>
      {#if serverPlan}
        <span class="vg-muted mono">
          Plan confirmé : {serverPlan.chunksPerVoice} {serverPlan.chunksPerVoice <= 1 ? 'bloc' : 'blocs'}/voix · {serverPlan.totalRequests} req ·
          ~{serverPlan.estimatedWaitSec} s
        </span>
        {#if serverPlan.oralAudit}
          <span class="vg-audit-score mono">Oralité {serverPlan.oralAudit.score}/100</span>
          {#if serverPlan.oralAudit.warnings.length > 0}
            <ul class="vg-audit-warnings">
              {#each serverPlan.oralAudit.warnings as warning}
                <li>{warning}</li>
              {/each}
            </ul>
          {/if}
        {/if}
      {/if}
      <label class="vg-inline">
        <input
          type="checkbox"
          checked={spellcheckEnabled}
          onchange={() => (spellcheckToggle = !spellcheckEnabled)}
        />
        Vérif. ortho
      </label>
    </div>

    {#if auditionTooLong}
      <div class="vg-warn">
        <span>
          {charCount} caractères pour une audition : teste les 2 premières phrases plutôt qu'une
          narration entière.
        </span>
        <button type="button" class="vg-secondary" onclick={keepFirstTwoSentences}>
          Garder les 2 premières phrases
        </button>
        <button type="button" class="vg-secondary" onclick={() => (purpose = 'full_narration')}>
          Basculer en Narration complète
        </button>
      </div>
    {/if}

    <div class="vg-options">
      <label><input type="checkbox" bind:checked={trimSilences} /> Nettoyer silences &gt; 400 ms</label>
      <label><input type="checkbox" bind:checked={normalizeLufs} /> Master -14.0 LUFS</label>
      <label title="Une prise identique déjà terminée est réutilisée sans nouvel appel API">
        <input type="checkbox" bind:checked={skipDuplicates} /> Ignorer doublons identiques (0 req)
      </label>
    </div>

    {#if submitError}<p class="vg-err">{submitError}</p>{/if}
  </div>

  <div class="vg-scroll" class:vg-off={voiceStudio.activeSubTab !== 'takes'}>
    <VoiceTakeBinPanel
      projectId={effectiveProjectId}
      compositionId={effectiveCompositionId}
      defaultStartUs={selectedVoiceClip?.start_us ?? 0}
      onReuseParams={reuseParams}
    />
  </div>

  {#if voiceStudio.activeSubTab === 'generate'}
    <div class="vg-footer">
      <div class="vg-footer-counts mono">
        <span>{charCount} car.</span>
        <span>{voiceCount} voix</span>
        <span>{serverPlan?.totalRequests ?? (charCount > 0 ? Math.max(1, Math.ceil(charCount / 1800)) * voiceCount : 0)} req</span>
      </div>
      <button type="button" class="vg-primary" onclick={runBatch} disabled={submitting || charCount === 0}>
        {#if submitting}
          Envoi en file…
        {:else if provider === 'gemini'}
          {`Générer ${voiceCount} voix (${serverPlan?.totalRequests ?? Math.max(1, Math.ceil(charCount / 1800)) * voiceCount} req · 0 €)`}
        {:else}
          {`Générer ${voiceCount} voix (Edge · gratuit)`}
        {/if}
      </button>
    </div>
  {/if}

  <VoiceLabModal
    bind:open={voiceStudio.labOpen}
    onSelectVoice={(id) => {
      voiceStudio.preferredProvider = 'gemini';
      provider = 'gemini';
      voiceIds = [id];
    }}
  />
</div>

<style>
  .vg-root {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    gap: 0;
    color: var(--text-primary);
    font-variant-numeric: tabular-nums;
  }
  .vg-scroll {
    display: flex;
    flex: 1 1 auto;
    flex-direction: column;
    gap: 10px;
    min-height: 0;
    overflow: auto;
    padding: 10px 10px 14px;
  }
  .vg-off {
    display: none;
  }
  .vg-subtabs {
    display: grid;
    flex: 0 0 auto;
    grid-template-columns: 1fr 1fr;
    gap: 4px;
    margin: 8px 10px 0;
    padding: 2px;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-capsule);
    background: var(--bg-surface);
  }
  .vg-subtabs button {
    min-width: 0;
    padding: 5px 6px;
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-secondary);
    font-size: 11.5px;
    cursor: pointer;
  }
  .vg-subtabs button.active {
    border-color: var(--accent-stroke);
    background: var(--bg-selection);
    color: var(--accent);
    font-weight: 600;
  }
  .vg-footer {
    position: sticky;
    bottom: 0;
    z-index: 2;
    display: flex;
    flex: 0 0 auto;
    align-items: center;
    gap: 10px;
    padding: 10px 12px 12px;
    border-top: 1px solid var(--separator);
    background: var(--bg-panel);
  }
  .vg-footer-counts {
    display: flex;
    flex-wrap: wrap;
    gap: 7px;
    color: var(--text-secondary);
    font-size: 11px;
  }
  .vg-engine-seg {
    display: grid;
    width: 100%;
    grid-template-columns: 1fr 1fr;
    gap: 4px;
    padding: 2px;
    border-radius: var(--radius-capsule);
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
  }
  .vg-engine-meta {
    display: flex;
    width: 100%;
    justify-content: space-between;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }
  .vg-engines {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: 6px;
  }
  .vg-engine-btn {
    justify-content: center;
    min-width: 0;
    padding: 5px 6px;
    text-align: center;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .vg-engine-meta .vg-quota-badge {
    margin: 0;
  }
  .vg-engine-meta .vg-lab-btn {
    padding: 4px 8px;
    font-size: 11px;
    white-space: nowrap;
  }
  .vg-steps {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 5px;
  }
  .vg-steps button {
    justify-content: center;
    min-width: 0;
    padding: 5px 4px;
  }
  .vg-controls,
  .vg-chips,
  .vg-options,
  .vg-estimate,
  .vg-warn,
  .vg-banner {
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
    padding: 5px 9px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-subtle);
    background: var(--bg-panel);
    color: var(--text-primary);
    cursor: pointer;
    font-size: 11.5px;
  }
  .vg-engine-btn.active,
  .vg-steps button.active,
  .vg-chip.active {
    border-color: var(--accent-stroke);
    background: var(--accent-soft);
    color: var(--accent);
    font-weight: 600;
  }
  .vg-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--text-muted);
  }
  .vg-dot.ok {
    background: var(--success);
  }
  .vg-quota-badge {
    font-size: 11px;
    color: var(--text-muted);
    margin-left: auto;
  }
  .vg-audit-score {
    color: var(--accent);
    font-size: 11px;
    font-weight: 700;
  }
  .vg-audit-warnings {
    flex-basis: 100%;
    margin: 0;
    padding-left: 18px;
    color: var(--warning);
    font-size: 11px;
  }
  .vg-banner,
  .vg-warn {
    justify-content: space-between;
    padding: 8px 10px;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    font-size: 11.5px;
  }
  .vg-warn {
    background: var(--warning-soft);
    border-color: color-mix(in srgb, var(--warning) 45%, transparent);
    color: var(--warning);
  }
  .vg-field {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 11px;
    color: var(--text-secondary);
  }
  .vg-field-wide {
    width: 100%;
  }
  .vg-inline {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11px;
    color: var(--text-secondary);
  }
  .vg-muted {
    color: var(--text-muted);
    font-size: 11px;
  }
  .vg-estimate-main {
    font-size: 11px;
    color: var(--text-secondary);
  }
  select,
  input[type='text'],
  textarea {
    background: var(--bg-app);
    color: var(--text-primary);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    padding: 6px 9px;
    font-size: 12px;
  }
  select:focus-visible,
  input[type='text']:focus-visible,
  textarea:focus-visible {
    outline: none;
    border-color: var(--accent-stroke);
  }
  .vg-primary {
    background: var(--accent);
    color: var(--accent-fg);
    border: none;
    border-radius: var(--radius-capsule);
    padding: 7px 14px;
    font-size: 12px;
    font-weight: 700;
    cursor: pointer;
    margin-left: auto;
    min-width: 0;
    max-width: 66%;
    text-align: center;
  }
  .vg-primary:hover:not(:disabled) {
    background: var(--accent-hover);
  }
  .vg-primary:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  .vg-err {
    color: var(--error);
    font-size: 11.5px;
  }
</style>
