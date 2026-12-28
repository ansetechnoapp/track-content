<script lang="ts">
  import '../../styles/local-chat-quota.css';
  import { localChat } from '../../lib/localChat.svelte';

  const offer = $derived(localChat.lastFallbackOffer);

  function providerLabel(id: string): string {
    if (id === 'claude_code') return 'Claude Code';
    if (id === 'codex_cli') return 'Codex CLI';
    if (id === 'antigravity_cli') return 'Antigravity';
    return id;
  }
</script>

{#if offer}
  <div class="lcq-fallback-banner" role="alert">
    <div class="lcq-fb-head">
      <span>
        {offer.errorKind === 'quota_exhausted' ? 'Limite atteinte' : 'Ralentissement temporaire'}
        · {providerLabel(offer.fromProviderId)}
      </span>
      <button
        type="button"
        class="lc-chip-x"
        aria-label="Fermer l’alerte de relais"
        onclick={() => localChat.dismissFallbackOffer()}
      >×</button>
    </div>

    <p class="lcq-fb-desc">
      {#if offer.resetsAtText}
        Réinitialisation annoncée : {offer.resetsAtText}.
      {:else}
        {offer.errorMessage}
      {/if}
      {#if offer.toolsExecutedCount > 0}
        ({offer.toolsExecutedCount} action(s) outil déjà exécutée(s) — le relais vérifiera l’état avant d’agir.)
      {/if}
    </p>

    <div class="lcq-fb-actions">
      {#if offer.suggested}
        <button
          type="button"
          class="btn xs primary"
          disabled={localChat.sending || localChat.streaming}
          onclick={() => void localChat.continueWithFallback(offer.suggested)}
        >
          Continuer avec {offer.suggested.providerLabel}
          {#if offer.suggested.usedPercent !== null}
            ({Math.round(offer.suggested.usedPercent)}%)
          {/if}
          →
        </button>
      {:else}
        <span class="lcq-note">Aucun autre abonnement disponible hors pause pour l’instant.</span>
      {/if}
      <button
        type="button"
        class="btn xs"
        onclick={() => localChat.dismissFallbackOffer()}
      >Ignorer</button>
    </div>
  </div>
{/if}
