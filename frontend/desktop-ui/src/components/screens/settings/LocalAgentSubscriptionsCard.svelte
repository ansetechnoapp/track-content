<script lang="ts">
  import { onMount } from 'svelte';
  import '../../../styles/local-chat-quota.css';
  import { localChat } from '../../../lib/localChat.svelte';
  import {
    formatResetAbsolute,
    formatResetCountdown,
    formatTokenCompact,
    formatWindowLabel,
    quotaTone,
    type QuotaWindowSnapshot,
  } from '../../../lib/localChatUsage';

  onMount(() => {
    localChat.init();
    void localChat.loadStatus();
    void localChat.loadUsageStatus();
  });

  function providerShort(id: string): string {
    if (id === 'claude_code') return 'Claude';
    if (id === 'codex_cli') return 'Codex';
    if (id === 'antigravity_cli') return 'Antigravity';
    return id;
  }

  function promoteOrder(providerId: string): void {
    const rest = localChat.fallbackPolicy.order.filter((p) => p !== providerId);
    void localChat.updateFallbackPolicy({ order: [providerId, ...rest] });
  }
</script>

{#snippet lasQuotaBar(win: QuotaWindowSnapshot)}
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
        ></span>
      {/if}
    </div>
  </div>
{/snippet}

<section class="las-card" aria-label="Abonnements Agents Locaux">
  <header class="las-head">
    <div>
      <div class="panel-eyebrow">ABONNEMENTS CLI LOCAUX · 0 € API</div>
      <h3 class="las-title">Chat intégré (Claude Code · Codex · Antigravity)</h3>
    </div>
    <div style="display:flex;gap:6px;flex-wrap:wrap;">
      <button
        type="button"
        class="btn sm"
        disabled={localChat.refreshingUsage}
        onclick={() => void localChat.refreshUsage()}
      >
        {localChat.refreshingUsage || localChat.refreshingProviders.length > 0
          ? 'Actualisation…'
          : 'Actualiser les quotas'}
      </button>
      <button
        type="button"
        class="btn sm"
        disabled={localChat.refreshingModels}
        onclick={() => void localChat.refreshModels()}
      >
        {localChat.refreshingModels ? 'Actualisation…' : 'Actualiser les modèles'}
      </button>
    </div>
  </header>

  <div class="las-grid">
    {#each localChat.providers as prov (prov.providerId)}
      {@const q = localChat.quotaForProvider(prov.providerId)}
      {@const groups = q?.modelGroups ?? []}
      <article class="las-item">
        <div class="las-item-head">
          <span class="las-dot" class:ok={prov.ready}></span>
          <strong>{prov.label}</strong>
          <span class="badge" class:success={prov.ready}>{prov.statusLabel}</span>
          {#if q?.refreshing}
            <span class="lcq-prov-tag is-sync" style="margin-left:auto;">Synchro…</span>
          {:else if q}
            <span class="lcq-prov-tag" class:is-server={q.provenance === 'server'} style="margin-left:auto;">
              {q.provenanceLabel}
            </span>
          {/if}
        </div>
        <p class="las-note">{prov.subscriptionNote}</p>

        {#if q && groups.length > 0 && prov.providerId === 'antigravity_cli'}
          <div style="display:flex;flex-direction:column;gap:6px;margin-top:2px;">
            {#each groups as grp (grp.id)}
              <div class="lcq-group-block" title={grp.description ?? undefined}>
                <div class="lcq-group-title">{grp.name}</div>
                {#if grp.primary}{@render lasQuotaBar(grp.primary)}{/if}
                {#if grp.secondary}{@render lasQuotaBar(grp.secondary)}{/if}
              </div>
            {/each}
          </div>
        {:else if q && (q.primary || q.secondary)}
          <div style="display:flex;flex-direction:column;gap:5px;margin-top:2px;">
            {#if q.primary}{@render lasQuotaBar(q.primary)}{/if}
            {#if q.secondary}{@render lasQuotaBar(q.secondary)}{/if}
            {#if q.note}
              <div class="lcq-note">{q.note}</div>
            {/if}
          </div>
        {:else if q}
          <div class="lcq-win-meta">
            <span>
              5 h : {q.local5hTurns} tour{q.local5hTurns > 1 ? 's' : ''}
              {q.local5hTokens > 0 ? ` (${formatTokenCompact(q.local5hTokens)})` : ''}
            </span>
            <span>
              7 j : {q.local7dTurns} tour{q.local7dTurns > 1 ? 's' : ''}
              {q.local7dTokens > 0 ? ` (${formatTokenCompact(q.local7dTokens)})` : ''}
            </span>
          </div>
          <div class="lcq-cta-row">
            {#if q.note}
              <span class="lcq-note">{q.note}</span>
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

        {#if prov.binaryPath}
          <div class="las-path mono" title={prov.binaryPath}>
            {prov.version ? `CLI ${prov.version}` : 'CLI détecté'} · survoler pour le chemin
          </div>
        {:else}
          <div class="las-hint">{prov.installHint}</div>
        {/if}
      </article>
    {/each}
  </div>

  <div class="las-fallback-bar">
    <div class="las-fallback-group">
      <span class="las-fb-label">Relais de secours :</span>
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
          onclick={() => void localChat.updateFallbackPolicy({ mode: 'auto' })}
        >Auto (sûr)</button>
      </div>
    </div>

    <div class="lcq-order-chips" title="Ordre de priorité en cas de limite (cliquer pour passer n° 1)">
      {#each localChat.fallbackPolicy.order as pid, idx (pid)}
        <button type="button" class="lcq-order-chip" onclick={() => promoteOrder(pid)}>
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
      <span>Sonde serveur Claude OAuth (opt-in lecture seule)</span>
    </label>
  </div>
</section>

<style>
  .las-card {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px;
    border-radius: var(--radius-panel);
    border: 1px solid var(--border);
    background: var(--bg-panel);
  }
  .las-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    flex-wrap: wrap;
  }
  .las-title {
    margin: 2px 0 0;
    font-size: 13.5px;
    font-weight: 700;
    color: var(--text-primary);
  }
  .las-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(230px, 1fr));
    gap: 8px;
  }
  .las-item {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 9px 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
  }
  .las-item-head {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    flex-wrap: wrap;
  }
  .las-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--text-muted);
    flex-shrink: 0;
  }
  .las-dot.ok {
    background: var(--success);
  }
  .las-note {
    margin: 0;
    font-size: 11px;
    color: var(--text-secondary);
    line-height: 1.4;
  }
  .las-path,
  .las-hint {
    font-size: 10.5px;
    color: var(--text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .las-fallback-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
    padding-top: 8px;
    border-top: 1px solid var(--separator);
  }
  .las-fallback-group {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }
  .las-fb-label {
    font-size: 11px;
    font-weight: 600;
    color: var(--text-secondary);
  }
</style>
