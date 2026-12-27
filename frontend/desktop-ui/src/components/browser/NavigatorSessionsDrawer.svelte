<script lang="ts">
  import { browser } from '../../lib/browser.svelte';
  import { navigatorActions, sessionColor } from '../../lib/navigatorActions.svelte';
  import { workspaceHub } from '../../lib/workspaceHub.svelte';
  import type { BrowserSession, WorkspaceChannelSummary } from '../../lib/types';
  import Icon from '../Icon.svelte';

  let {
    onResetPhaseTimer,
  }: {
    onResetPhaseTimer: () => void;
  } = $props();

  let creatingSession = $state(false);
  let newSessionName = $state('');
  let renamingSessionId = $state<string | null>(null);
  let renameValue = $state('');
  let confirmDeleteSessionId = $state<string | null>(null);

  const sessions = $derived(browser.snapshot?.sessions ?? []);
  const effectiveSessionKey = $derived(navigatorActions.effectiveSessionKey);
  const tabsLocked = $derived(navigatorActions.tabsLocked);

  const channelBySessionId = $derived.by(() => {
    const map = new Map<string, WorkspaceChannelSummary>();
    for (const channel of workspaceHub.channels) {
      if (channel.cefSessionId && !map.has(channel.cefSessionId)) {
        map.set(channel.cefSessionId, channel);
      }
    }
    return map;
  });

  function selectPrincipal(): void {
    onResetPhaseTimer();
    browser.selectSession('principal');
  }

  function selectSessionById(sessionId: string): void {
    onResetPhaseTimer();
    browser.selectSession('session', sessionId);
  }

  function detachSessionById(sessionId: string): void {
    if (tabsLocked) return;
    onResetPhaseTimer();
    browser.detachSession(sessionId);
  }

  function startCreateSession(): void {
    creatingSession = true;
    newSessionName = '';
    renamingSessionId = null;
    confirmDeleteSessionId = null;
  }

  function submitCreateSession(): void {
    if (!newSessionName.trim()) return;
    onResetPhaseTimer();
    if (browser.createSession(newSessionName)) {
      newSessionName = '';
      creatingSession = false;
    }
  }

  function startRenameSession(session: BrowserSession): void {
    renamingSessionId = session.id;
    renameValue = session.name;
    confirmDeleteSessionId = null;
    creatingSession = false;
  }

  function submitRenameSession(sessionId: string): void {
    if (!renameValue.trim()) return;
    if (browser.renameSession(sessionId, renameValue)) {
      renamingSessionId = null;
      renameValue = '';
    }
  }

  function handleDeleteClick(sessionId: string): void {
    if (confirmDeleteSessionId === sessionId) {
      confirmDeleteSessionId = null;
      onResetPhaseTimer();
      browser.deleteSession(sessionId);
    } else {
      confirmDeleteSessionId = sessionId;
      renamingSessionId = null;
    }
  }

  function closeSessionsCard(): void {
    browser.closeSessionsPanel();
    if (browser.railTab === 'sessions') {
      browser.railTab = 'tabs';
    }
  }

  function sessionTooltip(session: BrowserSession, linkedChannel: WorkspaceChannelSummary | null): string {
    const { total, live } = navigatorActions.sessionTabBreakdown(session.id);
    const loadedLabel = live > 1 ? `${live} chargés` : `${live} chargé`;
    const stats = total > 0 ? ` (${total} · ${loadedLabel})` : '';
    return linkedChannel
      ? `Basculer vers « ${session.name} »${stats} · Chaîne ${linkedChannel.name}`
      : `Basculer vers « ${session.name} »${stats}`;
  }
</script>

