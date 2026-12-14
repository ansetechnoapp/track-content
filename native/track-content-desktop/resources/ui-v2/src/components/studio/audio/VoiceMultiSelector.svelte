<script lang="ts">
  import { bridge } from '../../../lib/ipc';
  import { voiceStudio } from '../../../lib/voiceStudio.svelte';

  let {
    provider = 'gemini',
    purpose = 'audition',
    selected = $bindable<string[]>([]),
    maxVoices = 10,
    disabled = false,
  }: {
    provider?: 'gemini' | 'edge_tts';
    purpose?: 'audition' | 'full_narration' | 'segment';
    selected?: string[];
    maxVoices?: number;
    disabled?: boolean;
  } = $props();

  type Row = { id: string; name: string; gender: string; tone: string; mine: boolean };

  let open = $state(false);
  let search = $state('');
  let genderFilter = $state<'all' | 'F' | 'M' | 'mine'>('all');
  let compareEnabled = $state(false);
  let previewError = $state<string | null>(null);
  let previewAudio = $state<HTMLAudioElement | null>(null);

  const multi = $derived(purpose === 'audition' || (purpose === 'segment' && compareEnabled));
  const canCompare = $derived(purpose === 'segment');

  $effect(() => {
    if (!multi && selected.length > 1) {
      selected = [selected[0]];
    }
  });

  const rows = $derived.by<Row[]>(() => {
    if (provider === 'edge_tts') {
      return voiceStudio.edgeVoices.map((voice) => ({
        id: voice.id,
        name: voice.label,
        gender: voice.gender,
        tone: voice.language,
        mine: false,
      }));
    }
    const studio: Row[] = voiceStudio.geminiStudioVoices.map((voice) => ({
      id: voice.id,
      name: voice.name,
      gender: voice.gender,
      tone: voice.tone,
      mine: false,
    }));
    const mine: Row[] = voiceStudio.customProfiles.map((profile) => ({
      id: profile.voiceId,
      name: profile.displayName,
      gender: '—',
      tone: profile.defaultStyle ?? 'Ma voix',
      mine: true,
    }));
    return [...mine, ...studio];
  });

  const filtered = $derived.by(() => {
    const needle = search.trim().toLowerCase();
    return rows.filter((row) => {
      if (genderFilter === 'mine' && !row.mine) return false;
      if (genderFilter === 'F' && row.gender !== 'F') return false;
      if (genderFilter === 'M' && row.gender !== 'M') return false;
      if (!needle) return true;
      return `${row.name} ${row.gender} ${row.tone}`.toLowerCase().includes(needle);
    });
  });

  const labelOf = $derived.by(() => {
    const map = new Map<string, string>();
    for (const row of rows) map.set(row.id, row.name);
    return map;
  });

  const tooManyGemini = $derived(
    provider === 'gemini' && selected.length > 6 && purpose === 'audition',
  );

  function toggle(voiceId: string) {
    if (!multi) {
      selected = [voiceId];
      return;
    }
    if (selected.includes(voiceId)) {
      selected = selected.filter((id) => id !== voiceId);
      return;
    }
    if (selected.length >= maxVoices) return;
    selected = [...selected, voiceId];
  }

  function removeVoice(voiceId: string) {
    selected = selected.filter((id) => id !== voiceId);
  }

  async function preview(voiceId: string) {
    previewError = null;
    try {
      const path = await voiceStudio.previewVoiceSample(provider, voiceId);
      if (!path || !previewAudio) return;
      previewAudio.src = bridge.mediaUrl(path);
      await previewAudio.play();
    } catch (error) {
      previewError = error instanceof Error ? error.message : String(error);
    }
  }
</script>

