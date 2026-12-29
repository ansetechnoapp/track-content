<script lang="ts">
  import '../../styles/local-chat-quota.css';
  import { localChat } from '../../lib/localChat.svelte';
  import {
    computeRingIndicator,
    formatFreshness,
    formatResetAbsolute,
    formatResetCountdown,
    formatTokenCompact,
    formatWindowLabel,
    quotaTone,
    type QuotaWindowSnapshot,
  } from '../../lib/localChatUsage';

  let open = $state(false);
  let wrapEl = $state<HTMLElement | null>(null);

  const ring = $derived(
    computeRingIndicator(localChat.activeProviderQuota, localChat.threadContext),
  );
  const RING_R = 5.5;
  const RING_CIRC = 2 * Math.PI * RING_R;
  const ringOffset = $derived(
    ring.percent === null
      ? RING_CIRC
      : RING_CIRC * (1 - Math.max(0, Math.min(100, ring.percent)) / 100),
  );

  const ctx = $derived(localChat.threadContext);
  const ctxTone = $derived(quotaTone(ctx?.usedPercent));
  const sttAndCreative = $derived([
    ...(localChat.mediaQuotas?.stt?.providers ?? []),
    ...(localChat.mediaQuotas?.creative ?? []),
  ]);
  const aiVideoPool = $derived(localChat.mediaQuotas?.aiVideo ?? null);
  const mediaTotalCount = $derived(
    sttAndCreative.length + (aiVideoPool?.providers?.length ?? 0),
  );

  function providerShort(id: string): string {
    if (id === 'claude_code') return 'Claude';
    if (id === 'codex_cli') return 'Codex';
    if (id === 'antigravity_cli') return 'Antigravity';
    return id;
  }

  function promoteProviderOrder(providerId: string): void {
    const rest = localChat.fallbackPolicy.order.filter((p) => p !== providerId);
    void localChat.updateFallbackPolicy({ order: [providerId, ...rest] });
  }

  function toggleOpen(): void {
    open = !open;
    if (open) {
      void localChat.loadUsageStatus();
    }
  }

  function handleWindowPointerDown(event: PointerEvent): void {
    if (open && wrapEl && !wrapEl.contains(event.target as Node)) {
      open = false;
    }
  }
</script>

