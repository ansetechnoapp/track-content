<script lang="ts">
  import Icon from './Icon.svelte';
  import AsyncView from './AsyncView.svelte';
  import { bridge } from '../lib/ipc';
  import { app } from '../lib/state.svelte';
  import { autopilot } from '../lib/autopilot.svelte';
  import { workspaceLayout } from '../lib/workspaceLayout.svelte';
  import { WORK_PANEL_TABS } from '../lib/catalog';
  import { studioLiveSync } from '../lib/studioLiveSync.svelte';
  import { targetedEdits } from '../lib/studio/targetedEdits.svelte';
  import AgentActivityList from './studio/AgentActivityList.svelte';

  const loadNavigatorWorkspace = () => import('./browser/NavigatorWorkspace.svelte');
  const loadWorkPanelDossier = () => import('./WorkPanelDossier.svelte');
  const loadWorkPanelGovernance = () => import('./governance/WorkPanelGovernanceView.svelte');
  const loadWorkPanelMediaViewer = () => import('./WorkPanelMediaViewer.svelte');
  const loadWorkPanelChatView = () => import('./chat/WorkPanelChatView.svelte');

  let terminalTabs = $state<Array<{ id: string; title: string; log: string[]; input: string; busy: boolean }>>([
    {
      id: 'term-1',
      title: 'Shell 1',
      log: [],
      input: '',
      busy: false,
    },
  ]);
  let activeTerminalId = $state('term-1');

  const QUICK_SWITCH_TABS = [
    { id: 'home', label: 'Copilote' },
    { id: 'governance', label: 'Gouvernance' },
    { id: 'dossier', label: 'Dossier' },
  ] as const;

  const isOverlay = $derived(workspaceLayout.workPanelAsOverlay);
  const autopilotRunning = $derived(autopilot.activeRun?.status === 'running');
  const govHasPending = $derived(autopilot.pendingCount > 0);
  const activityCount = $derived(
    studioLiveSync.projectActivity.length +
      app.agentMessages.length +
      targetedEdits.badgeCount +
      (app.homeSummary?.operations.length ?? 0),
  );

  async function runTerminalCommand(tabId: string): Promise<void> {
    const tab = terminalTabs.find((t) => t.id === tabId);
    if (!tab || !tab.input.trim() || tab.busy) return;
    const cmd = tab.input.trim();
    tab.input = '';
    tab.busy = true;
    tab.log = [...tab.log, `$ ${cmd}`];
    try {
      const res = await bridge.call<{ output?: string; error?: string }>('work_panel.terminal.exec', {
        sessionId: tabId,
        command: cmd,
      });
      if (res.output) tab.log = [...tab.log, res.output];
      if (res.error) tab.log = [...tab.log, `[erreur] ${res.error}`];
    } catch (err) {
      tab.log = [...tab.log, `[erreur] ${err instanceof Error ? err.message : String(err)}`];
    } finally {
      tab.busy = false;
    }
  }

  function tabLabel(id: string): string {
    return WORK_PANEL_TABS.find((t) => t.id === id)?.label ?? id;
  }

  function addTerminalTab(): void {
    const n = terminalTabs.length + 1;
    const id = `term-${Date.now()}`;
    terminalTabs = [
      ...terminalTabs,
      { id, title: `Shell ${n}`, log: [`Session Shell ${n} prête.`], input: '', busy: false },
    ];
    activeTerminalId = id;
  }

  function startResize(event: PointerEvent): void {
    if (event.button !== 0 || isOverlay) return;
    event.preventDefault();
    const handleEl = event.currentTarget as HTMLElement | null;
    try {
      handleEl?.setPointerCapture(event.pointerId);
    } catch {
      // Ignore if pointer capture is unavailable.
    }
    const isRight = app.effectiveDock === 'right';
    const startPos = isRight ? event.clientX : event.clientY;
    const startSize = isRight ? app.workPanelWidth : app.workPanelHeight;

    function onMove(ev: PointerEvent): void {
      const delta = isRight ? startPos - ev.clientX : startPos - ev.clientY;
      if (delta !== 0) workspaceLayout.panelResizing = true;
      app.resizeWorkPanel(startSize + delta);
    }
    function cleanup(): void {
      workspaceLayout.panelResizing = false;
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', cleanup);
      window.removeEventListener('pointercancel', cleanup);
      window.removeEventListener('blur', cleanup);
    }
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', cleanup);
    window.addEventListener('pointercancel', cleanup);
    window.addEventListener('blur', cleanup);
  }

  function resetPanelSize(): void {
    app.resizeWorkPanel(app.effectiveDock === 'right' ? 400 : 280);
  }
