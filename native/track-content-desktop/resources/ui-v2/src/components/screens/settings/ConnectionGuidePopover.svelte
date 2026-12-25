<script lang="ts">
  import { connectionsHub, type ConnectionGuideDetail } from '../../../lib/connectionsHub.svelte';

  let { guide }: { guide: ConnectionGuideDetail } = $props();
  let closeBtn = $state<HTMLButtonElement | null>(null);

  $effect(() => {
    closeBtn?.focus();
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        connectionsHub.closeGuide();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  });

  function handleBackdropClick(event: MouseEvent) {
    if (event.target === event.currentTarget) {
      connectionsHub.closeGuide();
    }
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<div class="guide-backdrop" role="presentation" onclick={handleBackdropClick}>
  <div
    class="guide-dialog"
    role="dialog"
    aria-modal="true"
    aria-labelledby="connection-guide-title"
  >
    <header class="guide-head">
      <div class="guide-head-text">
        <div class="guide-eyebrow">{guide.categoryLabel}</div>
        <h2 id="connection-guide-title" class="guide-title">{guide.label}</h2>
        <div class="guide-zero-pill">{guide.zeroCostNote}</div>
      </div>
      <button
        type="button"
        class="guide-close"
        bind:this={closeBtn}
        aria-label="Fermer le guide"
        onclick={() => connectionsHub.closeGuide()}
      >
        ×
      </button>
    </header>

    <div class="guide-body">
      {#if guide.sharedNote}
        <div class="guide-shared">{guide.sharedNote}</div>
      {/if}

      <div class="guide-section-title">Étapes pour configurer</div>
      <ol class="guide-steps">
        {#each guide.guide.steps as step}
          <li>{step}</li>
        {/each}
      </ol>

      <div class="guide-tip">
        <div class="guide-tip-label">Sécurité & permissions minimales</div>
        <p>{guide.guide.securityTip}</p>
      </div>

      {#if guide.oauthSetupGuide}
        <div class="guide-oauth-box">
          <div class="guide-section-title">Configuration OAuth (optionnelle)</div>
          <ol class="guide-steps compact">
            {#each guide.oauthSetupGuide.steps as step}
              <li>{step}</li>
            {/each}
          </ol>
          <button
            type="button"
            class="btn-secondary oauth-open-btn"
            onclick={() => void connectionsHub.openOfficialUrl(guide.id, 'oauth_setup')}
          >
            {guide.oauthSetupGuide.urlLabel} ↗
          </button>
        </div>
      {/if}
    </div>

    <footer class="guide-foot">
      <button
        type="button"
        class="btn-secondary"
        onclick={() => connectionsHub.closeGuide()}
      >
        Fermer
      </button>
      <button
        type="button"
        class="btn-primary"
        onclick={() => void connectionsHub.openOfficialUrl(guide.id)}
      >
        {guide.guide.urlLabel} ↗
      </button>
    </footer>
  </div>
</div>

<style>
  .guide-backdrop {
    position: fixed;
    inset: 0;
    z-index: 120;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 20px;
    background: var(--preview-vignette);
  }
  .guide-dialog {
    width: min(540px, 100%);
    max-height: min(86vh, 680px);
    display: flex;
    flex-direction: column;
    border-radius: var(--radius-card);
    border: 1px solid var(--border-strong);
    background: var(--bg-panel);
    color: var(--text-primary);
    box-shadow: var(--shadow-floating);
    overflow: hidden;
  }
  .guide-head {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 12px;
    padding: 16px 18px 12px;
    border-bottom: 1px solid var(--border-subtle);
  }
  .guide-head-text {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }
  .guide-eyebrow {
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--accent);
  }
  .guide-title {
    margin: 0;
    font-size: 17px;
    font-weight: 700;
    line-height: 1.2;
  }
  .guide-zero-pill {
    display: inline-flex;
    align-self: flex-start;
    margin-top: 2px;
    padding: 2px 8px;
    border-radius: var(--radius-pill);
    background: var(--success-soft);
    color: var(--success);
    font-size: 11px;
    font-weight: 600;
  }
  .guide-close {
    width: 28px;
    height: 28px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    color: var(--text-primary);
    font-size: 18px;
    line-height: 1;
    cursor: pointer;
    flex-shrink: 0;
  }
  .guide-close:hover {
    background: var(--bg-surface-hover);
  }
  .guide-body {
    padding: 14px 18px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .guide-shared {
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    background: var(--accent-soft);
    border: 1px solid var(--accent-stroke);
    font-size: 12px;
    color: var(--text-primary);
  }
  .guide-section-title {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--text-muted);
  }
  .guide-steps {
    margin: 0;
    padding-left: 20px;
    display: flex;
    flex-direction: column;
    gap: 7px;
    font-size: 12.5px;
    line-height: 1.45;
  }
  .guide-steps.compact {
    gap: 5px;
    font-size: 12px;
  }
  .guide-tip {
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    background: var(--warning-soft);
    border: 1px solid var(--border-subtle);
  }
  .guide-tip-label {
    font-size: 11px;
    font-weight: 700;
    color: var(--warning);
    margin-bottom: 3px;
  }
  .guide-tip p {
    margin: 0;
    font-size: 12px;
    color: var(--text-primary);
    line-height: 1.4;
  }
  .guide-oauth-box {
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .oauth-open-btn {
    align-self: flex-start;
    margin-top: 4px;
  }
  .guide-foot {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 8px;
    padding: 12px 18px;
    border-top: 1px solid var(--border-subtle);
    background: var(--bg-surface);
  }
  .btn-secondary,
  .btn-primary {
    padding: 7px 14px;
    border-radius: var(--radius-sm);
    font-size: 12.5px;
    font-weight: 600;
    cursor: pointer;
    border: 1px solid var(--border-strong);
  }
  .btn-secondary {
    background: var(--bg-panel);
    color: var(--text-primary);
  }
  .btn-secondary:hover {
    background: var(--bg-surface-hover);
  }
  .btn-primary {
    background: var(--accent);
    color: var(--accent-fg);
    border-color: var(--accent);
  }
  .btn-primary:hover {
    background: var(--accent-hover);
  }
</style>
