<script lang="ts">
  import { app } from '../../lib/state.svelte';

  type CreateStep = 'format' | 'details';
  let step = $state<CreateStep>('format');
  let format = $state<'16:9' | '9:16'>('16:9');
  let profile = $state<'standard' | 'short' | 'podcast' | 'tutorial'>('standard');

  const PROFILES: Array<{ id: 'standard' | 'short' | 'podcast' | 'tutorial'; label: string; desc: string }> = [
    { id: 'standard', label: 'Standard', desc: 'Montage éditorial complet (narration, B-roll, motion)' },
    { id: 'short', label: 'Short / Reel', desc: 'Format court rythmé, sous-titres dynamiques' },
    { id: 'podcast', label: 'Podcast / Facecam', desc: 'Multicam, découpage silences et chapitres' },
    { id: 'tutorial', label: 'Tutoriel / Démo', desc: 'Captures écran, zoom et annotations' },
  ];

  function resetAndClose() {
    step = 'format';
    app.closeCreateModal();
  }
</script>

{#if app.createModalOpen}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div class="modal-scrim" onclick={resetAndClose}>
    <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
    <div class="modal-card" style="width:min(540px, 94vw);" onclick={(e) => e.stopPropagation()}>
      <div class="panel-eyebrow">Registre canonique · Étape {step === 'format' ? '1/2' : '2/2'}</div>
      <h2 style="margin:2px 0 6px;">Nouveau projet vidéo</h2>

      {#if step === 'format'}
        <p class="sec" style="margin:0 0 12px; font-size:12.5px;">
          Choisissez le format de sortie et le profil de production.
        </p>

        <div style="display:grid; grid-template-columns:1fr 1fr; gap:8px; margin-bottom:12px;">
          <button
            type="button"
            class="btn"
            class:primary={format === '16:9'}
            onclick={() => (format = '16:9')}
          >
            16:9 Paysage (1920×1080)
          </button>
          <button
            type="button"
            class="btn"
            class:primary={format === '9:16'}
            onclick={() => (format = '9:16')}
          >
            9:16 Vertical (1080×1920)
          </button>
        </div>

        <div style="display:grid; gap:6px; margin-bottom:14px;">
          {#each PROFILES as p}
            <button
              type="button"
              class="btn"
              style="justify-content:flex-start; text-align:left; flex-direction:column; align-items:flex-start; padding:8px 10px;"
              class:primary={profile === p.id}
              onclick={() => (profile = p.id)}
            >
              <strong>{p.label}</strong>
              <span class="sec" style="font-size:11.5px;">{p.desc}</span>
            </button>
          {/each}
        </div>

        <div style="display:flex; justify-content:flex-end; gap:8px;">
          <button type="button" class="btn sm" onclick={resetAndClose}>Annuler</button>
          <button type="button" class="btn sm primary" onclick={() => (step = 'details')}>
            Continuer vers le titre
          </button>
        </div>
      {:else}
        <div style="display:flex; align-items:center; justify-content:space-between; margin-bottom:10px; font-size:12px;">
          <span class="sec">Format : <strong>{format}</strong> · Profil : <strong>{profile}</strong></span>
          <button type="button" class="btn sm" onclick={() => (step = 'format')}>Changer</button>
        </div>

        <input
          class="text-input"
          style="width:100%; margin-bottom:10px;"
          placeholder="Titre exact du nouveau projet…"
          bind:value={app.createTitle}
        />

        {#if app.createPreview}
          <pre class="preview-receipt mono">{JSON.stringify(app.createPreview, null, 2)}</pre>
        {/if}

        <div style="display:flex; justify-content:flex-end; gap:8px;">
          <button type="button" class="btn sm" onclick={resetAndClose}>Annuler</button>
          <button type="button" class="btn sm" disabled={app.createBusy} onclick={() => void app.previewCreate()}>
            Vérifier le projet
          </button>
          <button
            type="button"
            class="btn sm primary"
            disabled={app.createBusy || !app.createPreview}
            onclick={() => void app.confirmCreate()}
          >
            Créer et ouvrir le Studio
          </button>
        </div>
      {/if}
    </div>
  </div>
{/if}
