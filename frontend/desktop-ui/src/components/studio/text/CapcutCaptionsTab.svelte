<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from '../../../lib/state.svelte';
  import { textAudio } from '../../../lib/textAudio.svelte';

  const status = $derived(textAudio.capcut);
  const linked = $derived(Boolean(status?.linkedDraftId && status.available));
  const segments = $derived(status?.segments ?? []);
  const coveredSeconds = $derived(
    segments.reduce((max, segment) => Math.max(max, segment.startSeconds + segment.durationSeconds), 0),
  );

  const CAPTION_STYLE_CARDS = [
    { id: 'clean', name: 'Blanc net', sample: 'Mot clé', fg: '#f8fafc', bg: '#14161b', outline: 'none' },
    { id: 'punch', name: 'Jaune contour', sample: 'IMPACT', fg: '#ffe42d', bg: '#14161b', outline: '0 2px 6px rgba(0,0,0,0.85)' },
    { id: 'pill', name: 'Cartouche', sample: 'Focus 01', fg: '#0c0d10', bg: '#f5d420', outline: 'none' },
  ] as const;

  let selectedStyleId = $state<string>('clean');

  onMount(() => {
    void textAudio.refreshCapcut();
  });

  function formatTime(seconds: number): string {
    const centi = Math.round(Math.max(0, seconds) * 100);
    const minutes = Math.floor(centi / 6000);
    const secs = Math.floor((centi % 6000) / 100);
    return `${String(minutes).padStart(2, '0')}:${String(secs).padStart(2, '0')}.${String(centi % 100).padStart(2, '0')}`;
  }

  function plural(n: number, singular: string, pluralForm = `${singular}s`): string {
    return `${n} ${n <= 1 ? singular : pluralForm}`;
  }

  function blocked(action: string): void {
    app.notify('info', `« ${action} » est piloté par le runtime d’agents : ${status?.notice ?? 'liaison CapCut requise.'}`);
  }
</script>

