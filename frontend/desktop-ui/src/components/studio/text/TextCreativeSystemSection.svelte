<script lang="ts">
  import { app } from '../../../lib/state.svelte';
  import { bridge } from '../../../lib/ipc';
  import { studio } from '../../../lib/studio.svelte';
  import { textAudio } from '../../../lib/textAudio.svelte';
  import { CREATIVE_COST_PROFILE_LABELS, PASSAGE_REVIEW_LABELS } from '../../../lib/catalog';
  import MediaHoverScrubThumb from '../MediaHoverScrubThumb.svelte';

  const catalog = $derived(textAudio.catalog);
  const creative = $derived(textAudio.textAudio?.creative ?? {});
  const packs = $derived(catalog?.catalog?.packs ?? []);
  const directions = $derived(catalog?.catalog?.directions ?? []);
  const costProfiles = $derived(catalog?.costProfiles ?? []);
  const activePack = $derived(packs.find((pack) => pack.pack_id === creative.pack_id) ?? null);
  const activeDirection = $derived(
    directions.find((direction) => direction.direction_id === activePack?.direction_id) ?? null,
  );

  const activePassage = $derived(
    textAudio.selectedPassage ??
      textAudio.passages.find((p) => studio.playheadUs >= p.start_us && studio.playheadUs < p.end_us) ??
      textAudio.passages[0] ??
      null,
  );

  const passageDurationSec = $derived(
    activePassage ? Math.max(0.1, (activePassage.end_us - activePassage.start_us) / 1_000_000) : 0,
  );

  const passageWordCount = $derived(
    activePassage
      ? activePassage.text
          .trim()
          .split(/\s+/)
          .filter((w) => w.length > 0).length
      : 0,
  );

  const wordsPerMin = $derived(
    passageDurationSec > 0 ? Math.round((passageWordCount / passageDurationSec) * 60) : 0,
  );

  const paceMeta = $derived.by(() => {
    if (wordsPerMin === 0) return { label: '—', tone: 'neutral' };
    if (wordsPerMin < 115) return { label: `Lent (${wordsPerMin} m/min)`, tone: 'warning' };
    if (wordsPerMin > 175) return { label: `Rapide (${wordsPerMin} m/min)`, tone: 'warning' };
    return { label: `Idéal (${wordsPerMin} m/min)`, tone: 'success' };
  });

  const linkedVisuals = $derived.by(() => {
    const comp = studio.activeComp;
    if (!comp || !activePassage) return [];
    const start = activePassage.start_us;
    const end = activePassage.end_us;
    const items: Array<{ clipId: string; name: string; localPath: string; kind: 'image' | 'video' }> = [];
    for (const clip of comp.image_clips ?? []) {
      const clipEnd = clip.start_us + clip.duration_us;
      if (clip.start_us < end && clipEnd > start) {
        const asset = comp.assets.find((a) => a.asset_id === clip.asset_id);
        items.push({
          clipId: clip.clip_id,
          name: asset?.name || clip.clip_id,
          localPath: asset?.path || '',
          kind: 'image',
        });
      }
    }
    for (const clip of comp.video_clips ?? []) {
      const clipEnd = clip.start_us + clip.duration_us;
      if (clip.start_us < end && clipEnd > start) {
        const asset = comp.assets.find((a) => a.asset_id === clip.asset_id);
        items.push({
          clipId: clip.clip_id,
          name: asset?.name || clip.clip_id,
          localPath: asset?.path || '',
          kind: 'video',
        });
      }
    }
    return items.slice(0, 6);
  });

  let costProfile = $state('balanced');
  let intention = $state('');
  let constraints = $state('');

  $effect(() => {
    costProfile = creative.cost_profile ?? 'balanced';
    intention = creative.intention ?? '';
    constraints = (creative.constraints ?? []).join(', ');
  });

  function formatClock(us: number): string {
    const total = Math.max(0, Math.floor(us / 1_000_000));
    const min = Math.floor(total / 60);
    const sec = total % 60;
    return `${String(min).padStart(2, '0')}:${String(sec).padStart(2, '0')}`;
  }

  function saveDirection(patch: Partial<typeof creative>): void {
    void textAudio.applyEdits([
      {
        action: 'set_creative_direction',
        direction: {
          intention: patch.intention ?? intention,
          pack_id: patch.pack_id !== undefined ? patch.pack_id : (creative.pack_id ?? null),
          constraints:
            patch.constraints ??
            constraints
              .split(',')
              .map((item) => item.trim())
              .filter((item) => item.length > 0),
          cost_profile: patch.cost_profile ?? costProfile,
        },
      },
    ]);
  }
