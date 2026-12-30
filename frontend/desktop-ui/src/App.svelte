<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import Tabstrip from './components/Tabstrip.svelte';
  import ActivityBar from './components/ActivityBar.svelte';
  import AsyncView from './components/AsyncView.svelte';
  import AppContextMenu from './components/AppContextMenu.svelte';
  import { app } from './lib/state.svelte';
  import { studio } from './lib/studio.svelte';
  import { skillsHub } from './lib/skillsHub.svelte';
  import { workspaceHub } from './lib/workspaceHub.svelte';
  import { workspaceLeases } from './lib/workspaceLeases.svelte';
  import { creatorsRadar } from './lib/creatorsRadar.svelte';
  import { workspaceLayout, type AppCtxMenuItem } from './lib/workspaceLayout.svelte';
  import { ACTIVITY_DRAWER_ORDER } from './lib/activityBar';
  import { disposeUiStateSync, scheduleUiStateSync } from './lib/uiStateSync.svelte';
  import { listenToBrowserShortcuts, runShellShortcut } from './lib/shellShortcuts';
  import {
    isAltGrModified,
    isEditableKeyboardTarget,
    isImeComposing,
    resolveEventElement,
  } from './lib/keyboardTarget';

  const loadTitlebar = () => import('./components/Titlebar.svelte');
  const loadSidebar = () => import('./components/Sidebar.svelte');
  const loadWorkPanel = () => import('./components/WorkPanel.svelte');
  const loadPopoverHost = () => import('./components/PopoverHost.svelte');
  const loadJobsTrayPopover = () => import('./components/modals/JobsTrayPopover.svelte');
  const loadStudioMontage = () => import('./components/studio/StudioMontageView.svelte');
  const loadStudioMotion = () => import('./components/studio/motion-workspace/StudioMotionWorkspace.svelte');
  const loadStudioComparison = () => import('./components/studio/StudioComparisonView.svelte');
  const loadStudioTextAudio = () => import('./components/studio/text/StudioTextAudioView.svelte');
  const loadStudioAudio = () => import('./components/studio/audio/StudioAudioView.svelte');
  const loadStudioVisuals = () => import('./components/studio/visuals/StudioVisualsView.svelte');
  const loadStudioFrameReview = () => import('./components/studio/frame-review/StudioFrameReviewView.svelte');
  const loadStudioVideoReview = () => import('./components/studio/video-review/StudioVideoReviewView.svelte');
  const loadStudioCodeArtefacts = () => import('./components/studio/code-artefacts/StudioCodeArtefactsView.svelte');
  const loadPlannerCanvasScreen = () => import('./components/planner/PlannerCanvasScreen.svelte');
  const loadGovernanceScreen = () => import('./components/governance/GovernanceScreen.svelte');
  const loadSkillsHubScreen = () => import('./components/skills/SkillsHubScreen.svelte');
  const loadMotionScreen = () => import('./components/motion/MotionScreen.svelte');
  const loadProductionScreen = () => import('./components/production/ProductionScreen.svelte');
  const loadWorkspaceScreens = () => import('./components/screens/WorkspaceScreens.svelte');
  const loadNavigatorWorkspace = () => import('./components/browser/NavigatorWorkspace.svelte');
  const loadProjectCreateModal = () => import('./components/modals/ProjectCreateModal.svelte');
  const loadCommandPaletteModal = () => import('./components/modals/CommandPaletteModal.svelte');
  const loadWorkspaceHubModal = () => import('./components/modals/WorkspaceHubModal.svelte');
  const loadCreatorsVideoPlayer = () => import('./components/production/CreatorsVideoPlayerModal.svelte');
  const loadLibraryDrawer = () => import('./components/studio/LibraryDrawer.svelte');
  const loadExpandedPreviewModal = () => import('./components/studio/ExpandedPreviewModal.svelte');

  let cancelCodeArtefactsPrefetch: (() => void) | undefined;

  async function startProductionFromRadar(): Promise<void> {
    const video = creatorsRadar.activePlayerVideo;
    const channel = workspaceHub.activeChannel;
    if (!video || !channel) {
      app.notify('error', 'La vidéo ou la niche active est indisponible.');
      return;
    }

    try {
      const { production } = await import('./lib/production.svelte');
      if (!production.recipes.length) await production.bootstrap();
      const defaultIndex = channel.dna.defaultRecipeId
        ? production.recipes.findIndex((recipe) => recipe.id === channel.dna.defaultRecipeId)
        : -1;
      const recipeIndex = defaultIndex >= 0 ? defaultIndex : production.selectedRecipeIndex;
      if (production.recipes[recipeIndex]) production.selectRecipe(recipeIndex);
      production.brief = creatorsRadar.buildProductionBrief(
        video,
        creatorsRadar.activePatterns,
        channel.dna,
      );
      production.setStage(1);
      if (app.screen !== 'production') {
        app.openScreen('production');
        await new Promise<void>((resolve) => window.requestAnimationFrame(() => resolve()));
      }
      window.dispatchEvent(new Event('creators-radar-workshop'));
      creatorsRadar.closePlayer();
      app.notify('success', 'Référence chargée dans le brief de la nouvelle production.');
    } catch (error) {
      app.notify('error', error instanceof Error ? error.message : 'Impossible de préparer la production.');
    }
  }

  async function closeBrowserTransientState(): Promise<boolean> {
    try {
      const { browser } = await import('./lib/browser.svelte');
      if (browser.dockOverlayOpen) {
        browser.call('browser.dock_overlay.set', { open: false });
        return true;
      }
      if (browser.openPageMenuId !== null) {
        browser.closeTransientMenus();
        return true;
      }
      if (browser.sessionsPanelOpen) {
        browser.closeSessionsPanel();
        return true;
      }
      if (browser.railTab !== 'tabs') {
        browser.railTab = 'tabs';
        return true;
      }
      return false;
    } catch (error) {
      console.error('Fermeture de l’état transitoire du navigateur impossible.', error);
      return false;
    }
  }

  async function handleBrowserShortcut(key: 't' | 'w'): Promise<void> {
    try {
      const { browser } = await import('./lib/browser.svelte');
      if (browser.snapshot?.tabsLocked) {
        app.notify('info', 'Termine la sélection ou l’import avant de changer de page.');
        return;
      }
      if (key === 't') {
        browser.call('browser.page.create');
      } else if (key === 'w') {
        const activeId = browser.snapshot?.activePageId;
        if (activeId != null) {
          browser.call('browser.page.close', { pageId: activeId });
        }
      }
    } catch (error) {
      console.error('Raccourci navigateur impossible.', error);
    }
  }

  function restoreEditableRange(el: HTMLElement, range: Range | null): void {
    el.focus();
    const sel = window.getSelection();
    if (!sel) return;
    sel.removeAllRanges();
    if (range && el.contains(range.startContainer) && el.contains(range.endContainer)) {
      sel.addRange(range);
      return;
    }
    const end = document.createRange();
    end.selectNodeContents(el);
    end.collapse(false);
    sel.addRange(end);
  }

  function insertPlainTextIntoContentEditable(
    el: HTMLElement,
    savedRange: Range | null,
    rawText: string,
  ): void {
    const normalized = rawText
      .replace(/\r\n?/g, '\n')
      .replace(/\u00A0/g, ' ')
      .replace(/\u200B/g, '');
    if (!normalized) return;
    restoreEditableRange(el, savedRange);
    try {
      if (document.execCommand('insertText', false, normalized)) {
        return;
      }
    } catch {
      // Fallback Range ci-dessous
    }
    const sel = window.getSelection();
    if (!sel || sel.rangeCount === 0) return;
    const range = sel.getRangeAt(0);
    if (!el.contains(range.startContainer)) return;
    range.deleteContents();
    const lines = normalized.split('\n');
    const frag = document.createDocumentFragment();
    let lastNode: Node | null = null;
    for (let i = 0; i < lines.length; i += 1) {
      if (lines[i]) {
        lastNode = document.createTextNode(lines[i]);
        frag.appendChild(lastNode);
      }
      if (i < lines.length - 1) {
        lastNode = document.createElement('br');
        frag.appendChild(lastNode);
      }
    }
    range.insertNode(frag);
    if (lastNode) {
      const after = document.createRange();
      after.setStartAfter(lastNode);
      after.collapse(true);
      sel.removeAllRanges();
      sel.addRange(after);
    }
    el.dispatchEvent(new InputEvent('input', { bubbles: true, inputType: 'insertFromPaste', data: normalized }));
  }

  function handleGlobalContextMenu(event: MouseEvent): void {
    if (event.defaultPrevented) return;
    event.preventDefault();
    const target = resolveEventElement(event.target);
    const editable = target?.closest(
      'input, textarea, [contenteditable="true"], [contenteditable=""], [contenteditable="plaintext-only"]',
    ) as HTMLInputElement | HTMLTextAreaElement | HTMLElement | null;
    const isNativeInput =
      editable instanceof HTMLInputElement || editable instanceof HTMLTextAreaElement;
    const sel = window.getSelection();
    const savedRange =
      editable &&
      !isNativeInput &&
      sel &&
      sel.rangeCount > 0 &&
      editable.contains(sel.getRangeAt(0).startContainer)
        ? sel.getRangeAt(0).cloneRange()
        : null;
    const selectedText =
      isNativeInput && editable
        ? editable.value.slice(editable.selectionStart ?? 0, editable.selectionEnd ?? 0)
        : (sel?.toString() ?? '');
    const items: AppCtxMenuItem[] = [];

    if (editable) {
      items.push({
        id: 'cut',
        label: 'Couper',
        shortcut: 'Ctrl+X',
        icon: 'scissors',
        disabled: !selectedText,
        action: () => {
          if (!selectedText) return;
          void navigator.clipboard?.writeText(selectedText).catch(() => undefined);
          if (editable instanceof HTMLInputElement || editable instanceof HTMLTextAreaElement) {
            const start = editable.selectionStart ?? 0;
            const end = editable.selectionEnd ?? start;
            editable.focus();
            editable.setRangeText('', start, end, 'start');
            editable.dispatchEvent(new Event('input', { bubbles: true }));
          } else {
            restoreEditableRange(editable, savedRange);
            let cutOk = false;
            try {
              cutOk = document.execCommand('delete');
            } catch {
              cutOk = false;
            }
            if (!cutOk) {
              const s = window.getSelection();
              if (s && s.rangeCount > 0) {
                s.getRangeAt(0).deleteContents();
              }
              editable.dispatchEvent(new InputEvent('input', { bubbles: true, inputType: 'deleteByCut' }));
            }
          }
        },
      });
      items.push({
        id: 'copy',
        label: 'Copier',
        shortcut: 'Ctrl+C',
        icon: 'copy',
        disabled: !selectedText,
        action: () => {
          if (selectedText) void navigator.clipboard?.writeText(selectedText).catch(() => undefined);
        },
      });
      items.push({
        id: 'paste',
        label: 'Coller',
        shortcut: 'Ctrl+V',
        icon: 'edit',
        action: () => {
          void navigator.clipboard
            ?.readText()
            .then((text) => {
              if (!text) return;
              if (editable instanceof HTMLInputElement || editable instanceof HTMLTextAreaElement) {
                const start = editable.selectionStart ?? editable.value.length;
                const end = editable.selectionEnd ?? start;
                editable.focus();
                editable.setRangeText(text, start, end, 'end');
                editable.dispatchEvent(new Event('input', { bubbles: true }));
              } else {
                insertPlainTextIntoContentEditable(editable, savedRange, text);
              }
            })
            .catch(() => undefined);
        },
      });
      items.push({
        id: 'select-all',
        label: 'Tout sélectionner',
        shortcut: 'Ctrl+A',
        action: () => {
          editable.focus();
          if (editable instanceof HTMLInputElement || editable instanceof HTMLTextAreaElement) {
            editable.select();
          } else {
            const s = window.getSelection();
            if (!s) return;
            const r = document.createRange();
            r.selectNodeContents(editable);
            s.removeAllRanges();
            s.addRange(r);
          }
        },
      });
    } else if (selectedText.trim()) {
      items.push({
        id: 'copy-sel',
        label: 'Copier la sélection',
        shortcut: 'Ctrl+C',
        icon: 'copy',
        action: () => {
          void navigator.clipboard?.writeText(selectedText).catch(() => undefined);
          app.notify('info', 'Texte copié.');
        },
      });
    }

    items.push({
      id: 'cmd-palette',
      label: 'Palette de commandes…',
      shortcut: 'Ctrl+K',
      icon: 'search',
      separatorBefore: items.length > 0,
      action: () => app.toggleCommandPalette(),
    });
    items.push({
      id: 'toggle-sidebar',
      label: app.sidebarOpen ? 'Masquer la barre latérale' : 'Afficher la barre latérale',
      shortcut: app.isBrowser ? undefined : 'Ctrl+Maj+B',
      icon: 'sidebar',
      action: () => app.toggleSidebar(),
    });
    if (!app.isBrowser) {
      items.push({
        id: 'toggle-workpanel',
        label: app.workPanelVisible ? 'Masquer Copilote & Gouvernance' : 'Ouvrir Copilote & Gouvernance',
        shortcut: 'Ctrl+J',
        icon: 'rightPanel',
        action: () => app.toggleWorkPanel(),
      });
    }
    if (app.isStudio && studio.canExport && !app.renderStatus.running) {
      items.push({
        id: 'export',
        label: 'Exporter la timeline',
        icon: 'export',
        separatorBefore: true,
        action: () => void studio.exportActiveComposition(),
      });
    }
    const isLight = app.data?.settings.appearance === 'light';
    items.push({
      id: 'toggle-theme',
      label: isLight ? 'Passer en thème Sombre Studio' : 'Passer en thème Clair',
      icon: 'sparkles',
      separatorBefore: true,
      action: () => void app.setAppearance(isLight ? 'dark' : 'light'),
    });
    items.push({
      id: 'open-settings',
      label: 'Paramètres…',
      icon: 'settings',
      action: () => app.openScreen('settings'),
    });

    workspaceLayout.openContextMenu({
      x: event.clientX,
      y: event.clientY,
      title: app.isStudio ? 'Studio Track Content' : app.currentScreenMeta.label,
      items,
    });
  }

  $effect(() => {
    const settings = app.data?.settings;
    if (!settings) return;
    try {
      window.localStorage.setItem('tc_ui_theme', settings.appearance || 'dark');
      window.localStorage.setItem('tc_ui_density', settings.density || 'standard');
    } catch {
      // ignore storage restrictions
    }
  });

  $effect(() => {
    const pid = app.activeProject.projectId;
    let active = true;
    const timer = pid
      ? window.setTimeout(() => {
          void import('./lib/codeArtefactsStore.svelte')
            .then(({ codeArtefacts }) => {
              if (!active) return;
              cancelCodeArtefactsPrefetch = () => codeArtefacts.cancelPrefetch();
              codeArtefacts.prefetchProject(pid, 0);
            })
            .catch((error: unknown) => console.error('Chargement du magasin Code & Artefacts impossible.', error));
        }, 3_000)
      : undefined;

    return () => {
      active = false;
      if (timer !== undefined) window.clearTimeout(timer);
      cancelCodeArtefactsPrefetch?.();
      cancelCodeArtefactsPrefetch = undefined;
    };
  });

  // Le Navigateur en plein écran cache le montage : sa lecture s’arrête, que l’écran
  // vienne d’un clic, d’un raccourci ou d’un agent. Le panneau latéral ne l’arrête pas.
  $effect(() => {
    if (app.isBrowser) untrack(() => studio.pause());
  });

  $effect(() => scheduleUiStateSync());
  $effect(() => {
    if (app.data?.workspace) workspaceHub.hydrateFromBootstrap(app.data.workspace);
  });

  onMount(() => {
    const stopLayout = workspaceLayout.init();
    void loadStudioMontage().catch((error: unknown) => console.error('Préchargement du montage impossible.', error));
    const prewarmTimer = window.setTimeout(() => {
      void loadStudioAudio().catch(() => undefined);
      void loadStudioTextAudio().catch(() => undefined);
      void loadStudioVisuals().catch(() => undefined);
      void loadProductionScreen().catch(() => undefined);
    }, 1500);
    app.init();
    studio.init();
    void import('./lib/studioLiveSync.svelte').catch((error: unknown) =>
      console.error('Initialisation de la synchro live impossible.', error),
    );
    const unlistenBrowserShortcuts = listenToBrowserShortcuts();
    let unlistenAgentControl = () => {};
    let disposed = false;
    void import('./lib/agentControlHandler')
      .then(({ initAgentControlHandler }) => {
        if (disposed) return;
        unlistenAgentControl = initAgentControlHandler();
      })
      .catch((error: unknown) => console.error('Initialisation du contrôle agent impossible.', error));
    const onCreatorsRadarProduce = () => void startProductionFromRadar();
    const onOpenChatPanel = () => {
      app.openWorkPanelTab('home');
      void import('./lib/localChat.svelte')
        .then(({ localChat }) => localChat.init())
        .catch(() => undefined);
    };

    const onKeydown = async (event: KeyboardEvent) => {
      const altGr = isAltGrModified(event);
      if (
        (event.ctrlKey || event.metaKey) &&
        !event.altKey &&
        !altGr &&
        (event.key === '+' || event.key === '=' || event.key === '-' || event.key === '_' || event.key === '0')
      ) {
        event.preventDefault();
        return;
      }
      if (workspaceHub.locked) return;
      if (isImeComposing(event)) return;
      if (event.key === 'Escape' && workspaceLayout.contextMenu) {
        event.preventDefault();
        workspaceLayout.closeContextMenu();
        return;
      }
      if (event.key === 'Escape' && creatorsRadar.activePlayerVideo) {
        event.preventDefault();
        creatorsRadar.closePlayer();
        return;
      }
      if (
        (event.ctrlKey || event.metaKey) &&
        !event.shiftKey &&
        !event.altKey &&
        !altGr &&
        event.key.toLowerCase() === 'j'
      ) {
        event.preventDefault();
        app.toggleWorkPanel();
        return;
      }
      if (
        (event.ctrlKey || event.metaKey) &&
        event.shiftKey &&
        !event.altKey &&
        !altGr &&
        event.key.toLowerCase() === 'j'
      ) {
        event.preventDefault();
        void import('./lib/localChat.svelte')
          .then(({ localChat }) => {
            localChat.init();
            localChat.sendActiveStudioSelectionToChat();
          })
          .catch(() => undefined);
        return;
      }
      // Parité stricte avec `browser-runtime/src/keyboard_relay.rs` :
      // `Ctrl+Maj+E` bascule Studio <-> Navigateur partout, y compris en champ éditable.
      if (
        (event.ctrlKey || event.metaKey) &&
        event.shiftKey &&
        !event.altKey &&
        !altGr &&
        event.key.toLowerCase() === 'e'
      ) {
        event.preventDefault();
        runShellShortcut('toggle_browser');
        return;
      }

      const isEditable = isEditableKeyboardTarget(event.target);

      // `Ctrl+K` uniquement hors champ éditable (parité stricte avec `keyboard_relay.rs`).
      if (
        (event.ctrlKey || event.metaKey) &&
        !event.shiftKey &&
        !event.altKey &&
        !altGr &&
        !isEditable &&
        event.key.toLowerCase() === 'k'
      ) {
        event.preventDefault();
        runShellShortcut('command_palette');
        return;
      }

      // Lot B3: Browser tab shortcuts when focus is in WebView2 UI.
      if (
        app.isBrowser &&
        (event.ctrlKey || event.metaKey) &&
        !event.shiftKey &&
        !event.altKey &&
        !altGr &&
        !isEditable
      ) {
        const lower = event.key.toLowerCase();
        if (lower === 't' || lower === 'w') {
          event.preventDefault();
          void handleBrowserShortcut(lower);
          return;
        }
      }

      if ((event.ctrlKey || event.metaKey) && event.shiftKey && !event.altKey && !altGr && !isEditable) {
        const digitMatch = /^Digit([1-5])$/.exec(event.code);
        if (digitMatch) {
          const index = Number(digitMatch[1]) - 1;
          const targetDrawer = ACTIVITY_DRAWER_ORDER[index];
          if (targetDrawer) {
            event.preventDefault();
            app.selectActivityDrawer(targetDrawer, false);
            return;
          }
        }
        const shifted = event.key.toLowerCase();
        if (shifted === 'b') {
          event.preventDefault();
          runShellShortcut('toggle_rail');
          return;
        }
        if (shifted === 's' && app.isBrowser) {
          event.preventDefault();
          runShellShortcut('toggle_sessions');
          return;
        }
      }

      if (event.key === 'Escape' && !event.defaultPrevented) {
        if (app.commandPaletteOpen) {
          app.closeCommandPalette();
        } else if (workspaceHub.modalOpen) {
          workspaceHub.closeModal();
        } else if (await closeBrowserTransientState()) {
          return;
        } else if (workspaceLeases.jobsTrayOpen) {
          workspaceLeases.closeJobsTray();
        } else if (app.popover) {
          app.closePopover();
        } else if (studio.expandedPreviewOpen) {
          studio.expandedPreviewOpen = false;
        } else if (studio.skillGuideModal) {
          studio.skillGuideModal = null;
        } else if (studio.skillEditModal) {
          studio.skillEditModal = null;
          skillsHub.pendingEditSection = null;
        } else if (studio.libraryDrawerOpen) {
          studio.libraryDrawerOpen = false;
        } else if (app.createModalOpen) {
          app.closeCreateModal();
        } else if (app.windowFullscreen) {
          void app.setWindowFullscreen(false);
        } else if (app.workPanelVisible && workspaceLayout.workPanelAsOverlay) {
          app.closeWorkPanel();
        }
      }
    };
    const onWindowWheel = (event: WheelEvent) => {
      if (event.ctrlKey || event.metaKey) {
        event.preventDefault();
      }
    };
    window.addEventListener('keydown', onKeydown);
    window.addEventListener('wheel', onWindowWheel, { passive: false });
    window.addEventListener('contextmenu', handleGlobalContextMenu);
    window.addEventListener('creators-radar-produce', onCreatorsRadarProduce);
    window.addEventListener('tc:open-chat-panel', onOpenChatPanel);
    return () => {
      disposed = true;
      stopLayout();
      window.clearTimeout(prewarmTimer);
      unlistenBrowserShortcuts();
      unlistenAgentControl();
      disposeUiStateSync();
      window.removeEventListener('keydown', onKeydown);
      window.removeEventListener('wheel', onWindowWheel);
      window.removeEventListener('contextmenu', handleGlobalContextMenu);
      window.removeEventListener('creators-radar-produce', onCreatorsRadarProduce);
      window.removeEventListener('tc:open-chat-panel', onOpenChatPanel);
    };
  });
