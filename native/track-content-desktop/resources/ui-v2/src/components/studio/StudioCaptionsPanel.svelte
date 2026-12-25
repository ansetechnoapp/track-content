<script lang="ts">
  import { app } from '../../lib/state.svelte';
  import { studio } from '../../lib/studio.svelte';
  import { settingsStore } from '../../lib/settings.svelte';
  import { connectionsHub } from '../../lib/connectionsHub.svelte';
  import {
    studioX4,
    type CaptionEngine,
    type CaptionPrivacyMode,
    type CaptionStyle,
  } from '../../lib/studio/studioX4.svelte';

  let subTab = $state<'auto' | 'transcript' | 'copyright'>('auto');

  const styles: { id: CaptionStyle; label: string }[] = [
    { id: 'doc_clean', label: 'Doc Propre' },
    { id: 'kinetic_yellow', label: 'Cinétique Jaune' },
    { id: 'pill_accent', label: 'Pilule Accent' },
    { id: 'minimal_bottom', label: 'Minimal Bas' },
  ];

  const engines: { id: CaptionEngine; label: string }[] = [
    { id: 'auto', label: 'Auto (Cloud 0 € → Local)' },
    { id: 'gemini', label: 'Gemini Transcribe 1' },
    { id: 'groq', label: 'Groq Whisper Turbo' },
    { id: 'cloudflare', label: 'Cloudflare AI' },
    { id: 'local', label: 'Whisper local' },
  ];

  const privacyModes: { id: CaptionPrivacyMode; label: string }[] = [
    { id: 'standard', label: 'Standard (Gemini → Groq → CF)' },
    { id: 'private_zdr', label: 'Privé ZDR (Groq → CF → Local)' },
  ];

  const engineNames: Record<CaptionEngine | 'none', string> = {
    auto: 'Auto',
    gemini: 'Gemini',
    groq: 'Groq',
    cloudflare: 'Cloudflare',
    local: 'Whisper local',
    none: 'aucun',
  };

  let groqKey = $state('');
  let cfAccountId = $state('');
  let cfToken = $state('');

  const probe = $derived(studioX4.whisperProbe);
  const gemini = $derived(probe?.cloudProviders.find((p) => p.id === 'gemini'));
  const cloudReady = $derived(
    !!probe && probe.recommendedEngine !== 'local' && probe.recommendedEngine !== 'none',
  );

  async function saveGroq(): Promise<void> {
    if (await studioX4.saveCloudSttConfig({ provider: 'groq', apiKey: groqKey.trim() })) {
      groqKey = '';
    }
  }

  async function saveCloudflare(): Promise<void> {
    const saved = await studioX4.saveCloudSttConfig({
      provider: 'cloudflare',
      apiKey: cfToken.trim() || undefined,
      accountId: cfAccountId.trim() || undefined,
    });
    if (saved) {
      cfAccountId = '';
      cfToken = '';
    }
  }

  $effect(() => {
    const _compKey = `${studio.activeComp?.composition_id ?? ''}:${studio.activeComp?.revision ?? 0}`;
    void _compKey;
    if (!studioX4.whisperProbe) {
      void studioX4.probeWhisper();
    }
    if (subTab === 'transcript') {
      void studioX4.refreshTranscript();
    } else if (subTab === 'copyright') {
      void studioX4.runCopyrightAudit();
    }
  });

  function fmtSec(us: number): string {
    return `${(us / 1_000_000).toFixed(1)}s`;
  }
</script>

