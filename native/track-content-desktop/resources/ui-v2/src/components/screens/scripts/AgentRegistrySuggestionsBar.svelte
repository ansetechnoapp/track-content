<script lang="ts">
  import { untrack } from 'svelte';
  import { rpc } from '../../../lib/ipc';
  import { app } from '../../../lib/state.svelte';
  import { scriptsStore } from '../../../lib/scripts.svelte';

  interface SuggestionEntry {
    command_id: string;
    title: string;
    surface?: string;
    reasons?: string[];
    command_template?: string;
  }

  interface LoopGuardState {
    triggered?: boolean;
    repeated_command_id?: string;
    consecutive_failures?: number;
  }

  let suggestions = $state<SuggestionEntry[]>([]);
  let loopGuard = $state<LoopGuardState | null>(null);
  let loading = $state(false);
  let collapsed = $state(false);
  let copiedId = $state<string | null>(null);
  let fetchSeq = 0;
  let copyTimer: ReturnType<typeof setTimeout> | null = null;

  function surfaceLabel(surface?: string): string {
    switch (surface) {
      case 'cli':
        return 'CLI';
      case 'live':
        return 'Live';
      case 'script':
        return 'Script';
      case 'skill':
        return 'Skill';
      default:
        return surface ?? 'SSOT';
    }
  }

  function matchingScript(entry: SuggestionEntry) {
    if (entry.surface !== 'script') return null;
    return (
      scriptsStore.catalog.find(
        (s) =>
          s.id === entry.command_id ||
          entry.command_id.endsWith(`.${s.id}`) ||
          (entry.command_template ? entry.command_template.includes(s.id) : false),
      ) ?? null
    );
  }

  async function loadSuggestions() {
    const seq = ++fetchSeq;
    loading = true;
    try {
      const res = await rpc<{
        suggestions?: SuggestionEntry[];
        loop_guard?: LoopGuardState;
      }>('agent.registry.suggest', { limit: 4 });
      if (seq !== fetchSeq) return;
      suggestions = Array.isArray(res?.suggestions) ? res.suggestions.slice(0, 4) : [];
      loopGuard = res?.loop_guard ?? null;
    } catch {
      if (seq !== fetchSeq) return;
      suggestions = [];
      loopGuard = null;
    } finally {
      if (seq === fetchSeq) loading = false;
    }
  }

  function copyCli(entry: SuggestionEntry) {
    const cmd = entry.command_template || entry.command_id;
    void navigator.clipboard?.writeText(cmd);
    copiedId = entry.command_id;
    if (copyTimer) clearTimeout(copyTimer);
    copyTimer = setTimeout(() => {
      copiedId = null;
    }, 1500);
  }

  $effect(() => {
    const _pid = app.activeProject?.projectId ?? '';
    untrack(() => {
      void loadSuggestions();
    });
  });
</script>

{#if suggestions.length > 0 || loopGuard?.triggered}
  <section class="ars-bar" aria-label="Recommandations Agent SSOT">
    <header class="ars-head">
      <div class="ars-title-row">
        <span class="ars-title">Recommandations Agent (SSOT)</span>
        {#if loopGuard?.triggered}
          <span class="ars-loop-badge">
            Boucle détectée : {loopGuard.repeated_command_id ?? 'commande répétée'}
            {#if loopGuard.consecutive_failures}({loopGuard.consecutive_failures} échecs consécutifs){/if}
          </span>
        {/if}
      </div>
      <div class="ars-actions">
        <button
          type="button"
          class="ars-btn"
          onclick={() => void loadSuggestions()}
          disabled={loading}
        >
          {loading ? 'Chargement…' : 'Actualiser'}
        </button>
        <button
          type="button"
          class="ars-btn"
          onclick={() => (collapsed = !collapsed)}
        >
          {collapsed ? 'Déplier' : 'Replier'}
        </button>
      </div>
    </header>

    {#if !collapsed && suggestions.length > 0}
      <div class="ars-grid">
        {#each suggestions as entry (entry.command_id)}
          {@const matched = matchingScript(entry)}
          <article class="ars-card">
            <div class="ars-card-top">
              <span class="ars-card-title">{entry.title}</span>
              <span class="ars-surface">{surfaceLabel(entry.surface)}</span>
            </div>
            {#if entry.reasons?.[0]}
              <p class="ars-reason">{entry.reasons[0]}</p>
            {/if}
            <div class="ars-card-foot">
              {#if matched}
                <button
                  type="button"
                  class="ars-action-btn"
                  onclick={() => scriptsStore.selectScript(matched.id)}
                >
                  Sélectionner
                </button>
              {:else}
                <button
                  type="button"
                  class="ars-action-btn"
                  onclick={() => copyCli(entry)}
                >
                  {copiedId === entry.command_id ? 'Copié' : 'Copier CLI'}
                </button>
              {/if}
            </div>
          </article>
        {/each}
      </div>
    {/if}
  </section>
{/if}

<style>
  .ars-bar {
    margin: 0 0 10px 0;
    padding: 8px 12px;
    background: var(--bg-panel);
    border: 1px solid var(--border);
    border-radius: 10px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .ars-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    flex-wrap: wrap;
  }

  .ars-title-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .ars-title {
    font-size: 12px;
    font-weight: 700;
    color: var(--text-primary);
  }

  .ars-loop-badge {
    font-size: 11px;
    font-weight: 600;
    padding: 2px 8px;
    border-radius: 999px;
    background: var(--accent-soft);
    border: 1px solid var(--warning, var(--danger));
    color: var(--warning, var(--danger));
  }

  .ars-actions {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .ars-btn {
    padding: 3px 9px;
    font-size: 11px;
    font-weight: 600;
    color: var(--text-secondary);
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: 6px;
    cursor: pointer;
  }

  .ars-btn:hover:not(:disabled) {
    background: var(--bg-surface-hover);
    color: var(--text-primary);
  }

  .ars-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: 8px;
  }

  .ars-card {
    padding: 8px 10px;
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: 8px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .ars-card-top {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 6px;
  }

  .ars-card-title {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-primary);
    line-height: 1.3;
  }

  .ars-surface {
    font-size: 10px;
    font-weight: 700;
    padding: 1px 6px;
    border-radius: 5px;
    background: var(--accent-soft);
    border: 1px solid var(--accent-stroke);
    color: var(--accent);
    flex-shrink: 0;
  }

  .ars-reason {
    margin: 0;
    font-size: 11px;
    color: var(--text-secondary);
    line-height: 1.35;
  }

  .ars-card-foot {
    margin-top: auto;
    display: flex;
    justify-content: flex-end;
  }

  .ars-action-btn {
    padding: 3px 8px;
    font-size: 11px;
    font-weight: 600;
    color: var(--accent);
    background: var(--accent-soft);
    border: 1px solid var(--accent-stroke);
    border-radius: 6px;
    cursor: pointer;
  }

  .ars-action-btn:hover {
    background: var(--bg-surface-hover);
  }
</style>