</script>

<AsyncView loader={loadTitlebar} />
<Tabstrip />

<div class="shell-body" class:has-activity-rail={app.activityBarPosition === 'side'}>
  {#if app.activityBarPosition === 'side'}
    <ActivityBar placement="side" />
  {/if}
  <AsyncView loader={loadSidebar} />

  <div class="workspace-area" class:dock-bottom={app.effectiveDock === 'bottom'}>
    <main
      class="central-stage"
      class:hidden-by-expanded={app.workPanelVisible && app.workPanelExpanded}
    >
      {#if !app.data}
        <div class="boot-center">Connexion au moteur Rust Track Content…</div>
      {:else if app.screen === 'editing_studio' && app.studioView === 'timeline'}
        <AsyncView loader={loadStudioMotion} />
      {:else if app.screen === 'editing_studio' && (app.studioView === 'montage_video' || app.studioView === 'rhythm')}
        <AsyncView
          loader={loadStudioMontage}
          props={{ mode: app.studioView === 'rhythm' ? 'rhythm' : 'montage' }}
        />
      {:else if app.screen === 'editing_studio' && app.studioView === 'reference_comparison'}
        <AsyncView loader={loadStudioComparison} />
      {:else if app.screen === 'editing_studio' && app.studioView === 'text_audio_workshop'}
        <AsyncView loader={loadStudioTextAudio} />
      {:else if app.screen === 'editing_studio' && app.studioView === 'audio_workshop'}
        <AsyncView loader={loadStudioAudio} />
      {:else if app.screen === 'editing_studio' && app.studioView === 'script_visuals'}
        <AsyncView loader={loadStudioVisuals} />
      {:else if app.screen === 'editing_studio' && app.studioView === 'frame_review'}
        <AsyncView loader={loadStudioFrameReview} />
      {:else if app.screen === 'editing_studio' && app.studioView === 'video_review'}
        <AsyncView loader={loadStudioVideoReview} />
      {:else if app.screen === 'editing_studio' && app.studioView === 'code_artefacts'}
        <AsyncView loader={loadStudioCodeArtefacts} />
      {:else if app.screen === 'planner_canvas'}
        <AsyncView loader={loadPlannerCanvasScreen} />
      {:else if app.screen === 'governance'}
        <AsyncView loader={loadGovernanceScreen} />
      {:else if app.screen === 'skills_hub'}
        <AsyncView loader={loadSkillsHubScreen} />
      {:else if app.screen === 'motion'}
        <AsyncView loader={loadMotionScreen} />
      {:else if app.screen === 'production'}
        <AsyncView loader={loadProductionScreen} />
      {:else if app.screen === 'browser'}
        <AsyncView loader={loadNavigatorWorkspace} props={{ mode: 'screen' }} />
      {:else}
        <AsyncView loader={loadWorkspaceScreens} />
      {/if}
    </main>

    {#if !app.isBrowser}
      <AsyncView loader={loadWorkPanel} />
    {/if}
  </div>
</div>

<AsyncView loader={loadPopoverHost} compact />
<AppContextMenu />
{#if workspaceLeases.jobsTrayOpen}
  <AsyncView loader={loadJobsTrayPopover} compact />
{/if}
{#if app.createModalOpen}
  <AsyncView loader={loadProjectCreateModal} compact />
{/if}
{#if app.commandPaletteOpen}
  <AsyncView loader={loadCommandPaletteModal} compact />
{/if}
{#if workspaceHub.modalOpen || workspaceHub.locked}
  <AsyncView loader={loadWorkspaceHubModal} compact />
{/if}
{#if app.isStudio && studio.libraryDrawerOpen}
  <AsyncView loader={loadLibraryDrawer} compact />
{/if}
{#if app.isStudio && studio.expandedPreviewOpen}
  <AsyncView loader={loadExpandedPreviewModal} compact />
{/if}
{#if creatorsRadar.activePlayerVideo && !workspaceHub.locked}
  <AsyncView loader={loadCreatorsVideoPlayer} compact />
{/if}

{#if app.toast}
  <div class="toast {app.toast.kind}" role="status">
    <span>{app.toast.text}</span>
  </div>
{/if}

<style>
  .boot-center {
    flex: 1;
    display: grid;
    place-items: center;
    color: var(--text-secondary);
    font-size: 13px;
  }
</style>
