<script lang="ts">
  import { textAudio } from '../../../lib/textAudio.svelte';

  const catalog = $derived(textAudio.catalog);
  const packs = $derived(catalog?.catalog?.packs?.length ?? 0);
  const demos = $derived(catalog?.catalog?.demos?.length ?? 0);
  const costProfile = $derived(textAudio.textAudio?.creative?.cost_profile ?? 'balanced');
</script>

<div class="pt-row" title={catalog?.proposalsNotice ?? ''}>
  <span class="pt-label">PARTITIONS</span>
  <span class="muted">{packs} pack(s) · {demos} démo(s)</span>
  <span class="muted">profil {costProfile}</span>
  <span class="pt-state" class:on={catalog?.proposalsAvailable}>
    {catalog?.proposalsAvailable ? 'jeu de propositions actif' : 'génération agent non raccordée'}
  </span>
  <button class="btn xs" onclick={() => void textAudio.refresh()}>Rafraîchir</button>
</div>

<style>
  .pt-row {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
    padding: 4px 10px;
    font-size: 11px;
    border-top: 1px solid var(--border-subtle, rgba(255, 255, 255, 0.08));
    border-bottom: 1px solid var(--border-subtle, rgba(255, 255, 255, 0.08));
    background: var(--bg-panel-raised, rgba(255, 255, 255, 0.02));
  }
  .pt-label {
    font-size: 9.5px;
    letter-spacing: 0.1em;
    font-weight: 700;
    color: var(--text-secondary);
  }
  .pt-state {
    color: var(--text-secondary);
  }
  .pt-state.on {
    color: var(--accent, #6aa8ff);
  }
</style>
