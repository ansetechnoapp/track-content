<script lang="ts">
  import Icon from '../Icon.svelte';
  import { studio } from '../../lib/studio.svelte';

  type SkillSectionId = 'video_montage' | 'text_motion' | 'audio' | 'visual_research';

  let { section }: { section: SkillSectionId } = $props();

  const CREATE_TITLES: Record<SkillSectionId, string> = {
    video_montage: 'Nouveau skill Montage Vidéo',
    text_motion: 'Nouveau skill Texte & Motion',
    audio: 'Nouveau skill Audio & Voix',
    visual_research: 'Nouveau skill Recherche Visuelle',
  };

  const activeSection = $derived((studio.skillEditModal?.section ?? section) as SkillSectionId);
</script>

{#if studio.skillGuideModal}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div class="modal-scrim" onclick={() => (studio.skillGuideModal = null)}>
    <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
    <div class="modal-card wide" onclick={(e) => e.stopPropagation()}>
      <div class="skill-modal-head">
        <div>
          <div class="panel-eyebrow">{studio.skillGuideModal.category_fr}</div>
          <h2 class="skill-modal-title">{studio.skillGuideModal.name_fr}</h2>
        </div>
        <button class="icon-btn" aria-label="Fermer" onclick={() => (studio.skillGuideModal = null)}>
          <Icon name="close" size={14} />
        </button>
      </div>
      <pre class="skill-md mono">{studio.skillGuideModal.markdown_guide || studio.skillGuideModal.summary_fr}</pre>
      <div class="skill-modal-actions">
        <button
          class="btn sm primary"
          onclick={() => {
            if (studio.skillGuideModal) {
              void studio.copySkillPrompt(studio.skillGuideModal.id, section);
            }
          }}
        >
          Copier la consigne agent
        </button>
        <button class="btn sm" onclick={() => (studio.skillGuideModal = null)}>Fermer</button>
      </div>
    </div>
  </div>
{/if}

{#if studio.skillEditModal}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div class="modal-scrim" onclick={() => (studio.skillEditModal = null)}>
    <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
    <div class="modal-card" onclick={(e) => e.stopPropagation()}>
      <h2 class="skill-edit-title">
        {studio.skillEditModal.mode === 'edit' ? 'Modifier le skill' : CREATE_TITLES[activeSection]}
      </h2>
      <div class="skill-edit-fields">
        <input class="text-input" placeholder="Nom français" bind:value={studio.skillEditModal.item.name_fr} />
        <input class="text-input" placeholder="Catégorie" bind:value={studio.skillEditModal.item.category_fr} />
        <input class="text-input" placeholder="Résumé court" bind:value={studio.skillEditModal.item.summary_fr} />
        <textarea class="text-area" rows="3" placeholder="Modèle de consigne agent…" bind:value={studio.skillEditModal.item.prompt_template_fr}></textarea>
        <textarea class="text-area mono" rows="5" placeholder="Guide Markdown…" bind:value={studio.skillEditModal.item.markdown_guide}></textarea>
      </div>
      <div class="skill-modal-actions">
        <button class="btn sm" onclick={() => (studio.skillEditModal = null)}>Annuler</button>
        <button
          class="btn sm primary"
          onclick={() => {
            if (studio.skillEditModal) {
              void studio.saveSkill(
                studio.skillEditModal.item,
                studio.skillEditModal.mode === 'edit',
                activeSection,
              );
            }
          }}
        >
          Enregistrer
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .skill-modal-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 10px;
  }
  .skill-modal-title {
    margin: 2px 0 0;
  }
  .skill-edit-title {
    margin: 0 0 12px;
  }
  .skill-edit-fields {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .skill-modal-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 12px;
  }
  .skill-md {
    max-height: 55vh;
    overflow: auto;
    padding: 12px;
    border-radius: 8px;
    background: var(--bg-app);
    font-size: 12px;
    line-height: 1.5;
    white-space: pre-wrap;
    word-break: break-word;
    margin: 0;
  }
</style>
