<script lang="ts">
  import Icon from '../Icon.svelte';
  import MarkdownView from '../common/MarkdownView.svelte';
  import { skillsHub } from '../../lib/skillsHub.svelte';
  import { studio } from '../../lib/studio.svelte';
  import type { SkillSectionId } from '../../lib/types';

  let { section }: { section: SkillSectionId } = $props();

  const CREATE_TITLES: Record<SkillSectionId, string> = {
    video_montage: 'Nouveau skill Montage Vidéo',
    text_motion: 'Nouveau skill Texte & Motion',
    audio: 'Nouveau skill Audio & Voix',
    visual_research: 'Nouveau skill Recherche Visuelle',
    workflow_delivery: 'Nouveau skill Gouvernance & Livraison',
  };

  const activeSection = $derived(
    (skillsHub.pendingEditSection ?? studio.skillEditModal?.section ?? section) as SkillSectionId,
  );

  const missingRequiredFields = $derived.by(() => {
    const item = studio.skillEditModal?.item;
    if (!item) return [] as string[];
    const missing: string[] = [];
    if (!item.name_fr?.trim()) missing.push('Nom français');
    if (!item.category_fr?.trim()) missing.push('Catégorie');
    if (!item.summary_fr?.trim()) missing.push('Résumé court');
    if (!item.intent_fr?.trim()) missing.push('Intention');
    if (!item.use_when_fr?.trim()) missing.push('Quand l’utiliser');
    if (!item.prompt_template_fr?.trim()) missing.push('Consigne agent');
    return missing;
  });

  function closeEditModal(): void {
    skillsHub.pendingEditSection = null;
    studio.skillEditModal = null;
  }

  async function copyEntryCommand(cmd: string): Promise<void> {
    try {
      await navigator.clipboard.writeText(`track-content-desktop --compact ${cmd}`);
    } catch {
      // Clipboard indisponible
    }
  }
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

      {#if studio.skillGuideModal.use_when_fr || studio.skillGuideModal.not_when_fr || studio.skillGuideModal.entry_command}
        <div class="skill-meta-grid">
          {#if studio.skillGuideModal.use_when_fr}
            <div class="skill-meta-box ok">
              <div class="skill-meta-label">Quand l’utiliser</div>
              <div class="skill-meta-text">{studio.skillGuideModal.use_when_fr}</div>
            </div>
          {/if}
          {#if studio.skillGuideModal.not_when_fr}
            <div class="skill-meta-box warn">
              <div class="skill-meta-label">Quand ne pas l’utiliser</div>
              <div class="skill-meta-text">{studio.skillGuideModal.not_when_fr}</div>
            </div>
          {/if}
        </div>
        {#if studio.skillGuideModal.entry_command}
          <div class="skill-cmd-bar">
            <code class="skill-cmd-code">track-content-desktop --compact {studio.skillGuideModal.entry_command}</code>
            <button
              type="button"
              class="btn sm"
              onclick={() => void copyEntryCommand(studio.skillGuideModal?.entry_command ?? '')}
            >
              <Icon name="copy" size={12} /> Copier
            </button>
          </div>
        {/if}
      {/if}

      <div class="skill-md-scroll">
        <MarkdownView content={studio.skillGuideModal.markdown_guide || studio.skillGuideModal.summary_fr} />
      </div>

      <div class="skill-modal-actions">
        <button
          class="btn sm primary"
          onclick={() => {
            if (studio.skillGuideModal) {
              void studio.copySkillPrompt(studio.skillGuideModal.id, activeSection);
            }
          }}
        >
          <Icon name="copy" size={12} /> Copier la consigne agent
        </button>
        <button class="btn sm" onclick={() => (studio.skillGuideModal = null)}>Fermer</button>
      </div>
    </div>
  </div>
{/if}

{#if studio.skillEditModal}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div class="modal-scrim" onclick={closeEditModal}>
    <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
    <div class="modal-card wide" onclick={(e) => e.stopPropagation()}>
      <h2 class="skill-edit-title">
        {studio.skillEditModal.mode === 'edit' ? 'Modifier le skill' : CREATE_TITLES[activeSection]}
      </h2>
      <div class="skill-edit-fields">
        <label class="skill-field">
          <span>Nom français *</span>
          <input class="text-input" placeholder="Ex. Détourage sujet IA" bind:value={studio.skillEditModal.item.name_fr} />
        </label>
        <label class="skill-field">
          <span>Catégorie *</span>
          <input class="text-input" placeholder="Ex. Montage" bind:value={studio.skillEditModal.item.category_fr} />
        </label>
        <label class="skill-field">
          <span>Résumé court *</span>
          <input class="text-input" placeholder="Résumé en une phrase" bind:value={studio.skillEditModal.item.summary_fr} />
        </label>
        <label class="skill-field">
          <span>Intention *</span>
          <input class="text-input" placeholder="Objectif principal du skill" bind:value={studio.skillEditModal.item.intent_fr} />
        </label>
        <label class="skill-field">
          <span>Quand l’utiliser *</span>
          <textarea class="text-area" rows="2" placeholder="Conditions de déclenchement…" bind:value={studio.skillEditModal.item.use_when_fr}></textarea>
        </label>
        <label class="skill-field">
          <span>Quand ne pas l’utiliser</span>
          <textarea class="text-area" rows="2" placeholder="Contre-indications et alternatives…" bind:value={studio.skillEditModal.item.not_when_fr}></textarea>
        </label>
        <label class="skill-field">
          <span>Commande CLI d’entrée</span>
          <input class="text-input mono" placeholder="Ex. editing-studio retention audit" bind:value={studio.skillEditModal.item.entry_command} />
        </label>
        <label class="skill-field">
          <span>Modèle de consigne agent *</span>
          <textarea class="text-area" rows="3" placeholder="Instruction envoyée à l’agent…" bind:value={studio.skillEditModal.item.prompt_template_fr}></textarea>
        </label>
        <label class="skill-field">
          <span>Guide Markdown détaillé</span>
          <textarea class="text-area mono" rows="5" placeholder="Procédure détaillée en Markdown…" bind:value={studio.skillEditModal.item.markdown_guide}></textarea>
        </label>
      </div>
      {#if missingRequiredFields.length > 0}
        <div class="skill-missing-note">
          Champs requis manquants : {missingRequiredFields.join(', ')}.
        </div>
      {/if}
      <div class="skill-modal-actions">
        <button class="btn sm" onclick={closeEditModal}>Annuler</button>
        <button
          class="btn sm primary"
          disabled={missingRequiredFields.length > 0}
          onclick={() => {
            if (studio.skillEditModal) {
              void skillsHub.saveModalSkill(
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
  .skill-meta-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    margin-bottom: 8px;
  }
  .skill-meta-box {
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-subtle);
    background: var(--bg-elevated);
  }
  .skill-meta-box.ok {
    border-left: 3px solid var(--success);
  }
  .skill-meta-box.warn {
    border-left: 3px solid var(--warning);
  }
  .skill-meta-label {
    font-size: 11px;
    font-weight: 700;
    color: var(--text-muted);
    margin-bottom: 2px;
  }
  .skill-meta-text {
    font-size: 12px;
    color: var(--text-primary);
  }
  .skill-cmd-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 6px 10px;
    margin-bottom: 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
  }
  .skill-cmd-code {
    font-family: var(--font-mono);
    font-size: 11.5px;
    color: var(--text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .skill-edit-title {
    margin: 0 0 12px;
  }
  .skill-edit-fields {
    display: flex;
    flex-direction: column;
    gap: 8px;
    max-height: 60vh;
    overflow-y: auto;
    padding-right: 4px;
  }
  .skill-field {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 12px;
    color: var(--text-secondary);
  }
  .skill-missing-note {
    margin-top: 8px;
    font-size: 11.5px;
    color: var(--warning);
  }
  .skill-modal-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 12px;
  }
  .skill-md-scroll {
    max-height: 50vh;
    overflow: auto;
    padding: 12px;
    border-radius: var(--radius-sm);
    background: var(--bg-app);
    border: 1px solid var(--border-subtle);
  }
</style>
