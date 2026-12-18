<script lang="ts">
  import Icon from '../../Icon.svelte';
  import { openMenuPosition, type CtxMenuState } from './timelineHelpers';
  import { studio, type ExtendedComposition } from '../../../lib/studio.svelte';
  import { tooltip } from '../../../lib/tooltip';

  let {
    comp,
    ctxMenu = $bindable(),
    summary,
  }: {
    comp: ExtendedComposition | null;
    ctxMenu: CtxMenuState;
    summary?: string;
  } = $props();
</script>

  <!-- Barre des chronologies (parité chronology_tabs.rs) -->
  {#if studio.compositions.length >= 1}
    <div class="tl-chronologies">
      {#each studio.compositions as c, idx (c.composition_id)}
        {@const isActive = c.composition_id === comp?.composition_id}
        <button
          class="tl-chrono-tab"
          class:active={isActive}
          title={c.name}
          onclick={() => studio.selectComposition(c.composition_id)}
          oncontextmenu={(e) => {
            e.preventDefault();
            e.stopPropagation();
            const pos = openMenuPosition(e.clientX, e.clientY);
            ctxMenu = { kind: 'chrono', x: pos.left, y: pos.top, compositionId: c.composition_id, index: idx };
          }}
        >
          {#if idx === 0}
            <span class="tl-chrono-pin" class:active={isActive} aria-hidden="true"><Icon name="pin" size={11} /></span>
          {:else if isActive}
            <span class="tl-chrono-dot" aria-hidden="true"></span>
          {/if}
          <span class="tl-chrono-name">{c.name}</span>
          {#if isActive}
            <span
              role="button"
              tabindex="0"
              use:tooltip={{ label: 'Actions de cette chronologie', detail: 'Renommer, dupliquer, épingler ou supprimer' }}
              onclick={(e) => {
                e.stopPropagation();
                const pos = openMenuPosition(e.clientX, e.clientY);
                ctxMenu = { kind: 'chrono', x: pos.left, y: pos.top, compositionId: c.composition_id, index: idx };
              }}
              onkeydown={(e) => {
                if (e.key === 'Enter') {
                  e.stopPropagation();
                  ctxMenu = { kind: 'chrono', x: 140, y: 360, compositionId: c.composition_id, index: idx };
                }
              }}
              style="font-size:13px; line-height:1; opacity:0.8;"
            >
              ≡
            </span>
          {/if}
        </button>
      {/each}
      <button
        type="button"
        class="tl-chrono-add"
        aria-label="Nouvelle chronologie"
        use:tooltip={{ label: 'Nouvelle chronologie', detail: 'Créer une chronologie vide 16:9' }}
        onclick={() => void studio.createComposition()}
      >
        <Icon name="plus" size={12} />
      </button>
      {#if summary}
        <span class="tl-chrono-summary">{summary}</span>
      {/if}
    </div>
  {/if}
