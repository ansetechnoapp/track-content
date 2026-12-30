<script lang="ts">
  import '../../styles/skills-hub.css';
  import Icon from '../Icon.svelte';
  import StudioSkillModals from '../studio/StudioSkillModals.svelte';
  import SkillsHubDetailPanel from './SkillsHubDetailPanel.svelte';
  import SkillsCascadeSimulator from './SkillsCascadeSimulator.svelte';
  import SkillsProposalsTab from './SkillsProposalsTab.svelte';
  import { activePlanner } from '../../lib/activePlanner.svelte';
  import { SKILL_SECTIONS, skillsHub } from '../../lib/skillsHub.svelte';
  import { app } from '../../lib/state.svelte';
  import type { SkillSectionId } from '../../lib/types';

  $effect(() => {
    void skillsHub.loadAllGlobalSections();
    if (app.activeProject?.projectId) {
      void activePlanner.loadForContext(app.activeProject.projectId);
    }
  });

  let filteredGlobal = $derived.by(() => {
    const q = skillsHub.searchQuery.trim().toLowerCase();
    return skillsHub.allGlobalEntries.filter((entry) => {
      if (skillsHub.sectionFilter !== 'all' && entry.section !== skillsHub.sectionFilter) {
        return false;
      }
      if (!q) return true;
      return (
        entry.item.name_fr.toLowerCase().includes(q) ||
        entry.item.id.toLowerCase().includes(q) ||
        entry.item.category_fr.toLowerCase().includes(q) ||
        (entry.item.entry_command ?? '').toLowerCase().includes(q) ||
        entry.item.use_when_fr.toLowerCase().includes(q)
      );
    });
  });

  let selectedEntry = $derived(skillsHub.selectedGlobalEntry);
  let forgeSkills = $derived(activePlanner.forgeSkills ?? []);
  let projectSkills = $derived(activePlanner.projectSkills ?? []);

  function sectionCount(id: SkillSectionId): number {
    return skillsHub.sections[id]?.items.length ?? 0;
  }
</script>

