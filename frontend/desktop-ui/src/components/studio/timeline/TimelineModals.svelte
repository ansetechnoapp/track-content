<script lang="ts">
  import Icon from '../../Icon.svelte';
  import { app } from '../../../lib/state.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import type { RenameModalState } from './timelineHelpers';

  let {
    markerModalOpen = $bindable(false),
    renameModal = $bindable<RenameModalState>(null),
  }: {
    markerModalOpen: boolean;
    renameModal: RenameModalState;
  } = $props();

  let markerNoteDraft = $state('À retravailler');

  async function submitWorkAreaMarkers(): Promise<void> {
    const { inUs, outUs } = studio.workArea;
    if (inUs === null || outUs === null || outUs <= inUs) return;
    const note = markerNoteDraft.trim() || 'Révision';
    await studio.addMarkerAtTime(inUs, `Révision · IN · ${note}`);
    await studio.addMarkerAtTime(outUs, `Révision · OUT · ${note}`);
    markerModalOpen = false;
    app.notify('success', 'Marqueurs persistants IN et OUT ajoutés à la timeline.');
  }
</script>

<!-- Modale Marqueurs In/Out (`work_area.rs::draw_note_dialog`) -->
{#if markerModalOpen}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div class="modal-scrim" onclick={() => (markerModalOpen = false)}>
    <div class="modal-card" style="max-width:380px;" onclick={(e) => e.stopPropagation()}>
      <div class="modal-head">
        <strong>Marqueurs In/Out</strong>
        <button class="icon-btn" onclick={() => (markerModalOpen = false)}>
          <Icon name="close" size={14} />
        </button>
      </div>
      <div style="padding:12px; display:flex; flex-direction:column; gap:10px;">
        <div class="muted" style="font-size:11.5px;">
          Les deux marqueurs persistants recevront cette note.
        </div>
        <div style="display:flex; flex-wrap:wrap; gap:5px;">
          {#each ['À retravailler', 'Ajouter bruitage', 'Validation client'] as preset (preset)}
            <button class="btn xs" onclick={() => (markerNoteDraft = preset)}>{preset}</button>
          {/each}
        </div>
        <input class="text-input" bind:value={markerNoteDraft} />
        <div style="display:flex; justify-content:flex-end; gap:6px;">
          <button class="btn sm" onclick={() => (markerModalOpen = false)}>Annuler</button>
          <button class="btn sm primary" onclick={() => void submitWorkAreaMarkers()}>
            Poser IN et OUT
          </button>
        </div>
      </div>
    </div>
  </div>
{/if}

<!-- Modale Renommer Chronologie / Piste -->
{#if renameModal}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div class="modal-scrim" onclick={() => (renameModal = null)}>
    <div class="modal-card" style="max-width:360px;" onclick={(e) => e.stopPropagation()}>
      <div class="modal-head">
        <strong>
          {renameModal.kind === 'chrono' ? 'Renommer la chronologie' : 'Renommer la piste'}
        </strong>
        <button class="icon-btn" onclick={() => (renameModal = null)}>
          <Icon name="close" size={14} />
        </button>
      </div>
      <div style="padding:12px; display:flex; flex-direction:column; gap:10px;">
        <div class="muted" style="font-size:11.5px;">
          Nouveau nom de « {renameModal.currentName} »
        </div>
        <input
          class="text-input"
          bind:value={renameModal.draft}
          onkeydown={(e) => {
            if (e.key === 'Enter' && renameModal?.draft.trim()) {
              if (renameModal.kind === 'chrono') {
                void studio.renameChronology(renameModal.id, renameModal.draft);
              } else {
                void studio.renameTrack(renameModal.id, renameModal.draft);
              }
              renameModal = null;
            }
          }}
        />
        <div style="display:flex; justify-content:flex-end; gap:6px;">
          <button class="btn sm" onclick={() => (renameModal = null)}>Annuler</button>
          <button
            class="btn sm primary"
            disabled={!renameModal.draft.trim()}
            onclick={() => {
              if (!renameModal?.draft.trim()) return;
              if (renameModal.kind === 'chrono') {
                void studio.renameChronology(renameModal.id, renameModal.draft);
              } else {
                void studio.renameTrack(renameModal.id, renameModal.draft);
              }
              renameModal = null;
            }}
          >
            Valider
          </button>
        </div>
      </div>
    </div>
  </div>
{/if}
