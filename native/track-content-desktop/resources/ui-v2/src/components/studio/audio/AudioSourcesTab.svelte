<script lang="ts">
  import { studio } from '../../../lib/studio.svelte';
  import {
    audio,
    audioKindKey,
    formatGainDb,
    kindLabel,
  } from '../../../lib/audio.svelte';
  import type { AudioClipFull, AudioRowKind, AudioSourceFilter, AudioSortOption } from '../../../lib/audioTypes';

  let menuClipId = $state<string | null>(null);
  let emptyResultsOpen = $state(false);
  const resultsOpen = $derived(
    audio.projectResults.length > 0 ? audio.productionResultsOpen : emptyResultsOpen,
  );

  const RESULT_LABELS: Record<string, string> = {
    approved: 'Approuvé',
    inserted: 'Inséré',
    pending: 'En attente',
    rejected: 'Rejeté',
  };

  function assetName(clip: AudioClipFull): string {
    return audio.assets.find((item) => item.asset_id === clip.asset_id)?.name ?? clip.clip_id;
  }

  function playClip(clip: AudioClipFull): void {
    audio.seek(clip.start_us);
    if (!studio.playing) studio.togglePlay();
  }

  function formatDurationClock(microseconds: number): string {
    const totalSeconds = Math.max(0, Math.floor(microseconds / 1_000_000));
    const minutes = Math.floor(totalSeconds / 60);
    const seconds = totalSeconds % 60;
    return `${String(minutes).padStart(2, '0')}:${String(seconds).padStart(2, '0')}`;
  }

  function removeClip(clip: AudioClipFull): void {
    menuClipId = null;
    studio.selectClip(clip.clip_id);
    void studio.deleteSelectedClip(false);
  }

  function changeKind(clip: AudioClipFull, kind: AudioRowKind): void {
    menuClipId = null;
    if (audioKindKey(clip.kind) === kind) return;
    void audio.updateClip(clip.clip_id, { kind });
  }

  const filters: Array<{ id: AudioSourceFilter; label: string }> = [
    { id: 'all', label: 'Tout' },
    { id: 'voice', label: 'Voix' },
    { id: 'music', label: 'Musique' },
    { id: 'effects', label: 'Effets' },
  ];
</script>