<div class="captions-panel">
  <div class="cp-seg">
    <button type="button" class="cp-seg-btn" class:active={subTab === 'auto'} onclick={() => (subTab = 'auto')}>
      Auto (2 clics)
    </button>
    <button type="button" class="cp-seg-btn" class:active={subTab === 'transcript'} onclick={() => (subTab = 'transcript')}>
      Transcription
    </button>
    <button type="button" class="cp-seg-btn" class:active={subTab === 'copyright'} onclick={() => (subTab = 'copyright')}>
      Droits YouTube
    </button>
  </div>

  {#if studioX4.error}
    <div class="cp-error">{studioX4.error}</div>
  {/if}

  <div class="cp-body">
    {#if subTab === 'auto'}
      <div class="cp-status">
        {#if !probe}
          <span class="cp-hint">Vérification des moteurs…</span>
        {:else if cloudReady}
          <span class="cp-ok">Cloud 0 € prêt ({engineNames[probe.recommendedEngine]})</span>
        {:else if probe.ready}
          <span class="cp-ok">Whisper local prêt</span>
        {:else if probe.cloudReady}
          <span class="cp-warn">Moteurs cloud en pause de quota. Réessayez plus tard.</span>
        {:else}
          <span class="cp-warn">
            Aucun moteur prêt : ajoutez une clé gratuite ci-dessous ou installez {probe.missing.join(', ')}.
          </span>
        {/if}
        {#if studioX4.lastEngineUsed}
          <span class="cp-badge">Dernier moteur : {engineNames[studioX4.lastEngineUsed]}</span>
        {/if}
      </div>

      <div class="cp-row">
        <label class="cp-label" for="cp-engine">Moteur</label>
        <select id="cp-engine" class="cp-select" bind:value={studioX4.captionEngine}>
          {#each engines as engine}
            <option
              value={engine.id}
              disabled={engine.id === 'gemini' && studioX4.captionPrivacyMode === 'private_zdr'}
            >
              {engine.label}
            </option>
          {/each}
        </select>
      </div>

      <div class="cp-row">
        <label class="cp-label" for="cp-privacy">Confidentialité</label>
        <select
          id="cp-privacy"
          class="cp-select"
          bind:value={studioX4.captionPrivacyMode}
          onchange={() => {
            if (studioX4.captionPrivacyMode === 'private_zdr' && studioX4.captionEngine === 'gemini') {
              studioX4.captionEngine = 'auto';
            }
          }}
        >
          {#each privacyModes as mode}
            <option value={mode.id}>{mode.label}</option>
          {/each}
        </select>
      </div>
      {#if studioX4.captionEngine !== 'local'}
        <p class="cp-hint">
          {studioX4.captionPrivacyMode === 'private_zdr'
            ? 'Groq : activez aussi « Zero Data Retention » dans les Data Controls de votre compte.'
            : 'La voix est envoyée au moteur choisi. Google peut réutiliser les données de son offre gratuite.'}
        </p>
      {/if}

      <div class="cp-row">
        <label class="cp-label" for="cp-lang">Langue</label>
        <select id="cp-lang" class="cp-select" bind:value={studioX4.captionLanguage}>
          <option value="fr">Français</option>
          <option value="en">Anglais</option>
          <option value="auto">Auto</option>
        </select>
      </div>

      <div class="cp-styles">
        {#each styles as st}
          <button
            type="button"
            class="cp-style-card"
            class:active={studioX4.captionStyle === st.id}
            onclick={() => (studioX4.captionStyle = st.id)}
          >
            <span class="cp-style-preview preview-{st.id}" aria-hidden="true">
              {#if st.id === 'kinetic_yellow'}
                <span>MOT <mark>CLÉ</mark></span>
              {:else if st.id === 'pill_accent'}
                <span class="cp-pill-sample">Légende</span>
              {:else if st.id === 'minimal_bottom'}
                <span>Sous-titre</span>
              {:else}
                <span class="cp-doc-sample">Texte net</span>
              {/if}
            </span>
            <span class="cp-style-name">{st.label}</span>
          </button>
        {/each}
      </div>

      <details class="cp-keys">
        <summary>Clés Cloud 0 € (Keyring Windows)</summary>
        <div class="cp-keys-body">
          {#each probe?.cloudProviders ?? [] as provider (provider.id)}
            <div class="cp-key-status">
              <span class={provider.configured ? 'cp-ok' : 'cp-label'}>
                {provider.label} : {provider.configured ? (provider.maskedHint ?? 'configuré') : 'non configuré'}
              </span>
              {#if provider.configured}
                <span class="cp-hint">{provider.quotaRemainingHint}</span>
              {/if}
            </div>
          {/each}
          <p class="cp-hint">
            {gemini?.configured
              ? 'Gemini réutilise la clé de Voice Studio.'
              : 'La clé Gemini s’ajoute dans Voice Studio.'}
          </p>
          <button
            type="button"
            class="cp-btn-link"
            onclick={() => {
              connectionsHub.setFocusService('groq');
              settingsStore.setTab('connections');
              app.openScreen('settings');
            }}
          >
            Tout gérer dans Paramètres →
          </button>

          <input
            type="password"
            class="cp-seg-input"
            autocomplete="off"
            aria-label="Groq API Key"
            placeholder="Groq API Key"
            bind:value={groqKey}
          />
          <div class="cp-key-actions">
            <button
              type="button"
              class="cp-btn-sec"
              disabled={studioX4.cloudConfigSaving || !groqKey.trim()}
              onclick={() => void saveGroq()}
            >
              Enregistrer Groq
            </button>
            <button
              type="button"
              class="cp-btn-sec"
              disabled={studioX4.cloudConfigSaving}
              onclick={() => void studioX4.saveCloudSttConfig({ provider: 'groq', delete: true })}
            >
              Effacer
            </button>
          </div>

          <input
            type="password"
            class="cp-seg-input"
            autocomplete="off"
            aria-label="Cloudflare Account ID"
            placeholder="Cloudflare Account ID"
            bind:value={cfAccountId}
          />
          <input
            type="password"
            class="cp-seg-input"
            autocomplete="off"
            aria-label="Cloudflare API Token"
            placeholder="Cloudflare API Token"
            bind:value={cfToken}
          />
          <div class="cp-key-actions">
            <button
              type="button"
              class="cp-btn-sec"
              disabled={studioX4.cloudConfigSaving || !(cfAccountId.trim() || cfToken.trim())}
              onclick={() => void saveCloudflare()}
            >
              Enregistrer Cloudflare
            </button>
            <button
              type="button"
              class="cp-btn-sec"
              disabled={studioX4.cloudConfigSaving}
              onclick={() => void studioX4.saveCloudSttConfig({ provider: 'cloudflare', delete: true })}
            >
              Effacer
            </button>
          </div>
        </div>
      </details>

      <div class="cp-actions">
        <button
          type="button"
          class="cp-btn-primary"
          disabled={studioX4.captionGenerating}
          onclick={() => void studioX4.generateCaptions()}
        >
          {studioX4.captionGenerating ? 'Génération...' : 'Générer les légendes'}
        </button>
        <button
          type="button"
          class="cp-btn-sec"
          onclick={() => void studioX4.applyCaptionStyleBatch(studioX4.captionStyle)}
        >
          Appliquer le style en lot
        </button>
        <button
          type="button"
          class="cp-btn-link"
          onclick={() => app.openStudioView('text_audio_workshop')}
        >
          Atelier Texte & Sous-titres →
        </button>
      </div>
    {:else if subTab === 'transcript'}
      {#if studioX4.transcriptSegments.length === 0}
        <div class="cp-empty">Aucun segment de légende dans la composition.</div>
      {:else}
        <div class="cp-list">
          {#each studioX4.transcriptSegments as seg (seg.clipId)}
            <div class="cp-seg-item">
              <div class="cp-seg-top">
                <button type="button" class="cp-tc" onclick={() => studio.seek(seg.startUs)}>
                  {fmtSec(seg.startUs)}
                </button>
                {#if seg.isFiller}
                  <span class="cp-filler">Hésitation</span>
                {/if}
                <button
                  type="button"
                  class="cp-ripple-btn"
                  onclick={() => void studioX4.deleteTranscriptRipple(seg.clipId, true)}
                >
                  Couper (Ripple)
                </button>
              </div>
              <input
                type="text"
                class="cp-seg-input"
                value={seg.text}
                onblur={(e) => {
                  const val = e.currentTarget.value;
                  if (val !== seg.text) {
                    void studioX4.updateTranscriptText(seg.clipId, val);
                  }
                }}
                onkeydown={(e) => {
                  if (e.key === 'Enter') {
                    const val = e.currentTarget.value;
                    if (val !== seg.text) {
                      void studioX4.updateTranscriptText(seg.clipId, val);
                    }
                  }
                }}
              />
            </div>
          {/each}
        </div>
      {/if}
    {:else}
      <div class="cp-audit-top">
        <button
          type="button"
          class="cp-btn-primary"
          disabled={studioX4.copyrightLoading}
          onclick={() => void studioX4.runCopyrightAudit()}
        >
          {studioX4.copyrightLoading ? 'Audit...' : 'Auditer la monétisation'}
        </button>
        {#if studioX4.copyrightReport}
          <span class="cp-score">
            Score : {studioX4.copyrightReport.monetizationScore}/100 ({studioX4.copyrightReport.verdict})
          </span>
        {/if}
      </div>

      {#if studioX4.copyrightReport?.syntheticDisclosureRecommended}
        <div class="cp-disclosure">
          Contenu IA détecté : cochez la déclaration « contenu modifié ou synthétique » dans YouTube Studio.
        </div>
      {/if}

      {#if studioX4.copyrightReport}
        <div class="cp-list">
          {#each studioX4.copyrightReport.findings as f}
            <button type="button" class="cp-finding" onclick={() => studio.seek(f.startUs)}>
              <span class="cp-finding-code">{f.severity.toUpperCase()} · {f.code}</span>
              <span class="cp-finding-msg">{f.message}</span>
            </button>
          {/each}
        </div>
      {/if}
    {/if}
  </div>
</div>

<style>
  .captions-panel {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    padding: 10px;
    gap: 8px;
    color: var(--text-primary);
  }
  .cp-seg {
    display: flex;
    gap: 4px;
  }
  .cp-seg-btn {
    flex: 1;
    padding: 5px 6px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--separator);
    background: var(--bg-surface);
    color: var(--text-secondary);
    font-size: 11px;
    cursor: pointer;
  }
  .cp-seg-btn.active {
    background: var(--accent-soft);
    color: var(--accent);
    border-color: var(--accent-stroke);
    font-weight: 600;
  }
  .cp-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .cp-status,
  .cp-disclosure {
    padding: 6px 8px;
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    border: 1px solid var(--separator);
    font-size: 11px;
  }
  .cp-ok { color: var(--success); }
  .cp-warn { color: var(--warning); }
  .cp-error { color: var(--error); font-size: 11px; }
  .cp-status {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
  }
  .cp-hint {
    margin: 0;
    font-size: 10.5px;
    line-height: 1.35;
    color: var(--text-muted);
  }
  .cp-badge {
    padding: 1px 7px;
    border-radius: var(--radius-pill);
    background: var(--accent-soft);
    color: var(--accent);
    font-size: 10px;
  }
  .cp-keys {
    border: 1px solid var(--separator);
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    font-size: 11px;
  }
  .cp-keys summary {
    padding: 6px 8px;
    color: var(--text-secondary);
    cursor: pointer;
  }
  .cp-keys-body {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 2px 8px 8px;
  }
  .cp-key-status {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .cp-key-actions {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 6px;
  }
  .cp-btn-sec:disabled,
  .cp-btn-primary:disabled {
    opacity: 0.55;
    cursor: default;
  }
  .cp-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .cp-label { font-size: 11px; color: var(--text-secondary); }
  .cp-select {
    min-width: 0;
    padding: 4px 8px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--separator);
    background: var(--bg-surface);
    color: var(--text-primary);
    font-size: 11px;
  }
  .cp-styles {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
  }
  .cp-style-card {
    display: flex;
    flex-direction: column;
    gap: 5px;
    padding: 6px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--separator);
    background: var(--bg-surface);
    color: var(--text-primary);
    font-size: 11px;
    cursor: pointer;
    text-align: center;
  }
  .cp-style-preview {
    height: 38px;
    width: 100%;
    border-radius: var(--radius-sm);
    background: var(--bg-app);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 4px 6px;
    font-size: 11px;
    color: var(--text-primary);
    overflow: hidden;
  }
  .cp-doc-sample {
    font-weight: 600;
    letter-spacing: 0.01em;
    padding: 1px 6px;
    border-radius: 3px;
    background: color-mix(in srgb, var(--bg-panel) 72%, transparent);
  }
  .preview-kinetic_yellow {
    text-transform: uppercase;
    font-weight: 800;
    letter-spacing: 0.02em;
  }
  .preview-kinetic_yellow mark {
    background: transparent;
    color: var(--warning);
  }
  .cp-pill-sample {
    background: var(--accent);
    color: var(--accent-fg);
    border-radius: var(--radius-pill);
    padding: 2px 8px;
    font-weight: 700;
    font-size: 10.5px;
  }
  .preview-minimal_bottom {
    align-items: flex-end;
    font-size: 10px;
    opacity: 0.9;
  }
  .cp-style-name {
    font-size: 11px;
    line-height: 1.2;
  }
  .cp-style-card.active {
    border-color: var(--accent-stroke);
    background: var(--accent-soft);
    color: var(--accent);
    font-weight: 600;
  }
  .cp-actions,
  .cp-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .cp-btn-primary {
    padding: 7px 10px;
    border-radius: var(--radius-sm);
    border: 0;
    background: var(--accent);
    color: var(--bg-canvas);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }
  .cp-btn-sec,
  .cp-btn-link {
    padding: 6px 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--separator);
    background: var(--bg-surface);
    color: var(--text-primary);
    font-size: 11px;
    cursor: pointer;
  }
  .cp-seg-item,
  .cp-finding {
    padding: 7px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--separator);
    background: var(--bg-surface);
    display: flex;
    flex-direction: column;
    gap: 4px;
    text-align: left;
  }
  .cp-seg-top {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .cp-tc {
    border: 0;
    background: var(--accent-soft);
    color: var(--accent);
    border-radius: var(--radius-sm);
    padding: 2px 6px;
    font-size: 10px;
    cursor: pointer;
  }
  .cp-filler {
    font-size: 10px;
    color: var(--warning);
  }
  .cp-ripple-btn {
    margin-left: auto;
    border: 1px solid var(--separator);
    background: transparent;
    color: var(--error);
    border-radius: var(--radius-sm);
    padding: 2px 6px;
    font-size: 10px;
    cursor: pointer;
  }
  .cp-seg-input {
    width: 100%;
    padding: 4px 6px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--separator);
    background: var(--bg-canvas);
    color: var(--text-primary);
    font-size: 11px;
  }
  .cp-audit-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .cp-score { font-size: 12px; font-weight: 600; }
  .cp-finding-code { font-size: 10px; font-weight: 700; color: var(--warning); }
  .cp-finding-msg { font-size: 11px; color: var(--text-secondary); }
  .cp-empty { padding: 16px; text-align: center; font-size: 11px; color: var(--text-secondary); }
</style>
