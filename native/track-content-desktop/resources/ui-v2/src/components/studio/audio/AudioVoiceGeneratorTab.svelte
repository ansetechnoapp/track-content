<script lang="ts">
  import { audio } from '../../../lib/audio.svelte';

  const available = $derived(audio.state?.voice.available ?? false);
  const notice = $derived(
    audio.state?.voice.notice ??
      'La génération Edge TTS / Google Gemini reste pilotée par le runtime d’agents : elle n’est pas encore exposée par le pont UI v2.',
  );
  const maxChars = $derived(audio.voiceStep === 1 ? 1500 : 20000);
  const charCount = $derived(audio.voiceText.length);

  const STEPS = [
    { id: 1, label: 'Tester la voix' },
    { id: 2, label: 'Narration complète' },
    { id: 3, label: 'Timeline' },
  ] as const;
</script>

<div class="voice-tab">
  <div class="voice-provider">
    <button
      class="provider-btn"
      class:active={audio.voiceProvider === 'edge_tts'}
      disabled={!available}
      onclick={() => (audio.voiceProvider = 'edge_tts')}
    >
      Edge TTS <span class="provider-state muted">· {available ? 'Prêt' : 'Indisponible'}</span>
    </button>
    <button
      class="provider-btn"
      class:active={audio.voiceProvider === 'gemini'}
      disabled={!available}
      onclick={() => (audio.voiceProvider = 'gemini')}
    >
      Google Gemini <span class="provider-state muted">· {available ? 'Prêt' : 'Indisponible'}</span>
    </button>
  </div>

  <div class="voice-note muted">{notice}</div>

  <div class="voice-steps">
    {#each STEPS as step (step.id)}
      <button
        class="step"
        class:active={audio.voiceStep === step.id}
        onclick={() => (audio.voiceStep = step.id)}
      >
        <span class="step-num">{step.id}</span>
        {step.label}
      </button>
    {/each}
  </div>

  <div class="voice-grid">
    <label class="voice-field">
      <span>Mode</span>
      <select class="text-input" bind:value={audio.voiceMode} disabled={!available}>
        <option value="solo">Voix unique</option>
        <option value="duo">Duo</option>
      </select>
    </label>
    <label class="voice-field">
      <span>Profil</span>
      <select class="text-input" bind:value={audio.voiceProfile} disabled={!available}>
        <option value="standard">Standard</option>
        <option value="narratif">Narratif</option>
        <option value="dynamique">Dynamique</option>
      </select>
    </label>
    <label class="voice-field">
      <span>Langue</span>
      <input class="text-input" bind:value={audio.voiceLanguage} disabled={!available} />
    </label>
    <label class="voice-field">
      <span>Débit Edge ({audio.voiceRate >= 0 ? '+' : ''}{audio.voiceRate} %)</span>
      <input
        type="range"
        min="-30"
        max="30"
        step="1"
        bind:value={audio.voiceRate}
        disabled={!available}
      />
    </label>
  </div>

  <label class="voice-field">
    <span>
      Texte à générer · {charCount} / {maxChars} caractères
    </span>
    <textarea
      class="text-area"
      rows={audio.voiceStep === 1 ? 4 : 8}
      maxlength={maxChars}
      placeholder={audio.voiceStep === 1
        ? 'Extrait à écouter avant de lancer la narration complète…'
        : 'Texte complet de la narration…'}
      bind:value={audio.voiceText}
      disabled={!available}
    ></textarea>
  </label>

  <div class="voice-actions">
    <button
      class="btn xs"
      disabled={!available || charCount === 0 || charCount > maxChars}
      title={notice}
    >{audio.voiceProvider === 'gemini' ? 'Générer avec Gemini' : 'Générer avec Edge TTS'}</button>
    <button
      class="btn xs"
      disabled={!available || audio.voiceStep < 3}
      title={notice}
    >Insérer la prise candidate</button>
  </div>

  <div class="voice-note muted">
    La prise reste candidate tant qu’elle n’est pas validée à l’écoute dans l’inspecteur
    (À VALIDER → Valider la prise) : aucune insertion silencieuse n’est possible.
  </div>

  {#if !available}
    <div class="voice-note muted">
      Les commandes restent visibles mais inactives tant que le pont ne les expose pas :
      aucune génération n’est simulée.
    </div>
  {/if}
</div>

<style>
  .voice-tab {
    display: flex;
    flex-direction: column;
    gap: 9px;
    padding: 9px;
    font-size: 11.5px;
  }
  .voice-provider {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 5px;
  }
  .provider-btn {
    border: 1px solid var(--border-subtle, rgba(255, 255, 255, 0.12));
    background: none;
    color: var(--text-secondary);
    border-radius: 6px;
    padding: 6px 7px;
    font-size: 11px;
    text-align: left;
    cursor: pointer;
  }
  .provider-btn.active {
    color: var(--text-primary);
    border-color: var(--accent, #00c1cd);
    background: color-mix(in srgb, var(--accent, #00c1cd) 12%, transparent);
  }
  .provider-btn:disabled {
    cursor: not-allowed;
    opacity: 0.7;
  }
  .provider-state {
    font-size: 9.5px;
  }
  .voice-note {
    font-size: 10.5px;
    line-height: 1.45;
  }
  .voice-steps {
    display: flex;
    gap: 4px;
  }
  .step {
    flex: 1 1 0;
    display: flex;
    align-items: center;
    gap: 5px;
    padding: 5px 6px;
    border-radius: 6px;
    border: 1px solid var(--border-subtle, rgba(255, 255, 255, 0.1));
    background: none;
    color: var(--text-secondary);
    font-size: 10.5px;
    cursor: pointer;
  }
  .step.active {
    color: var(--text-primary);
    border-color: var(--accent, #00c1cd);
  }
  .step-num {
    display: grid;
    place-items: center;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: rgba(255, 255, 255, 0.08);
    font-size: 9.5px;
  }
  .voice-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 7px;
  }
  .voice-field {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 10.5px;
    min-width: 0;
  }
  .voice-field input[type='range'] {
    width: 100%;
  }
  .voice-actions {
    display: flex;
    gap: 6px;
  }
</style>
