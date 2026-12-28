<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import Icon from './Icon.svelte';
  import { activePlanner } from '../lib/activePlanner.svelte';
  import { app } from '../lib/state.svelte';
  import { bridge } from '../lib/ipc';

  type DocSubTab = 'Info.md' | 'plan.md' | 'Prompts.md' | 'users.md' | 'fiches';

  let selectedFolderId = $state('');
  let lastSyncedActiveFolder = $state('');
  let activeSubTab = $state<DocSubTab>('plan.md');
  let usersDraft = $state('');
  let usersBaseSha = $state('');
  let usersDirty = $state(false);
  let savingUsers = $state(false);
  let conflictInfo = $state<{ currentContent: string; currentSha256: string } | null>(null);
  let expandedPrompt = $state<string | null>(null);

  const liveActivePlan = $derived(
    activePlanner.plan && activePlanner.plan.projectId === app.activeProject.projectId
      ? activePlanner.plan
      : null,
  );

  onMount(() => {
    void app.loadDossierList();
    const activeFolder = app.activeProject.folderId.trim();
    if (activeFolder) {
      lastSyncedActiveFolder = activeFolder;
      selectedFolderId = activeFolder;
      if (!app.dossierView || app.dossierView.project.folderId !== activeFolder) {
        void app.loadDossier(activeFolder);
      }
    }
  });

  // Synchronisation stricte au changement de projet actif : empêche toute fuite inter-projets sur users.md.
  $effect(() => {
    const activeFolder = app.activeProject.folderId.trim();
    if (!activeFolder || activeFolder === lastSyncedActiveFolder) return;
    untrack(() => {
      lastSyncedActiveFolder = activeFolder;
      selectedFolderId = activeFolder;
      usersDraft = '';
      usersBaseSha = '';
      usersDirty = false;
      conflictInfo = null;
      expandedPrompt = null;
      void app.loadDossier(activeFolder);
    });
  });

  $effect(() => {
    const view = app.dossierView;
    if (view) {
      selectedFolderId = view.project.folderId;
      if (!usersDirty || usersBaseSha !== view.usersSha256) {
        usersDraft = view.documents['users.md'] ?? '';
        usersBaseSha = view.usersSha256 ?? '';
        usersDirty = false;
        conflictInfo = null;
      }
    }
  });

  // Document demandé par un agent (`open_dossier` / `select_document`), appliqué une seule fois.
  $effect(() => {
    const doc = app.activeDossierDocument;
    if (!doc || !app.dossierView) return;
    untrack(() => {
      if (doc.startsWith('prompt:')) {
        activeSubTab = 'fiches';
        expandedPrompt = doc.slice('prompt:'.length);
      } else if (['Info.md', 'plan.md', 'Prompts.md', 'users.md'].includes(doc)) {
        activeSubTab = doc as DocSubTab;
      }
      app.activeDossierDocument = null;
    });
  });

  // Compteur d'étapes cochées dans plan.md (aligné sur work_panel_dossier_ui.rs)
  const planProgress = $derived.by(() => {
    const text = app.dossierView?.documents['plan.md'] ?? '';
    const checked = (text.match(/^\s*[-*]\s+\[[xX]\]/gm) ?? []).length;
    const unchecked = (text.match(/^\s*[-*]\s+\[\s\]/gm) ?? []).length;
    return { checked, total: checked + unchecked };
  });

  async function selectFolder(folderId: string): Promise<void> {
    selectedFolderId = folderId;
    usersDraft = '';
    usersBaseSha = '';
    usersDirty = false;
    conflictInfo = null;
    await app.loadDossier(folderId);
  }

  async function saveUsers(): Promise<void> {
    if (
      !selectedFolderId ||
      !usersBaseSha ||
      savingUsers ||
      !app.dossierView ||
      app.dossierView.project.folderId !== selectedFolderId
    ) {
      return;
    }
    savingUsers = true;
    try {
      const res = await bridge.call<{
        saved: boolean;
        conflict: boolean;
        sha256?: string;
        currentContent?: string;
        currentSha256?: string;
      }>('dossier.save_users', {
        folderId: selectedFolderId,
        content: usersDraft,
        expectedSha256: usersBaseSha,
      });
      if (res.saved && res.sha256) {
        usersBaseSha = res.sha256;
        usersDirty = false;
        conflictInfo = null;
        if (app.dossierView && app.dossierView.project.folderId === selectedFolderId) {
          app.dossierView = {
            ...app.dossierView,
            usersSha256: res.sha256,
            documents: { ...app.dossierView.documents, 'users.md': usersDraft },
          };
        }
        app.notify('success', 'users.md enregistré.');
      } else if (res.conflict) {
        conflictInfo = {
          currentContent: res.currentContent ?? '',
          currentSha256: res.currentSha256 ?? '',
        };
        app.notify('error', 'Conflit SHA-256 détecté sur users.md.');
      }
    } catch (err) {
      app.notify('error', err instanceof Error ? err.message : 'Sauvegarde users.md impossible.');
    } finally {
      savingUsers = false;
    }
  }

  function handleUsersKeydown(event: KeyboardEvent): void {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 's') {
      event.preventDefault();
      void saveUsers();
    }
  }

  function reloadFromConflict(): void {
    if (!conflictInfo) return;
    usersDraft = conflictInfo.currentContent;
    usersBaseSha = conflictInfo.currentSha256;
    usersDirty = false;
    conflictInfo = null;
  }
