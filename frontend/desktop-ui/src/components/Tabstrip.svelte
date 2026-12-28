<script lang="ts">
  import Icon from './Icon.svelte';
  import { app } from '../lib/state.svelte';
  import { screenMeta } from '../lib/catalog';

  // Bandeau d'onglets masqué dans EditingStudio et Navigateur pour libérer l'espace vertical.
  const hidden = $derived(app.isStudio || app.isBrowser);

  function labelWithSuffix(tab: string, index: number): string {
    const base = screenMeta(tab).label;
    const duplicates = app.openTabs.filter((t) => t === tab);
    if (duplicates.length <= 1) return base;
    let rank = 0;
    for (let i = 0; i <= index; i++) {
      if (app.openTabs[i] === tab) rank += 1;
    }
    return rank > 1 ? `${base} (${rank})` : base;
  }

  function closeOtherTabs(): void {
    app.openTabs = [app.screen];
  }
</script>

{#if !hidden}
  <div class="tabstrip" role="tablist" aria-label="Espaces ouverts">
    {#each app.openTabs as tab, index (`${tab}-${index}`)}
      {@const meta = screenMeta(tab)}
      <div
        class="ws-tab"
        class:active={app.screen === tab}
        role="tab"
        tabindex="0"
        aria-selected={app.screen === tab}
        onclick={() => app.openScreen(tab)}
        onkeydown={(event) => {
          if (event.key === 'Enter' || event.key === ' ') {
            event.preventDefault();
            app.openScreen(tab);
          }
        }}
      >
        <Icon name={meta.icon} size={13} />
        <span>{labelWithSuffix(tab, index)}</span>
        <button
          type="button"
          class="ws-tab-close"
          title="Fermer l’onglet"
          onclick={(event) => {
            event.stopPropagation();
            app.closeTab(tab);
          }}
        >
          <Icon name="close" size={10} />
        </button>
      </div>
    {/each}
    <button
      type="button"
      class="icon-btn"
      title="Ouvrir une vue ou un espace de travail"
      onclick={(event) => app.openPopover('new-tab', event.currentTarget)}
    >
      <Icon name="plus" size={13} />
    </button>
    {#if app.openTabs.length > 4}
      <button
        type="button"
        class="btn xs"
        style="margin-left:auto; flex-shrink:0;"
        title="Fermer les autres onglets ouverts"
        onclick={closeOtherTabs}
      >
        Fermer les autres
      </button>
    {/if}
  </div>
{/if}