</script>

<div class="cs-wrap">
  <section class="pi-card" aria-label="Inspecteur de passage">
    <div class="pi-title">Inspecteur de passage</div>

    {#if activePassage}
      <div class="pi-head">
        <span class="mono pi-range">
          {formatClock(activePassage.start_us)} – {formatClock(activePassage.end_us)}
        </span>
        <span class="mono pi-dur">{passageDurationSec.toFixed(1)} s</span>
        <span class="pi-review">{PASSAGE_REVIEW_LABELS[activePassage.review_state] ?? activePassage.review_state}</span>
      </div>

      <p class="pi-text">{activePassage.text}</p>

      <div class="pi-metrics">
        <span class="pi-pill">{passageWordCount} {passageWordCount <= 1 ? 'mot' : 'mots'}</span>
        <span class="pi-pill tone-{paceMeta.tone}">{paceMeta.label}</span>
      </div>

      <div class="pi-visuals-head">Visuels liés ({linkedVisuals.length})</div>
      {#if linkedVisuals.length > 0}
        <div class="pi-visuals-grid">
          {#each linkedVisuals as item (item.clipId)}
            <button
              type="button"
              class="pi-visual-tile"
              title={item.name}
              onclick={() => {
                studio.selectClip(item.clipId);
                studio.seek(activePassage.start_us);
              }}
            >
              <div class="pi-thumb-box">
                {#if item.localPath && item.kind === 'video'}
                  <MediaHoverScrubThumb path={item.localPath} alt={item.name} />
                {:else if item.localPath}
                  <img src={bridge.mediaUrl(item.localPath)} alt={item.name} loading="lazy" draggable="false" />
                {:else}
                  <span class="pi-thumb-fallback">{item.kind}</span>
                {/if}
              </div>
              <span class="pi-visual-name">{item.name}</span>
            </button>
          {/each}
        </div>
      {:else}
        <div class="cs-note muted">Aucun visuel sur cet intervalle.</div>
      {/if}

      <div class="pi-actions">
        <button
          type="button"
          class="btn xs primary"
          onclick={() => {
            studio.seek(activePassage.start_us);
            app.openStudioView('script_visuals');
          }}
        >Illustrer dans Visuels →</button>
        <button
          type="button"
          class="btn xs"
          onclick={() => {
            studio.seek(activePassage.start_us);
            app.openStudioView('audio_workshop');
          }}
        >Caler un son →</button>
      </div>
    {:else}
      <div class="cs-note muted">
        Écris ou synchronise le script pour inspecter chaque passage.
      </div>
    {/if}
  </section>

  <details class="cs-sub">
    <summary>Direction &amp; Pack créatif</summary>
    <div class="cs-details-body">
      <label class="cs-field">
        <span>Intention</span>
        <textarea
          class="text-area"
          rows="2"
          bind:value={intention}
          onchange={() => saveDirection({ intention })}
        ></textarea>
      </label>
      <label class="cs-field">
        <span>Contraintes</span>
        <input
          class="text-input"
          bind:value={constraints}
          placeholder="Séparées par des virgules"
          onchange={() => saveDirection({ constraints: undefined })}
        />
      </label>
      <label class="cs-field">
        <span>Pack créatif</span>
        <select
          class="text-input"
          value={creative.pack_id ?? ''}
          onchange={(event) => saveDirection({ pack_id: event.currentTarget.value || null })}
        >
          <option value="">Aucun pack</option>
          {#each packs as pack (pack.pack_id)}
            <option value={pack.pack_id}>{pack.title}</option>
          {/each}
        </select>
      </label>
      {#if activeDirection}
        <div class="cs-note muted">
          {activeDirection.title} — {activeDirection.summary}
        </div>
      {/if}
      <label class="cs-field">
        <span>Profil d’aperçu</span>
        <select
          class="text-input"
          value={costProfile}
          onchange={(event) => {
            costProfile = event.currentTarget.value;
            saveDirection({ cost_profile: costProfile });
          }}
        >
          {#each costProfiles as profile (profile.id)}
            <option value={profile.id}>
              {CREATIVE_COST_PROFILE_LABELS[profile.id as 'light' | 'balanced' | 'cinematic'] ?? profile.label}
              · {profile.previewShortSidePx} px
            </option>
          {/each}
        </select>
      </label>
    </div>
  </details>
</div>

<style>
  .cs-wrap {
    display: flex;
    flex-direction: column;
    gap: 10px;
    font-size: 11.5px;
    font-variant-numeric: tabular-nums;
  }
  .pi-card {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px;
    border-radius: var(--radius-panel);
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
  }
  .pi-title {
    font-size: 10.5px;
    font-weight: 700;
    letter-spacing: 0.05em;
    text-transform: uppercase;
    color: var(--text-muted);
  }
  .pi-head {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
  }
  .pi-range {
    font-size: 11px;
    font-weight: 600;
    color: var(--accent);
  }
  .pi-dur {
    font-size: 11px;
    color: var(--text-secondary);
  }
  .pi-review {
    margin-left: auto;
    font-size: 10px;
    padding: 2px 7px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border);
    color: var(--text-secondary);
  }
  .pi-text {
    margin: 0;
    font-size: 12px;
    line-height: 1.45;
    color: var(--text-primary);
  }
  .pi-metrics {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .pi-pill {
    font-size: 10.5px;
    font-weight: 600;
    padding: 2px 8px;
    border-radius: var(--radius-pill);
    background: var(--bg-panel);
    border: 1px solid var(--border-subtle);
    color: var(--text-secondary);
  }
  .pi-pill.tone-success {
    background: var(--success-soft);
    border-color: color-mix(in srgb, var(--success) 40%, transparent);
    color: var(--success);
  }
  .pi-pill.tone-warning {
    background: var(--warning-soft);
    border-color: color-mix(in srgb, var(--warning) 40%, transparent);
    color: var(--warning);
  }
  .pi-visuals-head {
    font-size: 10.5px;
    font-weight: 700;
    color: var(--text-muted);
  }
  .pi-visuals-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 6px;
  }
  .pi-visual-tile {
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding: 0;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    background: var(--bg-panel);
    color: var(--text-primary);
    overflow: hidden;
    cursor: pointer;
    text-align: left;
  }
  .pi-visual-tile:hover {
    border-color: var(--accent);
  }
  .pi-thumb-box {
    width: 100%;
    aspect-ratio: 16 / 9;
    overflow: hidden;
    background: var(--bg-app);
  }
  .pi-thumb-box img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .pi-thumb-fallback {
    display: grid;
    place-items: center;
    width: 100%;
    height: 100%;
    font-size: 10px;
    color: var(--text-muted);
    background: var(--bg-app);
  }
  .pi-visual-name {
    font-size: 10px;
    padding: 2px 5px 4px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .pi-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding-top: 4px;
  }
  .cs-field {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .cs-sub {
    border-top: 1px solid var(--separator);
    padding-top: 6px;
  }
  .cs-sub summary {
    cursor: pointer;
    font-size: 11px;
    font-weight: 700;
    padding: 2px 0;
    color: var(--text-secondary);
  }
  .cs-details-body {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-top: 6px;
  }
  .cs-note {
    font-size: 10.5px;
  }
</style>
