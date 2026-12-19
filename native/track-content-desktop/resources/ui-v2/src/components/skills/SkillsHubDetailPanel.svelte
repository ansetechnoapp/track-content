<script lang="ts">
  import Icon from '../Icon.svelte';
  import MarkdownView from '../common/MarkdownView.svelte';
  import { skillsHub } from '../../lib/skillsHub.svelte';
  import { studio } from '../../lib/studio.svelte';
  import type { SkillItem, SkillSectionId } from '../../lib/types';

  let {
    entry,
  }: {
    entry: { section: SkillSectionId; sectionLabel: string; item: SkillItem; softDeleted: boolean };
  } = $props();

  let confirmHardDelete = $state(false);
  let copiedKind = $state<'cmd' | 'prompt' | null>(null);

  $effect(() => {
    void entry.item.id;
    confirmHardDelete = false;
  });

  async function copyText(text: string, kind: 'cmd' | 'prompt'): Promise<void> {
    try {
      await navigator.clipboard.writeText(text);
      copiedKind = kind;
      window.setTimeout(() => {
        if (copiedKind === kind) copiedKind = null;
      }, 1500);
    } catch {
      // Clipboard indisponible
    }
  }

  function handleCopyPrompt(): void {
    if (studio.activeComp) {
      void studio.copySkillPrompt(entry.item.id, entry.section);
    } else {
      void copyText(entry.item.prompt_template_fr, 'prompt');
    }
  }
</script>

<article class="sh-detail">
  <header class="sh-detail-head">
    <div class="sh-badges">
      <span class="sh-badge level">Niveau 0 · Logiciel</span>
      <span class="sh-badge section">{entry.sectionLabel}</span>
      <span class="sh-badge" class:custom={entry.item.is_user_managed}>
        {entry.item.is_user_managed ? 'Personnalisé' : 'Intégré'}
      </span>
      {#if entry.softDeleted}
        <span class="sh-badge warn">Masqué</span>
      {/if}
    </div>
    <h2 class="sh-detail-title">{entry.item.name_fr}</h2>
    <div class="sh-detail-id">{entry.item.id} · {entry.item.category_fr}</div>
    <p class="sh-detail-summary">{entry.item.summary_fr}</p>
  </header>

  <section class="sh-triggers-grid">
    <div class="sh-trigger-card ok">
      <div class="sh-trigger-title">Quand l’utiliser</div>
      <div class="sh-trigger-body">{entry.item.use_when_fr || 'Non précisé.'}</div>
    </div>
    <div class="sh-trigger-card warn">
      <div class="sh-trigger-title">Quand ne pas l’utiliser</div>
      <div class="sh-trigger-body">{entry.item.not_when_fr || 'Aucune contre-indication précisée.'}</div>
    </div>
  </section>

  {#if entry.item.entry_command}
    <section class="sh-block">
      <div class="sh-block-head">
        <span>Commande CLI d’entrée</span>
        <button
          type="button"
          class="btn sm"
          onclick={() => void copyText(`track-content-desktop --compact ${entry.item.entry_command}`, 'cmd')}
        >
          <Icon name={copiedKind === 'cmd' ? 'check' : 'copy'} size={12} />
          <span>{copiedKind === 'cmd' ? 'Copié' : 'Copier la commande'}</span>
        </button>
      </div>
      <code class="sh-cmd-line">track-content-desktop --compact {entry.item.entry_command}</code>
    </section>
  {/if}

  <section class="sh-block">
    <div class="sh-block-head">
      <span>Consigne agent</span>
      <button type="button" class="btn sm primary" onclick={handleCopyPrompt}>
        <Icon name={copiedKind === 'prompt' ? 'check' : 'copy'} size={12} />
        <span>{copiedKind === 'prompt' ? 'Copié' : studio.activeComp ? 'Copier la consigne Studio' : 'Copier la consigne'}</span>
      </button>
    </div>
    <p class="sh-prompt-box">{entry.item.prompt_template_fr}</p>
  </section>

  <section class="sh-block">
    <div class="sh-block-head">
      <span>Procédure détaillée</span>
    </div>
    <div class="sh-md-panel">
      <MarkdownView content={entry.item.markdown_guide || entry.item.summary_fr} />
    </div>
  </section>

  <footer class="sh-detail-actions">
    <button
      type="button"
      class="btn sm"
      onclick={() => skillsHub.openEditModal(entry.section, entry.item)}
    >
      <Icon name="edit" size={12} /> Modifier
    </button>
    {#if entry.softDeleted}
      <button
        type="button"
        class="btn sm"
        onclick={() => void skillsHub.softDelete(entry.section, entry.item.id, false)}
      >
        <Icon name="refresh" size={12} /> Restaurer
      </button>
      {#if confirmHardDelete}
        <button
          type="button"
          class="btn sm danger"
          onclick={() => void skillsHub.hardDelete(entry.section, entry.item.id)}
        >
          Confirmer la suppression définitive
        </button>
        <button type="button" class="btn sm" onclick={() => (confirmHardDelete = false)}>Annuler</button>
      {:else}
        <button type="button" class="btn sm" onclick={() => (confirmHardDelete = true)}>
          <Icon name="trash" size={12} /> Supprimer définitivement
        </button>
      {/if}
    {:else}
      <button
        type="button"
        class="btn sm"
        onclick={() => void skillsHub.softDelete(entry.section, entry.item.id, true)}
      >
        <Icon name="trash" size={12} /> Masquer
      </button>
    {/if}
  </footer>
</article>
