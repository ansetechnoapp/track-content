<script lang="ts">
  import { app } from '../../../lib/state.svelte';
  import { settingsStore } from '../../../lib/settings.svelte';
  import {
    connectionsHub,
    type ConnectionServiceStatus,
  } from '../../../lib/connectionsHub.svelte';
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

  let secretInput = $state('');
  let cfAccountId = $state('');
  let cfEdgeUrl = $state('');
  let cfEdgeToken = $state('');
  let b2KeyId = $state('');
  let b2AppKey = $state('');
  let b2BucketId = $state('');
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
        : service.configured && !oauthConfigured,
  );
  const edgeStored = $derived(
    service.id === 'cloudflare' && Boolean(service.extra?.edgeTokenConfigured),
  );

  const statusText = $derived.by(() => {
    if (isCef) return 'Navigateur intégré · 0 clé';
    if (!service.configured) return 'Non configuré';
    if (oauthConfigured) return 'Connecté · OAuth';
    return 'Connecté · Clé';
  });

  const statusTone = $derived(
    isCef ? 'cef' : service.configured ? 'ok' : 'idle',
  );

  const canStartOAuth = $derived.by(() => {
    if (service.id === 'google_drive') return googleClientReady;
    if (service.id === 'youtube') return googleClientReady;
    if (service.id === 'github' || service.id === 'hf') return oauthClientReady;
    return false;
  });

  async function saveKey() {
    let ok = false;
    if (service.id === 'cloudflare') {
      ok = await connectionsHub.saveApiKey('cloudflare', {
        accountId: cfAccountId.trim() || undefined,
        apiKey: secretInput.trim() || undefined,
        edgeUrl: cfEdgeUrl.trim() || undefined,
        edgeToken: cfEdgeToken.trim() || undefined,
      });
      if (ok) {
        cfAccountId = '';
        secretInput = '';
        cfEdgeUrl = '';
        cfEdgeToken = '';
      }
    } else if (service.id === 'b2') {
      ok = await connectionsHub.saveApiKey('b2', {
        keyId: b2KeyId.trim() || undefined,
        appKey: b2AppKey.trim() || undefined,
        bucketId: b2BucketId.trim() || undefined,
      });
      if (ok) {
        b2KeyId = '';
        b2AppKey = '';
        b2BucketId = '';
      }
    } else if (service.id === 'hf' || service.id === 'github') {
      ok = await connectionsHub.saveApiKey(service.id, { token: secretInput.trim() });
      if (ok) secretInput = '';
    } else {
      ok = await connectionsHub.saveApiKey(service.id, { apiKey: secretInput.trim() });
      if (ok) secretInput = '';
    }
    if (ok) {
      confirmAction = null;
      onToggleExpand(service.id);
    }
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
          {#if service.id === 'cloudflare'}
            <input type="password" class="svc-input" autocomplete="off" placeholder="Cloudflare Account ID" bind:value={cfAccountId} />
            <input type="password" class="svc-input" autocomplete="off" placeholder="Cloudflare API Token (Workers AI)" bind:value={secretInput} />
            <input type="url" class="svc-input" autocomplete="off" placeholder={String(service.extra?.edgeUrl ?? 'URL Index Edge *.workers.dev (optionnel)')} bind:value={cfEdgeUrl} />
            <input type="password" class="svc-input" autocomplete="off" placeholder="EDGE_ADMIN_TOKEN (optionnel)" bind:value={cfEdgeToken} />
          {:else if service.id === 'b2'}
            <input type="password" class="svc-input" autocomplete="off" placeholder="Backblaze keyID" bind:value={b2KeyId} />
            <input type="password" class="svc-input" autocomplete="off" placeholder="Backblaze applicationKey (affichée 1 seule fois)" bind:value={b2AppKey} />
            <input type="password" class="svc-input" autocomplete="off" placeholder="Backblaze bucketId" bind:value={b2BucketId} />
          {:else}
            <input type="password" class="svc-input" autocomplete="off" placeholder="Coller la clé ou le jeton…" bind:value={secretInput} />
          {/if}
          <div class="drawer-row">
            <button type="button" class="svc-btn primary" disabled={busy || (service.id === 'cloudflare' ? !(cfAccountId.trim() || secretInput.trim() || cfEdgeUrl.trim() || cfEdgeToken.trim()) : service.id === 'b2' ? !(b2KeyId.trim() || b2AppKey.trim() || b2BucketId.trim()) : !secretInput.trim())} onclick={() => void saveKey()}>Enregistrer</button>
            {#if keyStored}
              <button type="button" class="svc-btn danger" disabled={busy} onclick={() => (confirmAction = 'delete')}>{service.id === 'cloudflare' ? 'Effacer clé Workers AI' : 'Effacer clé API'}</button>
            {/if}
            {#if edgeStored}
              <button type="button" class="svc-btn danger" disabled={busy} onclick={() => (confirmAction = 'delete_edge')}>Effacer jeton Edge</button>
            {/if}
            {#if oauthConfigured && service.id !== 'google_drive'}
              <button type="button" class="svc-btn danger" disabled={busy} onclick={() => (confirmAction = 'disconnect')}>Déconnecter OAuth</button>
            {/if}
          </div>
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
