<script lang="ts">
  import Icon from './Icon.svelte';
  import { clampToViewport, portalToBody } from '../lib/layoutGuards';
  import { workspaceLayout } from '../lib/workspaceLayout.svelte';

  const menu = $derived(workspaceLayout.contextMenu);

  function close(): void {
    workspaceLayout.closeContextMenu();
  }
</script>

{#if menu}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div
    class="app-ctx-backdrop"
    use:portalToBody
    onclick={close}
    oncontextmenu={(e) => {
      e.preventDefault();
      close();
    }}
  ></div>
  {#key `${menu.x}:${menu.y}:${menu.items.length}`}
    <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
    <div
      class="app-ctx-menu"
      role="menu"
      tabindex="-1"
      use:portalToBody
      use:clampToViewport={{ x: menu.x, y: menu.y, margin: 10 }}
      style="left:{menu.x}px; top:{menu.y}px;"
      onpointerdown={(e) => e.preventDefault()}
      onclick={(e) => e.stopPropagation()}
    >
      {#if menu.title}
        <div class="app-ctx-title">{menu.title}</div>
      {/if}
      {#each menu.items as item (item.id)}
        {#if item.separatorBefore}
          <div class="app-ctx-sep" role="separator"></div>
        {/if}
        <button
          type="button"
          class="app-ctx-item"
          class:danger={item.danger}
          disabled={item.disabled}
          role="menuitem"
          onpointerdown={(e) => e.preventDefault()}
          onclick={() => {
            close();
            item.action();
          }}
        >
          <span class="app-ctx-left">
            {#if item.icon}
              <Icon name={item.icon} size={13} />
            {/if}
            <span>{item.label}</span>
          </span>
          {#if item.shortcut}
            <span class="app-ctx-kbd">{item.shortcut}</span>
          {/if}
        </button>
      {/each}
    </div>
  {/key}
{/if}
