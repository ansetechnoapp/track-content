<script lang="ts">
  import Icon from './Icon.svelte';
  import { bridge } from '../lib/ipc';
  import { clampToViewport } from '../lib/layoutGuards';
  import { app } from '../lib/state.svelte';
  import { autopilot } from '../lib/autopilot.svelte';
  import { homeStore } from '../lib/home.svelte';
  import { studio } from '../lib/studio.svelte';
  import { workspaceHub } from '../lib/workspaceHub.svelte';
  import {
    MAIN_WORKSPACE_SCREENS,
    PRODUCTION_VIEW_SCREENS,
    STUDIO_VIEWS,
    WORK_PANEL_TABS,
    screenMeta,
  } from '../lib/catalog';
  import {
    ACTIVITY_BAR_DRAWERS,
    ACTIVITY_BAR_POSITIONS,
    activityDrawerMeta,
  } from '../lib/activityBar';

  const pop = $derived(app.popover);
  const popAlign = $derived.by<'start' | 'end'>(() => {
    if (!pop) return 'start';
    // When triggered from the right WorkPanel header (below the 38px titlebar),
    // align 'start' so the OUTILS LOCAUX menu stays inside the right panel
    // instead of spilling leftwards over the Montage Video preview tabs.
    if (pop.kind === 'work-panel-add' && (pop.anchorTop ?? 0) >= 42) {
      return 'start';
    }
    return pop.align ?? (app.isRightAligned(pop.kind) ? 'end' : 'start');
  });
  const stylePos = $derived.by(() => {
    if (!pop) return '';
    if (popAlign === 'end') {
      return `top:${pop.top}px; right:${pop.right}px;`;
    }
    return `top:${pop.top}px; left:${pop.left}px;`;
  });

  const renderPct = $derived(Math.round(Math.min(1, Math.max(0, app.renderStatus.progress)) * 100));
</script>

