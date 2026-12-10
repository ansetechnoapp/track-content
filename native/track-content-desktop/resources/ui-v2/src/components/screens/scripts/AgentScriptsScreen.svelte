<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from '../../../lib/state.svelte';
  import { scriptsStore } from '../../../lib/scripts.svelte';
  import AgentScriptsHeader from './AgentScriptsHeader.svelte';
  import AgentRegistrySuggestionsBar from './AgentRegistrySuggestionsBar.svelte';
  import AgentScriptsCatalog from './AgentScriptsCatalog.svelte';
  import AgentScriptsInspector from './AgentScriptsInspector.svelte';
  import AgentScriptsRunsList from './AgentScriptsRunsList.svelte';
  import AgentScriptsConsole from './AgentScriptsConsole.svelte';

  let rootEl: HTMLDivElement | null = $state(null);
  let width = $state(1280);
  const compact = $derived(width < 1100);

  $effect(() => {
    const pid = app.activeProject?.projectId ?? '';
    scriptsStore.onProjectChanged(pid);
  });

  onMount(() => {
    void scriptsStore.ensureLoaded();
    scriptsStore.startTimers();

    const ro = new ResizeObserver((entries) => {
      const entry = entries[0];
      if (entry) {
        width = entry.contentRect.width;
      }
    });
    if (rootEl) ro.observe(rootEl);

    return () => {
      ro.disconnect();
      scriptsStore.stopTimers();
    };
  });
</script>

<div class="as-screen" bind:this={rootEl}>
  <AgentScriptsHeader {compact} />
  <AgentRegistrySuggestionsBar />

  {#if !compact}
    <div class="as-split">
      <div class="as-col-left">
        <AgentScriptsCatalog {compact} />
      </div>
      <div class="as-col-right">
        <div class="as-tabs">
          <button
            class="as-tab"
            class:active={scriptsStore.tab === 'inspector'}
            onclick={() => (scriptsStore.tab = 'inspector')}
          >
            Configuration & Plan
          </button>
          <button
            class="as-tab"
            class:active={scriptsStore.tab === 'actives'}
            onclick={() => (scriptsStore.tab = 'actives')}
          >
            Exécutions actives ({scriptsStore.activeRuns.length})
          </button>
          <button
            class="as-tab"
            class:active={scriptsStore.tab === 'console'}
            onclick={() => (scriptsStore.tab = 'console')}
          >
            Console Live
          </button>
          <button
            class="as-tab"
            class:active={scriptsStore.tab === 'history'}
            onclick={() => (scriptsStore.tab = 'history')}
          >
            Historique
          </button>
        </div>

        <div class="as-tab-body">
          {#if scriptsStore.tab === 'inspector'}
            <AgentScriptsInspector {compact} />
          {:else if scriptsStore.tab === 'actives'}
            <AgentScriptsRunsList activeOnly={true} />
          {:else if scriptsStore.tab === 'console'}
            <AgentScriptsConsole />
          {:else}
            <AgentScriptsRunsList activeOnly={false} />
          {/if}
        </div>
      </div>
    </div>
  {:else}
    <div class="as-compact-body">
      <div class="as-tabs">
        <button
          class="as-tab"
          class:active={scriptsStore.tab === 'catalogue'}
          onclick={() => (scriptsStore.tab = 'catalogue')}
        >
          Catalogue
        </button>
        <button
          class="as-tab"
          class:active={scriptsStore.tab === 'actives'}
          onclick={() => (scriptsStore.tab = 'actives')}
        >
          Actifs ({scriptsStore.activeRuns.length})
        </button>
        <button
          class="as-tab"
          class:active={scriptsStore.tab === 'inspector'}
          onclick={() => (scriptsStore.tab = 'inspector')}
        >
          Inspecteur & lancement
        </button>
        <button
          class="as-tab"
          class:active={scriptsStore.tab === 'console'}
          onclick={() => (scriptsStore.tab = 'console')}
        >
          Console Live
        </button>
        <button
          class="as-tab"
          class:active={scriptsStore.tab === 'history'}
          onclick={() => (scriptsStore.tab = 'history')}
        >
          Historique
        </button>
      </div>

      <div class="as-tab-body">
        {#if scriptsStore.tab === 'catalogue'}
          <AgentScriptsCatalog {compact} />
        {:else if scriptsStore.tab === 'actives'}
          <AgentScriptsRunsList activeOnly={true} />
        {:else if scriptsStore.tab === 'inspector'}
          <AgentScriptsInspector {compact} />
        {:else if scriptsStore.tab === 'console'}
          <AgentScriptsConsole />
        {:else}
          <AgentScriptsRunsList activeOnly={false} />
        {/if}
      </div>
    </div>
  {/if}
</div>

<style>
  .as-screen {
    display: flex;
    flex-direction: column;
    gap: 12px;
    height: 100%;
    min-height: 0;
  }
  .as-split {
    display: grid;
    grid-template-columns: clamp(350px, 29%, 440px) minmax(0, 1fr);
    gap: 12px;
    flex: 1;
    min-height: 0;
  }
  .as-col-left,
  .as-col-right,
  .as-compact-body {
    display: flex;
    flex-direction: column;
    min-height: 0;
    gap: 10px;
  }
  .as-compact-body {
    flex: 1;
  }
  .as-tabs {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    border-bottom: 1px solid var(--border);
    padding-bottom: 6px;
  }
  .as-tab {
    background: transparent;
    color: var(--text-secondary);
    border: 1px solid transparent;
    border-radius: 6px;
    padding: 5px 10px;
    font-size: 12px;
    cursor: pointer;
  }
  .as-tab:hover {
    background: var(--bg-surface-hover);
    color: var(--text-primary);
  }
  .as-tab.active {
    background: var(--accent-soft);
    color: var(--accent);
    border-color: var(--accent-stroke);
    font-weight: 600;
  }
  .as-tab-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
</style>
