<script module lang="ts">
  import type { Component } from 'svelte';

  type AnyComponent = Component<any, any, any>;
  type Loader = () => Promise<{ default: AnyComponent }>;

  const moduleCache = new WeakMap<Loader, AnyComponent>();
  const keyCache = new Map<string, AnyComponent>();
</script>

<script lang="ts">
  let {
    loader,
    cacheKey,
    props = {},
    label = 'Chargement…',
    compact = false,
  }: {
    loader: Loader;
    cacheKey?: string;
    props?: Record<string, unknown>;
    label?: string;
    compact?: boolean;
  } = $props();

  const readCached = (fn: Loader, key?: string): AnyComponent | undefined =>
    (key ? keyCache.get(key) : undefined) ?? moduleCache.get(fn);

  let loaded = $state<{ loader: Loader; key?: string; component: AnyComponent } | undefined>(undefined);
  let errorMessage = $state('');
  let retrySequence = $state(0);
  let loadSeq = 0;

  const cachedComponent = $derived(readCached(loader, cacheKey));
  const Resolved = $derived(
    cachedComponent ?? (loaded && loaded.loader === loader && loaded.key === cacheKey ? loaded.component : undefined)
  );

  $effect(() => {
    const currentLoader = loader;
    const currentKey = cacheKey;
    retrySequence;
    const sequence = ++loadSeq;
    errorMessage = '';
    if (readCached(currentLoader, currentKey)) {
      return;
    }

    void currentLoader()
      .then(({ default: component }) => {
        if (sequence !== loadSeq) return;
        moduleCache.set(currentLoader, component);
        if (currentKey) keyCache.set(currentKey, component);
        loaded = { loader: currentLoader, key: currentKey, component };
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
{:else if compact}
  <div class="async-view-state compact" aria-live="polite" aria-label={label}>
    <span class="async-dot-pulse"></span>
  </div>
{:else}
  <div class="async-view-skeleton" aria-live="polite" aria-label={label}>
    <div class="async-skel-bar short"></div>
    <div class="async-skel-bar"></div>
    <div class="async-skel-bar mid"></div>
  </div>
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
    padding: 4px;
  }

  .async-dot-pulse {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--bg-surface-hover);
    animation: async-skel-pulse 1.2s ease-in-out infinite alternate;
  }

  .async-view-skeleton {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 18px;
    width: 100%;
    height: 100%;
    box-sizing: border-box;
    background: var(--bg-canvas);
  }

  .async-skel-bar {
    height: 14px;
    width: 72%;
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    animation: async-skel-pulse 1.2s ease-in-out infinite alternate;
  }

  .async-skel-bar.short {
    width: 28%;
    height: 18px;
  }

  .async-skel-bar.mid {
    width: 54%;
  }

  @keyframes async-skel-pulse {
    from { opacity: 0.45; }
    to { opacity: 0.9; }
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