{#snippet quotaBar(win: QuotaWindowSnapshot)}
  {@const pct = win.usedPercent ?? 0}
  {@const tone = quotaTone(win.usedPercent)}
  {@const resetTxt = formatResetCountdown(win.resetsAtMs)}
  {@const resetAbs = formatResetAbsolute(win.resetsAtMs)}
  <div class="lcq-win-row" title={resetAbs ? `Réinitialisation : ${resetAbs}` : undefined}>
    <div class="lcq-win-meta">
      <span>{formatWindowLabel(win)}{resetTxt ? ` · ${resetTxt}` : ''}</span>
      <span
        class="lcq-win-pct"
        class:is-warn={tone === 'warn'}
        class:is-danger={tone === 'danger'}
      >
        {win.usedPercent !== null ? `${Math.round(pct)}% utilisé` : '—'}
      </span>
    </div>
    <div class="lcq-bar-track" aria-hidden="true">
      <div
        class="lcq-bar-fill"
        class:is-warn={tone === 'warn'}
        class:is-danger={tone === 'danger'}
        style="width:{Math.min(100, pct)}%;"
      ></div>
      {#if win.pacePercent !== null}
        <span
          class="lcq-bar-pace"
          style="left:{Math.min(100, Math.max(0, win.pacePercent))}%;"
          title="Repère de cadence : {Math.round(win.pacePercent)}% de la fenêtre écoulée"
        ></span>
      {/if}
    </div>
  </div>
{/snippet}

<svelte:window
  onpointerdown={handleWindowPointerDown}
  onkeydown={(e) => {
    if (open && e.key === 'Escape') open = false;
  }}
/>

<div class="lcq-wrap" bind:this={wrapEl}>
  <button
    type="button"
    class="lcq-ring-btn"
    class:is-open={open}
    class:is-warn={ring.tone === 'warn'}
    class:is-danger={ring.tone === 'danger'}
    aria-haspopup="dialog"
    aria-expanded={open}
    title={ring.tooltip}
    onclick={toggleOpen}
  >
    <svg class="lcq-ring-svg" width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">
      <circle class="lcq-ring-track" cx="7" cy="7" r={RING_R} />
      {#if ring.percent !== null}
        <circle
          class="lcq-ring-fill"
          cx="7"
          cy="7"
          r={RING_R}
          stroke-dasharray={RING_CIRC}
          stroke-dashoffset={ringOffset}
        />
      {/if}
    </svg>
    <span>{ring.label}</span>
  </button>

  {#if open}
    <div class="lcq-popover" role="dialog" aria-label="Quotas, contexte et relais de secours">
      <div class="lcq-pop-head">
        <div>
          <div class="lcq-pop-title">Quotas &amp; Contexte</div>
          {#if localChat.usageUpdatedAtMs > 0}
            <div class="lcq-pop-meta">Mis à jour {formatFreshness(localChat.usageUpdatedAtMs)}</div>
          {/if}
        </div>
        <button
          type="button"
          class="lc-icon-btn"
          disabled={localChat.refreshingUsage}
          title="Actualiser les quotas"
          onclick={() => void localChat.refreshUsage()}
        >
          {localChat.refreshingUsage || localChat.refreshingProviders.length > 0 ? '…' : '↻'}
        </button>
      </div>

      <section class="lcq-section first">
        <div class="lcq-section-head">
          <span>Fenêtre de contexte du fil</span>
          {#if ctx && ctx.turnsCounted > 0}
            <span class="mono">{Math.round(ctx.usedPercent)}%</span>
          {/if}
        </div>
        <div class="lcq-ctx-card">
          {#if ctx && ctx.turnsCounted > 0}
            <div class="lcq-ctx-row">
              <span class="mono">
                {formatTokenCompact(ctx.activeContextTokens)} / {formatTokenCompact(ctx.contextWindowMax)}
              </span>
              {#if ctx.cacheHitPercent !== null}
                <span class="lcq-prov-tag">Cache {Math.round(ctx.cacheHitPercent)}%</span>
              {/if}
            </div>
            <div class="lcq-bar-track" aria-hidden="true">
              <div
                class="lcq-bar-fill"
                class:is-warn={ctxTone === 'warn'}
                class:is-danger={ctxTone === 'danger'}
                style="width:{Math.min(100, ctx.usedPercent)}%;"
              ></div>
            </div>
            <div class="lcq-ctx-sub">
              <span>{ctx.turnsCounted} tour{ctx.turnsCounted > 1 ? 's' : ''} · {formatTokenCompact(ctx.sessionTotalTokens)} cumulés</span>
              {#if ctx.usedPercent >= 75}
                <button
                  type="button"
                  class="lc-inline-link"
                  onclick={() => {
                    open = false;
                    void localChat.forkThreadWithSummary();
                  }}
                >
                  Nouveau fil avec résumé →
                </button>
              {/if}
            </div>
          {:else}
            <div class="lcq-note">Aucun tour mesuré sur ce fil pour l’instant.</div>
          {/if}
        </div>
      </section>

      <section class="lcq-section">
        <div class="lcq-section-head">
          <span>Abonnements CLI (0 €)</span>
          <span>5 h · 7 j</span>
        </div>

        {#each localChat.providerQuotas as prov (prov.providerId)}
          {@const isSelected = localChat.selectedProviderId === prov.providerId}
          {@const groups = prov.modelGroups ?? []}
          <div class="lcq-prov-card" class:is-active={isSelected}>
            <div class="lcq-prov-head">
              <span class="lcq-prov-name-wrap">
                <span class="lc-dot" class:ok={prov.ready}></span>
                <span class="lcq-prov-name">{prov.label}</span>
              </span>
              <span style="display:inline-flex;align-items:center;gap:4px;">
                {#if prov.refreshing}
                  <span class="lcq-prov-tag is-sync">Synchro…</span>
                {:else}
                  <span class="lcq-prov-tag" class:is-server={prov.provenance === 'server'}>
                    {prov.provenanceLabel}
                  </span>
                {/if}
                {#if !isSelected && prov.ready}
                  <button
                    type="button"
                    class="lc-inline-link"
                    onclick={() => {
                      localChat.selectProviderDefault(prov.providerId);
                      open = false;
                    }}
                  >Utiliser</button>
                {/if}
              </span>
            </div>

            {#if groups.length > 0 && prov.providerId === 'antigravity_cli'}
              {#each groups as grp (grp.id)}
                <div class="lcq-group-block" title={grp.description ?? undefined}>
                  <div class="lcq-group-title">{grp.name}</div>
                  {#if grp.primary}{@render quotaBar(grp.primary)}{/if}
                  {#if grp.secondary}{@render quotaBar(grp.secondary)}{/if}
                </div>
              {/each}
            {:else if prov.primary || prov.secondary}
              {#if prov.primary}{@render quotaBar(prov.primary)}{/if}
              {#if prov.secondary}{@render quotaBar(prov.secondary)}{/if}
              {#if groups.length > 0}
                {#each groups as grp (grp.id)}
                  <div class="lcq-group-block">
                    <div class="lcq-group-title">{grp.name}</div>
                    {#if grp.primary}{@render quotaBar(grp.primary)}{/if}
                    {#if grp.secondary}{@render quotaBar(grp.secondary)}{/if}
                  </div>
                {/each}
              {/if}
              {#if prov.note}
                <div class="lcq-note">{prov.note}</div>
              {/if}
            {:else}
              <div class="lcq-win-meta">
                <span>
                  5 h : {prov.local5hTurns} tour{prov.local5hTurns > 1 ? 's' : ''}
                  {prov.local5hTokens > 0 ? ` (${formatTokenCompact(prov.local5hTokens)})` : ''}
                </span>
                <span>
                  7 j : {prov.local7dTurns} tour{prov.local7dTurns > 1 ? 's' : ''}
                  {prov.local7dTokens > 0 ? ` (${formatTokenCompact(prov.local7dTokens)})` : ''}
                </span>
              </div>
              <div class="lcq-cta-row">
                {#if prov.note}
                  <span class="lcq-note">{prov.note}</span>
                {/if}
                {#if prov.providerId === 'claude_code' && !localChat.fallbackPolicy.allowClaudeOauthProbe}
                  <button
                    type="button"
                    class="lcq-cta-btn"
                    onclick={() => void localChat.enableClaudeOauthAndRefresh()}
                  >
                    Activer % serveur
                  </button>
                {/if}
              </div>
            {/if}
          </div>
        {/each}
      </section>

      <section class="lcq-section">
        <div class="lcq-fallback-row">
          <span class="lcq-section-head">Relais de secours</span>
          <div class="lc-effort-pills" role="group" aria-label="Mode de relais">
            <button
              type="button"
              class="lc-effort-btn"
              class:active={localChat.fallbackPolicy.mode === 'ask'}
              onclick={() => void localChat.updateFallbackPolicy({ mode: 'ask' })}
            >Demander</button>
            <button
              type="button"
              class="lc-effort-btn"
              class:active={localChat.fallbackPolicy.mode === 'auto'}
              title="Relais automatique en mode Conseil (ou Studio sans écriture commencée)"
              onclick={() => void localChat.updateFallbackPolicy({ mode: 'auto' })}
            >Auto</button>
          </div>
        </div>
        <div class="lcq-order-chips" title="Cliquer sur un fournisseur pour le placer en priorité n° 1">
          {#each localChat.fallbackPolicy.order as pid, idx (pid)}
            <button
              type="button"
              class="lcq-order-chip"
              onclick={() => promoteProviderOrder(pid)}
            >
              <span class="mono">{idx + 1}.</span>
              <span>{providerShort(pid)}</span>
            </button>
          {/each}
        </div>
        <label class="lcq-optin-label">
          <input
            type="checkbox"
            checked={localChat.fallbackPolicy.allowClaudeOauthProbe}
            onchange={(e) =>
              void localChat.updateFallbackPolicy({
                allowClaudeOauthProbe: e.currentTarget.checked,
              })}
          />
          <span>Sonde serveur Claude OAuth (lecture seule, opt-in)</span>
        </label>
      </section>

      {#if mediaTotalCount > 0}
        <details class="lcq-media-details">
          <summary class="lcq-media-summary">
            <span>Quotas médias &amp; Vidéo IA 0 €</span>
            <span class="mono">{mediaTotalCount}</span>
          </summary>
          <div class="lcq-media-list">
            {#each sttAndCreative as item (item.id)}
              {@const mTone = quotaTone(item.usedPercent)}
              <div class="lcq-media-row">
                <div class="lcq-win-meta">
                  <span>{item.label}</span>
                  <span class="mono">{item.summary}</span>
                </div>
                <div class="lcq-bar-track" aria-hidden="true">
                  <div
                    class="lcq-bar-fill"
                    class:is-warn={mTone === 'warn'}
                    class:is-danger={mTone === 'danger'}
                    style="width:{Math.min(100, item.usedPercent)}%;"
                  ></div>
                </div>
              </div>
            {/each}

            {#if aiVideoPool && aiVideoPool.providers.length > 0}
              <div class="lcq-media-subhead">
                <span>Pool Vidéo IA 0 € ({aiVideoPool.totalCommercialRemainingToday} disp./j)</span>
                {#if aiVideoPool.flowPeakPauseActive}
                  <span class="lcq-peak-pill">Pause Flow 15h–18h WAT</span>
                {/if}
              </div>
              {#each aiVideoPool.providers as v (v.id)}
                {@const vTone = v.blockedReason ? 'warn' : quotaTone(v.usedPercent)}
                <div class="lcq-media-row">
                  <div class="lcq-win-meta">
                    <span>{v.label}</span>
                    <span class="mono">{v.summary}</span>
                  </div>
                  <div class="lcq-bar-track" aria-hidden="true">
                    <div
                      class="lcq-bar-fill"
                      class:is-warn={vTone === 'warn'}
                      class:is-danger={vTone === 'danger'}
                      style="width:{Math.min(100, v.usedPercent)}%;"
                    ></div>
                  </div>
                </div>
              {/each}
            {/if}
          </div>
        </details>
      {/if}
    </div>
  {/if}
</div>
