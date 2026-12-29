<script lang="ts">
  import {
    visionMissions,
    type VisionMissionRecord,
    type VisionReportSection,
  } from '../../lib/visionMissions.svelte';

  let { mission, report }: { mission: VisionMissionRecord; report: Record<string, unknown> } =
    $props();

  type Row = Record<string, unknown>;

  const TABS: Array<{ id: VisionReportSection; label: string }> = [
    { id: 'summary', label: 'Résumé' },
    { id: 'hook', label: 'Hook' },
    { id: 'plans', label: 'Plans' },
    { id: 'son', label: 'Son' },
    { id: 'corrections', label: 'Corrections' },
    { id: 'surpass', label: 'Surpasser' },
  ];

  const section = $derived(String(report.section ?? 'summary') as VisionReportSection);
  const videoRef = $derived(String(report.videoRef ?? ''));
  const progress = $derived(rows(report.progress).find((row) => row.videoRef === videoRef));

  function rows(value: unknown): Row[] {
    return Array.isArray(value) ? (value as Row[]) : [];
  }

  function text(value: unknown): string {
    if (Array.isArray(value)) return value.filter(Boolean).join(' · ');
    return typeof value === 'string' || typeof value === 'number' ? String(value) : '';
  }

  function time(ms: unknown): string {
    const total = Math.max(0, Number(ms) || 0) / 1000;
    const seconds = (total % 60).toFixed(1).padStart(4, '0');
    return `${Math.floor(total / 60)}:${seconds}`;
  }

  /** Lignes « libellé : valeur », sans les champs que le rapport a laissés vides. */
  function facts(source: unknown, labels: Array<[string, string]>): Array<[string, string]> {
    const row = (source ?? {}) as Row;
    return labels
      .map(([key, label]): [string, string] => [label, text(row[key])])
      .filter(([, value]) => value !== '');
  }

  function open(next: VisionReportSection, video: string): void {
    void visionMissions.loadReportSection(mission.missionId, next, video);
  }

  const summaryFacts = $derived([
    ...facts(report.narrative, [
      ['promise', 'Promesse'],
      ['continuousSummary', 'Résumé'],
      ['acts', 'Actes'],
    ]),
    ...facts(report.retention, [
      ['openLoops', 'Boucles ouvertes'],
      ['closedLoops', 'Boucles refermées'],
      ['rehooks', 'Relances'],
      ['weakMoments', 'Moments faibles'],
    ]),
    ...facts(report.style, [
      ['fontsImpression', 'Polices'],
      ['palette', 'Palette'],
      ['density', 'Densité'],
      ['focalPointDiscipline', 'Point d’attention'],
    ]),
    ...facts(report.verticalNotes, [
      ['framingVertical', 'Cadrage vertical'],
      ['maskedSafeZones', 'Zones masquées'],
      ['firstSecondHook', 'Première seconde'],
      ['endingLoop', 'Boucle de fin'],
    ]),
    ...rows(report.unknowns).map((row): [string, string] => [
      `Non vu : ${text(row.topic)}`,
      text(row.reason),
    ]),
  ]);

  const soundFacts = $derived(
    facts(report.audio, [
      ['voicePacingNotes', 'Voix'],
      ['musicCues', 'Musique'],
      ['sfxCues', 'Effets sonores'],
    ]),
  );
</script>

