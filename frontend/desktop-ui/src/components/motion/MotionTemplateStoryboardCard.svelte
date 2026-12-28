<script lang="ts">
  import type { MotionDraft } from './motionTemplateHelpers';

  let {
    draft,
    disabled,
    onAddSlot,
    onRemoveSlot,
    onMoveSlot,
    onChooseSlotImage,
    onExportSlotMedia,
    onMarkDirty,
  }: {
    draft: MotionDraft;
    disabled: boolean;
    onAddSlot: () => void;
    onRemoveSlot: (index: number) => void;
    onMoveSlot: (index: number, offset: -1 | 1) => void;
    onChooseSlotImage: (index: number) => void;
    onExportSlotMedia: (index: number) => void;
    onMarkDirty: () => void;
  } = $props();
</script>

<div class="template-card storyboard-card">
  <div class="section-title">
    <div>
      <h2>Images du modèle · {draft.slots.length} emplacement(s)</h2>
      <p>
        {#if draft.imageMode === 'fixed-cadence'}
          {draft.durationSeconds * 2} images requises pour {draft.durationSeconds} s, à 2 images par seconde.
        {:else}
          Les images fournies sont réparties sur la durée.
        {/if}
      </p>
    </div>
    {#if draft.imageMode === 'provided-images'}
      <button type="button" class="btn sm" disabled={draft.slots.length >= 360} onclick={onAddSlot}>Ajouter un emplacement image</button>
    {/if}
  </div>
  <div class="slot-list">
    {#each draft.slots as slot, index (slot.id)}
      <article class="slot-row">
        <div class="slot-topline">
          <strong>{String(slot.index).padStart(3, '0')} · {slot.role}</strong>
          {#if slot.mediaName}
            <span class="asset-name">{slot.mediaName}</span>
          {:else}
            <span class="missing-media">image manquante</span>
          {/if}
        </div>
        <div class="slot-actions">
          <button type="button" class="btn xs" {disabled} onclick={() => onChooseSlotImage(index)}>Choisir image</button>
          {#if slot.mediaId}
            <button type="button" class="btn xs" {disabled} onclick={() => onExportSlotMedia(index)}>Enregistrer copie…</button>
          {/if}
          <button type="button" class="btn xs" aria-label="Déplacer cette image vers le haut" disabled={index === 0} onclick={() => onMoveSlot(index, -1)}>↑</button>
          <button type="button" class="btn xs" aria-label="Déplacer cette image vers le bas" disabled={index + 1 === draft.slots.length} onclick={() => onMoveSlot(index, 1)}>↓</button>
          {#if draft.imageMode === 'provided-images'}
            <button type="button" class="btn xs" disabled={draft.slots.length <= 1} onclick={() => onRemoveSlot(index)}>Retirer</button>
          {/if}
          <label class="crop-select">
            <span>Recadrage</span>
            <select bind:value={slot.cropMode} oninput={onMarkDirty}>
              <option value="cover">cover · remplir</option>
              <option value="contain">contain · tout voir</option>
            </select>
          </label>
        </div>
        <input
          class="caption-input"
          maxlength="240"
          placeholder="Légende de cette image"
          bind:value={slot.caption}
          oninput={onMarkDirty}
          aria-label={`Légende de l’image ${slot.index}`}
        />
      </article>
    {/each}
  </div>
</div>

<style>
  .template-card { min-width:0; padding:16px; border-radius:13px; background:var(--bg-panel); box-shadow:0 10px 28px color-mix(in srgb,var(--bg-app) 45%,transparent); }
  .section-title { display:flex; align-items:center; justify-content:space-between; flex-wrap:wrap; gap:8px; margin-bottom:12px; }
  h2 { margin:0; font-size:15px; }
  .section-title p { margin:5px 0 0; color:var(--text-secondary); font-size:11px; }
  .btn { border:1px solid color-mix(in srgb,var(--text-secondary) 17%,transparent); border-radius:8px; padding:7px 10px; color:var(--text-primary); background:var(--bg-elevated); cursor:pointer; font:inherit; font-size:12px; }
  .btn:hover:not(:disabled) { border-color:color-mix(in srgb,var(--accent) 62%,transparent); }
  .btn:disabled { cursor:not-allowed; opacity:.48; }
  .btn.xs { padding:5px 8px; font-size:11px; }
  .slot-list { display:grid; gap:7px; max-height:580px; overflow:auto; padding-right:3px; }
  .slot-row { display:grid; gap:7px; padding:10px; border-radius:9px; background:var(--bg-app); }
  .slot-topline { display:flex; flex-wrap:wrap; align-items:center; gap:6px 12px; font-size:11px; }
  .asset-name { color:var(--text-secondary); overflow-wrap:anywhere; }
  .missing-media { color:var(--warning); }
  .slot-actions { display:flex; flex-wrap:wrap; align-items:center; gap:6px; }
  .crop-select { display:flex; align-items:center; gap:5px; color:var(--text-secondary); font-size:10px; }
  input,select { min-width:0; border:1px solid color-mix(in srgb,var(--text-secondary) 18%,transparent); border-radius:8px; padding:8px 9px; color:var(--text-primary); background:var(--bg-elevated); font:inherit; }
  .crop-select select { padding:5px 7px; font-size:10px; }
  .caption-input { width:100%; }
  @media(max-width:650px) { .template-card { padding:12px; } .slot-actions { align-items:flex-start; } }
</style>
