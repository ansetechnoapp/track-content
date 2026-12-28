<script lang="ts">
  import { onMount } from 'svelte';
  import { localChat } from '../../../lib/localChat.svelte';

  onMount(() => {
    localChat.init();
    void localChat.loadStatus();
  });
</script>

<section class="las-card" aria-label="Abonnements Agents Locaux">
  <header class="las-head">
    <div>
      <div class="panel-eyebrow">ABONNEMENTS CLI LOCAUX · 0 € API</div>
      <h3 class="las-title">Chat intégré (Claude Code · Codex · Antigravity)</h3>
    </div>
    <button
      type="button"
      class="btn sm"
      disabled={localChat.refreshingModels}
      onclick={() => void localChat.refreshModels()}
    >
      {localChat.refreshingModels ? 'Actualisation…' : 'Actualiser les modèles'}
    </button>
  </header>

  <div class="las-grid">
    {#each localChat.providers as prov (prov.providerId)}
      <article class="las-item">
        <div class="las-item-head">
          <span class="las-dot" class:ok={prov.ready}></span>
          <strong>{prov.label}</strong>
          <span class="badge" class:success={prov.ready}>{prov.statusLabel}</span>
        </div>
        <p class="las-note">{prov.subscriptionNote}</p>
        {#if prov.binaryPath}
          <div class="las-path mono" title={prov.binaryPath}>
            {prov.version ? `${prov.version} · ` : ''}{prov.binaryPath}
          </div>
        {:else}
          <div class="las-hint">{prov.installHint}</div>
        {/if}
      </article>
    {/each}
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
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: 8px;
  }
  .las-item {
    display: flex;
    flex-direction: column;
    gap: 5px;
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
</style>