</script>

{#if app.workPanelVisible}
  {#if !isOverlay && !app.workPanelExpanded}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="wp-resizer"
      title="Glisser pour redimensionner · Double-clic pour réinitialiser"
      onpointerdown={startResize}
      ondblclick={resetPanelSize}
    ></div>
  {/if}

  <section
    class="work-panel"
    class:expanded={app.workPanelExpanded}
    class:is-overlay={isOverlay}
    aria-label="Panneau compagnon"
    style={app.workPanelExpanded || isOverlay
      ? ''
      : app.effectiveDock === 'right'
        ? `width:${workspaceLayout.shareRightColumnWithInspector ? Math.min(app.workPanelWidth, 400) : app.workPanelWidth}px;`
        : `height:${app.workPanelHeight}px;`}
  >
    <header class="wp-header">
      <div class="wp-title-only" style="display:flex;align-items:center;gap:6px;min-width:0;">
        <div class="wp-quick-tabs" role="tablist" aria-label="Onglets rapides du panneau">
          {#each QUICK_SWITCH_TABS as qt (qt.id)}
            <button
              type="button"
              role="tab"
              aria-selected={app.workPanelActiveTab === qt.id}
              class="wp-quick-tab"
              class:active={app.workPanelActiveTab === qt.id}
              title={qt.id === 'governance'
                ? govHasPending
                  ? `Gouvernance · ${autopilot.pendingCount} décision(s) en attente`
                  : autopilotRunning
                    ? 'Gouvernance · Autopilote actif'
                    : 'Gouvernance & Décisions'
                : undefined}
              onclick={() => app.openWorkPanelTab(qt.id)}
            >
              {#if qt.id === 'governance'}
                <span
                  class="wp-gov-mark"
                  class:running={autopilotRunning && !govHasPending}
                  class:pending={govHasPending}
                  aria-hidden="true"
                >◆</span>
              {/if}
              <span>{qt.label}</span>
              {#if qt.id === 'governance' && govHasPending}
                <span class="sb-badge-inline warn">{autopilot.pendingCount}</span>
              {/if}
            </button>
          {/each}
          {#if !QUICK_SWITCH_TABS.some((t) => t.id === app.workPanelActiveTab)}
            <span class="wp-quick-tab active">{tabLabel(app.workPanelActiveTab)}</span>
          {/if}
        </div>
        <button
          type="button"
          class="icon-btn"
          style="width:22px; height:22px; flex-shrink:0;"
          title="Ouvrir un autre outil dans le panneau (Navigateur, Terminal, Journal, Ports, Visionneuse)"
          aria-label="Ouvrir un autre outil dans le panneau"
          onclick={(event) => app.openPopover('work-panel-add', event.currentTarget)}
        >
          <Icon name="plus" size={12} />
        </button>
      </div>

      <div class="wp-header-actions">
        {#if workspaceLayout.shareRightColumnWithInspector}
          <button
            type="button"
            class="btn xs"
            title="Basculer vers l’Inspecteur Studio"
            onclick={() => app.closeWorkPanel()}
          >
            ⇄ Inspecteur
          </button>
        {/if}
        <button
          type="button"
          class="icon-btn"
          title={app.workPanelExpanded ? 'Restaurer la disposition côte à côte' : 'Agrandir le panneau'}
          aria-label={app.workPanelExpanded ? 'Restaurer la disposition' : 'Agrandir le panneau'}
          onclick={() => app.toggleWorkPanelExpanded()}
        >
          <Icon name="expand" size={13} />
        </button>
        <button
          type="button"
          class="icon-btn"
          title="Fermer le panneau (Ctrl+J)"
          aria-label="Fermer le panneau"
          onclick={() => app.closeWorkPanel()}
        >
          <Icon name="close" size={13} />
        </button>
      </div>
    </header>

    <div class="wp-body" class:wp-body-chat={app.workPanelActiveTab === 'home'}>
      {#if app.workPanelActiveTab === 'home'}
        {#if activityCount > 0}
          <details class="wp-activity-fold">
            <summary class="wp-activity-summary">
              <span>Activité & Retouches ({activityCount})</span>
              <button
                type="button"
                class="wp-link-btn"
                onclick={(e) => {
                  e.stopPropagation();
                  app.openScreen('home');
                }}
              >
                Tout voir ›
              </button>
            </summary>

            <div class="wp-activity-fold-body">
              {#if app.agentMessages.length > 0}
                <div class="wp-agent-messages">
                  {#each app.agentMessages.slice(0, 5) as msg, idx (msg.message_id ?? idx)}
                    <div class="empty-box" style="text-align:left;padding:8px 10px;">
                      <div style="font-size:11px;font-weight:700;color:var(--accent);">{msg.agent_id || 'Agent'}</div>
                      {#if msg.text}
                        <div style="font-size:12px;color:var(--text-primary);margin-top:2px;">{msg.text}</div>
                      {/if}
                    </div>
                  {/each}
                </div>
              {/if}

              {#if studioLiveSync.projectActivity.length > 0}
                <AgentActivityList limit={5} />
              {/if}

              {#if targetedEdits.badgeCount > 0}
                <div class="wp-retouch">
                  <span class="badge accent">✦ {targetedEdits.badgeCount}</span> retouche(s) en attente d’un agent externe
                </div>
              {/if}
            </div>
          </details>
        {/if}

        <AsyncView loader={loadWorkPanelChatView} compact />

      {:else if app.workPanelActiveTab === 'browser'}
        <AsyncView loader={loadNavigatorWorkspace} props={{ mode: 'dock' }} compact />

      {:else if app.workPanelActiveTab === 'terminal'}
        <div class="term-bar">
          <div class="wp-tabs">
            {#each terminalTabs as t (t.id)}
              <button
                type="button"
                class="wp-tab"
                class:active={activeTerminalId === t.id}
                onclick={() => (activeTerminalId = t.id)}
              >
                {t.title}
              </button>
            {/each}
          </div>
          <div style="display:flex; gap:4px;">
            <button type="button" class="btn xs" onclick={addTerminalTab}>+ Onglet</button>
            <button type="button" class="btn xs" onclick={() => app.toggleWorkPanelExpanded()}>
              {app.workPanelExpanded ? 'Réduire' : 'Agrandir'}
            </button>
          </div>
        </div>
        {#each terminalTabs.filter((t) => t.id === activeTerminalId) as activeTerm (activeTerm.id)}
          <div class="term-console mono">
            {#if activeTerm.log.length === 0}
              <div class="muted">Session PTY prête. Saisissez une commande ci-dessous.</div>
            {:else}
              <pre>{activeTerm.log.join('\n')}</pre>
            {/if}
          </div>
          <form
            class="term-input-row"
            onsubmit={(e) => {
              e.preventDefault();
              void runTerminalCommand(activeTerm.id);
            }}
          >
            <span class="mono muted">$</span>
            <input
              class="term-input mono"
              type="text"
              bind:value={activeTerm.input}
              placeholder="Commande shell…"
              disabled={activeTerm.busy}
            />
            <button class="btn xs" type="submit" disabled={activeTerm.busy || !activeTerm.input.trim()}>
              {activeTerm.busy ? '…' : 'Exécuter'}
            </button>
          </form>
        {/each}

      {:else if app.workPanelActiveTab === 'artifact_preview' || app.workPanelActiveTab === 'media_viewer'}
        <AsyncView loader={loadWorkPanelMediaViewer} compact />

      {:else if app.workPanelActiveTab === 'journal'}
        <div class="wp-section-head">
          <span class="wp-section-label">Journal des services</span>
          <button type="button" class="btn xs" onclick={() => void app.refreshHomeSummary()}>Actualiser</button>
        </div>
        {#if (app.homeSummary?.scriptRuns.length ?? 0) === 0}
          <div class="empty-box">Aucune exécution récente dans le journal local.</div>
        {:else}
          <div class="wp-activity-list">
            {#each (app.homeSummary?.scriptRuns ?? []).slice(0, 10) as run, idx (run.runId ?? idx)}
              <div class="studio-card">
                <div class="studio-card-head">
                  <span class="studio-card-title mono">{run.scriptId || 'script'}</span>
                  <span class="badge" class:err={run.status === 'failed'} class:success={run.status === 'completed'}>
                    {run.status || 'inconnu'}
                  </span>
                </div>
                {#if run.error}
                  <div class="studio-card-desc" style="color:var(--error);">{run.error}</div>
                {/if}
              </div>
            {/each}
          </div>
        {/if}

      {:else if app.workPanelActiveTab === 'ports'}
        <div class="wp-section-head">
          <span class="wp-section-label">Ports & Diagnostics locaux</span>
          <button type="button" class="btn xs" onclick={() => void app.refreshDiagnostics()}>Actualiser</button>
        </div>
        {#if app.diagnostics}
          <div class="studio-card">
            <div class="flat-row"><span class="k">Pont UI v2</span><span class="v mono">{app.diagnostics.bridgeUrl}</span></div>
            <div class="flat-row"><span class="k">WebSocket</span><span class="v mono">{app.diagnostics.wsUrl}</span></div>
            <div class="flat-row"><span class="k">PID Desktop</span><span class="v mono">{app.diagnostics.pid}</span></div>
            <div class="flat-row"><span class="k">Projets</span><span class="v mono">{app.diagnostics.projectRoot}</span></div>
            <div class="flat-row"><span class="k">Médias</span><span class="v mono">{app.diagnostics.mediaRoot}</span></div>
            <div class="flat-row"><span class="k">Données</span><span class="v mono">{app.diagnostics.dataDir}</span></div>
          </div>
        {:else}
          <div class="empty-box">Diagnostics non chargés.</div>
        {/if}

      {:else if app.workPanelActiveTab === 'dossier'}
        <AsyncView loader={loadWorkPanelDossier} compact />

      {:else if app.workPanelActiveTab === 'governance'}
        <AsyncView loader={loadWorkPanelGovernance} compact />
      {/if}
    </div>
  </section>
{/if}

<style>
  .wp-gov-mark {
    font-size: 9px;
    line-height: 1;
    color: var(--text-muted);
    flex-shrink: 0;
    transition: color 120ms ease;
  }
  .wp-quick-tab.active .wp-gov-mark,
  .wp-gov-mark.running {
    color: var(--accent);
  }
  .wp-gov-mark.pending {
    color: var(--warning);
  }
  .wp-body-chat {
    overflow: hidden;
    display: flex;
    flex-direction: column;
  }
  .wp-section-label {
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--text-muted);
  }
  .wp-retouch { font-size: 11.5px; color: var(--text-secondary); }
  .wp-section-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .wp-link-btn {
    border: none;
    background: transparent;
    color: var(--accent);
    font-size: 11.5px;
    font-weight: 600;
    cursor: pointer;
    padding: 0;
  }
  .wp-link-btn:hover { text-decoration: underline; }
  .wp-activity-fold {
    flex: 0 0 auto;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-panel);
    background: var(--bg-surface);
    padding: 5px 8px;
  }
  .wp-activity-summary {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    cursor: pointer;
    font-size: 11px;
    font-weight: 700;
    color: var(--text-secondary);
    list-style: none;
  }
  .wp-activity-summary::-webkit-details-marker { display: none; }
  .wp-activity-fold-body {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-top: 8px;
    max-height: 180px;
    overflow-y: auto;
  }
  .wp-agent-messages {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .wp-activity-list { display: flex; flex-direction: column; gap: 6px; }
  .term-bar { display: flex; align-items: center; justify-content: space-between; gap: 6px; }
  .term-console {
    flex: 1;
    min-height: 200px;
    margin: 0;
    padding: 10px;
    border-radius: 8px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-code);
    color: var(--text-primary);
    font-size: 11.5px;
    overflow: auto;
  }
</style>
