<script lang="ts">
  import { browser } from '../../lib/browser.svelte';
  import { navigatorActions } from '../../lib/navigatorActions.svelte';
  import { workspaceHub } from '../../lib/workspaceHub.svelte';
  import type { BrowserPage } from '../../lib/types';
  import Icon from '../Icon.svelte';
  import NavigatorSessionsDrawer from './NavigatorSessionsDrawer.svelte';

  let {
    visiblePages,
    onResetPhaseTimer,
  }: {
    visiblePages: BrowserPage[];
    onResetPhaseTimer: () => void;
  } = $props();

  const ESSENTIALS = [
    { id: 'flow', label: 'Google Flow', url: 'https://flow.google.com/' },
    { id: 'wikimedia', label: 'Wikimedia Commons', url: 'https://commons.wikimedia.org/' },
    { id: 'pixabay', label: 'Pixabay', url: 'https://pixabay.com/fr/' },
  ] as const;

  /** Quatrième raccourci : l’espace créateur de la plateforme de la chaîne active. */
  const CREATOR_STUDIOS = {
    youtube: { label: 'YouTube Studio', url: 'https://studio.youtube.com/' },
    tiktok: { label: 'TikTok Studio', url: 'https://www.tiktok.com/tiktokstudio' },
  } as const;

  let bookmarkFilter = $state('');
  let tabSearch = $state('');

  const railCollapsed = $derived(Boolean(browser.snapshot?.railCollapsed));
  const sessions = $derived(browser.snapshot?.sessions ?? []);
  const sessionSummary = $derived(navigatorActions.activeSessionSummary);
  const effectiveSessionKey = $derived(navigatorActions.effectiveSessionKey);
  const tabsLocked = $derived(navigatorActions.tabsLocked);
  const channelPlatform = $derived(workspaceHub.activeChannel?.platform ?? 'youtube');
  const creatorStudio = $derived(CREATOR_STUDIOS[channelPlatform]);
  const channelSession = $derived(
    sessions.find((session) => session.id === workspaceHub.activeChannel?.cefSessionId) ?? null,
  );
  const activeSessionChannel = $derived.by(() => {
    if (effectiveSessionKey === '__principal__' || effectiveSessionKey === '__loading__') {
      return null;
    }
    return (
      workspaceHub.channels.find((channel) => channel.cefSessionId === effectiveSessionKey) ?? null
    );
  });
  const newTabTitle = $derived(
    tabsLocked
      ? 'Termine la sélection ou l’import avant de changer de page'
      : 'Ouvrir un nouvel onglet (Ctrl+T)',
  );

  const filteredPages = $derived.by(() => {
    const q = tabSearch.trim().toLowerCase();
    if (!q) return visiblePages;
    return visiblePages.filter(
      (page) =>
        (page.title || '').toLowerCase().includes(q) ||
        (page.url || '').toLowerCase().includes(q),
    );
  });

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

  /** S’ouvre dans la session reliée à la chaîne ; sans lien, dans la session affichée. */
  function openCreatorStudio(): void {
    const { url } = creatorStudio;
    const snapshot = browser.snapshot;
    const sessionId = channelSession?.id ?? (snapshot?.principalView ? null : snapshot?.activeSessionId);
    const existing = snapshot?.pages.find(
      (page) => page.url.startsWith(url) && (!sessionId || page.sessionId === sessionId),
    );
    if (existing) {
      activatePage(existing.id);
      return;
    }
    onResetPhaseTimer();
    if (channelSession) browser.call('browser.page.open_in_session', { url, sessionId: channelSession.id });
    else browser.openUrl(url);
  }

  function activatePage(pageId: number): void {
    if (tabsLocked || pageId < 0) return;
    onResetPhaseTimer();
    browser.activatePage(pageId);
    browser.openPageMenuId = null;
  }

  function closePage(pageId: number): void {
    if (tabsLocked || pageId < 0) return;
    browser.call('browser.page.close', { pageId });
  }

  /** Sans cela, Chromium démarre le défilement automatique au clic milieu. */
  function preventAutoscroll(event: MouseEvent): void {
    if (event.button === 1) event.preventDefault();
  }

  function handleMiddleClose(event: MouseEvent, pageId: number): void {
    if (event.button !== 1) return;
    event.preventDefault();
    closePage(pageId);
  }

  function createPage(): void {
    if (tabsLocked) return;
    onResetPhaseTimer();
    browser.call('browser.page.create');
  }

  function toggleRail(): void {
    browser.toggleRail();
  }

  function openBookmark(url: string): void {
    onResetPhaseTimer();
    browser.openUrl(url);
    browser.railTab = 'tabs';
  }

  function toggleBookmarksDrawer(): void {
    if (browser.railTab === 'bookmarks') {
      browser.railTab = 'tabs';
    } else {
      browser.sessionsPanelOpen = false;
      browser.railTab = 'bookmarks';
    }
  }

  function handleTabSearchKeydown(event: KeyboardEvent): void {
    if (event.key === 'Escape' && tabSearch.length > 0) {
      event.preventDefault();
      event.stopPropagation();
      tabSearch = '';
    }
  }
