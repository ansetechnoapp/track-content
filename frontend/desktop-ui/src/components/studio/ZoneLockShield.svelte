<script lang="ts">
  import { workspaceLeases, type LeaseScopeKind } from '../../lib/workspaceLeases.svelte';

  interface Props {
    projectId: string;
    scope: LeaseScopeKind;
    resourceId?: string;
    zoneLabel?: string;
  }

  let { projectId, scope, resourceId = '*', zoneLabel = '' }: Props = $props();

  let nowMs = $state(Date.now());
  let confirmForce = $state(false);
  let busyAction = $state<'cancel' | 'force' | null>(null);

  const lease = $derived(workspaceLeases.blockingLeaseForZone(projectId, scope, resourceId));

  $effect(() => {
    if (!lease) {
      confirmForce = false;
      busyAction = null;
      return;
    }
    nowMs = Date.now();
    const id = window.setInterval(() => {
      nowMs = Date.now();
    }, 1000);
    return () => window.clearInterval(id);
  });

  const elapsedSec = $derived(
    lease ? Math.max(0, Math.floor((nowMs - lease.acquiredAtMs) / 1000)) : 0
  );

  const canForceUnlock = $derived.by(() => {
    if (!lease) return false;
    const cancelElapsed =
      lease.cancelRequested && lease.cancelRequestedAtMs != null
        ? nowMs - lease.cancelRequestedAtMs >= 3_000
        : false;
    const staleHeartbeat = nowMs - lease.heartbeatAtMs >= 10_000;
    return cancelElapsed || staleHeartbeat;
  });

  function stopEvent(e: Event) {
    e.stopPropagation();
  }

  async function handleRequestCancel(e: MouseEvent) {
    e.stopPropagation();
    if (!lease || lease.cancelRequested || busyAction) return;
    busyAction = 'cancel';
    try {
      await workspaceLeases.requestCancel(lease.leaseId);
    } finally {
      busyAction = null;
    }
  }

  async function handleForceUnlock(e: MouseEvent) {
    e.stopPropagation();
    if (!lease || busyAction) return;
    if (!confirmForce) {
      confirmForce = true;
      return;
    }
    busyAction = 'force';
    try {
      await workspaceLeases.forceUnlock(lease.leaseId);
      confirmForce = false;
    } finally {
      busyAction = null;
    }
  }
</script>

{#if lease}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div
    class="zone-lock-shield"
    role="region"
    aria-label={zoneLabel ? `Zone ${zoneLabel} verrouillée par ${lease.ownerLabel}` : `Zone verrouillée par ${lease.ownerLabel}`}
    onpointerdown={stopEvent}
    onclick={stopEvent}
    onkeydown={stopEvent}
  >
    <div class="zone-lock-badge">
      <div class="zone-lock-head">
        <span class="zone-lock-dot" aria-hidden="true"></span>
        <span class="zone-lock-owner">{lease.ownerLabel}</span>
        {#if zoneLabel}
          <span class="zone-lock-zone">{zoneLabel}</span>
        {/if}
        <span class="zone-lock-elapsed">{elapsedSec} s</span>
      </div>

      {#if lease.taskSummary}
        <div class="zone-lock-summary" title={lease.taskSummary}>
          {lease.taskSummary}
          {#if lease.progressCurrent != null && lease.progressTotal != null}
            <span class="zone-lock-progress">({lease.progressCurrent}/{lease.progressTotal})</span>
          {/if}
        </div>
      {:else if lease.progressCurrent != null && lease.progressTotal != null}
        <div class="zone-lock-summary">
          Progression <span class="zone-lock-progress">({lease.progressCurrent}/{lease.progressTotal})</span>
        </div>
      {/if}

      <div class="zone-lock-actions">
        <button
          type="button"
          class="btn xs"
          disabled={lease.cancelRequested || busyAction !== null}
          onclick={handleRequestCancel}
        >
          {lease.cancelRequested ? 'Pause demandée…' : 'Reprendre la main'}
        </button>

        {#if canForceUnlock}
          <button
            type="button"
            class="btn xs danger"
            disabled={busyAction !== null}
            onclick={handleForceUnlock}
          >
            {confirmForce ? 'Confirmer' : 'Forcer le déverrouillage'}
          </button>
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .zone-lock-shield {
    position: absolute;
    inset: 0;
    z-index: 45;
    pointer-events: all;
    background: color-mix(in srgb, var(--bg-surface) 22%, transparent);
    backdrop-filter: blur(0.6px);
    border: 2px solid var(--accent);
    border-radius: var(--radius-panel);
    animation: zone-lock-pulse 2.2s ease-in-out infinite;
  }

  .zone-lock-badge {
    position: absolute;
    top: 8px;
    right: 8px;
    max-width: min(320px, calc(100% - 16px));
    background: var(--bg-surface);
    border: 1px solid var(--separator);
    border-radius: var(--radius-panel);
    box-shadow: var(--shadow-popup);
    padding: 8px 10px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    color: var(--text-primary);
    font-size: 12px;
  }

  .zone-lock-head {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }

  .zone-lock-dot {
    width: 8px;
    height: 8px;
    border-radius: 999px;
    background: var(--accent);
    flex-shrink: 0;
    animation: zone-dot-pulse 1.4s ease-in-out infinite;
  }

  .zone-lock-owner {
    font-weight: 600;
    color: var(--text-primary);
  }

  .zone-lock-zone {
    font-size: 11px;
    color: var(--text-secondary);
    background: var(--bg-panel);
    border: 1px solid var(--separator);
    border-radius: 4px;
    padding: 1px 5px;
  }

  .zone-lock-elapsed {
    margin-left: auto;
    font-variant-numeric: tabular-nums;
    color: var(--text-secondary);
    font-size: 11px;
  }

  .zone-lock-summary {
    color: var(--text-secondary);
    font-size: 11px;
    line-height: 1.35;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .zone-lock-progress {
    color: var(--accent);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    margin-left: 4px;
  }

  .zone-lock-actions {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }

  @keyframes zone-lock-pulse {
    0%, 100% {
      border-color: var(--accent);
    }
    50% {
      border-color: color-mix(in srgb, var(--accent) 45%, transparent);
    }
  }

  @keyframes zone-dot-pulse {
    0%, 100% {
      opacity: 1;
      transform: scale(1);
    }
    50% {
      opacity: 0.45;
      transform: scale(0.85);
    }
  }
</style>
