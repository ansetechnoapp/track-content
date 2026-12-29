<script lang="ts">
  import '../../../styles/local-chat-quota.css';
  import { app } from '../../../lib/state.svelte';
  import { settingsStore } from '../../../lib/settings.svelte';
  import { localChat } from '../../../lib/localChat.svelte';
  import { quotaTone, type MediaQuotaItem } from '../../../lib/localChatUsage';
  import {
    connectionsHub,
    type ConnectionServiceStatus,
  } from '../../../lib/connectionsHub.svelte';
  import ConnectionKeyFields from './ConnectionKeyFields.svelte';
  import GithubDeviceFlowBox from './GithubDeviceFlowBox.svelte';

  let {
    service,
    expanded = false,
    onToggleExpand,
  }: {
    service: ConnectionServiceStatus;
    expanded?: boolean;
    onToggleExpand: (serviceId: string) => void;
  } = $props();

  let oauthClientDraft = $state('');
  let confirmAction = $state<'delete' | 'delete_edge' | 'disconnect' | null>(null);

  const busy = $derived(connectionsHub.busyService === service.id);
  const isHighlighted = $derived(connectionsHub.focusServiceId === service.id);
  const isOAuth = $derived(
    service.authModes.includes('oauth2_pkce') || service.authModes.includes('oauth2_device'),
  );
  const isCef = $derived(service.authModes.includes('cef_session'));
  const hasApiKey = $derived(service.authModes.includes('api_key'));
  const googleClientReady = $derived(Boolean(service.extra?.googleClientConfigured ?? service.extra?.clientConfigured));
  const oauthClientReady = $derived(Boolean(service.extra?.oauthClientConfigured));
  const oauthConfigured = $derived(
    service.authMode === 'oauth2_pkce' ||
      service.authMode === 'oauth2_device' ||
      Boolean(service.extra?.oauthConfigured),
  );
  const keyStored = $derived(
    service.id === 'youtube'
      ? Boolean(service.extra?.apiKeyConfigured)
      : service.id === 'cloudflare'
        ? Boolean(service.extra?.workersConfigured)
        : Boolean(service.extra?.keyStored ?? service.configured) && !oauthConfigured,
  );
  const edgeStored = $derived(
    service.id === 'cloudflare' && Boolean(service.extra?.edgeTokenConfigured),
  );

  const statusText = $derived.by(() => {
    if (isCef) return 'Navigateur intégré · 0 clé';
    if (service.id === 'pexels' && !service.configured) return 'API en pause · CEF prêt';
    if (!service.configured) return 'Non configuré';
    if (oauthConfigured) return 'Connecté · OAuth';
    return 'Connecté · Clé';
  });

  const statusTone = $derived(
    isCef
      ? 'cef'
      : service.id === 'pexels' && !service.configured
        ? 'cef'
        : service.configured
          ? 'ok'
          : 'idle',
  );

  const serviceQuotas = $derived.by<MediaQuotaItem[]>(() => {
    const mq = localChat.mediaQuotas;
    if (!mq) return [];
    const stt = mq.stt?.providers ?? [];
    const creative = mq.creative ?? [];
    const aiVideo = mq.aiVideo?.providers ?? [];
    const out: MediaQuotaItem[] = [];
    if (service.id === 'google_flow') {
      const flow = aiVideo.find((p) => p.id === 'google_flow');
      if (flow) out.push({ id: flow.id, label: 'Quota jour', usedPercent: flow.usedPercent, summary: flow.summary });
    } else if (service.id === 'gemini') {
      const g = stt.find((p) => p.id.toLowerCase().includes('gemini'));
      if (g) out.push(g);
    } else if (service.id === 'groq') {
      const g = stt.find((p) => p.id.toLowerCase().includes('groq'));
      if (g) out.push(g);
    } else if (service.id === 'cloudflare') {
      const cfStt = stt.find((p) => p.id.toLowerCase().includes('cloudflare'));
      const cfFlux = creative.find((c) => c.id === 'cf_flux');
      if (cfStt) out.push(cfStt);
      if (cfFlux) out.push(cfFlux);
    } else if (service.id === 'poof' || service.id === 'cloudinary' || service.id === 'imagekit') {
      const item = creative.find((c) => c.id === service.id);
      if (item) out.push(item);
    }
    return out;
  });

  const canStartOAuth = $derived.by(() => {
    if (service.id === 'google_drive') return googleClientReady;
    if (service.id === 'youtube') return googleClientReady;
    if (service.id === 'github' || service.id === 'hf') return oauthClientReady;
    return false;
  });

  async function saveKey(values: Record<string, string>): Promise<boolean> {
    const ok = await connectionsHub.saveApiKey(service.id, values);
    if (ok) {
      confirmAction = null;
      onToggleExpand(service.id);
    }
    return ok;
  }

  async function saveOAuthClient() {
    if (service.id !== 'github' && service.id !== 'hf') return;
    const ok = await connectionsHub.saveOAuthClientId(service.id, oauthClientDraft.trim());
    if (ok) oauthClientDraft = '';
  }

  async function runConfirmedAction() {
    if (confirmAction === 'disconnect' && (service.id === 'google_drive' || service.id === 'youtube' || service.id === 'github' || service.id === 'hf')) {
      await connectionsHub.disconnectOAuth(service.id);
    } else if (confirmAction === 'delete_edge') {
      await connectionsHub.deleteApiKey('cloudflare_edge');
    } else if (confirmAction === 'delete') {
      await connectionsHub.deleteApiKey(service.id);
    }
    confirmAction = null;
  }

  function handleGuideClick(event: MouseEvent) {
    void connectionsHub.openGuide(service.id, event.currentTarget as HTMLElement);
  }
