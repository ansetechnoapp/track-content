<script lang="ts">
  import { connectionsHub } from '../../../lib/connectionsHub.svelte';

  let nowMs = $state(Date.now());
  const device = $derived(connectionsHub.githubDevice);

  $effect(() => {
    if (!device || device.status !== 'pending') return;
    const timer = setInterval(() => {
      nowMs = Date.now();
    }, 1000);
    return () => clearInterval(timer);
  });

  const remainingLabel = $derived.by(() => {
    if (!device) return '00:00';
    const sec = Math.max(0, Math.floor((device.expiresAtMs - nowMs) / 1000));
    const min = Math.floor(sec / 60);
    const rem = sec % 60;
    return `${String(min).padStart(2, '0')}:${String(rem).padStart(2, '0')}`;
  });
</script>

{#if device && device.status === 'pending'}
  <div class="device-box" role="status">
    <div class="device-top">
      <span class="device-label">Code GitHub (Device Flow)</span>
      <span class="device-timer mono">Expire dans {remainingLabel}</span>
    </div>
    <div class="device-code-row">
      <code class="device-code mono">{device.userCode}</code>
      <button
        type="button"
        class="device-btn"
        onclick={() => void connectionsHub.copyGithubCode()}
      >
        {device.copied ? 'Copié ✓' : 'Copier'}
      </button>
    </div>
    <div class="device-actions">
      <button
        type="button"
        class="device-link"
        onclick={() => void connectionsHub.openOfficialUrl('github', 'device')}
      >
        Rouvrir github.com/login/device ↗
      </button>
      <button
        type="button"
        class="device-link danger"
        onclick={() => connectionsHub.cancelGithubDeviceFlow()}
      >
        Annuler
      </button>
    </div>
  </div>
{/if}

<style>
  .device-box {
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    background: var(--accent-soft);
    border: 1px solid var(--accent-stroke);
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  .device-top,
  .device-actions {
    display: flex;
    justify-content: space-between;
    gap: 8px;
    font-size: 11.5px;
  }
  .device-label {
    font-weight: 700;
    color: var(--accent);
  }
  .device-timer {
    color: var(--text-secondary);
  }
  .device-code-row {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .device-code {
    font-size: 17px;
    font-weight: 700;
    letter-spacing: 0.1em;
    padding: 3px 9px;
    border-radius: var(--radius-sm);
    background: var(--bg-code);
    border: 1px solid var(--border-strong);
  }
  .device-btn {
    padding: 4px 9px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-strong);
    background: var(--bg-surface);
    color: var(--text-primary);
    font-size: 11.5px;
    font-weight: 600;
    cursor: pointer;
  }
  .device-link {
    background: transparent;
    border: none;
    padding: 0;
    font-size: 11.5px;
    font-weight: 600;
    color: var(--accent);
    cursor: pointer;
  }
  .device-link.danger {
    color: var(--error);
  }
</style>
