<script lang="ts">
  import Icon from './Icon.svelte';
  import AsyncView from './AsyncView.svelte';
  import { bridge } from '../lib/ipc';
  import { app } from '../lib/state.svelte';
  import { WORK_PANEL_TABS } from '../lib/catalog';

  const loadNavigatorWorkspace = () => import('./browser/NavigatorWorkspace.svelte');
  const loadWorkPanelDossier = () => import('./WorkPanelDossier.svelte');
  const loadWorkPanelGovernance = () => import('./governance/WorkPanelGovernanceView.svelte');
  const loadWorkPanelMediaViewer = () => import('./WorkPanelMediaViewer.svelte');
  const loadWorkPanelDecisionQueue = () => import('./WorkPanelDecisionQueue.svelte');

  // Onglets Terminal multi-sessions reliés au PTY natif (work_panel.terminal.*)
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

  const PANEL_TOOL_CARDS: Array<{ id: string; label: string; icon: string }> = [
    { id: 'governance', label: 'Gouvernance', icon: 'bell' },
    { id: 'browser', label: 'Navigateur', icon: 'browser' },
    { id: 'journal', label: 'Journal', icon: 'file' },
    { id: 'ports', label: 'Ports', icon: 'views' },
    { id: 'terminal', label: 'Terminal', icon: 'terminal' },
    { id: 'media_viewer', label: 'Visionneuse média', icon: 'image' },
  ];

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
    if (event.button !== 0) return;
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
      app.resizeWorkPanel(startSize + delta);
    }
    function cleanup(): void {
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
</script>

{#if app.workPanelVisible}
  {#if !app.workPanelExpanded}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="wp-resizer"
      title="Redimensionner le panneau partagé"
      onpointerdown={startResize}
    ></div>
  {/if}

  <section
    class="work-panel"
    class:expanded={app.workPanelExpanded}
    style={app.workPanelExpanded
      ? ''
      : app.effectiveDock === 'right'
        ? `width:${app.workPanelWidth}px;`
        : `height:${app.workPanelHeight}px;`}
  >
    <header class="wp-header">
      <div class="wp-title-only">
        <span>{tabLabel(app.workPanelActiveTab)}</span>
        <button
          class="icon-btn"
          style="width:22px; height:22px;"
          title="Ouvrir un onglet dans le panneau partagé"
          onclick={(event) => app.openPopover('work-panel-add', event.currentTarget)}
        >
          <Icon name="plus" size={12} />
        </button>
      </div>

      <div class="wp-header-actions">
        <button
          class="icon-btn"
          title={app.workPanelExpanded ? 'Restaurer la disposition côte à côte' : 'Agrandir le panneau'}
          onclick={() => app.toggleWorkPanelExpanded()}
        >
          <Icon name="expand" size={13} />
        </button>
        <button
          class="icon-btn"
          title="Fermer le panneau partagé (Ctrl+J)"
          onclick={() => app.closeWorkPanel()}
        >
          <Icon name="close" size={13} />
        </button>
      </div>
    </header>

    <div class="wp-body">
      {#if app.workPanelActiveTab === 'home'}
        <div>
          <div class="panel-eyebrow">Votre espace de travail</div>
          <div class="wp-subtitle">
            {app.activeProject.title || 'Aucun projet actif'}
          </div>
        </div>

        <div class="wp-kpi-row">
          <div class="wp-kpi">
            <div class="muted">PROJET ACTIF</div>
            <strong>{app.activeProject.folderId || '—'}</strong>
          </div>
          <div class="wp-kpi">
            <div class="muted">EN COURS</div>
            <strong>{app.homeSummary?.counts.operationsTotal ?? 0}</strong>
          </div>
          <div class="wp-kpi">
            <div class="muted">À REPRENDRE</div>
            <strong class:warn-txt={app.unresolvedIssueCount > 0}>{app.unresolvedIssueCount}</strong>
          </div>
        </div>

        <AsyncView loader={loadWorkPanelDecisionQueue} compact />

        <div class="wp-section-label">Vues</div>
        <div class="wp-views-grid">
          {#each PANEL_TOOL_CARDS as tool (tool.id)}
            <button class="wp-view-card" onclick={() => app.openWorkPanelTab(tool.id)}>
              <Icon name={tool.icon} size={14} />
              <span>{tool.label}</span>
            </button>
          {/each}
        </div>

        {#if app.agentMessages.length > 0}
          <div class="wp-section-label">Messages des agents</div>
          <div class="wp-agent-messages" style="display:flex;flex-direction:column;gap:6px;margin-bottom:8px;">
            {#each app.agentMessages.slice(0, 5) as msg, idx (msg.message_id ?? idx)}
              <div class="empty-box" style="text-align:left;padding:8px 10px;">
                <div style="font-size:11px;font-weight:700;color:var(--accent);">{msg.agent_id || 'Agent'}</div>
                {#if msg.text}
                  <div style="font-size:12px;color:var(--text);margin-top:2px;">{msg.text}</div>
                {/if}
                {#if msg.links && msg.links.length > 0}
                  <div style="display:flex;flex-wrap:wrap;gap:6px;margin-top:4px;">
                    {#each msg.links as link (link.url)}
                      <a href={link.url} target="_blank" rel="noreferrer" class="wp-link-btn">{link.label}</a>
                    {/each}
                  </div>
                {/if}
              </div>
            {/each}
          </div>
        {/if}

        <div class="wp-section-label">En bref</div>
        <div class="wp-section-head">
          <span class="wp-section-label">Activité récente</span>
          <button class="wp-link-btn" onclick={() => app.openScreen('home')}>
            Opérations et résultats ›
          </button>
        </div>

        {#if (app.homeSummary?.operations.length ?? 0) === 0 && (app.homeSummary?.scriptRuns.length ?? 0) === 0}
          <div class="empty-box">Aucune activité récente enregistrée pour ce projet.</div>
        {:else}
          <div class="wp-activity-list">
            {#each (app.homeSummary?.operations ?? []).slice(0, 5) as op (op.operation_id)}
              <div class="studio-card">
                <div class="studio-card-head">
                  <span class="studio-card-title">{op.tool_id}</span>
                  <span class="badge" class:err={op.status === 'failed'} class:success={op.status === 'completed'}>
                    {op.status}
                  </span>
                </div>
                {#if op.summary}
                  <div class="studio-card-desc">{op.summary}</div>
                {/if}
              </div>
            {/each}
          </div>
        {/if}

      {:else if app.workPanelActiveTab === 'browser'}
        {#if app.screen === 'hyperframes_studio'}
          <div class="studio-card">
            <div class="studio-card-head">
              <span class="studio-card-title">Navigateur partagé en pause</span>
              <button class="btn sm" onclick={() => app.openScreen('hyperframes_studio')}>Ouvrir HyperFrames Studio</button>
            </div>
            <div class="studio-card-desc">HyperFrames Studio utilise la WebView intégrée. Le navigateur partagé sera disponible après avoir quitté cette section.</div>
          </div>
        {:else}
          <AsyncView loader={loadNavigatorWorkspace} props={{ mode: 'dock' }} compact />
        {/if}

      {:else if app.workPanelActiveTab === 'terminal'}
        <div class="term-bar">
          <div class="wp-tabs">
            {#each terminalTabs as t (t.id)}
              <button
                class="wp-tab"
                class:active={activeTerminalId === t.id}
                onclick={() => (activeTerminalId = t.id)}
              >
                {t.title}
              </button>
            {/each}
          </div>
          <div style="display:flex; gap:4px;">
            <button class="btn xs" onclick={addTerminalTab}>+ Onglet</button>
            <button class="btn xs" onclick={() => app.toggleWorkPanelExpanded()}>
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
          <button class="btn xs" onclick={() => void app.refreshHomeSummary()}>Actualiser</button>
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
          <button class="btn xs" onclick={() => void app.refreshDiagnostics()}>Actualiser</button>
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
  .wp-subtitle { font-size: 14px; font-weight: 700; margin-top: 2px; }
  .wp-section-label {
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--text-muted);
  }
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
  .wp-kpi-row {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 6px;
  }
  .wp-kpi {
    background: var(--bg-surface);
    border-radius: 8px;
    padding: 8px 10px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 11px;
  }
  .wp-kpi strong { font-size: 17px; font-variant-numeric: tabular-nums; }
  .warn-txt { color: var(--warning); }
  .wp-views-grid {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: 6px;
  }
  .wp-view-card {
    background: var(--bg-surface);
    border: none;
    border-radius: 8px;
    padding: 9px 10px;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    font-weight: 500;
    cursor: pointer;
    text-align: left;
  }
  .wp-view-card:hover { background: var(--bg-surface-hover); color: var(--accent); }
  .wp-activity-list { display: flex; flex-direction: column; gap: 6px; }
  .term-bar { display: flex; align-items: center; justify-content: space-between; gap: 6px; }
  .term-console {
    flex: 1;
    min-height: 200px;
    margin: 0;
    padding: 10px;
    border-radius: 8px;
    background: #0c0d11;
    color: #d6dde8;
    font-size: 11.5px;
    overflow: auto;
  }
</style>
