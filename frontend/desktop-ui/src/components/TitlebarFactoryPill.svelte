<script lang="ts">
  import { onMount } from 'svelte';
  import { factorySupervisor, type SupervisorMode } from '../lib/factorySupervisor.svelte';
  import { workspaceLeases } from '../lib/workspaceLeases.svelte';

  onMount(() => {
    factorySupervisor.init();
  });

  const mode = $derived(factorySupervisor.mode);
  const running = $derived(factorySupervisor.runningCount);
  const queued = $derived(factorySupervisor.queuedCount);
  const graceActive = $derived(factorySupervisor.graceActive);
  const graceSec = $derived(factorySupervisor.graceRemainingSec);
  const diskBlocked = $derived(factorySupervisor.diskBlocked);

  const label = $derived.by(() => {
    if (graceActive) return `Reprise ${graceSec}s`;
    if (diskBlocked) return 'Disque < 25 Go';
    if (mode === 'active') return running > 0 ? `Usine · ${running}` : 'Usine active';
    if (mode === 'drain') return `Drain · ${running}`;
    return queued > 0 ? `Pause · ${queued}` : 'Usine en pause';
  });

  function nextQuickMode(): SupervisorMode {
    if (mode === 'active') return 'drain';
    if (mode === 'drain') return 'paused';
    return 'active';
  }

  function handlePrimaryClick(): void {
    if (graceActive) {
      void factorySupervisor.cancelStartupGrace();
      return;
    }
    workspaceLeases.toggleJobsTray();
  }

  function handleQuickSwitch(event: MouseEvent): void {
    event.stopPropagation();
    void factorySupervisor.setMode(nextQuickMode());
  }
</script>

<div
  class="tb-factory-group"
  class:is-active={mode === 'active' && !graceActive}
  class:is-drain={mode === 'drain'}
  class:is-grace={graceActive}
  class:is-warn={diskBlocked}
  role="group"
  aria-label="Superviseur d'usine autonome"
>
  <button
    type="button"
    class="tb-factory-pill"
    title={graceActive
      ? 'Cliquer pour annuler la reprise automatique et passer en Pause'
      : 'Ouvrir le Centre de tâches et l’interrupteur Usine'}
    onclick={handlePrimaryClick}
  >
    <span class="tb-factory-dot" aria-hidden="true"></span>
    <span class="tb-factory-label">{label}</span>
  </button>

  {#if !graceActive}
    <button
      type="button"
      class="tb-factory-toggle"
      disabled={factorySupervisor.busy}
      title={mode === 'active'
        ? 'Passer en Drain (terminer les tâches en cours puis arrêter)'
        : mode === 'drain'
          ? 'Mettre en Pause immédiate'
          : 'Activer le Superviseur d’usine'}
      onclick={handleQuickSwitch}
    >
      {mode === 'active' ? 'Drain' : mode === 'drain' ? 'Pause' : 'Activer'}
    </button>
  {/if}
</div>

<style>
  .tb-factory-group {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    height: 24px;
    padding: 0 3px 0 8px;
    border-radius: var(--radius-pill);
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    color: var(--text-secondary);
    font-size: 11px;
    font-weight: 600;
    line-height: 1;
    -webkit-app-region: no-drag;
  }

  .tb-factory-group.is-active {
    background: var(--success-soft);
    border-color: color-mix(in srgb, var(--success) 45%, transparent);
    color: var(--success);
  }

  .tb-factory-group.is-drain,
  .tb-factory-group.is-grace {
    background: var(--warning-soft);
    border-color: color-mix(in srgb, var(--warning) 45%, transparent);
    color: var(--warning);
  }

  .tb-factory-group.is-warn {
    background: var(--error-soft);
    border-color: color-mix(in srgb, var(--error) 45%, transparent);
    color: var(--error);
  }

  .tb-factory-pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    border: none;
    background: transparent;
    color: inherit;
    font: inherit;
    cursor: pointer;
    padding: 0 4px 0 0;
  }

  .tb-factory-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: currentColor;
    flex-shrink: 0;
  }

  .tb-factory-label {
    white-space: nowrap;
  }

  .tb-factory-toggle {
    height: 18px;
    padding: 0 7px;
    border-radius: var(--radius-pill);
    border: 1px solid color-mix(in srgb, currentColor 28%, transparent);
    background: color-mix(in srgb, var(--bg-surface) 75%, transparent);
    color: inherit;
    font-size: 10px;
    font-weight: 700;
    cursor: pointer;
    white-space: nowrap;
  }

  .tb-factory-toggle:hover:not(:disabled) {
    background: var(--bg-surface);
  }

  .tb-factory-toggle:disabled {
    opacity: 0.55;
    cursor: default;
  }
</style>