<section class="sh-screen">
  <header class="sh-header">
    <div class="sh-header-left">
      <div class="sh-title-row">
        <h1>Hub Skills</h1>
        {#if activePlanner.forgeSummary?.nicheTopic}
          <span class="sh-badge section">{activePlanner.forgeSummary.nicheTopic}</span>
        {/if}
      </div>
      <div class="sh-counts mono">
        {#if !skillsHub.initialized}
          Chargement du catalogue…
        {:else}
          {skillsHub.totalGlobalCount} logiciel · {forgeSkills.length} chaîne · {projectSkills.length} projet
        {/if}
      </div>
    </div>

    <div class="sh-header-actions">
      <button
        type="button"
        class="btn sm"
        disabled={skillsHub.syncingStandard}
        onclick={() => void skillsHub.syncAgentStandard(true)}
      >
        <Icon name="check" size={12} /> Vérifier SKILL.md
      </button>
      <button
        type="button"
        class="btn sm"
        disabled={skillsHub.syncingStandard}
        onclick={() => void skillsHub.syncAgentStandard(false)}
      >
        <Icon name="refresh" size={12} /> Synchroniser .agents/skills/
      </button>
      <button
        type="button"
        class="btn sm primary"
        onclick={() =>
          skillsHub.openCreateModal(
            skillsHub.sectionFilter === 'all' ? 'video_montage' : skillsHub.sectionFilter,
          )}
      >
        <Icon name="plus" size={12} /> Nouveau skill global
      </button>
    </div>
  </header>

  {#if skillsHub.lastSyncReport}
    <div class="sh-sync-banner">
      <Icon name="context" size={12} />
      <span class="mono">
        Dernière {skillsHub.lastSyncReport.dryRun ? 'vérification' : 'synchronisation'} :
        <strong>{skillsHub.lastSyncReport.totalExported}</strong> skills ·
        {skillsHub.lastSyncReport.written} écrits ·
        {skillsHub.lastSyncReport.unchanged} inchangés ·
        {skillsHub.lastSyncReport.removedStale} nettoyés
      </span>
    </div>
  {/if}

  <nav class="sh-tabs" aria-label="Vues Hub Skills">
    <button
      type="button"
      class="sh-tab"
      class:active={skillsHub.activeTab === 'global'}
      onclick={() => (skillsHub.activeTab = 'global')}
    >
      Logiciel (Niveau 0)
    </button>
    <button
      type="button"
      class="sh-tab"
      class:active={skillsHub.activeTab === 'channel'}
      onclick={() => (skillsHub.activeTab = 'channel')}
    >
      Chaîne / Niche (Niveau 1)
    </button>
    <button
      type="button"
      class="sh-tab"
      class:active={skillsHub.activeTab === 'project'}
      onclick={() => (skillsHub.activeTab = 'project')}
    >
      Projet Vidéo (Niveau 2)
    </button>
    <button
      type="button"
      class="sh-tab"
      class:active={skillsHub.activeTab === 'cascade'}
      onclick={() => (skillsHub.activeTab = 'cascade')}
    >
      Cascade &amp; Budget (≤ 6 Ko)
    </button>
    <button
      type="button"
      class="sh-tab"
      class:active={skillsHub.activeTab === 'proposals'}
      onclick={() => (skillsHub.activeTab = 'proposals')}
    >
      Propositions IA
    </button>
  </nav>

  <div class="sh-body">
    {#if skillsHub.activeTab === 'global'}
      <div class="sh-global-toolbar">
        <div class="sh-pills">
          <button
            type="button"
            class="sh-pill"
            class:active={skillsHub.sectionFilter === 'all'}
            onclick={() => (skillsHub.sectionFilter = 'all')}
          >
            Toutes ({skillsHub.totalGlobalCount})
          </button>
          {#each SKILL_SECTIONS as meta}
            <button
              type="button"
              class="sh-pill"
              class:active={skillsHub.sectionFilter === meta.id}
              onclick={() => (skillsHub.sectionFilter = meta.id)}
            >
              {meta.shortLabel} ({sectionCount(meta.id)})
            </button>
          {/each}
        </div>
        <input
          class="text-input sh-search"
          type="search"
          placeholder="Rechercher nom, id, catégorie, commande CLI…"
          bind:value={skillsHub.searchQuery}
        />
      </div>

      <div class="sh-split">
        <aside class="sh-master">
          {#if !skillsHub.initialized || (skillsHub.loading && filteredGlobal.length === 0)}
            <div class="sh-skeleton-list" aria-busy="true" aria-label="Chargement des skills">
              {#each [0, 1, 2, 3, 4, 5] as i (i)}
                <div class="sh-skeleton-row"></div>
              {/each}
            </div>
          {:else if filteredGlobal.length === 0}
            <div class="sh-muted">Aucun skill ne correspond au filtre.</div>
          {:else}
            {#each filteredGlobal as entry (`${entry.section}:${entry.item.id}`)}
              <button
                type="button"
                class="sh-row"
                class:selected={selectedEntry?.section === entry.section && selectedEntry?.item.id === entry.item.id}
                class:muted={entry.softDeleted}
                onclick={() => (skillsHub.selectedGlobalKey = { section: entry.section, id: entry.item.id })}
              >
                <div class="sh-row-title">{entry.item.name_fr}</div>
                <div class="sh-row-meta">
                  <span>{entry.sectionLabel}</span>
                  <span>·</span>
                  <span class="sh-row-id">{entry.item.id}</span>
                </div>
              </button>
            {/each}
          {/if}
        </aside>

        <div class="sh-detail-pane">
          {#if selectedEntry}
            <SkillsHubDetailPanel entry={selectedEntry} />
          {:else if !skillsHub.initialized}
            <div class="sh-skeleton-list" aria-busy="true">
              <div class="sh-skeleton-row"></div>
              <div class="sh-skeleton-row"></div>
            </div>
          {:else}
            <div class="sh-empty">
              <Icon name="book" size={20} />
              <p>Sélectionne un skill dans la liste pour consulter sa fiche complète et ses déclencheurs.</p>
            </div>
          {/if}
        </div>
      </div>
    {:else if skillsHub.activeTab === 'channel'}
      <div class="sh-card-list">
        {#if forgeSkills.length === 0}
          <div class="sh-empty">
            <Icon name="layers" size={20} />
            <p>Aucun skill de chaîne / niche chargé pour le contexte actif.</p>
          </div>
        {:else}
          {#each forgeSkills as nSkill (nSkill.skillId)}
            <article class="sh-niche-card">
              <div class="sh-niche-head">
                <strong>{nSkill.title}</strong>
                <div class="sh-badges">
                  <span class="sh-badge section">{nSkill.phase}</span>
                  <span class="sh-badge mono">P{nSkill.priority}</span>
                  <span class="sh-badge mono">{nSkill.autoChecks.length} {nSkill.autoChecks.length <= 1 ? 'vérif.' : 'vérifs'}</span>
                  <span class="sh-badge">{nSkill.enabled ? 'Actif' : 'Inactif'}</span>
                </div>
              </div>
              <p class="sh-muted">{nSkill.objective}</p>
              {#if nSkill.rules.length > 0}
                <ul class="sh-rules-list">
                  {#each nSkill.rules.slice(0, 4) as r}
                    <li class="sh-rule-row"><span class="sh-rule-text">{r}</span></li>
                  {/each}
                </ul>
                {#if nSkill.rules.length > 4}
                  {@const extra = nSkill.rules.length - 4}
                  <span class="sh-muted">+{extra} {extra <= 1 ? 'règle supplémentaire' : 'règles supplémentaires'}</span>
                {/if}
              {/if}
              {#if nSkill.extendsGlobalSkills?.length}
                <div class="sh-link-row">
                  {#each nSkill.extendsGlobalSkills as gSlug}
                    <button
                      type="button"
                      class="sh-link-badge"
                      onclick={() => void skillsHub.openGlobalSkill(gSlug)}
                    >
                      Global · {gSlug}
                    </button>
                  {/each}
                </div>
              {/if}
            </article>
          {/each}
        {/if}
      </div>
    {:else if skillsHub.activeTab === 'project'}
      <div class="sh-card-list">
        {#if projectSkills.length === 0}
          <div class="sh-empty">
            <Icon name="folder" size={20} />
            <p>Aucun skill projet défini pour le projet actif.</p>
          </div>
        {:else}
          {#each projectSkills as pSkill (pSkill.projectSkillId)}
            <article class="sh-niche-card">
              <div class="sh-niche-head">
                <strong>{pSkill.title}</strong>
                <div class="sh-badges">
                  <span class="sh-badge section">{pSkill.scopeKind === 'project' ? 'projet' : `${pSkill.scopeKind}:${pSkill.scopeValue}`}</span>
                  <span class="sh-badge">{pSkill.origin === 'human_decision' ? '◆ Humain' : pSkill.origin === 'topic_seed' ? 'Brief sujet' : 'Agent'}</span>
                </div>
              </div>
              {#if [...pSkill.rulesAdd, ...pSkill.rulesReplace].length > 0}
                <ul class="sh-rules-list">
                  {#each [...pSkill.rulesAdd, ...pSkill.rulesReplace].slice(0, 3) as r}
                    <li class="sh-rule-row"><span class="sh-rule-text">{r}</span></li>
                  {/each}
                </ul>
              {/if}
              <div class="sh-niche-actions">
                {#if pSkill.promotedToNicheSkillId}
                  <span class="sh-badge ok">Promu</span>
                {:else}
                  <button
                    type="button"
                    class="btn sm"
                    onclick={() =>
                      void activePlanner.promoteProjectSkillToNiche(
                        pSkill.projectSkillId,
                        pSkill.scopeKind === 'project' ? (activePlanner.activeStep?.phase || 'assembly') : undefined,
                      )}
                  >
                    Promouvoir vers la Chaîne
                  </button>
                {/if}
              </div>
            </article>
          {/each}
        {/if}
      </div>
    {:else if skillsHub.activeTab === 'cascade'}
      <SkillsCascadeSimulator />
    {:else}
      <SkillsProposalsTab />
    {/if}
  </div>

  <StudioSkillModals section={skillsHub.pendingEditSection ?? 'video_montage'} />
</section>

<style>
  .sh-skeleton-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 8px;
  }
  .sh-skeleton-row {
    height: 44px;
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
  }
</style>
