<script lang="ts">
  import { textAudio } from '../../../lib/textAudio.svelte';
  import {
    CREATIVE_COST_PROFILE_LABELS,
    RENDER_ENGINE_LABELS,
  } from '../../../lib/catalog';

  const catalog = $derived(textAudio.catalog);
  const creative = $derived(textAudio.textAudio?.creative ?? {});
  const packs = $derived(catalog?.catalog?.packs ?? []);
  const demos = $derived(catalog?.catalog?.demos ?? []);
  const directions = $derived(catalog?.catalog?.directions ?? []);
  const engines = $derived(catalog?.engines ?? []);
  const costProfiles = $derived(catalog?.costProfiles ?? []);
  const currentEngine = $derived(textAudio.state?.renderEngine ?? 'pixi_webcodecs');

  const activePack = $derived(packs.find((pack) => pack.pack_id === creative.pack_id) ?? null);
  const activeDirection = $derived(
    directions.find((direction) => direction.direction_id === activePack?.direction_id) ?? null,
  );
  const engineLocked = $derived(textAudio.busy);

  let costProfile = $state(creative.cost_profile ?? 'balanced');
  let intention = $state(creative.intention ?? '');
  let constraints = $state((creative.constraints ?? []).join(', '));

  $effect(() => {
    costProfile = creative.cost_profile ?? 'balanced';
    intention = creative.intention ?? '';
    constraints = (creative.constraints ?? []).join(', ');
  });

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

  function elementsFor(keywords: string[]): Array<{ label: string; note: string; kind: string }> {
    const elements = activePack?.elements ?? [];
    if (keywords.length === 0) return elements;
    return elements.filter((element) =>
      keywords.some((keyword) => element.kind.toLowerCase().includes(keyword)),
    );
  }
</script>

<div class="cs-wrap">
  <div class="cs-row">
    <button class="btn sm" onclick={() => void textAudio.refresh()}>
      Rafraîchir les propositions
    </button>
    <span class="cs-badge" class:on={catalog?.proposalsAvailable}>
      {catalog?.proposalsAvailable ? 'Partitions disponibles' : 'Partitions non raccordées'}
    </span>
  </div>
  {#if catalog?.proposalsNotice}
    <div class="cs-note muted">{catalog.proposalsNotice}</div>
  {/if}

  <label class="cs-field">
    <span>Profils de coût des aperçus</span>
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

  <details class="cs-sub" open>
    <summary>Direction et intention</summary>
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
    <div class="cs-block">
      <strong>Exemples et références</strong>
      {#each demos as demo (demo.demo_id)}
        <div class="cs-line">
          <span>{demo.title}</span>
          <span class="mono">{demo.synthetic ? 'démo synthétique' : 'référence'}</span>
        </div>
      {/each}
      {#if demos.length === 0}
        <div class="cs-note muted">Aucune démo dans le catalogue.</div>
      {/if}
    </div>
  </details>

  <details class="cs-sub">
    <summary>Typographie et hiérarchie</summary>
    {#if elementsFor(['typo', 'text']).length > 0}
      {#each elementsFor(['typo', 'text']) as element, index (index)}
        <div class="cs-line"><span>{element.label}</span><span class="muted">{element.note}</span></div>
      {/each}
    {:else}
      <div class="cs-note muted">Piloté par la partition créative active du pack.</div>
    {/if}
  </details>

  <details class="cs-sub">
    <summary>Apparition, sortie et transitions</summary>
    {#if elementsFor(['transition', 'in', 'out', 'reveal']).length > 0}
      {#each elementsFor(['transition', 'in', 'out', 'reveal']) as element, index (index)}
        <div class="cs-line"><span>{element.label}</span><span class="muted">{element.note}</span></div>
      {/each}
    {:else}
      <div class="cs-note muted">Piloté par la partition créative active du pack.</div>
    {/if}
  </details>

  <details class="cs-sub">
    <summary>Cadres, badges et checklists</summary>
    {#if elementsFor(['badge', 'frame', 'checklist', 'card']).length > 0}
      {#each elementsFor(['badge', 'frame', 'checklist', 'card']) as element, index (index)}
        <div class="cs-line"><span>{element.label}</span><span class="muted">{element.note}</span></div>
      {/each}
    {:else}
      <div class="cs-note muted">Piloté par la partition créative active du pack.</div>
    {/if}
  </details>

  <details class="cs-sub">
    <summary>Texte 2D et profondeur typographique</summary>
    {#if elementsFor(['2d', 'depth', 'layer']).length > 0}
      {#each elementsFor(['2d', 'depth', 'layer']) as element, index (index)}
        <div class="cs-line"><span>{element.label}</span><span class="muted">{element.note}</span></div>
      {/each}
    {:else}
      <div class="cs-note muted">Piloté par la partition créative active du pack.</div>
    {/if}
  </details>

  <details class="cs-sub">
    <summary>Motion design et composants HyperFrames</summary>
    <label class="cs-field">
      <span>Moteur de rendu</span>
      <select
        class="text-input"
        value={currentEngine}
        disabled={engineLocked}
        onchange={(event) => void textAudio.setRenderEngine(event.currentTarget.value)}
      >
        {#each engines as engine (engine.id)}
          <option value={engine.id} disabled={!engine.previewAvailable}>
            {RENDER_ENGINE_LABELS[engine.id as 'pixi_webcodecs' | 'hyperframes'] ?? engine.label}
            {engine.previewAvailable ? '' : ' · aperçu non branché'}
          </option>
        {/each}
      </select>
    </label>
    {#each engines as engine (engine.id)}
      <div class="cs-line">
        <span>{engine.label}</span>
        <span class="muted">
          {engine.previewAvailable ? 'aperçu actif' : 'aperçu indisponible'} · {engine.maxMotionElements} éléments max
        </span>
      </div>
    {/each}
  </details>
</div>

<style>
  .cs-wrap {
    display: flex;
    flex-direction: column;
    gap: 8px;
    font-size: 11.5px;
  }
  .cs-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .cs-badge {
    font-size: 10px;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    padding: 2px 7px;
    border-radius: 999px;
    border: 1px solid var(--border-subtle, rgba(255, 255, 255, 0.16));
    color: var(--text-secondary);
  }
  .cs-badge.on {
    color: var(--accent, #6aa8ff);
    border-color: var(--accent, #6aa8ff);
  }
  .cs-field {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .cs-sub {
    border-top: 1px solid var(--border-subtle, rgba(255, 255, 255, 0.08));
    padding-top: 6px;
  }
  .cs-sub summary {
    cursor: pointer;
    font-size: 11px;
    font-weight: 700;
    padding: 2px 0;
  }
  .cs-block {
    display: flex;
    flex-direction: column;
    gap: 3px;
    margin-top: 4px;
  }
  .cs-line {
    display: flex;
    justify-content: space-between;
    gap: 8px;
    font-size: 11px;
  }
  .cs-note {
    font-size: 10.5px;
  }
</style>
