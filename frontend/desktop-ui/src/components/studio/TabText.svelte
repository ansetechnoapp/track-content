<script lang="ts">
  import { studio } from '../../lib/studio.svelte';
  import type { TextPreset } from '../../lib/types';

  interface PresetSpec {
    kind: string;
    title: string;
    sample: string;
    subtitle: string;
  }

  const PRESET_SPECS: PresetSpec[] = [
    { kind: 'main_title', title: 'Titre principal', sample: 'TITRE', subtitle: '88 px · contour + ombre' },
    { kind: 'subtitle', title: 'Sous-titre bas', sample: 'Sous-titre', subtitle: '46 px · bandeau bas' },
    { kind: 'accent_badge', title: 'Badge accent', sample: 'POINT CLÉ', subtitle: '50 px · pilule accent' },
    { kind: 'framed_callout', title: 'Carton encadré', sample: 'À retenir', subtitle: '54 px · cadre accent' },
    { kind: 'highlight_yellow', title: 'Surligné impact', sample: 'MOT CLÉ', subtitle: '68 px · contour épais' },
  ];

  let search = $state('');

  const presets = $derived(studio.data?.textPresets ?? []);
  const comp = $derived(studio.activeComp);
  const canAddText = $derived(Boolean(comp));
  const disabledTooltip = $derived(
    comp ? 'Aucune piste texte libre et la limite de pistes du montage est atteinte.' : 'Aucun montage actif.',
  );

  const styleSpecs = $derived.by(() => {
    const query = search.trim().toLowerCase();
    const specs = PRESET_SPECS.map((spec) => ({
      spec,
      preset: presets.find((preset) => preset.kind === spec.kind) ?? null,
    }));
    if (!query) return specs;
    return specs.filter(
      ({ spec }) =>
        spec.title.toLowerCase().includes(query) ||
        spec.subtitle.toLowerCase().includes(query) ||
        spec.sample.toLowerCase().includes(query),
    );
  });

  const textClipCount = $derived(comp?.text_clips.length ?? 0);
  const selectionIsText = $derived(
    Boolean(studio.selectedClipId) &&
      Boolean(comp?.text_clips.some((clip) => clip.clip_id === studio.selectedClipId)),
  );

  function thumbnailStyle(preset: TextPreset | null): string {
    if (!preset) return '';
    const parts: string[] = [];
    if (preset.colorHex) parts.push(`color:${preset.colorHex}`);
    if (preset.bgHex) parts.push(`background:${preset.bgHex}`);
    else parts.push('background:#0a0d10');
    if (preset.borderHex) parts.push(`border:1.5px solid ${preset.borderHex}`);
    if (preset.pill) parts.push('border-radius:99px');
    if (preset.outlineHex) parts.push(`text-shadow:0 1px 4px ${preset.outlineHex}`);
    return parts.join(';');
  }

  function startDrag(event: DragEvent, kind: string): void {
    if (!event.dataTransfer) return;
    event.dataTransfer.effectAllowed = 'copy';
    event.dataTransfer.setData('application/x-tc-text-preset', kind);
  }

  function insertPreset(kind: string): void {
    if (!canAddText) return;
    void studio.addTextPreset(kind);
  }
</script>

<div class="text-tab-wrap">
  <div>
    <div class="text-tab-title">Texte</div>
    <div class="text-tab-sub">Titres, textes simples et styles rapides à poser sur la timeline.</div>
  </div>

  <input
    class="text-input"
    style="height:26px;"
    placeholder="Filtrer un style de texte…"
    bind:value={search}
  />

  <div class="flat-section-title">Ajouter du texte</div>
  <div class="text-tile-grid">
    <button
      class="text-tile default"
      class:disabled={!canAddText}
      title={canAddText
        ? 'Clique pour poser ce texte à la tête de lecture · glisse la vignette sur une piste'
        : disabledTooltip}
      draggable={canAddText}
      ondragstart={(e) => startDrag(e, 'default')}
      onclick={() => insertPreset('default')}
    >
      <div class="text-thumb" style="background:#10131a;">
        <span class="text-thumb-sample default-sample">T</span>
      </div>
      <span class="text-tile-label">Texte par défaut</span>
    </button>
  </div>

  <div class="flat-section-title">Styles &amp; modèles de texte</div>
  {#if styleSpecs.length === 0}
    <div class="muted" style="font-size:11px;">
      Aucun style ne correspond à « {search.trim()} ».
    </div>
  {:else}
    <div class="text-tile-grid">
      {#each styleSpecs as { spec, preset } (spec.kind)}
        <button
          class="text-tile"
          class:disabled={!canAddText}
          title={canAddText
            ? 'Clique pour poser ce texte à la tête de lecture · glisse la vignette sur une piste'
            : disabledTooltip}
          draggable={canAddText}
          ondragstart={(e) => startDrag(e, spec.kind)}
          onclick={() => insertPreset(spec.kind)}
        >
          <div class="text-thumb" style={thumbnailStyle(preset)}>
            <span class="text-thumb-sample">{spec.sample}</span>
          </div>
          <span class="text-tile-label">{spec.title}</span>
          <span class="text-tile-sub">{spec.subtitle}</span>
        </button>
      {/each}
    </div>
  {/if}

  <div class="muted" style="font-size:11px;">
    {comp ? `${textClipCount} clip(s) de texte dans le montage actif.` : 'Aucun montage actif.'}
  </div>

  <div class="muted" style="font-size:11px;">
    {selectionIsText
      ? 'Contenu, style et animation du clip sélectionné se règlent dans l’Inspecteur.'
      : 'Sélectionne un clip texte pour l’éditer dans l’Inspecteur.'}
  </div>
</div>

<style>
  .text-tab-wrap { display: flex; flex-direction: column; gap: 8px; }
  .text-tab-title { font-size: 12.5px; font-weight: 700; color: var(--text-primary); }
  .text-tab-sub { font-size: 11px; color: var(--text-muted); margin-top: 2px; }
  .text-tile-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(96px, 1fr)); gap: 8px; }
  .text-tile {
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding: 6px;
    border: none;
    border-radius: 8px;
    background: var(--bg-panel-raised, var(--bg-surface));
    cursor: grab;
    text-align: left;
  }
  .text-tile:hover:not(.disabled) { outline: 1px solid var(--accent); }
  .text-tile.disabled { cursor: not-allowed; opacity: 0.55; }
  .text-thumb {
    display: flex;
    align-items: center;
    justify-content: center;
    height: 52px;
    border-radius: 5px;
    border: 1px solid var(--separator);
    overflow: hidden;
    padding: 2px 4px;
  }
  .text-thumb-sample {
    font-size: 11px;
    font-weight: 700;
    text-align: center;
    line-height: 1.1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 100%;
  }
  .default-sample { font-size: 26px; color: var(--text-primary); }
  .text-tile-label { font-size: 11px; font-weight: 600; color: var(--text-primary); }
  .text-tile-sub { font-size: 10px; color: var(--text-muted); }
</style>
