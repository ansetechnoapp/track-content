<script lang="ts">
  import { studio } from '../../../lib/studio.svelte';
  import { app } from '../../../lib/state.svelte';
  import { audio, formatSeconds } from '../../../lib/audio.svelte';

  let selectedPassageId = $state<string | null>(null);
  const selectedPassage = $derived(
    audio.passages.find((passage) => passage.passageId === selectedPassageId) ?? null,
  );

  function focusPassage(passageId: string, startUs: number): void {
    selectedPassageId = passageId;
    audio.seek(startUs);
  }

  function anchorSfx(): void {
    const passage = selectedPassage;
    const clip = audio.selectedClip;
    if (!passage || !clip) return;
    void audio.updateClip(clip.clip_id, {
      anchor: {
        kind: 'passage',
        passage_id: passage.passageId,
        token_id: null,
        event: null,
        time_us: null,
        offset_us: 0,
      },
    });
    studio.selectClip(clip.clip_id);
  }
</script>

<div class="cues-tab">
  <div class="cues-head">{audio.passages.length} passage(s)</div>
  {#each audio.passages as passage (passage.passageId)}
    <button
      class="cue-card"
      class:selected={selectedPassageId === passage.passageId}
      onclick={() => focusPassage(passage.passageId, passage.startUs)}
    >
      <span class="cue-time mono">
        {formatSeconds(passage.startUs, 2)}–{formatSeconds(passage.endUs, 2)} s
      </span>
      <span class="cue-text">{passage.text}</span>
    </button>
  {/each}
  {#if audio.passages.length === 0}
    <div class="cues-empty muted">
      Aucun passage : le script synchronisé n’a pas encore découpé ce montage.
    </div>
    <button
      class="btn xs"
      onclick={() => app.openStudioView('text_audio_workshop')}
    >Ouvrir l’atelier Texte →</button>
  {/if}

  {#if selectedPassage}
    <div class="cues-anchor">
      <div class="muted">Passage sélectionné · {selectedPassage.text.slice(0, 60)}</div>
      <button
        class="btn xs"
        disabled={!audio.selectedClip}
        title={audio.selectedClip
          ? 'Ancrer le clip audio sélectionné sur ce passage'
          : 'Sélectionne d’abord un clip SFX ou musique sur la timeline'}
        onclick={anchorSfx}
      >+ Ancrer un SFX ici</button>
    </div>
  {/if}
</div>

<style>
  .cues-tab {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 8px;
    font-size: 11.5px;
  }
  .cues-head {
    font-weight: 700;
    font-size: 11px;
    letter-spacing: 0.03em;
    padding: 2px 2px 4px;
  }
  .cue-card {
    display: grid;
    grid-template-columns: 104px 1fr;
    gap: 6px;
    text-align: left;
    padding: 6px;
    border-radius: 6px;
    border: 1px solid transparent;
    background: none;
    color: var(--text-primary);
    cursor: pointer;
  }
  .cue-card:hover {
    background: var(--bg-surface-hover);
  }
  .cue-card.selected {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .cue-time {
    font-size: 10px;
    color: var(--text-muted);
  }
  .cue-text {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .cues-empty {
    padding: 8px 4px;
    font-size: 10.5px;
  }
  .cues-anchor {
    display: flex;
    flex-direction: column;
    gap: 5px;
    margin-top: 6px;
    padding-top: 6px;
    border-top: 1px solid var(--border-subtle);
    font-size: 10.5px;
  }
</style>