<div class="vm-root">
  <div class="vm-head">
    <button
      type="button"
      class="vm-trigger"
      {disabled}
      onclick={() => (open = !open)}
      aria-expanded={open}
    >
      <span class="vm-trigger-label">
        {multi ? 'Voix du lot' : 'Voix'}
        <strong>{selected.length}</strong>
      </span>
      <span class="vm-caret">{open ? '▴' : '▾'}</span>
    </button>
    {#if canCompare}
      <label class="vm-inline">
        <input type="checkbox" bind:checked={compareEnabled} />
        Comparer plusieurs voix
      </label>
    {/if}
    <span class="vm-hint">
      {multi ? `1 à ${maxVoices} voix` : 'Une seule voix'}
    </span>
  </div>

  {#if selected.length > 0}
    <div class="vm-pills">
      {#each selected as voiceId (voiceId)}
        <span class="vm-pill">
          {labelOf.get(voiceId) ?? voiceId}
          <button type="button" aria-label="Retirer" onclick={() => removeVoice(voiceId)}>×</button>
        </span>
      {/each}
      {#if selected.length > 1}
        <button type="button" class="vm-clear" onclick={() => (selected = [])}>Tout effacer</button>
      {/if}
    </div>
  {/if}

  {#if tooManyGemini}
    <p class="vm-warn">
      {selected.length} voix &gt; 6 : chaque voix consomme son propre quota Gemini Free Tier.
    </p>
  {/if}

  {#if open}
    <div class="vm-pop">
      <div class="vm-searchbar">
        <input type="search" placeholder="Chercher un nom, un ton, une langue…" bind:value={search} />
      </div>
      <div class="vm-filters">
        <button type="button" class:active={genderFilter === 'all'} onclick={() => (genderFilter = 'all')}>Toutes</button>
        <button type="button" class:active={genderFilter === 'F'} onclick={() => (genderFilter = 'F')}>Femme</button>
        <button type="button" class:active={genderFilter === 'M'} onclick={() => (genderFilter = 'M')}>Homme</button>
        {#if provider === 'gemini'}
          <button type="button" class:active={genderFilter === 'mine'} onclick={() => (genderFilter = 'mine')}>
            Mes voix ★
          </button>
        {/if}
      </div>
      <ul class="vm-list">
        {#each filtered as row (row.id)}
          <li class="vm-row" class:checked={selected.includes(row.id)}>
            <label class="vm-pick">
              <input
                type={multi ? 'checkbox' : 'radio'}
                name="voice-pick"
                checked={selected.includes(row.id)}
                onchange={() => toggle(row.id)}
              />
              <span class="vm-name">{row.name}{row.mine ? ' ★' : ''}</span>
              <span class="vm-meta">{row.gender} · {row.tone}</span>
            </label>
            <button
              type="button"
              class="vm-play"
              title="Aperçu 3 s (0 quota si déjà généré)"
              disabled={voiceStudio.previewLoadingKey === `${provider}:${row.id}`}
              onclick={() => preview(row.id)}
            >
              ▶
            </button>
          </li>
        {:else}
          <li class="vm-empty">Aucune voix ne correspond à ce filtre.</li>
        {/each}
      </ul>
      {#if previewError}
        <p class="vm-error">{previewError}</p>
      {/if}
    </div>
  {/if}

  <audio bind:this={previewAudio} hidden></audio>
</div>

<style>
  .vm-root {
    display: flex;
    flex-direction: column;
    gap: 8px;
    position: relative;
    color: var(--text-primary);
  }
  .vm-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
  }
  .vm-trigger {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 6px 12px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--separator);
    background: var(--bg-panel);
    color: var(--text-primary);
    cursor: pointer;
    font-size: 0.85rem;
  }
  .vm-trigger:hover {
    background: var(--bg-hover);
  }
  .vm-caret {
    color: var(--text-secondary);
  }
  .vm-inline {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 0.8rem;
    color: var(--text-secondary);
  }
  .vm-hint {
    font-size: 0.76rem;
    color: var(--text-muted);
  }
  .vm-pills {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
  }
  .vm-pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 3px 8px;
    border-radius: var(--radius-pill);
    background: var(--bg-pill);
    border: 1px solid var(--separator);
    font-size: 0.78rem;
  }
  .vm-pill button {
    border: none;
    background: transparent;
    color: var(--text-secondary);
    cursor: pointer;
    font-size: 0.85rem;
    line-height: 1;
  }
  .vm-clear {
    border: none;
    background: transparent;
    color: var(--accent);
    cursor: pointer;
    font-size: 0.76rem;
  }
  .vm-warn {
    margin: 0;
    padding: 6px 10px;
    border-radius: var(--radius-sm);
    background: var(--warning-soft);
    color: var(--warning);
    font-size: 0.78rem;
  }
  .vm-pop {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px;
    border: 1px solid var(--separator);
    border-radius: var(--radius-card);
    background: var(--bg-surface);
    box-shadow: var(--shadow-popup);
  }
  .vm-searchbar input {
    width: 100%;
    background: var(--bg-panel);
    color: var(--text-primary);
    border: 1px solid var(--separator);
    border-radius: var(--radius-sm);
    padding: 6px 10px;
    font-size: 0.85rem;
  }
  .vm-filters {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .vm-filters button {
    padding: 4px 10px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--separator);
    background: var(--bg-panel);
    color: var(--text-secondary);
    cursor: pointer;
    font-size: 0.76rem;
  }
  .vm-filters button.active {
    border-color: var(--accent);
    color: var(--text-primary);
    background: var(--bg-surface-hover);
  }
  .vm-list {
    list-style: none;
    margin: 0;
    padding: 0;
    max-height: 300px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .vm-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 4px 6px;
    border-radius: var(--radius-sm);
  }
  .vm-row:hover {
    background: var(--bg-hover);
  }
  .vm-row.checked {
    background: var(--bg-selection);
  }
  .vm-pick {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: 1;
    min-width: 0;
    font-size: 0.82rem;
    cursor: pointer;
  }
  .vm-name {
    white-space: nowrap;
  }
  .vm-meta {
    color: var(--text-muted);
    font-size: 0.74rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .vm-play {
    border: 1px solid var(--separator);
    background: var(--bg-panel);
    color: var(--text-primary);
    border-radius: var(--radius-pill);
    width: 26px;
    height: 26px;
    cursor: pointer;
    font-size: 0.72rem;
  }
  .vm-play:disabled {
    opacity: 0.5;
  }
  .vm-empty {
    padding: 10px;
    color: var(--text-muted);
    font-size: 0.8rem;
  }
  .vm-error {
    margin: 0;
    color: var(--error);
    font-size: 0.78rem;
  }
</style>