</script>

<article id="conn-card-{service.id}" class="svc-card" class:highlighted={isHighlighted} class:expanded>
  <div class="svc-head">
    <div class="svc-title-block">
      <div class="svc-title-row">
        <h3 class="svc-title">{service.label}</h3>
        <button
          type="button"
          class="svc-help"
          aria-label="Comment obtenir l'accès {service.label}"
          title="Guide étape par étape"
          onclick={handleGuideClick}
        >
          ?
        </button>
      </div>
      <div class="svc-status-row">
        <span class="svc-badge {statusTone}">{statusText}</span>
        {#if service.maskedHint && !isCef}
          <span class="svc-hint mono">{service.maskedHint}</span>
        {/if}
      </div>
    </div>

    {#if !isCef}
      <button
        type="button"
        class="svc-btn compact"
        onclick={() => {
          confirmAction = null;
          onToggleExpand(service.id);
        }}
      >
        {expanded ? 'Réduire' : service.configured ? 'Modifier' : 'Configurer'}
      </button>
    {/if}
  </div>

  <div class="svc-used-by">
    {#each service.usedBy as feature}
      <span class="svc-chip">{feature}</span>
    {/each}
  </div>

  {#if service.sharedNote}
    <p class="svc-note">{service.sharedNote}</p>
  {/if}

  {#if serviceQuotas.length > 0 && (service.configured || isCef)}
    <div class="lcq-svc-quota">
      {#each serviceQuotas as mq (mq.id)}
        {@const tone = quotaTone(mq.usedPercent)}
        <div class="lcq-media-row">
          <div class="lcq-win-meta">
            <span>{mq.label}</span>
            <span class="mono">{mq.summary}</span>
          </div>
          <div class="lcq-bar-track" aria-hidden="true">
            <div
              class="lcq-bar-fill"
              class:is-warn={tone === 'warn'}
              class:is-danger={tone === 'danger'}
              style="width:{Math.min(100, mq.usedPercent)}%;"
            ></div>
          </div>
        </div>
      {/each}
    </div>
  {/if}

  <div class="svc-primary-row">
    {#if isCef}
      <button
        type="button"
        class="svc-btn primary"
        onclick={() => app.openScreen('browser')}
      >
        Ouvrir dans le navigateur intégré
      </button>
    {:else if service.id === 'google_drive'}
      <button
        type="button"
        class="svc-btn primary"
        disabled={busy || !googleClientReady}
        onclick={() => void connectionsHub.startOAuth('google_drive')}
      >
        {service.configured ? 'Reconnecter Google' : 'Connecter Google Drive'}
      </button>
      <button
        type="button"
        class="svc-link"
        onclick={() => settingsStore.setTab('google_drive')}
      >
        Réglages de synchro →
      </button>
    {:else if service.id === 'youtube'}
      {#if !googleClientReady}
        <span class="svc-inline-warn">
          OAuth indisponible : importez d’abord le JSON Google Desktop dans Google Drive.
        </span>
      {:else}
        <button
          type="button"
          class="svc-btn primary"
          disabled={busy}
          onclick={() => void connectionsHub.startOAuth('youtube')}
        >
          {oauthConfigured ? 'Reconnecter YouTube' : 'Se connecter avec Google'}
        </button>
      {/if}
    {:else if service.id === 'github' || service.id === 'hf'}
      {#if oauthClientReady}
        <button
          type="button"
          class="svc-btn primary"
          disabled={busy}
          onclick={() => void connectionsHub.startOAuth(service.id as 'github' | 'hf')}
        >
          Connecter {service.label} (OAuth)
        </button>
      {:else if !expanded}
        <span class="svc-inline-muted">Jeton Fine-grained (3 clics) · OAuth optionnel</span>
      {/if}
    {/if}
  </div>

  {#if service.id === 'github' && connectionsHub.githubDevice?.status === 'pending'}
    <GithubDeviceFlowBox />
  {/if}

  {#if expanded && !isCef}
    <div class="svc-drawer">
      {#if service.id === 'google_drive'}
        <div class="drawer-row">
          <button
            type="button"
            class="svc-btn"
            disabled={busy}
            onclick={() => void connectionsHub.importGoogleDriveJson()}
          >
            Importer client_secret_*.json…
          </button>
          {#if service.configured}
            <button
              type="button"
              class="svc-btn danger"
              disabled={busy}
              onclick={() => (confirmAction = 'disconnect')}
            >
              Déconnecter
            </button>
          {/if}
        </div>
      {/if}

      {#if hasApiKey}
        <div class="drawer-group">
          <div class="drawer-label">{service.id === 'github' || service.id === 'hf' ? 'Jeton Fine-grained (recommandé, 3 clics)' : 'Clé API (Windows Keyring)'}</div>
          <ConnectionKeyFields {service} {busy} onSave={saveKey}>
            {#snippet actions()}
              {#if keyStored}
                <button type="button" class="svc-btn danger" disabled={busy} onclick={() => (confirmAction = 'delete')}>{service.id === 'cloudflare' ? 'Effacer clé Workers AI' : 'Effacer clé API'}</button>
              {/if}
              {#if edgeStored}
                <button type="button" class="svc-btn danger" disabled={busy} onclick={() => (confirmAction = 'delete_edge')}>Effacer jeton Edge</button>
              {/if}
              {#if oauthConfigured && service.id !== 'google_drive'}
                <button type="button" class="svc-btn danger" disabled={busy} onclick={() => (confirmAction = 'disconnect')}>Déconnecter OAuth</button>
              {/if}
            {/snippet}
          </ConnectionKeyFields>
        </div>
      {/if}
      {#if isOAuth && (service.id === 'github' || service.id === 'hf')}
        <div class="drawer-group">
          <div class="drawer-label">OAuth navigateur avancé (Client ID public)</div>
          <div class="drawer-row">
            <input type="text" class="svc-input flex-1" autocomplete="off" placeholder={oauthClientReady ? 'Mettre à jour le Client ID…' : 'Client ID de votre OAuth App'} bind:value={oauthClientDraft} />
            <button type="button" class="svc-btn" disabled={busy || !oauthClientDraft.trim()} onclick={() => void saveOAuthClient()}>Sauver ID</button>
            {#if oauthClientReady}
              <button type="button" class="svc-btn danger compact" disabled={busy} onclick={() => void connectionsHub.deleteOAuthClientId(service.id as 'github' | 'hf')}>Retirer ID</button>
            {/if}
          </div>
          {#if canStartOAuth}<span class="svc-inline-muted">Client ID prêt : le bouton OAuth est actif ci-dessus.</span>{/if}
        </div>
      {/if}
      {#if confirmAction}
        <div class="confirm-bar" role="alert">
          <span>{confirmAction === 'disconnect' ? 'Confirmer la déconnexion de cette session OAuth ?' : confirmAction === 'delete_edge' ? 'Confirmer la suppression du jeton Edge ?' : service.id === 'b2' ? 'Confirmer ? L’applicationKey B2 n’est pas réaffichable sur Backblaze.' : 'Confirmer la suppression définitive dans Windows Keyring ?'}</span>
          <div class="drawer-row">
            <button type="button" class="svc-btn danger" disabled={busy} onclick={() => void runConfirmedAction()}>Confirmer</button>
            <button type="button" class="svc-btn compact" onclick={() => (confirmAction = null)}>Annuler</button>
          </div>
        </div>
      {/if}
    </div>
  {/if}
</article>

<style>
  .svc-card { display: flex; flex-direction: column; gap: 8px; padding: 12px 14px; border-radius: var(--radius-panel); border: 1px solid var(--border-subtle); background: var(--bg-panel); min-width: 0; transition: border-color 120ms ease, background 120ms ease; }
  .svc-card.highlighted { border-color: var(--accent-stroke); box-shadow: 0 0 0 1px var(--accent-stroke); }
  .svc-card.expanded { border-color: var(--border-strong); }
  .svc-head { display: flex; justify-content: space-between; align-items: flex-start; gap: 10px; }
  .svc-title-block { min-width: 0; display: flex; flex-direction: column; gap: 4px; }
  .svc-title-row { display: flex; align-items: center; gap: 6px; }
  .svc-title { margin: 0; font-size: 13.5px; font-weight: 700; line-height: 1.25; }
  .svc-help { width: 19px; height: 19px; border-radius: var(--radius-pill); border: 1px solid var(--border-strong); background: var(--bg-surface); color: var(--text-secondary); font-size: 11px; font-weight: 700; line-height: 1; cursor: pointer; flex-shrink: 0; }
  .svc-help:hover { border-color: var(--accent); color: var(--accent); background: var(--accent-soft); }
  .svc-status-row, .svc-used-by, .svc-primary-row, .drawer-row { display: flex; align-items: center; flex-wrap: wrap; gap: 6px; }
  .svc-badge { font-size: 10.5px; font-weight: 600; padding: 2px 7px; border-radius: var(--radius-pill); background: var(--bg-surface); color: var(--text-secondary); }
  .svc-badge.ok { background: var(--success-soft); color: var(--success); }
  .svc-badge.cef { background: var(--accent-soft); color: var(--accent); }
  .svc-hint { font-size: 11px; color: var(--text-muted); }
  .svc-chip { font-size: 10.5px; padding: 2px 7px; border-radius: var(--radius-sm); background: var(--bg-surface); color: var(--text-secondary); border: 1px solid var(--border-subtle); }
  .svc-note, .svc-inline-warn, .svc-inline-muted { margin: 0; font-size: 11.5px; line-height: 1.35; }
  .svc-note, .svc-inline-muted { color: var(--text-muted); }
  .svc-inline-warn { color: var(--warning); }
  .svc-btn { padding: 6px 11px; border-radius: var(--radius-sm); border: 1px solid var(--border-strong); background: var(--bg-surface); color: var(--text-primary); font-size: 12px; font-weight: 600; cursor: pointer; }
  .svc-btn.compact { padding: 4px 9px; font-size: 11.5px; }
  .svc-btn.primary { background: var(--accent); color: var(--accent-fg); border-color: var(--accent); }
  .svc-btn.primary:hover:not(:disabled) { background: var(--accent-hover); }
  .svc-btn.danger { color: var(--error); border-color: var(--error); background: var(--error-soft); }
  .svc-btn:disabled { opacity: 0.55; cursor: not-allowed; }
  .svc-link { background: transparent; border: none; padding: 0; font-size: 11.5px; font-weight: 600; color: var(--accent); cursor: pointer; }
  .svc-link.danger { color: var(--error); }
  .svc-drawer { margin-top: 2px; padding-top: 10px; border-top: 1px solid var(--border-subtle); display: flex; flex-direction: column; gap: 10px; }
  .drawer-group { display: flex; flex-direction: column; gap: 6px; }
  .drawer-label { font-size: 11px; font-weight: 700; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.04em; }
  .svc-input { width: 100%; padding: 6px 9px; border-radius: var(--radius-sm); border: 1px solid var(--border-strong); background: var(--bg-canvas); color: var(--text-primary); font-size: 12px; }
  .flex-1 { flex: 1; min-width: 140px; }
  .confirm-bar { padding: 8px 10px; border-radius: var(--radius-sm); background: var(--error-soft); border: 1px solid var(--error); font-size: 11.5px; color: var(--text-primary); display: flex; flex-direction: column; gap: 6px; }
</style>
