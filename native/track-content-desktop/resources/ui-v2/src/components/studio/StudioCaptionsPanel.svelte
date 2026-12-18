<script lang="ts">
  import { app } from '../../lib/state.svelte';
  import { studio } from '../../lib/studio.svelte';
  import { studioX4, type CaptionStyle } from '../../lib/studio/studioX4.svelte';

  let subTab = $state<'auto' | 'transcript' | 'copyright'>('auto');

  const styles: { id: CaptionStyle; label: string }[] = [
    { id: 'doc_clean', label: 'Doc Propre' },
    { id: 'kinetic_yellow', label: 'Cinétique Jaune' },
    { id: 'pill_accent', label: 'Pilule Accent' },
    { id: 'minimal_bottom', label: 'Minimal Bas' },
  ];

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
        {#if studioX4.whisperProbe?.ready}
          <span class="cp-ok">Whisper local prêt</span>
        {:else}
          <span class="cp-warn">
            Whisper manquant : {studioX4.whisperProbe?.missing.join(', ') || 'non sondé'}
          </span>
        {/if}
      </div>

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
  .cp-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .cp-label { font-size: 11px; color: var(--text-secondary); }
  .cp-select {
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