<div class="zen-drawer-panel" role="region" aria-label="Gestion des sessions">
  <div class="zen-section-head">
    <span>SESSIONS</span>
    <div class="zen-head-actions">
      <button
        type="button"
        class="zen-icon-btn"
        title="Nouvelle session"
        aria-label="Nouvelle session"
        onclick={startCreateSession}
      >
        +
      </button>
      <button
        type="button"
        class="zen-icon-btn"
        title="Fermer Sessions (Échap)"
        aria-label="Fermer Sessions"
        onclick={closeSessionsCard}
      >
        ×
      </button>
    </div>
  </div>

  {#if creatingSession}
    <form
      class="zen-inline-form"
      onsubmit={(e) => {
        e.preventDefault();
        submitCreateSession();
      }}
    >
      <input
        type="text"
        bind:value={newSessionName}
        placeholder="Nom de session…"
        maxlength="48"
      />
      <button type="submit" class="zen-mini-btn primary" disabled={!newSessionName.trim()}>
        Créer
      </button>
      <button
        type="button"
        class="zen-icon-btn"
        title="Annuler"
        aria-label="Annuler la création"
        onclick={() => {
          creatingSession = false;
        }}
      >
        ×
      </button>
    </form>
  {/if}

  <div class="zen-tabs-scroll">
    {#each sessions as session (session.id)}
      {@const color = sessionColor(session)}
      {@const isSelected = effectiveSessionKey === session.id}
      {@const isCustom = session.id !== 'default'}
      {@const pageCount = navigatorActions.countPagesForSession(session.id)}
      {@const linkedChannel = channelBySessionId.get(session.id) ?? null}
      {#if renamingSessionId === session.id}
        <form
          class="zen-inline-form"
          onsubmit={(e) => {
            e.preventDefault();
            submitRenameSession(session.id);
          }}
        >
          <input
            type="text"
            bind:value={renameValue}
            placeholder="Nom de session…"
            maxlength="48"
          />
          <button type="submit" class="zen-icon-btn" title="Valider" disabled={!renameValue.trim()}>
            ✓
          </button>
          <button
            type="button"
            class="zen-icon-btn"
            title="Annuler"
            onclick={() => {
              renamingSessionId = null;
            }}
          >
            ×
          </button>
        </form>
      {:else}
        <div
          class="zen-session-row has-hover-actions"
          class:active={isSelected}
          class:confirming={confirmDeleteSessionId === session.id}
          style:--session-color={color}
        >
          <button
            type="button"
            class="zen-session-select"
            title={sessionTooltip(session, linkedChannel)}
            onclick={() => selectSessionById(session.id)}
          >
            <span
              class="zen-session-dot"
              class:pending={browser.pendingSessionId === session.id}
            ></span>
            <span class="zen-session-name">{session.name}</span>
            {#if linkedChannel}
              <span
                class="zen-channel-badge mono"
                title={`Chaîne liée : ${linkedChannel.name}`}
              >
                {linkedChannel.platform === 'tiktok' ? 'TT' : 'YT'}
              </span>
            {/if}
            <span class="zen-session-count mono">{pageCount}</span>
          </button>
          <div class="zen-session-actions">
            {#if confirmDeleteSessionId === session.id}
              <button
                type="button"
                class="zen-confirm-del"
                onclick={() => handleDeleteClick(session.id)}
              >
                Suppr ?
              </button>
              <button
                type="button"
                class="zen-icon-btn"
                title="Annuler"
                aria-label="Annuler la suppression"
                onclick={() => {
                  confirmDeleteSessionId = null;
                }}
              >
                ×
              </button>
            {:else}
              <button
                type="button"
                class="zen-icon-btn"
                title={tabsLocked
                  ? 'Termine la sélection ou l’import avant de détacher'
                  : 'Ouvrir cette session dans une fenêtre détachée'}
                aria-label={`Détacher la session ${session.name}`}
                disabled={tabsLocked}
                onclick={() => detachSessionById(session.id)}
              >
                ↗
              </button>
              {#if isCustom}
                <button
                  type="button"
                  class="zen-icon-btn"
                  title="Renommer"
                  aria-label={`Renommer ${session.name}`}
                  onclick={() => startRenameSession(session)}
                >
                  ✎
                </button>
                <button
                  type="button"
                  class="zen-icon-btn danger"
                  title="Supprimer"
                  aria-label={`Supprimer ${session.name}`}
                  onclick={() => handleDeleteClick(session.id)}
                >
                  <Icon name="trash" size={13} />
                </button>
              {/if}
            {/if}
          </div>
        </div>
      {/if}
    {/each}

    <div class="zen-drawer-sep"></div>

    <div
      class="zen-session-row"
      class:active={effectiveSessionKey === '__principal__'}
      style:--session-color="var(--text-muted)"
    >
      <button
        type="button"
        class="zen-session-select"
        title="Afficher temporairement les onglets de toutes les sessions"
        onclick={selectPrincipal}
      >
        <span
          class="zen-session-dot"
          class:pending={browser.pendingSessionId === '__principal__'}
        ></span>
        <span class="zen-session-name">Toutes les sessions</span>
        <span class="zen-session-count mono">{navigatorActions.allPages.length}</span>
      </button>
    </div>
  </div>

  {#if browser.snapshot?.catalogNeedsRetry}
    <div class="zen-catalog-alert" role="status">
      <span>Catalogue des sessions indisponible</span>
      <button
        type="button"
        class="zen-mini-btn primary"
        onclick={() => browser.call('browser.session.retry_catalog')}
      >
        Réessayer le catalogue
      </button>
    </div>
  {/if}
</div>