</script>

<div class="dossier-wrap">
  <div class="dossier-toolbar">
    <select
      class="text-select"
      style="flex:1; min-width:0;"
      value={selectedFolderId}
      onchange={(e) => void selectFolder(e.currentTarget.value)}
    >
      {#if app.dossierList.length === 0 && app.activeProject.folderId}
        <option value={app.activeProject.folderId}>
          {app.activeProject.folderId} · {app.activeProject.title}
        </option>
      {/if}
      {#each app.dossierList as d (d.folderId)}
        <option value={d.folderId}>{d.folderId} · {d.title}</option>
      {/each}
    </select>
    <button
      class="btn sm"
      title="Créer un dossier projet canonique"
      onclick={() => app.openCreateModal()}
    >
      <Icon name="plus" size={12} />
      <span>Créer</span>
    </button>
    <button
      class="btn sm"
      title="Actualiser le dossier"
      onclick={() => void app.loadDossier(selectedFolderId)}
    >
      <Icon name="refresh" size={12} />
    </button>
  </div>

  {#if app.dossierLoading}
    <div class="empty-box">Chargement du dossier canonique…</div>
  {:else if app.dossierError}
    <div class="empty-box" style="color:var(--error);">{app.dossierError}</div>
  {:else if app.dossierView}
    <div class="dossier-tabs">
      {#each [
        ['Info.md', 'Info.md'],
        ['plan.md', liveActivePlan ? `plan.md (${liveActivePlan.completedSteps}/${liveActivePlan.totalSteps})` : planProgress.total > 0 ? `plan.md (${planProgress.checked}/${planProgress.total})` : 'plan.md'],
        ['Prompts.md', 'Prompts.md'],
        ['users.md', usersDirty ? 'users.md ●' : 'users.md'],
        ['fiches', `Fiches (${app.dossierView.prompts.length})`],
      ] as [key, label]}
        <button
          class="seg-btn"
          class:active={activeSubTab === key}
          data-dossier-doc={key}
          onclick={() => (activeSubTab = key as DocSubTab)}
        >
          {label}
        </button>
      {/each}
    </div>

    {#if activeSubTab === 'users.md'}
      {#if conflictInfo}
        <div class="conflict-banner">
          <strong>Conflit SHA-256 :</strong> <code>users.md</code> a été modifié hors de cet éditeur.
          <div style="display:flex; gap:6px; margin-top:6px;">
            <button class="btn xs" onclick={reloadFromConflict}>Recharger la version disque</button>
            <button
              class="btn xs primary"
              onclick={() => {
                if (conflictInfo) {
                  usersBaseSha = conflictInfo.currentSha256;
                  conflictInfo = null;
                  void saveUsers();
                }
              }}
            >
              Écraser avec ma version
            </button>
          </div>
        </div>
      {/if}
      <div class="users-actions">
        <span class="muted" style="font-size:11px;">
          {usersDirty ? 'Modifications non enregistrées (Ctrl+S)' : 'Synchronisé avec le disque'}
        </span>
        <button
          class="btn sm primary"
          disabled={!usersDirty || savingUsers}
          onclick={() => void saveUsers()}
        >
          {savingUsers ? 'Enregistrement…' : 'Enregistrer (Ctrl+S)'}
        </button>
      </div>
      <textarea
        class="text-area users-editor mono"
        bind:value={usersDraft}
        oninput={() => (usersDirty = true)}
        onkeydown={handleUsersKeydown}
        placeholder="Notes éditoriales et directives utilisateur (users.md)…"
      ></textarea>
    {:else if activeSubTab === 'fiches'}
      {#if app.dossierView.prompts.length === 0}
        <div class="empty-box">Aucune fiche Scène ou Prompt dans ce dossier.</div>
      {:else}
        <div class="fiches-list">
          {#each app.dossierView.prompts as prompt (prompt.fileName)}
            <div class="studio-card">
              <div class="studio-card-head">
                <span class="studio-card-title">
                  <span class="badge accent" style="margin-right:5px;">
                    {prompt.isScene ? 'Scène ·' : 'Prompt ·'}
                  </span>
                  {prompt.title || prompt.fileName}
                </span>
                <div style="display:flex; gap:4px;">
                  <button
                    class="btn xs"
                    onclick={() =>
                      app.copyText(prompt.content, `Contenu copié (${prompt.fileName}).`)}
                  >
                    Copier
                  </button>
                  <button
                    class="btn xs"
                    onclick={() =>
                      (expandedPrompt = expandedPrompt === prompt.fileName ? null : prompt.fileName)}
                  >
                    {expandedPrompt === prompt.fileName ? 'Réduire' : 'Lire'}
                  </button>
                </div>
              </div>
              {#if expandedPrompt === prompt.fileName}
                <pre class="doc-pre mono">{prompt.content}</pre>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    {:else}
      {#if activeSubTab === 'plan.md' && liveActivePlan && app.dossierView.project.folderId === app.activeProject.folderId}
        <div class="dossier-plan-sync">
          <span>
            Plan actif SQLite : <strong>{liveActivePlan.completedSteps}/{liveActivePlan.totalSteps}</strong> étapes
          </span>
          <button
            type="button"
            class="btn xs primary"
            onclick={() => {
              activePlanner.setWorkspaceMode('plan');
              app.openScreen('planner_canvas');
            }}
          >
            Ouvrir Plan & Atelier ›
          </button>
        </div>
      {/if}
      <pre class="doc-pre mono">{app.dossierView.documents[activeSubTab] || '(Document vide)'}</pre>
    {/if}
  {:else}
    <div class="empty-box">Sélectionnez un projet pour consulter son dossier canonique.</div>
  {/if}
</div>

<style>
  .dossier-wrap { display: flex; flex-direction: column; gap: 8px; height: 100%; }
  .dossier-toolbar { display: flex; align-items: center; gap: 6px; }
  .dossier-tabs {
    display: flex;
    flex-wrap: wrap;
    gap: 3px;
    background: var(--bg-app);
    padding: 3px;
    border-radius: var(--radius-capsule);
  }
  .dossier-plan-sync {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 6px 8px;
    border-radius: var(--radius-sm);
    background: var(--accent-soft);
    border: 1px solid var(--accent-stroke);
    font-size: 11px;
    color: var(--text-primary);
  }
  .users-actions {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .users-editor { flex: 1; min-height: 220px; font-size: 12px; }
  .doc-pre {
    flex: 1;
    margin: 0;
    padding: 10px;
    border-radius: 8px;
    background: var(--bg-app);
    color: var(--text-primary);
    font-size: 11.5px;
    line-height: 1.5;
    white-space: pre-wrap;
    word-break: break-word;
    overflow-y: auto;
  }
  .fiches-list { display: flex; flex-direction: column; gap: 6px; }
  .conflict-banner {
    background: var(--error-soft);
    color: var(--error);
    border-radius: 8px;
    padding: 8px 10px;
    font-size: 11.5px;
  }
</style>