<div class="cap-wrap">
  <div class="cap-head">
    <div>
      <div class="panel-eyebrow">Sous-titres &amp; Légendes (CapCut)</div>
      <p class="cap-lead muted">
        Précontrôle, conversion sécurisée et import direct comme clips de texte éditables.
      </p>
    </div>
    <button type="button" class="btn xs" onclick={() => void textAudio.refreshCapcut()}>
      Actualiser
    </button>
  </div>

  <div class="cap-card">
    <div class="cap-card-head">
      <strong>Styles de légendes</strong>
      <button type="button" class="btn xs" onclick={() => blocked('Templates et transitions CapCut')}>
        Templates CapCut…
      </button>
    </div>
    <div class="cap-styles-grid">
      {#each CAPTION_STYLE_CARDS as preset (preset.id)}
        <button
          type="button"
          class="cap-style-tile"
          class:active={selectedStyleId === preset.id}
          onclick={() => {
            selectedStyleId = preset.id;
            app.notify('info', `Style sélectionné : ${preset.name}`);
          }}
        >
          <span
            class="cap-style-preview"
            style="color:{preset.fg}; background:{preset.bg}; text-shadow:{preset.outline};"
          >
            {preset.sample}
          </span>
          <span class="cap-style-label">{preset.name}</span>
        </button>
      {/each}
    </div>
  </div>

  <div class="cap-card">
    <div class="cap-card-head">
      <strong>Projet CapCut lié</strong>
      <span class="badge" class:success={linked} class:warn={!linked}>
        {linked ? 'Lié' : 'Non lié'}
      </span>
    </div>
    <div class="cap-kv-grid">
      <span class="muted">Projet Studio</span>
      <span class="cap-val">{app.activeProject.title || '—'}</span>
      <span class="muted">Titre CapCut</span>
      <span class="cap-val">{status?.linkedCapcutTitle ?? '—'}</span>
      <span class="muted">Identifiant</span>
      <span class="cap-val mono">{status?.linkedDraftId ?? '—'}</span>
    </div>
    {#if !linked}
      <div class="cap-warn">La liaison CapCut exacte et un titre identique sont requis pour la migration.</div>
    {/if}
  </div>

  <div class="cap-actions">
    <button type="button" class="btn sm" disabled={!linked} onclick={() => blocked('Actualiser le précontrôle')}>
      Précontrôle
    </button>
    <button
      type="button"
      class="btn sm primary"
      disabled={!linked}
      title="Précontrôle, conversion sécurisée, puis import dans une piste texte dédiée."
      onclick={() => blocked('Migration complète')}
    >
      Migration complète
    </button>
  </div>

  {#if textAudio.capcutLoading}
    <div class="cap-line muted">Lecture du statut CapCut…</div>
  {:else if status}
    <div class="cap-card">
      <div class="cap-card-head">
        <strong>Segments détectés</strong>
        <span class="mono muted">{plural(segments.length, 'légende')} · {coveredSeconds.toFixed(2)} s</span>
      </div>
      {#if segments.length === 0}
        <div class="cap-line muted">Aucun segment texte dans la composition active.</div>
      {:else}
        <div class="cap-segments">
          {#each segments as segment, index (segment.clipId)}
            <div class="cap-segment">
              <span class="mono cap-seg-tc">
                {String(index + 1).padStart(2, '0')} · {formatTime(segment.startSeconds)}
              </span>
              <span class="cap-seg-txt">{segment.text}</span>
              <span class="mono muted cap-seg-dur">{segment.durationSeconds.toFixed(1)}s</span>
            </div>
          {/each}
        </div>
      {/if}
      <div class="cap-actions">
        <button type="button" class="btn xs" disabled={!linked || segments.length === 0} onclick={() => blocked('Importer dans la timeline')}>
          Importer
        </button>
        <button type="button" class="btn xs" disabled={!linked} onclick={() => blocked('Convertir dans CapCut')}>
          Convertir
        </button>
        <button type="button" class="btn xs" disabled={!linked} onclick={() => blocked('Confirmer la conversion CapCut')}>
          Confirmer
        </button>
      </div>
    </div>

    {#if status.notice}
      <div class="cap-notice">{status.notice}</div>
    {/if}

    <details class="cap-details">
      <summary>Détails techniques du précontrôle (JSON)</summary>
      <pre class="mono cap-json">{JSON.stringify(status, null, 2)}</pre>
    </details>
  {:else}
    <div class="cap-line muted">
      Actualise le statut pour détecter les légendes CapCut, leurs timecodes et les pistes converties.
    </div>
  {/if}
</div>

<style>
  .cap-wrap {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px;
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }
  .cap-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 8px;
  }
  .cap-lead {
    margin: 2px 0 0;
    font-size: 11px;
    line-height: 1.35;
  }
  .cap-card {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 9px 10px;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-capsule);
    background: var(--bg-surface);
  }
  .cap-card-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    font-size: 11.5px;
  }
  .cap-styles-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 6px;
  }
  .cap-style-tile {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 5px;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    background: var(--bg-panel);
    color: var(--text-primary);
    cursor: pointer;
    text-align: center;
  }
  .cap-style-tile:hover {
    border-color: var(--border-strong);
  }
  .cap-style-tile.active {
    border-color: var(--accent);
    box-shadow: inset 0 0 0 1px var(--accent-stroke);
  }
  .cap-style-preview {
    height: 30px;
    border-radius: 4px;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 11px;
    font-weight: 800;
    letter-spacing: 0.02em;
  }
  .cap-style-label {
    font-size: 10px;
    color: var(--text-secondary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .cap-kv-grid {
    display: grid;
    grid-template-columns: 88px minmax(0, 1fr);
    gap: 3px 8px;
    font-size: 11px;
  }
  .cap-val {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .cap-line {
    font-size: 11.5px;
  }
  .cap-warn {
    color: var(--warning);
    font-size: 11px;
    line-height: 1.35;
  }
  .cap-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .cap-segments {
    display: flex;
    flex-direction: column;
    gap: 4px;
    max-height: 210px;
    overflow: auto;
  }
  .cap-segment {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 11px;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    background: var(--bg-panel);
    padding: 4px 7px;
  }
  .cap-seg-tc {
    color: var(--accent);
    font-size: 10px;
    flex-shrink: 0;
  }
  .cap-seg-txt {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .cap-seg-dur {
    font-size: 10px;
    flex-shrink: 0;
  }
  .cap-details {
    font-size: 11px;
    color: var(--text-muted);
    border-top: 1px solid var(--separator);
    padding-top: 6px;
  }
  .cap-details summary {
    cursor: pointer;
    user-select: none;
  }
  .cap-json {
    max-height: 180px;
    overflow: auto;
    margin: 6px 0 0;
    padding: 8px;
    border-radius: var(--radius-sm);
    background: var(--bg-code);
    font-size: 10.5px;
    white-space: pre-wrap;
  }
  .cap-notice {
    font-size: 11px;
    color: var(--text-secondary);
    border-left: 2px solid var(--accent);
    padding: 4px 8px;
    background: var(--bg-surface);
    border-radius: 0 var(--radius-sm) var(--radius-sm) 0;
  }
</style>