</script>

<aside
  class="navigator-rail"
  class:collapsed={railCollapsed}
  aria-label="Navigation et sessions"
  oncontextmenu={(e) => e.preventDefault()}
>
  {#if railCollapsed}
    <!-- Mode compact 48 px : déplier en haut -> onglets (clic milieu = fermer) -> + -> session active -->
    <div class="zen-compact-top">
      <button
        type="button"
        class="zen-compact-btn"
        title="Déplier le rail de navigation"
        aria-label="Déplier le rail de navigation"
        onclick={toggleRail}
      >
        <Icon name="sidebar" size={15} />
      </button>
    </div>

    <div class="rail-divider"></div>

    <div class="zen-tabs-scroll zen-compact-tabs">
      {#each visiblePages as page (page.id)}
        {@const favicon = browser.faviconForPage(page)}
        <button
          type="button"
          class="zen-compact-btn"
          class:active={browser.snapshot?.activePageId === page.id}
          class:discarded={page.discarded}
          title={`${shortTabTitle(page)} — clic milieu pour fermer`}
          aria-label={shortTabTitle(page)}
          disabled={tabsLocked || page.id < 0}
          onclick={() => activatePage(page.id)}
          onmousedown={preventAutoscroll}
          onauxclick={(e) => handleMiddleClose(e, page.id)}
        >
          {#if favicon}
            <img class="zen-favicon-img" src={favicon} alt="" width="16" height="16" />
          {:else}
            <span>{tabInitial(page)}</span>
          {/if}
        </button>
      {/each}

      <button
        type="button"
        class="zen-compact-btn zen-compact-add"
        title={newTabTitle}
        aria-label="Nouvel onglet"
        disabled={tabsLocked}
        onclick={createPage}
      >
        <Icon name="plus" size={14} />
      </button>
    </div>

    <div class="zen-compact-footer">
      <button
        type="button"
        class="zen-compact-session-dot active"
        style:--session-color={sessionSummary.color}
        title={`${sessionSummary.label} (${sessionSummary.countLabel}) — ouvrir les sessions (Ctrl+Maj+S)`}
        aria-label={`Session active : ${sessionSummary.label}`}
        onclick={() => browser.openSessionsPanel()}
      >
        <span class="zen-session-dot" class:pending={sessionSummary.pending}></span>
        {#if browser.snapshot?.catalogNeedsRetry}
          <span class="zen-footer-alert-dot" aria-label="Erreur catalogue sessions"></span>
        {/if}
      </button>
    </div>
  {:else}
    <!-- 1. En-tête compact : 4 raccourcis icônes (28-30 px) + bouton Replier à droite -->
    <div class="zen-top-bar">
      <div class="zen-essentials-row" role="group" aria-label="Accès rapides">
        {#each ESSENTIALS as item (item.id)}
          <button
            type="button"
            class="zen-essential-icon-btn"
            title={`${item.label} (${item.url})`}
            aria-label={item.label}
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
            {:else}
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <rect x="3" y="4" width="18" height="16" rx="2" />
                <circle cx="8.5" cy="9.5" r="1.5" />
                <path d="M21 15l-5-5-9 9" />
              </svg>
            {/if}
          </button>
        {/each}
        <button
          type="button"
          class="zen-essential-icon-btn"
          title={channelSession
            ? `${creatorStudio.label} · session « ${channelSession.name} »`
            : `${creatorStudio.label} (${creatorStudio.url})`}
          aria-label={creatorStudio.label}
          disabled={tabsLocked}
          onclick={openCreatorStudio}
        >
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            {#if channelPlatform === 'tiktok'}
              <path d="M14 4v10.5a3.5 3.5 0 1 1-3.5-3.5" />
              <path d="M14 4c.4 2.6 2.2 4.4 5 4.8" />
            {:else}
              <rect x="3" y="5" width="18" height="14" rx="3" />
              <path d="M10 9l5 3-5 3V9z" />
            {/if}
          </svg>
        </button>
      </div>

      <button
        type="button"
        class="zen-collapse-top-btn"
        title="Replier le rail en barre d’icônes (48 px · Ctrl+Maj+B)"
        aria-label="Replier le rail"
        onclick={toggleRail}
      >
        <Icon name="sidebar" size={14} />
      </button>
    </div>

    <div class="rail-divider"></div>

    <!-- 2. Corps principal : Onglets (+ carte Sessions split bas ~45 %) | Favoris -->
    <div class="zen-rail-body">
      {#if browser.railTab === 'bookmarks'}
        <div class="zen-section-head">
          <span>FAVORIS</span>
          <button
            type="button"
            class="zen-icon-btn"
            title="Revenir aux onglets (Échap)"
            aria-label="Revenir aux onglets"
            onclick={() => {
              browser.railTab = 'tabs';
            }}
          >
            ×
          </button>
        </div>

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
              >
                Actualiser
              </button>
            </div>
          {/if}
          {#if filteredBookmarks.length === 0}
            <div class="zen-empty-note">
              <span>
                {bookmarkFilter.trim()
                  ? 'Aucun favori correspondant.'
                  : 'Aucun favori disponible.'}
              </span>
              {#if !browser.snapshot?.bookmarks.lastError}
                <button
                  type="button"
                  class="zen-mini-btn"
                  onclick={() => browser.call('browser.bookmarks.retry')}
                >
                  Actualiser
                </button>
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
                <span class="zen-tab-badge">
                  {(bm.title || bm.url).trim().charAt(0).toUpperCase() || '★'}
                </span>
                <span class="zen-bm-copy">
                  <strong>{bm.title}</strong>
                  <small>{bm.folder ? `${bm.folder} · ${bm.url}` : bm.url}</small>
                </span>
              </button>
            {/each}
          {/if}
        </div>
      {:else}
        <!-- En-tête de session active + recherche d’onglets (façon Sidekick) -->
        <button
          type="button"
          class="zen-session-header"
          class:open={browser.sessionsPanelOpen}
          style:--session-color={sessionSummary.color}
          title={`Session active : ${sessionSummary.label} — ouvrir ou fermer Sessions (Ctrl+Maj+S)`}
          onclick={() => browser.toggleSessionsPanel()}
        >
          <span class="zen-session-dot" class:pending={sessionSummary.pending}></span>
          <span class="zen-session-header-name">{sessionSummary.label}</span>
          {#if activeSessionChannel}
            <span
              class="zen-channel-badge mono"
              title={`Chaîne liée : ${activeSessionChannel.name}`}
            >
              {activeSessionChannel.platform === 'tiktok' ? 'TT' : 'YT'}
            </span>
          {/if}
          <span class="zen-session-header-count mono">{sessionSummary.countLabel}</span>
        </button>

        <div class="zen-tab-search-wrap">
          <svg
            class="zen-tab-search-icon"
            viewBox="0 0 24 24"
            width="13"
            height="13"
            fill="none"
            stroke="currentColor"
            stroke-width="2"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
          >
            <circle cx="11" cy="11" r="7" />
            <path d="m20 20-3.5-3.5" />
          </svg>
          <input
            type="search"
            class="zen-tab-search"
            placeholder="Rechercher un onglet…"
            aria-label="Rechercher un onglet"
            bind:value={tabSearch}
            onkeydown={handleTabSearchKeydown}
          />
          {#if tabSearch.length > 0}
            <button
              type="button"
              class="zen-tab-search-clear"
              title="Effacer la recherche (Échap)"
              aria-label="Effacer la recherche"
              onclick={() => {
                tabSearch = '';
              }}
            >
              ×
            </button>
          {/if}
        </div>

        <div class="zen-tabs-split" class:has-sessions={browser.sessionsPanelOpen}>
          <div class="zen-tabs-pane">
            <div class="zen-tabs-scroll">
              {#if filteredPages.length === 0}
                <div class="zen-empty-note">
                  {#if tabSearch.trim()}
                    <span>Aucun onglet ne correspond à « {tabSearch.trim()} ».</span>
                    <button
                      type="button"
                      class="zen-mini-btn"
                      onclick={() => {
                        tabSearch = '';
                      }}
                    >
                      Effacer
                    </button>
                  {:else}
                    <span>
                      {sessionSummary.isFiltered
                        ? `Aucun onglet dans « ${sessionSummary.label} ».`
                        : 'Aucun onglet ouvert.'}
                    </span>
                  {/if}
                </div>
              {:else}
                {#each filteredPages as page (page.id)}
                  {@const menuOpen = browser.openPageMenuId === page.id}
                  {@const isActive = browser.snapshot?.activePageId === page.id}
                  {@const favicon = browser.faviconForPage(page)}
                  {@const isWaking = browser.isPageWaking(page.id)}
                  {@const isPreview = page.id < 0}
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
                        title={`${shortTabTitle(page)} — ${page.url}`}
                        disabled={tabsLocked || isPreview}
                        onclick={() => activatePage(page.id)}
                        onmousedown={preventAutoscroll}
                        onauxclick={(e) => handleMiddleClose(e, page.id)}
                      >
                        <span class="zen-tab-badge" class:has-favicon={Boolean(favicon)}>
                          {#if favicon}
                            <img class="zen-favicon-img" src={favicon} alt="" width="15" height="15" />
                          {:else}
                            {tabInitial(page)}
                          {/if}
                        </span>
                        <span class="zen-tab-title">{shortTabTitle(page)}</span>
                        {#if isWaking}
                          <span class="zen-tab-waking" title="Réveil en cours…" aria-label="Réveil en cours"></span>
                        {:else if page.discarded}
                          <span class="zen-tab-sleep" title="En veille — cliquer pour charger">☾</span>
                        {/if}
                      </button>
                      <div class="zen-tab-actions">
                        <button
                          type="button"
                          class="zen-icon-btn"
                          title="Options de l’onglet"
                          aria-label="Options de l’onglet"
                          disabled={tabsLocked || isPreview}
                          onclick={() => {
                            browser.openPageMenuId = menuOpen ? null : page.id;
                          }}
                        >
                          …
                        </button>
                        <button
                          type="button"
                          class="zen-icon-btn"
                          title="Fermer cet onglet"
                          aria-label="Fermer cet onglet"
                          disabled={tabsLocked || isPreview}
                          onclick={() => closePage(page.id)}
                        >
                          ×
                        </button>
                      </div>
                    </div>

                    {#if menuOpen}
                      <div class="zen-tab-drawer">
                        {#if !page.discarded}
                          <button
                            type="button"
                            disabled={isActive || tabsLocked}
                            onclick={() => {
                              browser.discardPage(page.id);
                              browser.openPageMenuId = null;
                            }}
                          >
                            Mettre en veille
                          </button>
                        {/if}
                        <button
                          type="button"
                          disabled={tabsLocked}
                          onclick={() => {
                            if (page.detached) {
                              browser.reattachPage(page.id);
                            } else {
                              browser.detachPage(page.id);
                            }
                            browser.openPageMenuId = null;
                          }}
                        >
                          {page.detached ? 'Ré-ancrer' : 'Détacher (fenêtre 2FA)'}
                        </button>
                        {#if sessions.length > 0}
                          <div class="zen-drawer-sep"></div>
                          {#each sessions as session (session.id)}
                            <button
                              type="button"
                              disabled={tabsLocked}
                              onclick={() => {
                                onResetPhaseTimer();
                                browser.call('browser.page.open_in_session', {
                                  url: page.url,
                                  sessionId: session.id,
                                });
                                browser.openPageMenuId = null;
                              }}
                            >
                              Ouvrir dans {session.name}
                            </button>
                          {/each}
                        {/if}
                      </div>
                    {/if}
                  </div>
                {/each}
              {/if}

              <!-- Bouton + Nouvel onglet directement après le dernier onglet -->
              <button
                type="button"
                class="zen-new-tab-btn"
                title={newTabTitle}
                disabled={tabsLocked}
                onclick={createPage}
              >
                <Icon name="plus" size={13} />
                <span>Nouvel onglet</span>
                <kbd class="zen-kbd mono">Ctrl+T</kbd>
              </button>
            </div>
          </div>

          {#if browser.sessionsPanelOpen}
            <div class="zen-sessions-split-card">
              <NavigatorSessionsDrawer {onResetPhaseTimer} />
            </div>
          {/if}
        </div>
      {/if}
    </div>

    <!-- 3. Pied de rail sur 1 ligne : sélecteur de session actif + Favoris -->
    <div class="zen-footer-bar">
      <button
        type="button"
        class="zen-session-pill-btn"
        class:active={browser.railTab === 'tabs' && browser.sessionsPanelOpen}
        style:--session-color={sessionSummary.color}
        title={browser.snapshot?.catalogNeedsRetry
          ? 'Sessions — erreur de catalogue, cliquer pour réessayer'
          : `Session active : ${sessionSummary.label} (${sessionSummary.countLabel}) · Ctrl+Maj+S`}
        onclick={() => browser.toggleSessionsPanel()}
      >
        <span class="zen-session-dot" class:pending={sessionSummary.pending}></span>
        <span class="zen-session-pill-label">{sessionSummary.label}</span>
        <span class="zen-session-pill-count mono">{sessionSummary.countLabel}</span>
        {#if browser.snapshot?.catalogNeedsRetry}
          <span class="zen-footer-alert-badge" title="Catalogue des sessions à réessayer">!</span>
        {:else}
          <span class="zen-session-chevron" aria-hidden="true">
            {browser.railTab === 'tabs' && browser.sessionsPanelOpen ? '▾' : '▴'}
          </span>
        {/if}
      </button>

      <button
        type="button"
        class="zen-footer-icon-btn"
        class:active={browser.railTab === 'bookmarks'}
        title="Favoris"
        aria-label="Afficher les favoris"
        onclick={toggleBookmarksDrawer}
      >
        <Icon name="bookmark" size={14} />
      </button>
    </div>
  {/if}
</aside>