<div class="src-tab">
  {#if audio.projectResults.length > 0 || Boolean(audio.state?.projectResultsError)}
    <section class="src-results">
      <button
        class="src-head"
        onclick={() => {
          if (audio.projectResults.length > 0) {
            audio.productionResultsOpen = !audio.productionResultsOpen;
          } else {
            emptyResultsOpen = !emptyResultsOpen;
          }
        }}
      >
        {resultsOpen ? '▾' : '▸'} Rendus de production · {audio.projectResults.length}
        <span class="src-head-actions">
          <span
            class="btn xs"
            role="button"
            tabindex="0"
            onclick={(event) => {
              event.stopPropagation();
              void audio.refreshProjectResults();
            }}
            onkeydown={(event) => {
              if (event.key === 'Enter') void audio.refreshProjectResults();
            }}
          >Actualiser</span>
        </span>
      </button>
      {#if resultsOpen || Boolean(audio.state?.projectResultsError)}
        {#if audio.projectResults.length === 0}
          <div class="src-empty muted">
            Aucun rendu audio du projet n’attend de revue.
            {#if audio.state?.projectResultsError}
              <div class="src-error">{audio.state.projectResultsError}</div>
            {/if}
          </div>
        {:else}
          {#each audio.projectResults as result (result.requestId)}
            <div class="result-card">
              <div class="result-top">
                <strong class="result-title">{result.title}</strong>
                <span class="badge" class:ok={result.reviewStatus === 'approved' || result.reviewStatus === 'inserted'}>
                  {RESULT_LABELS[result.reviewStatus ?? 'pending'] ?? result.reviewStatus}
                </span>
              </div>
              <div class="result-meta muted">
                {result.engine} · {formatDurationClock(result.audio.durationSeconds * 1_000_000)} · {result.turnCount} tours
                · {result.voices.map((voice) => voice.voiceLabel).join(' + ')}
              </div>
              {#if audio.mediaUrlForResult(result)}
                <audio controls preload="metadata" src={audio.mediaUrlForResult(result)}></audio>
              {/if}
              <div class="result-actions">
                <button
                  class="btn xs"
                  onclick={() => void audio.reviewProjectResult(result, 'approved')}
                >Approuver</button>
                <button
                  class="btn xs"
                  onclick={() => void audio.reviewProjectResult(result, 'rejected')}
                >Rejeter</button>
              </div>
            </div>
          {/each}
        {/if}
      {/if}
    </section>
  {/if}

  <div class="src-search">
    <input
      class="text-input"
      placeholder="Rechercher une source audio…"
      bind:value={audio.searchQuery}
    />
    <select class="text-input" bind:value={audio.sortBy}>
      {#each [
        { id: 'name', label: 'Tri : Nom' },
        { id: 'duration', label: 'Tri : Durée' },
        { id: 'type', label: 'Tri : Type' },
      ] as option (option.id)}
        <option value={option.id as AudioSortOption}>{option.label}</option>
      {/each}
    </select>
    {#if audio.projectResults.length === 0 && !audio.state?.projectResultsError}
      <button
        type="button"
        class="btn xs"
        title="Actualiser les rendus de production"
        aria-label="Actualiser les rendus"
        onclick={() => void audio.refreshProjectResults()}
      >↻</button>
    {/if}
    <button class="btn xs" onclick={() => void studio.pickImportMedia()}>+ Importer</button>
  </div>

  <div class="src-filters">
    {#each filters as filter (filter.id)}
      <button
        class="chip"
        class:active={audio.sourceFilter === filter.id}
        onclick={() => (audio.sourceFilter = filter.id)}
      >
        {filter.label} {audio.sourceCounts[filter.id]}
      </button>
    {/each}
  </div>

  <div class="src-list">
    {#each audio.visibleClips as clip (clip.clip_id)}
      {@const kind = audioKindKey(clip.kind)}
      {@const treatment = audio.treatmentFor(clip.clip_id)}
      <div
        class="clip-card"
        class:selected={studio.selectedClipId === clip.clip_id}
        role="button"
        tabindex="0"
        onclick={() => studio.selectClip(clip.clip_id)}
        onkeydown={(event) => {
          if (event.key === 'Enter') studio.selectClip(clip.clip_id);
        }}
      >
        <div
          class="clip-wave kind-{kind}"
          style={audio.waveformUrl(clip)
            ? `background-image:url('${audio.waveformUrl(clip)}')`
            : ''}
        ></div>
        <div class="clip-main">
          <div class="clip-name" title={assetName(clip)}>{assetName(clip)}</div>
          <div class="clip-meta muted">
            <span class="kind-dot kind-{kind}"></span>
            {kindLabel(kind)} · {formatDurationClock(clip.duration_us)} · {formatGainDb(clip.gain)}
            {#if treatment.ducking}<span class="duck-badge">DUCK</span>{/if}
            {#if clip.voiceover_generation?.status === 'candidate'}
              <span class="candidate-badge">À VALIDER</span>
            {/if}
          </div>
        </div>
        <div class="clip-actions">
          <button class="icon-btn" title="Lire depuis le début du clip" onclick={(e) => {
            e.stopPropagation();
            playClip(clip);
          }}>▶</button>
          <button
            class="icon-btn"
            title="Autres actions"
            onclick={(e) => {
              e.stopPropagation();
              menuClipId = menuClipId === clip.clip_id ? null : clip.clip_id;
            }}>⋯</button>
        </div>
        {#if menuClipId === clip.clip_id}
          <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
          <div class="clip-menu" onclick={(e) => e.stopPropagation()}>
            <button class="menu-item" onclick={() => {
              menuClipId = null;
              audio.seek(clip.start_us);
            }}>Sauter au curseur</button>
            <div class="menu-sep">Changer de type</div>
            {#each [
              { id: 'voice', label: 'Voix' },
              { id: 'music', label: 'Musique' },
              { id: 'effects', label: 'SFX' },
            ] as option (option.id)}
              <button
                class="menu-item"
                class:active={kind === option.id}
                onclick={() => changeKind(clip, option.id as AudioRowKind)}
              >→ {option.label}</button>
            {/each}
            <div class="menu-sep"></div>
            <button class="menu-item danger" onclick={() => removeClip(clip)}>Supprimer</button>
          </div>
        {/if}
      </div>
    {/each}
    {#if audio.visibleClips.length === 0}
      <div class="src-empty muted">Aucun clip audio ne correspond à ce filtre.</div>
    {/if}
  </div>
</div>

{#if menuClipId}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div class="menu-scrim" onclick={() => (menuClipId = null)}></div>
{/if}

<style>
  .src-tab {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 8px;
    font-size: 12px;
    position: relative;
  }
  .src-head {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    padding: 6px 4px;
    background: none;
    border: none;
    color: var(--text-primary);
    font-size: 11.5px;
    font-weight: 700;
    cursor: pointer;
  }
  .src-head-actions {
    margin-left: auto;
  }
  .src-empty {
    padding: 8px 4px;
    font-size: 11px;
  }
  .src-error {
    margin-top: 4px;
    color: var(--warning);
    font-size: 10.5px;
  }
  .result-card {
    display: flex;
    flex-direction: column;
    gap: 5px;
    padding: 8px;
    border: 1px solid var(--border-subtle);
    border-radius: 8px;
    margin-bottom: 6px;
    background: var(--bg-panel);
  }
  .result-top {
    display: flex;
    justify-content: space-between;
    gap: 6px;
    align-items: baseline;
  }
  .result-title {
    font-size: 11.5px;
  }
  .result-meta {
    font-size: 10.5px;
  }
  .result-actions {
    display: flex;
    gap: 6px;
  }
  .badge {
    font-size: 9.5px;
    padding: 1px 6px;
    border-radius: 999px;
    border: 1px solid var(--border-subtle);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }
  .badge.ok {
    color: var(--success);
    border-color: currentColor;
  }
  .src-search {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
  .src-search .text-input:first-child {
    flex: 1 1 120px;
    min-width: 0;
  }
  .src-filters {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }
  .chip {
    border: 1px solid var(--border-subtle);
    background: none;
    color: var(--text-secondary);
    border-radius: 999px;
    padding: 2px 8px;
    font-size: 10.5px;
    cursor: pointer;
  }
  .chip.active {
    color: var(--text-primary);
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .src-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .clip-card {
    position: relative;
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 5px;
    border-radius: 7px;
    border: 1px solid transparent;
    cursor: pointer;
  }
  .clip-card:hover {
    background: var(--bg-surface-hover);
  }
  .clip-card.selected {
    border-color: var(--accent);
    background: var(--accent-soft);
  }
  .clip-wave {
    flex: 0 0 auto;
    width: 36px;
    height: 18px;
    border-radius: 3px;
    background-size: 100% 100%;
    background-repeat: no-repeat;
    opacity: 0.85;
  }
  .kind-voice { background-color: var(--success); color: var(--success); }
  .kind-music { background-color: var(--accent); color: var(--accent); }
  .kind-effects { background-color: var(--warning); color: var(--warning); }
  .clip-main {
    min-width: 0;
    flex: 1 1 auto;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .clip-name {
    font-size: 11.5px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .clip-meta {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 10px;
    flex-wrap: wrap;
  }
  .kind-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: currentColor;
  }
  .duck-badge,
  .candidate-badge {
    font-size: 8.5px;
    padding: 0 4px;
    border-radius: 4px;
    border: 1px solid currentColor;
    letter-spacing: 0.04em;
  }
  .candidate-badge {
    color: var(--warning);
  }
  .clip-actions {
    display: flex;
    gap: 2px;
  }
  .clip-actions .icon-btn {
    font-size: 11px;
    padding: 1px 4px;
  }
  .clip-menu {
    position: absolute;
    right: 4px;
    top: calc(100% - 2px);
    z-index: 30;
    min-width: 168px;
    padding: 4px;
    border-radius: 7px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-panel);
    box-shadow: var(--shadow-popup);
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .menu-item {
    text-align: left;
    background: none;
    border: none;
    color: var(--text-primary);
    padding: 5px 7px;
    border-radius: 5px;
    font-size: 11px;
    cursor: pointer;
  }
  .menu-item:hover,
  .menu-item.active {
    background: var(--bg-surface-hover);
  }
  .menu-item.danger {
    color: var(--error);
  }
  .menu-sep {
    padding: 3px 7px;
    font-size: 9.5px;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-muted);
  }
  .menu-scrim {
    position: fixed;
    inset: 0;
    z-index: 25;
  }
</style>
