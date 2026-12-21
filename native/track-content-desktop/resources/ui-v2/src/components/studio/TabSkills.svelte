<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import Icon from '../Icon.svelte';
  import MarkdownView from '../common/MarkdownView.svelte';
  import { app } from '../../lib/state.svelte';
  import { skillsHub } from '../../lib/skillsHub.svelte';
  import { studio } from '../../lib/studio.svelte';
  import type { SkillItem, SkillSectionId } from '../../lib/types';

  let selectedCategory = $state<string>('__all__');
  let openGuideId = $state<string | null>(null);
  let openMenuId = $state<string | null>(null);
  let openInfoInMenu = $state(false);
  let showRestoreMenu = $state(false);
  let noticeText = $state<string | null>(null);
  let deletedNotice = $state<{ id: string; name: string } | null>(null);
  let gridEl = $state<HTMLElement | null>(null);
  let colCount = $state(2);
  let loadedOnce = $state(false);

  /** `video_montage` (Vue 1), `text_motion` (Vue 4), `audio` (Vue 5), `visual_research` (Vue 3) ou `workflow_delivery` — même composant, même CRUD. */
  let { section = 'video_montage' }: {
    section?: SkillSectionId;
  } = $props();

  const payload = $derived(studio.skillsPayload(section));
  const softDeletedSet = $derived(new Set(payload?.softDeletedIds ?? []));

  const allActive = $derived(
    (payload?.items ?? []).filter((item) => !softDeletedSet.has(item.id)),
  );
  const trashedItems = $derived(
    (payload?.items ?? []).filter((item) => softDeletedSet.has(item.id)),
  );

  const categories = $derived.by(() => {
    const counts = new Map<string, number>();
    for (const item of allActive) {
      counts.set(item.category_fr, (counts.get(item.category_fr) ?? 0) + 1);
    }
    return [...counts.entries()].map(([name, count]) => ({ name, count }));
  });

  const visibleItems = $derived.by(() => {
    if (selectedCategory === '__all__') return allActive;
    return allActive.filter((item) => item.category_fr === selectedCategory);
  });

  const openGuideSkill = $derived(
    openGuideId ? allActive.find((item) => item.id === openGuideId) ?? null : null,
  );

  const targetSummary = $derived.by(() => {
    const playheadS = (studio.playheadUs / 1_000_000).toFixed(1);
    const ids = studio.selectedClipIds;
    if (ids.length > 1) {
      const selected = studio.allClips.filter((c) => ids.includes(c.clipId));
      if (selected.length > 1) {
        const minStart = Math.min(...selected.map((c) => c.startUs)) / 1_000_000;
        const maxEnd = Math.max(...selected.map((c) => c.startUs + c.durationUs)) / 1_000_000;
        return `Cible : ${selected.length} clips sélectionnés · ${minStart.toFixed(1)}s → ${maxEnd.toFixed(1)}s`;
      }
    }
    if (studio.selectedClipId) {
      const clip = studio.allClips.find((c) => c.clipId === studio.selectedClipId);
      if (clip) {
        const startS = (clip.startUs / 1_000_000).toFixed(1);
        const endS = ((clip.startUs + clip.durationUs) / 1_000_000).toFixed(1);
        return `Cible : Clip « ${clip.label} » (${clip.kind}) · ${startS}s → ${endS}s`;
      }
    }
    return `Cible : curseur timeline ${playheadS}s (aucun clip sélectionné)`;
  });

  let observer: ResizeObserver | null = null;
  onMount(() => {
    if (payload !== null) {
      loadedOnce = true;
    }
    void studio.loadSkillsSection(section).finally(() => {
      loadedOnce = true;
    });
    if (!gridEl) return;
    const updateCols = (width: number) => {
      if (width >= 560) colCount = 3;
      else if (width >= 330) colCount = 2;
      else colCount = 1;
    };
    updateCols(gridEl.clientWidth);
    observer = new ResizeObserver((entries) => {
      for (const entry of entries) updateCols(entry.contentRect.width);
    });
    observer.observe(gridEl);
  });
  onDestroy(() => {
    observer?.disconnect();
  });


  function openCreate(): void {
    skillsHub.openCreateModal(section);
  }

  async function handleCopy(item: SkillItem): Promise<void> {
    await studio.copySkillPrompt(item.id, section);
    noticeText = `Consigne pour "${item.name_fr}" copiée dans le presse-papier !`;
    deletedNotice = null;
  }

  async function handleSoftDelete(item: SkillItem): Promise<void> {
    openMenuId = null;
    await studio.softDeleteSkill(item.id, true, section);
    if (openGuideId === item.id) openGuideId = null;
    deletedNotice = { id: item.id, name: item.name_fr };
    noticeText = null;
  }

  async function handleRestoreOne(id: string): Promise<void> {
    showRestoreMenu = false;
    await studio.softDeleteSkill(id, false, section);
    if (deletedNotice?.id === id) deletedNotice = null;
  }

  function formatCategoryDisplay(cat: string): string {
    return cat;
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
<div
  class="skills-wrap"
  onclick={() => {
    openMenuId = null;
    showRestoreMenu = false;
  }}
>
  <!-- En-tête aligné sur video_montage_skills_panel_contents -->
  <div class="sk-header-top">
    <span class="sk-eyebrow">
      {section === 'text_motion'
        ? 'SKILLS TEXTE & MOTION DESIGN'
        : section === 'audio'
          ? 'SKILLS AUDIO & VOIX'
          : section === 'visual_research'
            ? 'SKILLS RECHERCHE VISUELLE'
            : section === 'workflow_delivery'
              ? 'SKILLS GOUVERNANCE & LIVRAISON'
              : 'SKILLS MONTAGE VIDÉO'} · {visibleItems.length}
    </span>
    <button class="sk-link-btn" onclick={openCreate} title="Créer un skill personnalisé">
      ＋ Ajouter
    </button>
    <button
      type="button"
      class="sk-link-btn"
      onclick={() => app.openScreen('skills_hub')}
      title="Ouvrir le Hub Skills unifié"
    >
      Hub Skills →
    </button>
    <div class="sk-header-right">
      <span class="sk-cols-label">{colCount} colonne{colCount > 1 ? 's' : ''}</span>
      {#if trashedItems.length > 0}
        <div style="position:relative;">
          <button
            class="sk-restore-btn"
            onclick={() => void studio.restoreAllSkills(section)}
            oncontextmenu={(e) => {
              e.preventDefault();
              e.stopPropagation();
              showRestoreMenu = !showRestoreMenu;
            }}
            title="Clic : restaurer tout. Clic droit : choisir un skill."
          >
            ↺ Restaurer ({trashedItems.length})
          </button>
          {#if showRestoreMenu}
            <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
            <div class="sk-popover-menu" onclick={(e) => e.stopPropagation()}>
              <button
                class="sk-menu-item accent"
                onclick={() => {
                  showRestoreMenu = false;
                  void studio.restoreAllSkills(section);
                }}
              >
                Tout restaurer ({trashedItems.length})
              </button>
              <div class="sk-menu-sep"></div>
              {#each trashedItems as t (t.id)}
                <div class="sk-trash-row">
                  <button class="sk-menu-item" onclick={() => void handleRestoreOne(t.id)}>
                    ↺ {t.name_fr}
                  </button>
                  <button
                    class="sk-trash-hard"
                    title="Supprimer définitivement"
                    onclick={() => {
                      showRestoreMenu = false;
                      void studio.hardDeleteSkill(t.id, section);
                    }}
                  >
                    ×
                  </button>
                </div>
              {/each}
            </div>
          {/if}
        </div>
      {/if}
    </div>
  </div>

  <div class="sk-subtitle">
    {section === 'text_motion'
      ? "Fiches pratiques de texte et motion design : copie la consigne prête pour l’agent ou ouvre le guide."
      : section === 'audio'
        ? "Fiches pratiques d’audio et voix : copie la consigne prête pour l’agent ou ouvre le guide."
        : section === 'visual_research'
          ? "Fiches pratiques de recherche visuelle : copie la consigne prête pour l’agent ou ouvre le guide."
          : section === 'workflow_delivery'
            ? "Fiches de gouvernance & livraison : copie la consigne prête pour l’agent ou ouvre le guide."
            : "Fiches pratiques de montage vidéo : copie la consigne prête pour l’agent ou ouvre le guide."}
  </div>

  <!-- Bandeau Cible active -->
  <div class="sk-target-banner" title={targetSummary}>
    <span class="sk-target-dot"></span>
    <span class="sk-target-text">{targetSummary}</span>
  </div>

  <!-- Sélecteur de catégorie avec compteurs -->
  <select class="text-select sk-cat-select" bind:value={selectedCategory}>
    <option value="__all__">
      {!loadedOnce && allActive.length === 0
        ? 'Catégorie · Chargement…'
        : `Catégorie · Toutes (${allActive.length})`}
    </option>
    {#each categories as cat (cat.name)}
      <option value={cat.name}>{formatCategoryDisplay(cat.name)} ({cat.count})</option>
    {/each}
  </select>

  {#if noticeText}
    <div class="sk-notice">
      <span>{noticeText}</span>
      <button class="sk-notice-close" onclick={() => (noticeText = null)}>×</button>
    </div>
  {:else if deletedNotice}
    <div class="sk-notice warn">
      <span>Skill « {deletedNotice.name} » masqué.</span>
      <div style="display:flex; align-items:center; gap:6px;">
        <button class="sk-link-btn" onclick={() => void handleRestoreOne(deletedNotice!.id)}>
          Annuler
        </button>
        <button class="sk-notice-close" onclick={() => (deletedNotice = null)}>×</button>
      </div>
    </div>
  {/if}

  <!-- Grille multi-colonnes de cartes compactes -->
  <div
    class="sk-grid"
    bind:this={gridEl}
    style="grid-template-columns: repeat({colCount}, minmax(0, 1fr));"
  >
    {#if !loadedOnce && allActive.length === 0}
      {#each [0, 1, 2, 3] as i (i)}
        <div class="skill-skeleton-card" aria-hidden="true">
          <div class="sk-skel-line short"></div>
          <div class="sk-skel-line"></div>
          <div class="sk-skel-line mid"></div>
        </div>
      {/each}
    {:else if visibleItems.length === 0}
      <div class="empty-box" style="grid-column: 1 / -1;">
        Aucun skill dans cette catégorie.
      </div>
    {:else}
      {#each visibleItems as item (item.id)}
        {@const guideOpen = openGuideId === item.id}
        {@const menuOpen = openMenuId === item.id}
        <div class="sk-card" class:guide-open={guideOpen}>
          <div class="sk-card-cat" title={item.category_fr}>
            {formatCategoryDisplay(item.category_fr)}
          </div>
          <div class="sk-card-title" title={item.name_fr}>{item.name_fr}</div>

          <div class="sk-card-actions">
            <button
              class="sk-act-btn primary"
              title="Copier la consigne complète pour l'agent"
              onclick={() => void handleCopy(item)}
            >
              <Icon name="copy" size={12} />
            </button>

            <div style="position:relative;">
              <button
                class="sk-act-btn"
                title={`Actions du skill « ${item.name_fr} »`}
                onclick={(e) => {
                  e.stopPropagation();
                  if (menuOpen) {
                    openMenuId = null;
                  } else {
                    openMenuId = item.id;
                    openInfoInMenu = false;
                  }
                }}
              >
                <Icon name="kebab" size={12} />
              </button>

              {#if menuOpen}
                <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
                <div class="sk-popover-menu" onclick={(e) => e.stopPropagation()}>
                  <button
                    class="sk-menu-item"
                    onclick={() => {
                      openGuideId = guideOpen ? null : item.id;
                      openMenuId = null;
                    }}
                  >
                    <Icon name="book" size={12} /> {guideOpen ? 'Masquer la fiche technique (.md)' : 'Consulter la fiche technique (.md)'}
                  </button>

                  <button
                    class="sk-menu-item"
                    onclick={() => (openInfoInMenu = !openInfoInMenu)}
                  >
                    <Icon name="context" size={12} /> Informations {openInfoInMenu ? '▾' : '▸'}
                  </button>
                  {#if openInfoInMenu}
                    <div class="sk-menu-info">
                      <div>{item.summary_fr}</div>
                      {#if item.use_when_fr}
                        <div class="muted">Quand l'utiliser : {item.use_when_fr}</div>
                      {/if}
                    </div>
                  {/if}

                  <button
                    class="sk-menu-item"
                    onclick={() => {
                      openMenuId = null;
                      skillsHub.openEditModal(section, item);
                    }}
                  >
                    <Icon name="edit" size={12} /> Modifier ce skill
                  </button>
                  <div class="sk-menu-sep"></div>
                  <button
                    class="sk-menu-item danger"
                    onclick={() => void handleSoftDelete(item)}
                  >
                    <Icon name="trash" size={12} /> Gérer la suppression de ce skill
                  </button>
                </div>
              {/if}
            </div>
          </div>
        </div>
      {/each}
    {/if}
  </div>

  <!-- Fiche technique (.md) dépliée sous la grille lorsqu'ouverte -->
  {#if openGuideSkill}
    <div class="sk-guide-box">
      <div class="sk-guide-head">
        <span class="sk-guide-title">Fiche technique · {openGuideSkill.name_fr}</span>
        <div style="display:flex; gap:6px; align-items:center;">
          <button class="btn xs primary" onclick={() => void handleCopy(openGuideSkill)}>
            <Icon name="copy" size={11} />
            <span>Copier</span>
          </button>
          <button
            class="btn xs"
            onclick={() => (studio.skillGuideModal = openGuideSkill)}
            title="Ouvrir en grand"
          >
            <Icon name="expand" size={11} />
          </button>
          <button class="sk-notice-close" onclick={() => (openGuideId = null)}>×</button>
        </div>
      </div>
      {#if openGuideSkill.use_when_fr}
        <div class="sk-guide-when"><strong>Quand l'utiliser :</strong> {openGuideSkill.use_when_fr}</div>
      {/if}
      {#if openGuideSkill.not_when_fr}
        <div class="sk-notice warn" style="margin-bottom: 6px;">
          <strong>Quand ne pas l’utiliser :</strong> {openGuideSkill.not_when_fr}
        </div>
      {/if}
      {#if openGuideSkill.entry_command}
        <div class="sk-notice" style="margin-bottom: 6px; font-family: var(--font-mono); display: flex; justify-content: space-between; align-items: center; gap: 6px;">
          <span>track-content-desktop --compact {openGuideSkill.entry_command}</span>
          <button
            type="button"
            class="sk-link-btn"
            title="Copier la commande CLI"
            onclick={() => {
              const cmd = `track-content-desktop --compact ${openGuideSkill.entry_command}`;
              void navigator.clipboard.writeText(cmd).then(() => {
                noticeText = `Commande copiée : ${cmd}`;
              });
            }}
          >
            <Icon name="copy" size={11} />
          </button>
        </div>
      {/if}
      <div class="sk-guide-md">
        <MarkdownView content={openGuideSkill.markdown_guide || openGuideSkill.summary_fr} compact />
      </div>
    </div>
  {/if}
</div>

<style>
  .skills-wrap {
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  .sk-header-top {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .sk-eyebrow {
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.05em;
    text-transform: uppercase;
    color: var(--text-muted);
  }
  .sk-link-btn {
    border: none;
    background: transparent;
    color: var(--accent);
    font-size: 11px;
    font-weight: 600;
    padding: 1px 4px;
    border-radius: 4px;
    cursor: pointer;
  }
  .sk-link-btn:hover {
    background: var(--accent-soft);
  }
  .sk-header-right {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .sk-cols-label {
    font-size: 10.5px;
    color: var(--text-muted);
  }
  .sk-restore-btn {
    border: none;
    background: var(--bg-surface);
    color: var(--accent);
    font-size: 10.5px;
    font-weight: 600;
    padding: 2px 7px;
    border-radius: 5px;
    cursor: pointer;
  }
  .sk-restore-btn:hover {
    background: var(--bg-surface-hover);
  }
  .sk-subtitle {
    font-size: 10.5px;
    color: var(--text-muted);
    line-height: 1.35;
  }
  .sk-target-banner {
    display: flex;
    align-items: center;
    gap: 6px;
    background: var(--bg-surface);
    border-radius: 6px;
    padding: 5px 8px;
    font-size: 11px;
    color: var(--text-secondary);
  }
  .sk-target-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent);
    flex-shrink: 0;
  }
  .sk-target-text {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .sk-cat-select {
    height: 26px;
    font-size: 11.5px;
    width: 100%;
  }
  .sk-notice {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    padding: 5px 8px;
    border-radius: 6px;
    background: var(--accent-soft);
    color: var(--text-primary);
    font-size: 11px;
  }
  .sk-notice.warn {
    background: color-mix(in srgb, var(--warning) 14%, transparent);
  }
  .sk-notice-close {
    border: none;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    font-size: 14px;
    line-height: 1;
    padding: 0 3px;
  }
  .sk-grid {
    display: grid;
    gap: 6px;
  }
  .sk-card {
    background: var(--bg-surface);
    border-radius: 7px;
    padding: 6px 7px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    position: relative;
    transition: background 110ms ease, box-shadow 110ms ease;
  }
  .sk-card:hover {
    background: var(--bg-surface-hover);
  }
  .sk-card.guide-open {
    box-shadow: inset 0 0 0 1.5px var(--accent);
  }
  .sk-card-cat {
    display: inline-block;
    align-self: flex-start;
    max-width: 100%;
    padding: 1px 6px;
    border-radius: 4px;
    background: var(--bg-elevated);
    color: var(--text-secondary);
    font-size: 9.5px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sk-card-title {
    font-size: 11.5px;
    font-weight: 600;
    line-height: 1.28;
    color: var(--text-primary);
    display: -webkit-box;
    line-clamp: 2;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    min-height: 29px;
  }
  .sk-card-actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 3px;
    margin-top: auto;
  }
  .sk-act-btn {
    border: none;
    background: transparent;
    color: var(--text-secondary);
    width: 24px;
    height: 22px;
    border-radius: 5px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 12px;
    cursor: pointer;
  }
  .sk-act-btn:hover {
    background: var(--bg-panel);
    color: var(--text-primary);
  }
  .sk-act-btn.primary {
    background: var(--accent-soft);
    color: var(--accent);
  }
  .sk-popover-menu {
    position: absolute;
    right: 0;
    top: calc(100% + 4px);
    min-width: 224px;
    background: var(--bg-panel);
    border: 1px solid var(--separator);
    border-radius: 8px;
    padding: 5px;
    box-shadow: var(--shadow-floating);
    z-index: 40;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .sk-menu-item {
    border: none;
    background: transparent;
    color: var(--text-primary);
    text-align: left;
    font-size: 11.5px;
    padding: 5px 8px;
    border-radius: 5px;
    cursor: pointer;
    width: 100%;
  }
  .sk-menu-item:hover {
    background: var(--bg-surface-hover);
  }
  .sk-menu-item.accent {
    color: var(--accent);
    font-weight: 600;
  }
  .sk-menu-item.danger {
    color: var(--error);
  }
  .sk-menu-sep {
    height: 1px;
    background: var(--separator);
    margin: 3px 0;
  }
  .sk-menu-info {
    padding: 4px 8px 6px;
    font-size: 10.5px;
    line-height: 1.35;
    color: var(--text-secondary);
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .sk-trash-row {
    display: flex;
    align-items: center;
    gap: 2px;
  }
  .sk-trash-hard {
    border: none;
    background: transparent;
    color: var(--error);
    cursor: pointer;
    padding: 3px 6px;
    font-size: 13px;
  }
  .sk-guide-box {
    background: var(--bg-surface);
    border-radius: 8px;
    padding: 9px 10px;
    box-shadow: inset 0 0 0 1px var(--accent-soft);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .sk-guide-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
  }
  .sk-guide-title {
    font-size: 11.5px;
    font-weight: 700;
    color: var(--accent);
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .sk-guide-when {
    font-size: 11px;
    color: var(--text-secondary);
  }
  .sk-guide-md {
    margin: 0;
    word-break: break-word;
    font-family: var(--font-ui);
    font-size: 11px;
    line-height: 1.4;
    color: var(--text-primary);
    max-height: 220px;
    overflow-y: auto;
  }
  .skill-skeleton-card {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px;
    border-radius: 8px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    min-height: 82px;
  }
  .sk-skel-line {
    height: 11px;
    width: 82%;
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    animation: sk-skel-pulse 1.2s ease-in-out infinite alternate;
  }
  .sk-skel-line.short {
    width: 44%;
    height: 9px;
  }
  .sk-skel-line.mid {
    width: 60%;
  }
  @keyframes sk-skel-pulse {
    from { opacity: 0.45; }
    to { opacity: 0.9; }
  }
</style>
