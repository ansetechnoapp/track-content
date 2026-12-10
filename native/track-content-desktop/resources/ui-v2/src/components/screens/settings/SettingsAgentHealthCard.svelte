<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from '../../Icon.svelte';
  import { bridge } from '../../../lib/ipc';
  import { app } from '../../../lib/state.svelte';

  interface DesktopInspectPayload {
    schema_version?: number | string;
    ui_host?: string;
    pid?: number;
    bridge_port?: number;
    active_screen?: string;
    active_studio_view?: string;
    active_project?: {
      project_id?: string | null;
      title?: string | null;
    } | null;
    active_composition?: {
      composition_id?: string;
      name?: string;
      revision?: number;
      track_count?: number;
      clip_count?: number;
    } | null;
    agent_runtime?: Record<string, unknown> | null;
    native_audio?: Record<string, unknown> | null;
    browser?: Record<string, unknown> | null;
    hyperframes?: Record<string, unknown> | null;
  }

  let snapshot = $state<DesktopInspectPayload | null>(null);
  let loading = $state(false);
  let errorText = $state<string | null>(null);

  const CLI_COMMAND =
    'cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- agent desktop inspect --json';

  async function refreshInspect(): Promise<void> {
    loading = true;
    errorText = null;
    try {
      snapshot = await bridge.call<DesktopInspectPayload>('desktop.inspect');
    } catch (err) {
      errorText = err instanceof Error ? err.message : String(err);
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void refreshInspect();
  });

  const isOnline = $derived(app.connection === 'online');

  const hostSummary = $derived.by(() => {
    if (!snapshot) return '—';
    const host = snapshot.ui_host || 'ui_v2_tao';
    const pid = snapshot.pid !== undefined ? `PID ${snapshot.pid}` : 'PID ?';
    const port = snapshot.bridge_port !== undefined ? `:${snapshot.bridge_port}` : 'port ?';
    return `${host} · ${pid} · ${port}`;
  });

  const compositionSummary = $derived.by(() => {
    const comp = snapshot?.active_composition;
    if (!comp || !comp.name) return 'Aucune composition';
    const rev = comp.revision !== undefined ? `rev.${comp.revision}` : '';
    const tracks = comp.track_count !== undefined ? `${comp.track_count} pistes` : '';
    const clips = comp.clip_count !== undefined ? `${comp.clip_count} clips` : '';
    return [comp.name, rev, tracks, clips].filter(Boolean).join(' · ');
  });

  const runtimeSummary = $derived.by(() => {
    if (!snapshot) return '—';
    const agent = snapshot.agent_runtime;
    const audio = snapshot.native_audio;
    const agentState =
      agent && typeof agent.status === 'string'
        ? agent.status
        : agent
          ? 'actif'
          : 'inactif';
    const audioState =
      audio && typeof audio.status === 'string'
        ? audio.status
        : audio && typeof audio.ready === 'boolean'
          ? audio.ready
            ? 'prêt'
            : 'en attente'
          : audio
            ? 'initialisé'
            : 'inactif';
    return `Agents : ${agentState} · Audio : ${audioState}`;
  });

  const cefSummary = $derived.by(() => {
    if (!snapshot) return '—';
    const br = snapshot.browser as { pages?: unknown[]; flow?: { presentationPhase?: string } } | null | undefined;
    const hf = snapshot.hyperframes as { connected?: boolean; statusBadge?: string } | null | undefined;
    const brPages = Array.isArray(br?.pages)
      ? `${br.pages.length} onglet(s)`
      : br?.flow?.presentationPhase === 'error'
        ? 'erreur'
        : 'prêt';
    const hfState =
      hf && typeof hf.connected === 'boolean'
        ? hf.connected
          ? 'connecté'
          : 'hors ligne'
        : 'en attente';
    return `Navigateur : ${brPages} · HyperFrames : ${hfState}`;
  });
</script>

<section class="panel-card health-card">
  <div class="health-head">
    <div>
      <div class="health-eyebrow">Agent-First</div>
      <h3 class="health-title">Santé Agent-First &amp; Diagnostics Live</h3>
    </div>
    <span class="conn-pill" class:online={isOnline} class:offline={!isOnline}>
      <span class="conn-dot"></span>
      {isOnline ? 'Connecté' : 'Hors ligne / Reconnexion'}
    </span>
  </div>

  {#if errorText}
    <div class="health-error">Erreur desktop.inspect : {errorText}</div>
  {/if}

  <div class="health-grid">
    <div class="health-kpi">
      <span class="kpi-k">Hôte natif</span>
      <span class="kpi-v">{hostSummary}</span>
    </div>
    <div class="health-kpi">
      <span class="kpi-k">Composition active</span>
      <span class="kpi-v">{compositionSummary}</span>
    </div>
    <div class="health-kpi">
      <span class="kpi-k">Runtime Agents &amp; Audio natif</span>
      <span class="kpi-v">{runtimeSummary}</span>
    </div>
    <div class="health-kpi">
      <span class="kpi-k">Surfaces CEF</span>
      <span class="kpi-v">{cefSummary}</span>
    </div>
  </div>

  <div class="health-actions">
    <button
      type="button"
      class="btn sm"
      disabled={loading}
      onclick={() => void refreshInspect()}
    >
      <Icon name="refresh" size={13} />
      {loading ? 'Actualisation…' : 'Actualiser'}
    </button>
    <button
      type="button"
      class="btn sm"
      disabled={!snapshot}
      onclick={() => {
        if (snapshot) {
          app.copyText(JSON.stringify(snapshot, null, 2), 'Diagnostic desktop.inspect copié.');
        }
      }}
    >
      <Icon name="copy" size={13} />
      Copier JSON desktop.inspect
    </button>
    <button
      type="button"
      class="btn sm"
      onclick={() => app.copyText(CLI_COMMAND, 'Commande CLI copiée.')}
    >
      <Icon name="terminal" size={13} />
      Copier commande CLI
    </button>
    <button
      type="button"
      class="btn sm primary"
      onclick={() => app.openWorkPanelTab('ports')}
    >
      Ouvrir Ports &amp; Diagnostics
    </button>
  </div>
</section>

<style>
  .health-card {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 14px;
    border: 1px solid var(--separator);
    border-radius: 10px;
    background: var(--bg-panel);
    color: var(--text-primary);
  }

  .health-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
  }

  .health-eyebrow {
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--accent);
  }

  .health-title {
    margin: 2px 0 0;
    font-size: 14px;
    font-weight: 650;
    color: var(--text-primary);
  }

  .conn-pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 3px 9px;
    border-radius: 999px;
    font-size: 11px;
    font-weight: 600;
    border: 1px solid var(--separator);
    background: var(--bg-surface);
    color: var(--text-secondary);
    white-space: nowrap;
  }

  .conn-pill.online {
    background: var(--success-soft);
    color: var(--success);
  }

  .conn-pill.offline {
    background: var(--warning-soft);
    color: var(--warning);
  }

  .conn-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: currentColor;
  }

  .health-error {
    padding: 8px 10px;
    border-radius: 6px;
    background: var(--error-soft);
    color: var(--error);
    font-size: 12px;
  }

  .health-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(210px, 1fr));
    gap: 8px;
  }

  .health-kpi {
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding: 9px 10px;
    border: 1px solid var(--separator);
    border-radius: 8px;
    background: var(--bg-surface);
  }

  .kpi-k {
    font-size: 11px;
    color: var(--text-muted);
  }

  .kpi-v {
    font-size: 12.5px;
    font-weight: 550;
    color: var(--text-primary);
    word-break: break-word;
  }

  .health-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
</style>