{#snippet factList(items: Array<[string, string]>)}
  {#each items as [label, value], index (index)}
    <p class="vv-fact"><strong>{label}</strong> {value}</p>
  {:else}
    <p class="vv-empty">Rien dans cette section.</p>
  {/each}
{/snippet}

<div class="vv-box">
  <div class="vv-head">
    <strong>Verdict · {mission.title}</strong>
    <button type="button" class="btn xs" onclick={() => visionMissions.closeVerdict()}>Fermer</button>
  </div>

  {#if mission.videos.length > 1}
    <label class="vv-video">
      Vidéo
      <select value={videoRef} onchange={(e) => open(section, e.currentTarget.value)}>
        {#each mission.videos as video (video.videoRef)}
          <option value={video.videoRef}>{video.label}</option>
        {/each}
      </select>
    </label>
  {/if}

  <div class="vv-tabs" role="tablist" aria-label="Sections du rapport">
    {#each TABS as tab (tab.id)}
      <button
        type="button"
        role="tab"
        class="btn xs"
        class:active={section === tab.id}
        aria-selected={section === tab.id}
        onclick={() => open(tab.id, videoRef)}
      >
        {tab.label}
      </button>
    {/each}
  </div>

  <div class="vv-body" role="tabpanel" aria-busy={visionMissions.verdictLoading}>
    {#if section === 'summary'}
      {#if progress && !progress.complete}
        <p class="vv-fact warn">
          <strong>Rapport incomplet</strong> Il manque : {text(progress.missingParts)}
        </p>
      {/if}
      <p class="vv-fact">
        {text(report.shotsCount)} plan(s) · {text(report.correctionsCount)} correction(s) ·
        {text(report.surpassCount)} idée(s) pour surpasser
      </p>
      {@render factList(summaryFacts)}
    {:else if section === 'son'}
      {@render factList(soundFacts)}
    {:else if section === 'hook'}
      {#each rows(report.hookSeconds) as row, index (index)}
        <div class="vv-row">
          <span class="mono">{text(row.second)} s</span>
          <div>
            <p>{text(row.visual)}</p>
            {@render details([
              ['Texte', row.onScreenText],
              ['Voix', row.voice],
              ['Son', row.sound],
              ['Question', row.openQuestion],
            ])}
          </div>
        </div>
      {:else}
        <p class="vv-empty">Aucune seconde décrite.</p>
      {/each}
    {:else if section === 'plans'}
      {#each rows(report.shots) as row, index (index)}
        <div class="vv-row">
          <span class="mono">{time(row.startMs)}–{time(row.endMs)}</span>
          <div>
            <p>{text(row.subject)}</p>
            {@render details([
              ['Cadrage', row.framing],
              ['Caméra', row.camera],
              ['Mouvement', row.motion],
              ['Texte', row.onScreenText],
              ['Sons', row.sounds],
              ['Transition', row.transition],
              ['Rôle', row.role],
              ['À corriger', (row.finding as Row | null)?.change],
            ])}
          </div>
        </div>
      {:else}
        <p class="vv-empty">Aucun plan décrit.</p>
      {/each}
    {:else if section === 'corrections'}
      {#each rows(report.corrections) as row, index (index)}
        <div class="vv-row">
          <span class="mono" class:urgent={row.severity === 'P0'}>
            {text(row.severity)} · {time(row.startMs)}
          </span>
          <div>
            <p>{text(row.observation)}</p>
            {@render details([
              ['À faire', row.exactChange],
              ['Pourquoi', row.reason],
              ['Outil', row.tool],
              ['Critère', row.acceptance],
            ])}
          </div>
        </div>
      {:else}
        <p class="vv-empty">Aucune correction demandée.</p>
      {/each}
    {:else}
      {#each rows(report.surpassEntries) as row, index (index)}
        <div class="vv-row">
          <span class="mono">{time(Number(row.timecodeSec) * 1000)}</span>
          <div>
            <p>{text(row.mechanism)} ({text(row.sourceCreator)})</p>
            {@render details([
              ['Pourquoi ça retient', row.whyItRetains],
              ['Faiblesse', row.weaknessToBeat],
              ['Notre version', row.ourUpgrade],
              ['Outil', row.localTool],
              ['Critère', row.acceptance],
            ])}
          </div>
        </div>
      {:else}
        <p class="vv-empty">Aucune idée relevée.</p>
      {/each}
    {/if}
  </div>
</div>

{#snippet details(items: Array<[string, unknown]>)}
  {@const shown = items.filter(([, value]) => text(value) !== '')}
  {#if shown.length > 0}
    <p class="vv-details">
      {#each shown as [label, value], index (label)}
        {index > 0 ? ' · ' : ''}<strong>{label} :</strong> {text(value)}
      {/each}
    </p>
  {/if}
{/snippet}

<style>
  .vv-box {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    background: var(--bg-app);
    border: 1px solid var(--separator);
    font-size: 11.5px;
    color: var(--text-secondary);
  }
  .vv-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    color: var(--text-primary);
  }
  .vv-video {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .vv-video select {
    flex: 1;
    min-width: 0;
    padding: 4px 8px;
    border: 1px solid var(--separator);
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    color: var(--text-primary);
    font: inherit;
  }
  .vv-tabs {
    display: flex;
    gap: 4px;
    flex-wrap: wrap;
  }
  .vv-tabs .active {
    background: var(--accent-soft);
    color: var(--accent);
    font-weight: 600;
  }
  .vv-body {
    display: flex;
    flex-direction: column;
    gap: 6px;
    max-height: 320px;
    overflow: auto;
  }
  .vv-body p {
    margin: 0;
    line-height: 1.45;
  }
  .vv-body[aria-busy='true'] {
    opacity: 0.6;
  }
  .vv-fact strong {
    display: block;
    color: var(--text-primary);
  }
  .vv-fact.warn,
  .vv-row .urgent {
    color: var(--warning);
  }
  .vv-row {
    display: grid;
    grid-template-columns: 92px 1fr;
    gap: 8px;
    padding-bottom: 6px;
    border-bottom: 1px solid var(--separator);
    overflow-wrap: anywhere;
  }
  .vv-row > div > p:first-child {
    color: var(--text-primary);
  }
  .vv-details,
  .vv-empty {
    color: var(--text-muted);
  }
</style>
