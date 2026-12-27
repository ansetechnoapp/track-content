<script lang="ts">
  import Icon from '../Icon.svelte';
  import { app } from '../../lib/state.svelte';
  import { studio } from '../../lib/studio.svelte';

  let {
    domain,
  }: {
    domain: 'audio' | 'captions';
  } = $props();
</script>

<div class="bridge-card-wrap">
  {#if domain === 'audio'}
    <header class="bc-header">
      <h3 class="bc-title">Son & Voix</h3>
      <p class="bc-sub">
        Accès direct aux ateliers audio. Le pack SFX & Overlays CC0 local arrivera au Lot X4.
      </p>
    </header>

    <div class="bc-actions">
      <button
        type="button"
        class="bc-action-card"
        onclick={() => app.openStudioView('audio_workshop')}
      >
        <Icon name="volume" size={16} />
        <div>
          <div class="bc-action-title">Atelier Audio & Mixage</div>
          <div class="bc-action-sub">Pistes, ducking, EQ et résultats audio du projet</div>
        </div>
      </button>

      <button
        type="button"
        class="bc-action-card"
        onclick={() => app.openStudioView('audio_workshop')}
      >
        <Icon name="mic" size={16} />
        <div>
          <div class="bc-action-title">Voice Studio (Voix IA)</div>
          <div class="bc-action-sub">Générer une voix off ou une narration multi-voix</div>
        </div>
      </button>

      <button
        type="button"
        class="bc-action-card"
        onclick={() => studio.analyzeClipSilences()}
      >
        <Icon name="scissors" size={16} />
        <div>
          <div class="bc-action-title">Détecter & couper les silences</div>
          <div class="bc-action-sub">Analyse automatique sur le clip sélectionné</div>
        </div>
      </button>
    </div>
  {:else}
    <header class="bc-header">
      <h3 class="bc-title">Légendes & Sous-titres</h3>
      <p class="bc-sub">
        Synchronisation des sous-titres et pose rapide sur la timeline.
      </p>
    </header>

    <div class="bc-actions">
      <button
        type="button"
        class="bc-action-card"
        onclick={() => app.openStudioView('text_audio_workshop')}
      >
        <Icon name="text" size={16} />
        <div>
          <div class="bc-action-title">Atelier Texte & Sous-titres</div>
          <div class="bc-action-sub">Import sous-titres CapCut et synchronisation passages</div>
        </div>
      </button>

      <button
        type="button"
        class="bc-action-card"
        onclick={() => studio.addTextPreset('subtitle')}
      >
        <Icon name="plus" size={16} />
        <div>
          <div class="bc-action-title">Poser un sous-titre stylé</div>
          <div class="bc-action-sub">Ajoute un clip sous-titre à la tête de lecture</div>
        </div>
      </button>
    </div>
  {/if}
</div>

<style>
  .bridge-card-wrap {
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    color: var(--text-primary);
  }
  .bc-header {
    border-bottom: 1px solid var(--separator);
    padding-bottom: 8px;
  }
  .bc-title {
    margin: 0;
    font-size: 13px;
    font-weight: 600;
  }
  .bc-sub {
    margin: 3px 0 0;
    font-size: 11px;
    color: var(--text-secondary);
  }
  .bc-actions {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .bc-action-card {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    border-radius: var(--radius-panel);
    border: 1px solid var(--separator);
    background: var(--bg-surface);
    color: var(--text-primary);
    text-align: left;
    cursor: pointer;
    transition: background-color 120ms ease, border-color 120ms ease;
  }
  .bc-action-card:hover {
    background: var(--bg-surface-hover);
    border-color: var(--accent-stroke);
  }
  .bc-action-title {
    font-size: 12px;
    font-weight: 600;
  }
  .bc-action-sub {
    font-size: 11px;
    color: var(--text-secondary);
    margin-top: 2px;
  }
</style>
