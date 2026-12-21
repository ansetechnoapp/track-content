<script lang="ts">
  import { browser } from '../../lib/browser.svelte';
  import type { BrowserPage, BrowserSession } from '../../lib/types';
  import Icon from '../Icon.svelte';

  let {
    visiblePages,
    onResetPhaseTimer,
  }: {
    visiblePages: BrowserPage[];
    onResetPhaseTimer: () => void;
  } = $props();

  const ESSENTIALS = [
    { id: 'flow', label: 'Flow', url: 'https://flow.google.com/' },
    { id: 'wikimedia', label: 'Wiki', url: 'https://commons.wikimedia.org/' },
    { id: 'pixabay', label: 'Pixabay', url: 'https://pixabay.com/fr/' },
    { id: 'youtube', label: 'YouTube', url: 'https://www.youtube.com/' },
  ] as const;

  const SESSION_COLORS = [
    'var(--accent)',
    'var(--success)',
    'var(--track-text)',
    'var(--warning)',
    'var(--track-template)',
    'var(--track-visual)',
    'var(--track-audio)',
    'var(--error)',
  ] as const;

  let creatingSession = $state(false);
  let newSessionName = $state('');
  let renamingSessionId = $state<string | null>(null);
  let renameValue = $state('');
  let confirmDeleteSessionId = $state<string | null>(null);
  let bookmarkFilter = $state('');

  const railCollapsed = $derived(Boolean(browser.snapshot?.railCollapsed));
  const principalView = $derived(Boolean(browser.snapshot?.principalView));
  const activeSessionId = $derived(browser.snapshot?.activeSessionId ?? null);
  const sessions = $derived(browser.snapshot?.sessions ?? []);

  const effectiveSessionKey = $derived(
    browser.pendingSessionId ?? (principalView || !activeSessionId ? '__principal__' : activeSessionId),
  );

  const filteredBookmarks = $derived.by(() => {
    const items = browser.snapshot?.bookmarks.items ?? [];
    const q = bookmarkFilter.trim().toLowerCase();
    if (!q) return items;
    return items.filter(
      (item) =>
        item.title.toLowerCase().includes(q) ||
        item.url.toLowerCase().includes(q) ||
        (item.folder ?? '').toLowerCase().includes(q),
    );
  });

  function sessionColor(session: BrowserSession): string {
    if (session.id === 'default') return 'var(--accent)';
    let hash = 0;
    for (let i = 0; i < session.id.length; i += 1) {
      hash = (hash * 31 + session.id.charCodeAt(i)) >>> 0;
    }
    return SESSION_COLORS[hash % SESSION_COLORS.length];
  }

  function tabInitial(page: BrowserPage): string {
    const raw = (page.title || '').trim();
    if (raw) return raw.charAt(0).toUpperCase();
    try {
      const host = new URL(page.url).hostname.replace(/^www\./, '');
      return host.charAt(0).toUpperCase() || '·';
    } catch {
      return '·';
    }
  }

  function shortTabTitle(page: BrowserPage): string {
    const raw = (page.title || '').trim();
    if (raw) return raw;
    try {
      return new URL(page.url).hostname.replace(/^www\./, '');
    } catch {
      return 'Nouvel onglet';
    }
  }

  function openEssential(url: string): void {
    onResetPhaseTimer();
    browser.openUrl(url, true);
  }

  function activatePage(pageId: number): void {
    onResetPhaseTimer();
    browser.call('browser.page.activate', { pageId });
    browser.openPageMenuId = null;
  }

  function createPage(): void {
    onResetPhaseTimer();
    browser.call('browser.page.create');
  }

  function toggleRail(): void {
    browser.call('browser.rail.toggle');
  }

  function selectPrincipal(): void {
    onResetPhaseTimer();
    browser.selectSession('principal');
  }

  function selectSessionById(sessionId: string): void {
    onResetPhaseTimer();
    browser.selectSession('session', sessionId);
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

  function openBookmark(url: string): void {
    onResetPhaseTimer();
    browser.openUrl(url);
  }
</script>

<aside
  class="navigator-rail"
  class:collapsed={railCollapsed}
  aria-label="Navigation et sessions"
  oncontextmenu={(e) => e.preventDefault()}
>
  <!-- 1. Accès rapides (Essentiels) -->
  <div class="zen-essentials">
    {#each ESSENTIALS as item (item.id)}
      <button
        type="button"
        class="zen-essential-tile"
        title={item.url}
        onclick={() => openEssential(item.url)}
      >
        {#if item.id === 'flow'}
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M12 3l2.2 5.8L20 11l-5.8 2.2L12 19l-2.2-5.8L4 11l5.8-2.2L12 3z" />
          </svg>
        {:else if item.id === 'wikimedia'}
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <circle cx="12" cy="12" r="9" />
            <path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18" />
          </svg>
        {:else if item.id === 'pixabay'}
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <rect x="3" y="4" width="18" height="16" rx="2" />
            <circle cx="8.5" cy="9.5" r="1.5" />
            <path d="M21 15l-5-5-9 9" />
          </svg>
        {:else}
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <rect x="3" y="5" width="18" height="14" rx="3" />
            <path d="M10 9l5 3-5 3V9z" />
          </svg>
        {/if}
        {#if !railCollapsed}
          <span>{item.label}</span>
        {/if}
      </button>
    {/each}
  </div>

  <div class="rail-divider"></div>

  {#if railCollapsed}
    <!-- Mode compact 48 px : pastilles d'onglets -->
    <div class="zen-tabs-scroll">
      <button
        type="button"
        class="zen-compact-btn"
        title="Nouvel onglet"
        onclick={createPage}
      >+</button>
      {#each visiblePages as page (page.id)}
        <button
          type="button"
          class="zen-compact-btn"
          class:active={browser.snapshot?.activePageId === page.id}
          title={shortTabTitle(page)}
          onclick={() => activatePage(page.id)}
        >{tabInitial(page)}</button>
      {/each}
    </div>

    <!-- Mode compact 48 px : pastilles sessions colorées -->
    <div class="zen-sessions-footer">
      <button
        type="button"
        class="zen-compact-session-dot"
        class:active={effectiveSessionKey === '__principal__'}
        style:--session-color="var(--text-muted)"
        title="Principal · Tous les onglets"
        onclick={selectPrincipal}
      >
        <span class="zen-session-dot" class:pending={browser.pendingSessionId === '__principal__'}></span>
      </button>
      {#each sessions as session (session.id)}
        <button
          type="button"
          class="zen-compact-session-dot"
          class:active={effectiveSessionKey === session.id}
          style:--session-color={sessionColor(session)}
          title={session.name}
          onclick={() => selectSessionById(session.id)}
        >
          <span class="zen-session-dot" class:pending={browser.pendingSessionId === session.id}></span>
        </button>
      {/each}
    </div>
  {:else}
    <!-- 2. Contrôle segmenté Onglets | Favoris -->
    <div class="zen-segmented" role="tablist" aria-label="Contenu du rail">
      <button
        type="button"
        role="tab"
        aria-selected={browser.railTab === 'tabs'}
        class:active={browser.railTab === 'tabs'}
        onclick={() => { browser.railTab = 'tabs'; }}
      >
        <span>Onglets</span>
        <span class="zen-count-pill">{String(visiblePages.length).padStart(2, '0')}</span>
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={browser.railTab === 'bookmarks'}
        class:active={browser.railTab === 'bookmarks'}
        onclick={() => { browser.railTab = 'bookmarks'; }}
      >
        <span>Favoris</span>
      </button>
    </div>

    <!-- Corps : Onglets ou Favoris -->
    <div class="zen-rail-body">
      {#if browser.railTab === 'tabs'}
        <div class="zen-section-head">
          <span>OUVERTS</span>
          <button
            type="button"
            class="zen-icon-btn"
            title="Nouvel onglet"
            aria-label="Nouvel onglet"
            onclick={createPage}
          >+</button>
        </div>

        <div class="zen-tabs-scroll">
          {#if visiblePages.length === 0}
            <div class="zen-empty-note">Aucun onglet ouvert</div>
          {:else}
            {#each visiblePages as page (page.id)}
              {@const menuOpen = browser.openPageMenuId === page.id}
              {@const isActive = browser.snapshot?.activePageId === page.id}
              <div class="zen-tab-item">
                <div
                  class="zen-tab-row"
                  class:active={isActive}
                  class:discarded={page.discarded}
                  class:menu-open={menuOpen}
                >
                  <button
                    type="button"
                    class="zen-tab-main"
                    title={page.url}
                    onclick={() => activatePage(page.id)}
                  >
                    <span class="zen-tab-badge">{tabInitial(page)}</span>
                    <span class="zen-tab-title">{shortTabTitle(page)}</span>
                    {#if page.discarded}
                      <span class="zen-tab-sleep" title="En veille">☾</span>
                    {/if}
                  </button>
                  <div class="zen-tab-actions">
                    <button
                      type="button"
                      class="zen-icon-btn"
                      title="Options de l’onglet"
                      aria-label="Options de l’onglet"
                      onclick={() => { browser.openPageMenuId = menuOpen ? null : page.id; }}
                    >…</button>
                    <button
                      type="button"
                      class="zen-icon-btn"
                      title="Fermer cet onglet"
                      aria-label="Fermer cet onglet"
                      onclick={() => browser.call('browser.page.close', { pageId: page.id })}
                    >×</button>
                  </div>
                </div>

                {#if menuOpen}
                  <div class="zen-tab-drawer">
                    {#if !page.discarded}
                      <button
                        type="button"
                        disabled={isActive || browser.snapshot?.tabsLocked}
                        onclick={() => { browser.discardPage(page.id); browser.openPageMenuId = null; }}
                      >Mettre en veille</button>
                    {/if}
                    <button
                      type="button"
                      onclick={() => {
                        if (page.detached) {
                          browser.reattachPage(page.id);
                        } else {
                          browser.detachPage(page.id);
                        }
                        browser.openPageMenuId = null;
                      }}
                    >{page.detached ? 'Ré-ancrer' : 'Détacher (fenêtre 2FA)'}</button>
                    {#if sessions.length > 0}
                      <div class="zen-drawer-sep"></div>
                      {#each sessions as session (session.id)}
                        <button
                          type="button"
                          onclick={() => {
                            onResetPhaseTimer();
                            browser.call('browser.page.open_in_session', { url: page.url, sessionId: session.id });
                            browser.openPageMenuId = null;
                          }}
                        >Ouvrir dans {session.name}</button>
                      {/each}
                    {/if}
                  </div>
                {/if}
              </div>
            {/each}
          {/if}
        </div>
      {:else}
        <input
          type="search"
          class="zen-bm-filter"
          placeholder="Filtrer les favoris…"
          bind:value={bookmarkFilter}
        />
        <div class="zen-tabs-scroll">
          {#if browser.snapshot?.bookmarks.lastError}
            <div class="zen-empty-note">
              <span>{browser.snapshot.bookmarks.lastError}</span>
              <button
                type="button"
                class="zen-mini-btn"
                onclick={() => browser.call('browser.bookmarks.retry')}
              >Actualiser</button>
            </div>
          {/if}
          {#if filteredBookmarks.length === 0}
            <div class="zen-empty-note">
              <span>{bookmarkFilter.trim() ? 'Aucun favori correspondant.' : 'Aucun favori disponible.'}</span>
              {#if !browser.snapshot?.bookmarks.lastError}
                <button
                  type="button"
                  class="zen-mini-btn"
                  onclick={() => browser.call('browser.bookmarks.retry')}
                >Actualiser</button>
              {/if}
            </div>
          {:else}
            {#each filteredBookmarks as bm (bm.id)}
              <button
                type="button"
                class="zen-bm-item"
                title={bm.url}
                onclick={() => openBookmark(bm.url)}
              >
                <span class="zen-tab-badge">{(bm.title || bm.url).trim().charAt(0).toUpperCase() || '★'}</span>
                <span class="zen-bm-copy">
                  <strong>{bm.title}</strong>
                  <small>{bm.folder ? `${bm.folder} · ${bm.url}` : bm.url}</small>
                </span>
              </button>
            {/each}
          {/if}
        </div>
      {/if}
    </div>

    <!-- 3. Pied de rail ancré : Sessions 1-clic façon Zen -->
    <div class="zen-sessions-footer">
      <div class="zen-section-head">
        <span>SESSIONS</span>
        <button
          type="button"
          class="zen-icon-btn"
          title="Nouvelle session"
          aria-label="Nouvelle session"
          onclick={startCreateSession}
        >+</button>
      </div>

      <div class="zen-sessions-list">
        <div
          class="zen-session-row"
          class:active={effectiveSessionKey === '__principal__'}
          style:--session-color="var(--text-muted)"
        >
          <button type="button" class="zen-session-select" onclick={selectPrincipal}>
            <span class="zen-session-dot" class:pending={browser.pendingSessionId === '__principal__'}></span>
            <span>Principal · Tous</span>
          </button>
        </div>

        {#each sessions as session (session.id)}
          {@const color = sessionColor(session)}
          {@const isSelected = effectiveSessionKey === session.id}
          {@const isCustom = session.id !== 'default'}
          {#if renamingSessionId === session.id}
            <form
              class="zen-inline-form"
              onsubmit={(e) => { e.preventDefault(); submitRenameSession(session.id); }}
            >
              <input
                type="text"
                bind:value={renameValue}
                placeholder="Nom de session…"
                maxlength="48"
              />
              <button
                type="submit"
                class="zen-icon-btn"
                title="Valider"
                disabled={!renameValue.trim()}
              >✓</button>
              <button
                type="button"
                class="zen-icon-btn"
                title="Annuler"
                onclick={() => { renamingSessionId = null; }}
              >×</button>
            </form>
          {:else}
            <div
              class="zen-session-row"
              class:active={isSelected}
              class:confirming={confirmDeleteSessionId === session.id}
              style:--session-color={color}
            >
              <button
                type="button"
                class="zen-session-select"
                onclick={() => selectSessionById(session.id)}
              >
                <span class="zen-session-dot" class:pending={browser.pendingSessionId === session.id}></span>
                <span>{session.name}</span>
              </button>
              {#if isCustom}
                <div class="zen-session-actions">
                  {#if confirmDeleteSessionId === session.id}
                    <button
                      type="button"
                      class="zen-confirm-del"
                      onclick={() => handleDeleteClick(session.id)}
                    >Suppr ?</button>
                    <button
                      type="button"
                      class="zen-icon-btn"
                      title="Annuler"
                      onclick={() => { confirmDeleteSessionId = null; }}
                    >×</button>
                  {:else}
                    <button
                      type="button"
                      class="zen-icon-btn"
                      title="Renommer"
                      aria-label={`Renommer ${session.name}`}
                      onclick={() => startRenameSession(session)}
                    >✎</button>
                    <button
                      type="button"
                      class="zen-icon-btn danger"
                      title="Supprimer"
                      aria-label={`Supprimer ${session.name}`}
                      onclick={() => handleDeleteClick(session.id)}
                    ><Icon name="trash" size={13} /></button>
                  {/if}
                </div>
              {/if}
            </div>
          {/if}
        {/each}
      </div>

      {#if creatingSession}
        <form
          class="zen-inline-form"
          onsubmit={(e) => { e.preventDefault(); submitCreateSession(); }}
        >
          <input
            type="text"
            bind:value={newSessionName}
            placeholder="Nom de session…"
            maxlength="48"
          />
          <button
            type="submit"
            class="zen-mini-btn primary"
            disabled={!newSessionName.trim()}
          >Créer</button>
          <button
            type="button"
            class="zen-icon-btn"
            title="Annuler"
            onclick={() => { creatingSession = false; }}
          >×</button>
        </form>
      {/if}

      {#if browser.snapshot?.catalogNeedsRetry}
        <button
          type="button"
          class="zen-mini-btn"
          onclick={() => browser.call('browser.session.retry_catalog')}
        >Réessayer le catalogue</button>
      {/if}
    </div>
  {/if}

  <div class="zen-collapse-row">
    <button
      type="button"
      class="zen-icon-btn"
      title={railCollapsed ? 'Déplier le rail' : 'Replier le rail'}
      aria-label={railCollapsed ? 'Déplier le rail' : 'Replier le rail'}
      onclick={toggleRail}
    >{railCollapsed ? '›' : '‹'}</button>
  </div>
</aside>
