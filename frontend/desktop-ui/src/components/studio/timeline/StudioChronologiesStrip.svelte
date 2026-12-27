<script lang="ts">
  import TimelineChronologiesBar from './TimelineChronologiesBar.svelte';
  import type { CtxMenuState } from './timelineHelpers';
  import { studio } from '../../../lib/studio.svelte';

  let { summary }: { summary?: string } = $props();

  let ctxMenu = $state<CtxMenuState>(null);
  let renameModal = $state<{ id: string; currentName: string; draft: string } | null>(null);

  function submitRename(): void {
    if (!renameModal) return;
    const trimmed = renameModal.draft.trim();
    const id = renameModal.id;
    renameModal = null;
    if (trimmed) void studio.renameChronology(id, trimmed);
  }
</script>

<svelte:window
  onclick={() => (ctxMenu = null)}
  onkeydown={(e) => {
    if (e.key === 'Escape') {
      ctxMenu = null;
      renameModal = null;
    }
  }}
/>

<TimelineChronologiesBar comp={studio.activeComp} bind:ctxMenu {summary} />

{#if ctxMenu?.kind === 'chrono'}
  {@const chronoId = ctxMenu.compositionId}
  {@const chronoIndex = ctxMenu.index}
  {@const c = studio.compositions.find((x) => x.composition_id === chronoId)}
  {#if c}
    <div
      class="tl-ctx-menu"
      style={`left:${ctxMenu.x}px; top:${ctxMenu.y}px;`}
      role="menu"
      tabindex="-1"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => e.stopPropagation()}
    >
      <div class="tl-ctx-title">{c.name}</div>
      <button
        type="button"
        class="tl-ctx-item"
        onclick={() => {
          renameModal = { id: c.composition_id, currentName: c.name, draft: c.name };
          ctxMenu = null;
        }}
      >
        Renommer…
      </button>
      <button
        type="button"
        class="tl-ctx-item"
        onclick={() => {
          void studio.duplicateChronology(c.composition_id);
          ctxMenu = null;
        }}
      >
        Dupliquer la chronologie
      </button>
      {#if chronoIndex > 0}
        <button
          type="button"
          class="tl-ctx-item"
          onclick={() => {
            void studio.pinChronology(c.composition_id);
            ctxMenu = null;
          }}
        >
          Définir comme chronologie principale
        </button>
      {/if}
      <div class="tl-ctx-sep"></div>
      <button
        type="button"
        class="tl-ctx-item"
        onclick={() => {
          void studio.createComposition();
          ctxMenu = null;
        }}
      >
        + Nouvelle chronologie
      </button>
      {#if studio.compositions.length > 1}
        <div class="tl-ctx-sep"></div>
        <button
          type="button"
          class="tl-ctx-item danger"
          onclick={() => {
            void studio.deleteComposition(c.composition_id);
            ctxMenu = null;
          }}
        >
          Supprimer la chronologie
        </button>
      {/if}
    </div>
  {/if}
{/if}

{#if renameModal}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div class="modal-scrim" onclick={() => (renameModal = null)}>
    <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
    <div class="modal-card" style="max-width:360px;" onclick={(e) => e.stopPropagation()}>
      <h2 style="margin:0 0 10px; font-size:14px;">Renommer la chronologie</h2>
      <input
        class="text-input"
        style="width:100%;"
        bind:value={renameModal.draft}
        onkeydown={(e) => {
          if (e.key === 'Enter') submitRename();
        }}
      />
      <div style="display:flex; justify-content:flex-end; gap:8px; margin-top:12px;">
        <button type="button" class="btn sm" onclick={() => (renameModal = null)}>Annuler</button>
        <button type="button" class="btn sm primary" onclick={submitRename}>Enregistrer</button>
      </div>
    </div>
  </div>
{/if}
