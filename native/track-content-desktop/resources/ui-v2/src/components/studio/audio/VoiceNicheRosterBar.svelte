<script lang="ts">
  import { onMount } from 'svelte';
  import { voiceStudio } from '../../../lib/voiceStudio.svelte';
  import type { ChannelVoicePreset } from '../../../lib/voiceStudioTypes';
  import { workspaceHub } from '../../../lib/workspaceHub.svelte';

  let { onApply }: { onApply: (preset: ChannelVoicePreset) => void } = $props();

  const channelId = $derived(workspaceHub.activeChannel?.channelId);
  const primary = $derived(voiceStudio.channelVoicePrimary);
  const fallback = $derived(voiceStudio.channelVoiceFallback);

  onMount(() => voiceStudio.initListeners());

  // Recharge le casting quand la niche active change.
  $effect(() => {
    void voiceStudio.loadChannelVoiceRoster(channelId);
  });

  function describe(preset: ChannelVoicePreset): string {
    const style = preset.defaultStyle || 'Naturel pur';
    return `${preset.label} · ${preset.mode} · ${style} · ${preset.masteringProfile}`;
  }
</script>

<section class="vr" aria-label="Top Voix de la niche">
  <span class="vr-title">Top Voix Niche ({primary.length}/{voiceStudio.channelVoiceMaxPrimary})</span>
  {#each primary as preset (preset.presetId)}
    <span class="vr-pill" class:top={preset.rank === 1}>
      <button type="button" class="vr-apply" title={describe(preset)} onclick={() => onApply(preset)}>
        #{preset.rank} {preset.label}
      </button>
      {#if preset.rank > 1}
        <button
          type="button"
          class="vr-action"
          title="Définir #1"
          onclick={() => voiceStudio.setChannelVoiceRank(preset.presetId, 1)}
        >Définir #1</button>
      {/if}
      <button
        type="button"
        class="vr-action"
        title="Retirer du Top Voix"
        aria-label={`Retirer ${preset.label} du Top Voix`}
        onclick={() => voiceStudio.deleteChannelVoicePreset(preset.presetId)}
      >×</button>
    </span>
  {:else}
    <span class="vr-empty">Aucune voix : ajoute une prise avec « + Top Niche ».</span>
  {/each}
  {#if fallback}
    <span class="vr-pill vr-fallback">
      <button type="button" class="vr-apply" title={describe(fallback)} onclick={() => onApply(fallback)}>
        Secours Edge
      </button>
    </span>
  {/if}
</section>

<style>
  .vr {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 5px;
    min-width: 0;
  }
  .vr-title {
    flex-basis: 100%;
    color: var(--text-secondary);
    font-size: 0.72rem;
    font-weight: 600;
  }
  .vr-pill {
    display: inline-flex;
    align-items: center;
    min-width: 0;
    border: 1px solid var(--separator);
    border-radius: var(--radius-pill);
    background: var(--bg-panel);
  }
  .vr-pill.top {
    border-color: var(--accent);
  }
  .vr-fallback {
    margin-left: auto;
    border-style: dashed;
  }
  button {
    border: 0;
    background: transparent;
    cursor: pointer;
  }
  .vr-apply {
    padding: 3px 8px;
    color: var(--text-primary);
    font-size: 0.76rem;
  }
  .vr-action {
    padding: 3px 6px;
    color: var(--text-muted);
    font-size: 0.7rem;
  }
  .vr-action:hover {
    color: var(--accent);
  }
  .vr-empty {
    color: var(--text-muted);
    font-size: 0.74rem;
  }
</style>
