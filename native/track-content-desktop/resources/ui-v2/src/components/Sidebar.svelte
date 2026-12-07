<script lang="ts">
  import Icon from './Icon.svelte';
  import { app } from '../lib/state.svelte';
  import { studio } from '../lib/studio.svelte';
  import type { ProjectRow } from '../lib/types';

  const query = $derived(app.sidebarSearchQuery.trim().toLowerCase());
  const filteredActive = $derived(matches(app.activeProjects));
  const filteredArchived = $derived(matches(app.archivedProjects));
  const countLabel = $derived(
    query
      ? `${filteredActive.length} résultat${filteredActive.length === 1 ? '' : 's'}`
      : `${filteredActive.length} projet${filteredActive.length === 1 ? '' : 's'}`,
  );
  const sectionTitle = $derived(
    app.isStudio ? 'Studio de montage' : app.isBrowser ? 'Navigateur' : 'Atelier natif',
  );

  function matches(rows: ProjectRow[]): ProjectRow[] {
    if (!query) return rows;
    return rows.filter(
      (row) =>
        row.folder_id.toLowerCase().includes(query) || row.title.toLowerCase().includes(query),
    );
  }

  function linkDot(row: ProjectRow): string {
    if (!row.draft_id) return 'dot-muted';
    return row.link_status === 'verified' ? 'dot-accent' : 'dot-warning';
  }

  function globalScreens() {
    return [
      { id: 'home', label: 'Accueil agents', icon: 'home' },
      { id: 'agent_scripts', label: 'Scripts agents', icon: 'scripts' },
      { id: 'production', label: 'Nouvelle production', icon: 'production' },
      { id: 'settings', label: 'Paramètres', icon: 'settings' },
    ] as const;
  }

  function openProjectContext(event: MouseEvent, project: ProjectRow): void {
    event.preventDefault();
    app.openPopover('proj-kebab', event.currentTarget as HTMLElement, {
      id: project.project_id,
      project,
    });
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<aside
  class="sidebar"
  class:wide={!app.isStudio}
  class:collapsed={!app.sidebarOpen && !app.sidebarHoverOpen}
  class:hover-overlay={!app.sidebarOpen && app.sidebarHoverOpen}
  onmouseenter={() => app.onSidebarOverlayEnter()}
  onmouseleave={() => app.onSidebarOverlayLeave()}
>
  <div class="sb-header">
    <button
      class="sb-brand-btn"
      title="Section active : {sectionTitle}"
      onclick={(event) => app.openPopover('section-selector', event.currentTarget)}
    >
      <span>Track Content</span>
      <Icon name="chevronDown" size={12} />
    </button>
    <div class="sb-header-actions">
      <button
        class="sb-square-btn"
        class:active={app.popover?.kind === 'messages'}
        title="Messages du Studio"
        onclick={(event) => app.openPopover('messages', event.currentTarget)}
      >
        <Icon name="bell" size={13} />
        {#if app.renderBadgeKind === 'active'}
          <span class="icon-badge-dot"></span>
        {:else if app.renderBadgeKind === 'error'}
          <span class="icon-badge-err">!</span>
        {/if}
      </button>
      <button
        class="sb-square-btn"
        class:active={app.sidebarSearchOpen}
        title="Rechercher un projet"
        onclick={() => app.toggleSearch()}
      >
        <Icon name="search" size={13} />
      </button>
    </div>
  </div>

  {#if app.sidebarSearchOpen}
    <div class="sb-search-wrap">
      <span class="muted"><Icon name="search" size={13} /></span>
      <!-- svelte-ignore a11y_autofocus -->
      <input
        type="text"
        autofocus
        bind:value={app.sidebarSearchQuery}
        placeholder="Rechercher par numéro ou titre…"
        onkeydown={(e) => {
          if (e.key === 'Enter' && filteredActive.length > 0) {
            void app.activateProject(filteredActive[0].project_id);
            app.sidebarSearchQuery = '';
          }
        }}
      />
    </div>
  {/if}

  <button
    class="sb-primary-btn"
    onclick={(event) => app.openPopover('create-menu', event.currentTarget)}
  >
    <Icon name="plus" size={14} />
    <span>Nouveau projet / montage</span>
  </button>

  <div class="sb-global-row">
    {#each globalScreens() as entry (entry.id)}
      <button
        class="sb-global-btn"
        class:active={app.screen === entry.id}
        title={entry.label}
        onclick={() => app.openScreen(entry.id)}
      >
        <Icon name={entry.icon} size={14} />
      </button>
    {/each}
  </div>

  <div class="sb-sep"></div>

  <div class="sb-section-head">
    <span class="sb-section-title">Vues du Studio</span>
    <button
      class="icon-btn sb-views-toggle"
      disabled={!app.activeProject.projectId}
      title={app.activeProject.projectId ? 'Afficher ou masquer les vues du Studio' : 'Aucun projet actif'}
      onclick={(event) => app.openPopover('studio-views', event.currentTarget, null, false, 'start')}
    >
      <Icon name="views" size={12} />
    </button>
  </div>

  <div class="sb-views-list">
    {#each app.visibleStudioViews as view (view.id)}
      <button
        class="sb-row"
        class:active={app.isStudio && app.studioView === view.id}
        title={view.detail}
        onclick={() => app.openStudioView(view.id)}
      >
        <span class="sb-row-icon"><Icon name={view.icon} size={14} /></span>
        <span class="sb-row-label">{view.label}</span>
      </button>
    {/each}
  </div>

  <button
    class="sb-projects-head"
    onclick={() => (app.projectsExpanded = !app.projectsExpanded)}
  >
    <Icon name={app.projectsExpanded ? 'chevronDown' : 'chevronRight'} size={12} />
    <span class="title">Projets</span>
    <span class="count">{countLabel}</span>
  </button>

  {#if app.projectsExpanded}
    <div class="sb-projects-scroll">
      {#if filteredActive.length === 0}
        <div class="muted sb-empty-note">Aucun projet trouvé</div>
      {:else}
        {#each filteredActive as project (project.project_id)}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div
            class="sb-project-row"
            class:active={project.project_id === app.activeProject.projectId}
            oncontextmenu={(event) => openProjectContext(event, project)}
          >
            <button
              class="sb-proj-main"
              title="{project.title}&#10;{project.project_id}"
              onclick={() => void app.activateProject(project.project_id)}
            >
              <span
                class="sb-proj-dot"
                class:dot-muted={linkDot(project) === 'dot-muted'}
                class:dot-accent={linkDot(project) === 'dot-accent'}
                class:dot-warning={linkDot(project) === 'dot-warning'}
              ></span>
              <span class="sb-proj-folder">{project.folder_id}</span>
              <span class="sb-proj-title">{project.title}</span>
            </button>
            <button
              class="sb-kebab"
              title="Actions du projet"
              onclick={(event) =>
                app.openPopover('proj-kebab', event.currentTarget, {
                  id: project.project_id,
                  project,
                })}
            >
              <Icon name="kebab" size={13} />
            </button>
          </div>
        {/each}
      {/if}

      {#if filteredArchived.length > 0}
        <button
          class="sb-projects-head archived-head"
          onclick={() => (app.archivedExpanded = !app.archivedExpanded)}
        >
          <Icon name={app.archivedExpanded ? 'chevronDown' : 'chevronRight'} size={11} />
          <span class="sec archived-label">Projets archivés</span>
          <span class="count">{filteredArchived.length}</span>
        </button>
        {#if app.archivedExpanded}
          {#each filteredArchived as project (project.project_id)}
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <div
              class="sb-project-row archived"
              oncontextmenu={(event) => openProjectContext(event, project)}
            >
              <div
                class="sb-proj-main archived-passive"
                title="{project.title} · Projet archivé (lecture seule)"
              >
                <span class="sb-proj-dot dot-muted"></span>
                <span class="sb-proj-folder">{project.folder_id}</span>
                <span class="sb-proj-title">{project.title}</span>
              </div>
              <button
                class="sb-kebab"
                title="Actions du projet archivé"
                onclick={(event) =>
                  app.openPopover('proj-kebab', event.currentTarget, {
                    id: project.project_id,
                    project,
                  })}
              >
                <Icon name="kebab" size={13} />
              </button>
            </div>
          {/each}
        {/if}
      {/if}
    </div>
  {:else}
    <div class="sb-spacer"></div>
  {/if}

  {#if app.isStudio}
    <div class="sb-footer">
      <button
        type="button"
        class="sb-row"
        class:active={studio.libraryDrawerOpen}
        title={studio.libraryDrawerOpen ? 'Fermer la bibliothèque du projet' : 'Ouvrir la bibliothèque du projet'}
        onclick={() => {
          studio.libraryDrawerOpen = !studio.libraryDrawerOpen;
        }}
      >
        <span class="sb-row-icon"><Icon name="bookmark" size={14} /></span>
        <span class="sb-row-label">Bibliothèque</span>
      </button>
    </div>
  {/if}
</aside>

<style>
  .archived-head { margin-top: 8px; }
  .archived-label { font-size: 11.5px; font-weight: 600; }
  .archived-passive { cursor: default; opacity: 0.72; }
  .sb-views-toggle { width: 22px; height: 20px; }
  .sb-empty-note { font-size: 11.5px; padding: 6px; }
  .sb-spacer { flex: 1; }
</style>
