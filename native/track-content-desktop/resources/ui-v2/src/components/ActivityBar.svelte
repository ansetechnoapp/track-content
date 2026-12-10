<script lang="ts">
  import Icon from './Icon.svelte';
  import { app } from '../lib/state.svelte';
  import { ACTIVITY_BAR_DRAWERS, type ActivityDrawerMeta } from '../lib/activityBar';
  import { tooltip } from '../lib/tooltip';
  import type { ActivityDrawerId } from '../lib/types';

  let { placement }: { placement: 'side' | 'bottom' | 'top' } = $props();

  let barEl: HTMLElement | null = $state(null);
  let barWidth = $state(240);

  const isSide = $derived(placement === 'side');
  const iconSize = $derived(isSide ? 17 : 15);

  const visibleDrawers = $derived(
    ACTIVITY_BAR_DRAWERS.filter((drawer) => app.isActivityDrawerVisible(drawer.id)),
  );

  // En mode horizontal (bas/haut), bascule les icônes excédentaires dans « ... » si la largeur diminue.
  const splitDrawers = $derived.by(() => {
    if (isSide) {
      return { primary: visibleDrawers, overflow: [] as ActivityDrawerMeta[] };
    }
    const reservedSettings = 30;
    const reservedSep = 9;
    const padding = 10;
    const slotWidth = 30;
    const capacity = Math.max(1, Math.floor((barWidth - padding - reservedSettings - reservedSep) / slotWidth));
    if (visibleDrawers.length <= capacity) {
      return { primary: visibleDrawers, overflow: [] as ActivityDrawerMeta[] };
    }
    const keep = Math.max(1, capacity - 1);
    return {
      primary: visibleDrawers.slice(0, keep),
      overflow: visibleDrawers.slice(keep),
    };
  });

  const primaryScreenActive = $derived(app.screen !== 'settings');
  const overflowHasActive = $derived(
    primaryScreenActive && splitDrawers.overflow.some((d) => d.id === app.activityDrawer),
  );

  $effect(() => {
    if (isSide || !barEl) return;
    const target = barEl;
    const update = () => {
      const next = target.clientWidth;
      if (next > 0) barWidth = next;
    };
    update();
    if (typeof ResizeObserver === 'undefined') return;
    const observer = new ResizeObserver(update);
    observer.observe(target);
    return () => observer.disconnect();
  });

  interface DrawerBadge {
    kind: 'dot' | 'count' | 'error';
    tone: 'accent' | 'warn' | 'error';
    text?: string;
    pulse?: boolean;
  }

  function drawerBadge(id: ActivityDrawerId): DrawerBadge | null {
    if (!app.activityBarShowBadges) return null;
    if (id === 'studio') {
      if (app.renderBadgeKind === 'error') {
        return { kind: 'error', tone: 'error', text: '!' };
      }
      if (app.renderBadgeKind === 'active') {
        return { kind: 'dot', tone: 'accent', pulse: app.renderStatus.running };
      }
      return null;
    }
    if (id === 'agents') {
      const issues = app.unresolvedIssueCount;
      if (issues > 0) {
        return {
          kind: 'count',
          tone: 'warn',
          text: issues > 9 ? '9+' : String(issues),
        };
      }
      return null;
    }
    if (id === 'workspaces') {
      if (app.isBrowser || app.screen === 'hyperframes_studio' || app.screen === 'motion') {
        return { kind: 'dot', tone: 'accent' };
      }
      return null;
    }
    if (id === 'activity') {
      if (app.renderBadgeKind === 'error' || app.driveStatusTone === 'error') {
        return { kind: 'error', tone: 'error', text: '!' };
      }
      if (app.renderBadgeKind === 'active' || app.driveStatusTone === 'syncing') {
        return { kind: 'dot', tone: 'accent', pulse: true };
      }
      if (app.driveStatusTone === 'warning') {
        return { kind: 'dot', tone: 'warn' };
      }
      return null;
    }
    return null;
  }

  function openContextMenu(event: MouseEvent): void {
    event.preventDefault();
    event.stopPropagation();
    app.openPopoverAtPoint('activity-bar-menu', event.clientX, event.clientY);
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<nav
  bind:this={barEl}
  class="activity-bar"
  class:is-side={isSide}
  class:is-horizontal={!isSide}
  class:is-bottom={placement === 'bottom'}
  class:is-top={placement === 'top'}
  aria-label="Barre d’activité"
  oncontextmenu={openContextMenu}
>
  <div class="ab-primary">
    {#each splitDrawers.primary as drawer (drawer.id)}
      {@const badge = drawerBadge(drawer.id)}
      {@const active = primaryScreenActive && (isSide
        ? app.sidebarOpen && app.activityDrawer === drawer.id
        : app.activityDrawer === drawer.id)}
      {@const selectedWhenCollapsed = isSide && !app.sidebarOpen && app.activityDrawer === drawer.id}
      <button
        type="button"
        class="ab-btn"
        class:active={active}
        class:is-standby={selectedWhenCollapsed}
        aria-label={drawer.label}
        aria-pressed={active}
        use:tooltip={{
          label: drawer.label,
          shortcut: drawer.shortcut,
          detail:
            isSide && active
              ? `${drawer.detail} · Cliquer de nouveau pour replier`
              : drawer.detail,
        }}
        onclick={() => app.selectActivityDrawer(drawer.id, true)}
      >
        <Icon name={drawer.icon} size={iconSize} />
        {#if badge}
          {#if badge.kind === 'count'}
            <span class="ab-badge-count">{badge.text}</span>
          {:else if badge.kind === 'error'}
            <span class="ab-badge-err">{badge.text}</span>
          {:else}
            <span
              class="ab-badge-dot"
              class:tone-warn={badge.tone === 'warn'}
              class:pulse={Boolean(badge.pulse)}
            ></span>
          {/if}
        {/if}
      </button>
    {/each}

    {#if splitDrawers.overflow.length > 0}
      <button
        type="button"
        class="ab-btn"
        class:active={app.popover?.kind === 'activity-bar-overflow' || overflowHasActive}
        aria-label="Autres tiroirs d’activité"
        use:tooltip={{
          label: 'Autres tiroirs',
          detail: `${splitDrawers.overflow.length} section${splitDrawers.overflow.length > 1 ? 's' : ''} supplémentaire${splitDrawers.overflow.length > 1 ? 's' : ''}`,
        }}
        onclick={(event) =>
          app.openPopover('activity-bar-overflow', event.currentTarget, {
            overflowDrawers: splitDrawers.overflow.map((d) => d.id),
          })}
      >
        <Icon name="moreHorizontal" size={iconSize} />
      </button>
    {/if}
  </div>

  <div class="ab-utility">
    <div class="ab-sep" aria-hidden="true"></div>
    <button
      type="button"
      class="ab-btn"
      class:active={app.screen === 'settings'}
      aria-label="Paramètres"
      use:tooltip={{
        label: 'Paramètres',
        detail: 'Apparence, Google Drive, stockage et barre d’activité (clic droit pour configurer)',
      }}
      onclick={() => app.openScreen('settings')}
    >
      <Icon name="settings" size={iconSize} />
    </button>
  </div>
</nav>