{#if pop}
  {#if !pop.transient}
    <button type="button" class="popover-backdrop" aria-label="Fermer" onclick={() => app.closePopover()}></button>
  {/if}

  {#key `${pop.kind}:${pop.extra?.id ?? ''}:${pop.left}:${pop.top}:${popAlign}`}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="popover"
      class:wide-328={pop.kind === 'studio-views' || pop.kind === 'context' || pop.kind === 'messages' || pop.kind === 'workspace-switcher'}
      style={stylePos}
      use:clampToViewport={{
        x: pop.left,
        y: (pop.anchorBottom ?? pop.top - 6) + 6,
        anchorTop: pop.anchorTop,
        anchorBottom: pop.anchorBottom,
        anchorLeft: pop.anchorLeft,
        anchorRight: pop.anchorRight,
        align: popAlign,
      }}
      onmouseenter={() => {
        if (pop.kind === 'context') app.onContextPopoverEnter();
      }}
      onmouseleave={() => {
        if (pop.kind === 'context') app.onContextPopoverLeave();
      }}
      role="menu"
      tabindex="-1"
    >
      {#if pop.kind === 'app-menu'}
        <details class="menu-submenu" open>
          <summary class="menu-item"><span>Fichier</span><span class="menu-arrow">▸</span></summary>
          <div class="menu-submenu-body">
            <button type="button" class="menu-item" onclick={() => app.openScreen('production')}>
              <span>Veille & Radar</span>
            </button>
            <button type="button" class="menu-item" onclick={() => app.openProjectsSidebar()}>
              <span>Projets</span>
            </button>
            <button type="button" class="menu-item" onclick={() => app.openProjectsTab('import')}>
              <span>Importer les projets</span>
            </button>
            <button type="button" class="menu-item" onclick={() => app.quitApp()}>
              <span>Quitter Track Content Desktop</span>
            </button>
          </div>
        </details>

        <details class="menu-submenu">
          <summary class="menu-item"><span>Modifier</span><span class="menu-arrow">▸</span></summary>
          <div class="menu-submenu-body">
            <button
              type="button"
              class="menu-item"
              disabled={!app.activeProject.projectId}
              onclick={() => app.copyText(app.activeProject.projectId, 'projectId copié.')}
            >
              <span>Copier le projectId actif</span>
            </button>
            <button
              type="button"
              class="menu-item"
              disabled={!app.activeProject.draftId}
              onclick={() => app.copyText(app.activeProject.draftId, 'draftId CapCut copié.')}
            >
              <span>Copier le draftId CapCut lié</span>
            </button>
            <button type="button" class="menu-item" onclick={() => app.clearAllSearches()}>
              <span>Effacer les recherches</span>
            </button>
          </div>
        </details>

        <details class="menu-submenu">
          <summary class="menu-item"><span>Affichage</span><span class="menu-arrow">▸</span></summary>
          <div class="menu-submenu-body">
            <button
              type="button"
              class="menu-item"
              disabled={!app.workPanelVisible || app.isBrowser}
              onclick={() => { app.toggleWorkPanelExpanded(); app.closePopover(); }}
            >
              <span>{app.workPanelExpanded ? 'Restaurer la disposition côte à côte' : 'Agrandir le panneau'}</span>
            </button>
            <button
              type="button"
              class="menu-item"
              disabled={app.isBrowser}
              onclick={() => app.toggleWorkPanel()}
            >
              <span>{app.workPanelVisible ? 'Masquer le panneau' : 'Afficher le panneau'}</span>
              <span class="menu-shortcut">Ctrl+J</span>
            </button>
            <button type="button" class="menu-item" onclick={() => app.openWorkPanelTab('terminal')}>
              <span>Ouvrir l’onglet Terminal</span>
            </button>
            <div class="menu-sep"></div>
            <div class="menu-section-label">Barre d’activité</div>
            {#each ACTIVITY_BAR_POSITIONS as pos (pos.id)}
              <button
                type="button"
                class="menu-item"
                class:active={app.activityBarPosition === pos.id}
                onclick={() => app.setActivityBarPosition(pos.id)}
              >
                <span>{pos.label}</span>
                {#if app.activityBarPosition === pos.id}
                  <Icon name="check" size={12} />
                {/if}
              </button>
            {/each}
            <div class="menu-sep"></div>
            <button type="button" class="menu-item" class:active={app.screen === 'editing_studio'} onclick={() => app.openScreen('editing_studio')}>
              <span>Studio de montage</span>
            </button>
            <button type="button" class="menu-item" class:active={app.screen === 'home'} onclick={() => app.openScreen('home')}>
              <span>Accueil agents</span>
            </button>
            <button type="button" class="menu-item" class:active={app.screen === 'browser'} onclick={() => app.openScreen('browser')}>
              <span>Navigateur</span>
            </button>
            <button type="button" class="menu-item" class:active={app.screen === 'hyperframes_studio'} onclick={() => app.openScreen('hyperframes_studio')}>
              <span>HyperFrames Studio</span>
            </button>
            <button type="button" class="menu-item" onclick={() => app.openProjectsSidebar()}>
              <span>Projets</span>
            </button>
            <button type="button" class="menu-item" class:active={app.screen === 'production'} onclick={() => app.openScreen('production')}>
              <span>Veille & Radar</span>
            </button>
            <button type="button" class="menu-item" onclick={() => { homeStore.focusZone = 'operations'; app.openScreen('home'); }}>
              <span>Opérations et résultats</span>
            </button>
            <button type="button" class="menu-item" onclick={() => { homeStore.focusZone = 'sites'; app.openScreen('home'); }}>
              <span>Sites et médias</span>
            </button>
            <button type="button" class="menu-item" class:active={app.screen === 'agent_scripts'} onclick={() => app.openScreen('agent_scripts')}>
              <span>Scripts agents</span>
            </button>
          </div>
        </details>

        <details class="menu-submenu">
          <summary class="menu-item"><span>Aide</span><span class="menu-arrow">▸</span></summary>
          <div class="menu-submenu-body">
            <button type="button" class="menu-item" onclick={() => app.openScreen('settings')}>
              <span>Paramètres et informations</span>
            </button>
          </div>
        </details>

      {:else if pop.kind === 'activity-bar-menu'}
        <div class="menu-section-label">Position de la barre d’activité</div>
        {#each ACTIVITY_BAR_POSITIONS as pos (pos.id)}
          <button
            type="button"
            class="menu-item"
            class:active={app.activityBarPosition === pos.id}
            onclick={() => app.setActivityBarPosition(pos.id)}
          >
            <span>{pos.label}</span>
            {#if app.activityBarPosition === pos.id}
              <Icon name="check" size={12} />
            {/if}
          </button>
        {/each}
        <div class="menu-sep"></div>
        <div class="menu-section-label">Tiroirs visibles</div>
        <div class="sv-list">
          {#each ACTIVITY_BAR_DRAWERS as drawer (drawer.id)}
            <label class="sv-row">
              <input
                type="checkbox"
                checked={app.isActivityDrawerVisible(drawer.id)}
                onchange={() => app.toggleActivityDrawerVisibility(drawer.id)}
              />
              <div class="sv-row-meta">
                <div class="sv-row-title">{drawer.label}</div>
                <div class="sv-row-status muted">{drawer.shortcut}</div>
              </div>
            </label>
          {/each}
        </div>
        <div class="menu-sep"></div>
        <label class="sv-row">
          <input
            type="checkbox"
            checked={app.activityBarShowBadges}
            onchange={(e) => app.setActivityBarShowBadges((e.currentTarget as HTMLInputElement).checked)}
          />
          <div class="sv-row-meta">
            <div class="sv-row-title">Afficher les badges d’activité</div>
          </div>
        </label>
        <div class="menu-sep"></div>
        <button
          type="button"
          class="btn sm"
          style="width:100%;"
          onclick={() => {
            app.resetActivityBar();
            app.closePopover();
          }}
        >
          Rétablir la barre par défaut
        </button>

      {:else if pop.kind === 'activity-bar-overflow'}
        <div class="menu-section-label">Autres tiroirs</div>
        {#each pop.extra?.overflowDrawers ?? [] as drawerId (drawerId)}
          {@const meta = activityDrawerMeta(drawerId)}
          <button
            type="button"
            class="menu-item"
            class:active={app.activityDrawer === drawerId}
            onclick={() => {
              app.selectActivityDrawer(drawerId, true);
              app.closePopover();
            }}
          >
            <span class="row-inline"><Icon name={meta.icon} size={13} />{meta.label}</span>
            <span class="menu-shortcut">{meta.shortcut}</span>
          </button>
        {/each}
        <div class="menu-sep"></div>
        <button
          type="button"
          class="menu-item"
          onclick={() =>
            app.openPopoverAtPoint(
              'activity-bar-menu',
              pop.anchorLeft ?? pop.left,
              pop.anchorTop ?? pop.top,
            )}
        >
          <span>Personnaliser la barre d’activité…</span>
        </button>

      {:else if pop.kind === 'section-selector'}
        <div class="menu-section-label">Espaces principaux</div>
        <button
          type="button"
          class="menu-item"
          class:active={app.isStudio}
          title="Ouvrir le Studio de montage"
          onclick={() => app.openScreen('editing_studio')}
        >
          <span>Studio de montage{app.isStudio ? ' · ACTIF' : ''}</span>
        </button>
        <button
          type="button"
          class="menu-item"
          class:active={!app.isStudio && !app.isBrowser}
          title="Ouvrir l’Atelier natif"
          onclick={() => app.switchNative()}
        >
          <span>Atelier natif{!app.isStudio && !app.isBrowser ? ' · ACTIF' : ''}</span>
        </button>
        <button
          type="button"
          class="menu-item"
          class:active={app.isBrowser}
          title="Ouvrir le Navigateur intégré"
          onclick={() => app.openScreen('browser')}
        >
          <span>Navigateur{app.isBrowser ? ' · ACTIF' : ''}</span>
        </button>

      {:else if pop.kind === 'create-menu'}
        <div class="menu-section-label">Création</div>
        <button type="button" class="menu-item" onclick={() => app.openCreateModal()}>
          <span>Nouveau projet complet…</span>
        </button>
        <button
          type="button"
          class="menu-item"
          disabled={!app.activeProject.projectId}
          onclick={() => {
            app.closePopover();
            app.openStudioView('montage_video');
            void studio.createComposition('16:9');
          }}
        >
          <span>Nouveau montage vide</span>
        </button>
        <button type="button" class="menu-item" onclick={() => app.openWorkPanelTab('dossier')}>
          <span>Dossier & Prompts</span>
        </button>

      {:else if pop.kind === 'studio-views'}
        <div class="sv-head">
          <strong>Vues du Studio</strong>
          <span class="muted">{app.visibleStudioViews.length} visibles</span>
        </div>
        <div class="menu-sep"></div>
        <div class="sv-list">
          {#each STUDIO_VIEWS as view (view.id)}
            {@const visible = app.isStudioViewVisible(view.id)}
            <label class="sv-row">
              <input
                type="checkbox"
                checked={visible}
                onchange={() => void app.toggleStudioView(view.id)}
              />
              <div class="sv-row-meta">
                <div class="sv-row-title">{view.label}</div>
                <div class="sv-row-status muted">{app.studioViewStatusLabel(view.id)}</div>
              </div>
            </label>
          {/each}
        </div>
        <div class="menu-sep"></div>
        <button
          type="button"
          class="btn sm"
          style="width:100%;"
          disabled={!app.hasStudioViewOverrides}
          onclick={() => void app.resetStudioViews()}
        >
          Rétablir les règles automatiques
        </button>

      {:else if pop.kind === 'drive'}
        <div class="menu-section-label">PONT DE MONTAGE GEMINI</div>
        <div class="pop-info-box">
          <div class="pop-info-title">{app.driveLabel}</div>
          <div class="mono muted" style="font-size:11px;">
            {app.activeProject.folderId ? `project/${app.activeProject.folderId}/gemini_bridge/` : 'Aucun projet actif'}
          </div>
          <div class="muted" style="font-size:11.5px; margin-top:4px;">{app.data?.drive.detection.summary || 'État indisponible'}</div>
          {#if app.driveProbeResult}
            <div class="badge accent" style="margin-top:6px;">{app.driveProbeResult}</div>
          {/if}
        </div>
        <div class="menu-sep"></div>
        <button type="button" class="menu-item" disabled={app.syncingDrive} onclick={() => void app.driveSync()}>
          <span>Actualiser maintenant</span>
        </button>
        <button type="button" class="menu-item" onclick={() => app.driveOpen()}>
          <span>Ouvrir sur Drive</span>
        </button>
        <button
          type="button"
          class="menu-item"
          onclick={() => {
            const current = (app.data?.drive.projectState as { auto_sync?: boolean } | null)?.auto_sync ?? true;
            void bridge.call('drive.update_config', { auto_sync: !current }).then(() => app.bootstrap());
          }}
        >
          <span>Synchro auto</span>
          <span class="badge">{((app.data?.drive.projectState as { auto_sync?: boolean } | null)?.auto_sync ?? true) ? 'Activée' : 'Manuel'}</span>
        </button>
        <button type="button" class="menu-item" onclick={() => void app.driveProbe()}>
          <span>Tester la connexion Drive</span>
        </button>
        <div class="menu-sep"></div>
        <button type="button" class="menu-item" onclick={() => app.openScreen('settings')}>
          <span>Configurer le pont Cloud</span>
        </button>

      {:else if pop.kind === 'messages'}
        <div class="menu-section-label">MESSAGES DU STUDIO</div>
        <div class="pop-info-box">
          {#if app.renderStatus.running}
            <div class="pop-info-title">RENDU EN COURS · {renderPct}%</div>
            <div class="progress-bar"><div class="progress-fill" style="width:{renderPct}%"></div></div>
            <div class="muted" style="font-size:11px; margin-top:4px;">{app.renderStatus.message || 'Rendu actif…'}</div>
          {:else if app.renderStatus.error}
            <div class="pop-info-title" style="color:var(--error);">ÉCHEC DU RENDU</div>
            <div class="muted" style="font-size:11px;">{app.renderStatus.error}</div>
          {:else if app.renderStatus.completedFileName}
            <div class="pop-info-title" style="color:var(--success);">RENDU TERMINÉ</div>
            <div class="mono" style="font-size:11px;">{app.renderStatus.completedFileName}</div>
          {:else}
            <div class="muted" style="font-size:11.5px;">Aucun message récent.</div>
          {/if}
        </div>
        <div class="menu-sep"></div>
        <button type="button" class="menu-item" onclick={() => app.openScreen('settings')}>
          <span>Paramètres et aide</span>
        </button>

      {:else if pop.kind === 'workspace-switcher'}
        <div class="workspace-popover-head">
          <div class="workspace-popover-account">
            <strong>{workspaceHub.activeAccount?.displayName}</strong>
            <span>@{workspaceHub.activeAccount?.handle}</span>
          </div>
          <button type="button" class="menu-item" onclick={() => {
            workspaceHub.openModal('account');
            app.closePopover();
          }}>Gérer comptes & ADN…</button>
        </div>
        <div class="menu-sep"></div>
        <div class="menu-section-label">Chaînes / Niches</div>
        {#each workspaceHub.channels as channel (channel.channelId)}
          <button
            type="button"
            class="menu-item workspace-channel-option"
            class:active={channel.channelId === workspaceHub.activeChannel?.channelId}
            onclick={() => {
              void workspaceHub.activateChannel(channel.channelId).then(() => app.closePopover()).catch(() => workspaceHub.openModal('channels'));
            }}
          >
            <span class="workspace-dot" style={`--workspace-accent:${channel.accentColor}`}></span>
            <span class="workspace-channel-label">{channel.name}</span>
            <span class="workspace-project-count">{channel.projectCount}</span>
            {#if channel.channelId === workspaceHub.activeChannel?.channelId}<Icon name="check" size={12} />{/if}
          </button>
        {/each}
        <div class="menu-sep"></div>
        <button type="button" class="menu-item" onclick={() => {
          workspaceHub.openModal('channels');
          app.closePopover();
        }}><span>+ Nouvelle chaîne / niche…</span></button>
        {#if workspaceHub.activeAccount?.hasPin}
          <button type="button" class="menu-item" onclick={() => {
            void workspaceHub.lockAccount().then(() => app.closePopover()).catch(() => workspaceHub.openModal('account'));
          }}><span>Verrouiller le compte</span></button>
        {/if}
      {:else if pop.kind === 'context'}
        <div class="menu-section-label">CONTEXTE ACTIF</div>
        <div class="pop-info-box">
          <div class="pop-info-title">{app.currentScreenMeta.label}</div>
          <div class="muted" style="font-size:11px; margin-top:2px;">
            {app.activeProject.title || 'Aucun projet actif'}
          </div>
          <div class="mono muted" style="font-size:11px;">
            {app.activeProject.folderId ? `Dossier ${app.activeProject.folderId}` : '—'} · {app.activeProject.projectId || '—'}
          </div>
          <div style="margin-top:6px;">
            {#if app.activeProject.draftId}
              <span class="badge accent">CapCut lié · {app.activeProject.draftId.slice(0, 12)}…</span>
            {:else}
              <span class="badge">Sans liaison CapCut</span>
            {/if}
          </div>
        </div>

        <div class="menu-sep"></div>
        <div class="menu-section-label">MESSAGES DU STUDIO</div>
        <div class="pop-info-box">
          {#if app.renderStatus.running}
            <div class="pop-info-title">Export en cours · {renderPct}%</div>
            <div class="progress-bar"><div class="progress-fill" style="width:{renderPct}%"></div></div>
          {:else if app.renderStatus.error}
            <div class="pop-info-title" style="color:var(--error);">Échec du rendu</div>
          {:else if app.renderStatus.completedFileName}
            <div class="pop-info-title" style="color:var(--success);">Dernier rendu terminé</div>
          {:else}
            <div class="muted" style="font-size:11.5px;">Aucun message récent.</div>
          {/if}
        </div>

        {#if app.unresolvedIssueCount > 0}
          <div class="menu-sep"></div>
          <button type="button" class="menu-item" onclick={() => app.openWorkPanelTab('home')}>
            <span>Voir les {app.unresolvedIssueCount} point(s) Copilote</span>
          </button>
        {/if}

      {:else if pop.kind === 'work-panel-add'}
        <div class="menu-section-label">OUTILS LOCAUX</div>
        <button type="button" class="menu-item" onclick={() => app.openScreen('browser')}>
          <span>Navigateur intégré</span>
        </button>
        <button type="button" class="menu-item" onclick={() => app.openWorkPanelTab('terminal')}>
          <span>Nouveau terminal</span>
        </button>
        <button type="button" class="menu-item" onclick={() => void app.pickAndOpenMediaInWorkPanel()}>
          <span>Ouvrir une image ou une vidéo…</span>
        </button>
        <div class="menu-sep"></div>
        {#each WORK_PANEL_TABS as tab (tab.id)}
          <button
            type="button"
            class="menu-item"
            class:active={app.workPanelVisible && app.workPanelActiveTab === tab.id}
            onclick={() => app.openWorkPanelTab(tab.id)}
          >
            <span>{tab.label}</span>
            {#if tab.id === 'governance' && autopilot.pendingCount > 0}
              <span class="sb-badge-inline warn">{autopilot.pendingCount}</span>
            {:else}
              <span class="muted" style="font-size:10.5px;">{app.workPanelOpenTabs.includes(tab.id) ? 'Ouvert' : ''}</span>
            {/if}
          </button>
        {/each}

      {:else if pop.kind === 'new-tab'}
        <div class="menu-section-label">Espaces principaux</div>
        {#each MAIN_WORKSPACE_SCREENS as sc (sc)}
          {@const meta = screenMeta(sc)}
          <button type="button" class="menu-item" class:active={app.screen === sc} onclick={() => app.openScreen(sc)}>
            <span class="row-inline"><Icon name={meta.icon} size={13} />{meta.label}</span>
          </button>
        {/each}
        <div class="menu-sep"></div>
        <div class="menu-section-label">Vues de production</div>
        {#each PRODUCTION_VIEW_SCREENS as sc (sc)}
          {@const meta = screenMeta(sc)}
          <button type="button" class="menu-item" class:active={app.screen === sc} onclick={() => app.openScreen(sc)}>
            <span class="row-inline"><Icon name={meta.icon} size={13} />{meta.label}</span>
          </button>
        {/each}

      {:else if pop.kind === 'proj-kebab' && pop.extra?.project}
        {@const proj = pop.extra.project}
        {@const isCurrent = proj.project_id === app.activeProject.projectId}
        <div class="menu-section-label">{proj.folder_id} · {proj.title}</div>
        <button
          type="button"
          class="menu-item"
          disabled={proj.archived || isCurrent}
          onclick={() => void app.activateProject(proj.project_id)}
        >
          <span>
            {proj.archived
              ? 'Projet archivé'
              : isCurrent
                ? 'Actif dans le Studio'
                : 'Ouvrir dans le Studio'}
          </span>
        </button>
        <button type="button" class="menu-item" onclick={() => app.openProjectFolder(proj.folder_id)}>
          <span>Ouvrir le dossier local</span>
        </button>
        <button
          type="button"
          class="menu-item"
          onclick={() => {
            if (app.activeProject.projectId !== proj.project_id && !proj.archived) {
              void app.activateProject(proj.project_id).then(() => {
                app.openProjectsTab('media');
              });
            } else {
              app.openProjectsTab('media');
            }
          }}
        >
          <span>Médias du projet</span>
        </button>
        <button
          type="button"
          class="menu-item"
          onclick={() => {
            app.openWorkPanelTab('dossier');
            void app.loadDossier(proj.folder_id);
          }}
        >
          <span>Dossier & Prompts</span>
        </button>
        <div class="menu-sep"></div>
        <div class="pop-info-box" style="margin:2px 4px;">
          <div class="muted" style="font-size:11px;">
            {proj.draft_id
              ? `Liaison CapCut (${proj.link_status || 'local'}) : ${proj.draft_id}`
              : 'Aucune liaison CapCut enregistrée'}
          </div>
        </div>
        <button type="button" class="menu-item" onclick={() => app.copyText(proj.project_id, 'projectId copié.')}>
          <span>Copier le projectId</span>
        </button>
        <button type="button" class="menu-item" onclick={() => void app.setProjectArchived(proj.project_id, !proj.archived)}>
          <span>{proj.archived ? 'Désarchiver le projet' : 'Archiver le projet'}</span>
        </button>
      {/if}
    </div>
  {/key}
{/if}

<style>
  .sv-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 4px 8px;
    font-size: 13px;
  }
  .sv-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
    max-height: 44vh;
    overflow-y: auto;
    padding: 2px 4px;
  }
  .sv-row {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    padding: 5px 6px;
    border-radius: 6px;
    cursor: pointer;
  }
  .sv-row:hover { background: var(--bg-surface-hover); }
  .sv-row-meta { display: flex; flex-direction: column; gap: 1px; }
  .sv-row-title { font-size: 12.5px; font-weight: 600; }
  .sv-row-status { font-size: 11px; }
  .pop-info-box {
    background: var(--bg-surface);
    border-radius: 7px;
    padding: 8px 10px;
  }
  .pop-info-title { font-size: 12px; font-weight: 600; margin-bottom: 2px; }
  .progress-bar {
    height: 6px;
    border-radius: 99px;
    background: var(--bg-app);
    overflow: hidden;
    margin-top: 6px;
  }
  .progress-fill {
    height: 100%;
    background: var(--accent);
    transition: width 180ms ease;
  }
  .row-inline { display: inline-flex; align-items: center; gap: 7px; }
  .workspace-popover-head { display: flex; flex-direction: column; gap: 5px; }
  .workspace-popover-account { display: flex; flex-direction: column; gap: 2px; padding: 3px 8px; }
  .workspace-popover-account strong { color: var(--text-primary); font-size: 12px; }
  .workspace-popover-account span, .workspace-project-count { color: var(--text-muted); font-size: 10px; }
  .workspace-channel-option { display: flex; align-items: center; gap: 8px; width: 100%; }
  .workspace-dot { width: 8px; height: 8px; flex: 0 0 auto; border-radius: 50%; background: var(--workspace-accent); }
  .workspace-channel-label { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
