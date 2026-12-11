<script module lang="ts">
  import type { Component } from 'svelte';

  type AnyComponent = Component<any, any, any>;
  type Loader = () => Promise<{ default: AnyComponent }>;

  const moduleCache = new WeakMap<Loader, AnyComponent>();
</script>

<script lang="ts">
  let {
    loader,
    props = {},
    label = 'Chargement…',
    compact = false,
  }: {
    loader: Loader;
    props?: Record<string, unknown>;
    label?: string;
    compact?: boolean;
  } = $props();
  let Resolved = $state<AnyComponent | undefined>();
  let errorMessage = $state('');
  let retrySequence = $state(0);
  let loadSeq = 0;

  $effect(() => {
    const currentLoader = loader;
    retrySequence;
    const sequence = ++loadSeq;
    errorMessage = '';
    const cached = moduleCache.get(currentLoader);
    if (cached) {
      Resolved = cached;
      return;
    }

    Resolved = undefined;
    void currentLoader()
      .then(({ default: component }) => {
        if (sequence !== loadSeq) return;
        moduleCache.set(currentLoader, component);
        Resolved = component;
      })
      .catch((error: unknown) => {
        if (sequence !== loadSeq) return;
        errorMessage = error instanceof Error ? error.message : String(error);
      });

    return () => {
      if (sequence === loadSeq) loadSeq += 1;
    };
  });

  function retry(): void {
    errorMessage = '';
    retrySequence += 1;
  }
</script>

{#if Resolved}
  <Resolved {...props} />
{:else if errorMessage}
  <div class="async-view-state error" class:compact role="alert">
    <span class="async-view-error">{errorMessage}</span>
    <button type="button" onclick={retry}>Réessayer</button>
  </div>
{:else}
  <div class="async-view-state" class:compact aria-live="polite">{label}</div>
{/if}

<style>
  .async-view-state {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    min-width: 0;
    color: var(--text-secondary);
    font-size: 12px;
  }

  .async-view-state.error {
    flex-direction: column;
    padding: 12px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--bg-surface);
    text-align: center;
  }

  .async-view-state.compact {
    font-size: 11px;
  }

  .async-view-error {
    max-width: 100%;
    overflow-wrap: anywhere;
    color: var(--error);
  }

  button {
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 4px 8px;
    background: var(--bg-surface);
    color: var(--text-primary);
    cursor: pointer;
  }

  button:hover {
    color: var(--accent);
  }
</style>
