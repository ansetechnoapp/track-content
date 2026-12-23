<script lang="ts">
  import { studio } from '../../../lib/studio.svelte';
  import {
    motionCraftLive,
    type LiveElementOverride,
  } from '../../../lib/studio/motionCraftLive.svelte';

  let {
    selectedTrackLocked = false,
  }: {
    selectedTrackLocked?: boolean;
  } = $props();

  const layer = $derived(motionCraftLive.selectedLayer);
  const ov = $derived<LiveElementOverride>(layer?.override ?? {});
  const baseStyle = $derived(layer?.computedStyle);
  const clipDur = $derived(Math.max(0.8, motionCraftLive.durationSec));
  const localTimeSec = $derived.by(() => {
    const cid = motionCraftLive.clipId;
    const ref = cid ? studio.allClips.find((c) => c.clipId === cid) : null;
    return ref ? Math.max(0, (studio.playheadUs - ref.startUs) / 1_000_000) : 0;
  });

  const displayColor = $derived(
    typeof ov.color === 'string' && ov.color.startsWith('#')
      ? ov.color
      : baseStyle?.color && baseStyle.color.startsWith('#')
        ? baseStyle.color
        : '#F8FAFC',
  );
  const displayBgColor = $derived(
    typeof ov.bgColor === 'string' && ov.bgColor.startsWith('#')
      ? ov.bgColor
      : baseStyle?.bgColor && baseStyle.bgColor.startsWith('#')
        ? baseStyle.bgColor
        : '#1A1E29',
  );
  const displayFontSize = $derived(
    typeof ov.fontSizePx === 'number' ? ov.fontSizePx : (baseStyle?.fontSizePx ?? 36),
  );
  const displayRadius = $derived(
    typeof ov.borderRadiusPx === 'number' ? ov.borderRadiusPx : (baseStyle?.borderRadiusPx ?? 0),
  );
  const displayAlign = $derived(ov.textAlign ?? baseStyle?.textAlign ?? 'center');
  const displayOpacityPct = $derived(
    Math.round((typeof ov.opacity === 'number' ? ov.opacity : (baseStyle?.opacity ?? 1)) * 100),
  );
  const canEditTextInline = $derived(
    Boolean(
      layer &&
        layer.kind !== 'image' &&
        layer.kind !== 'arrow' &&
        (layer.isAdded || layer.textPath || layer.numPath || motionCraftLive.component === 'custom_html'),
    ),
  );

  let newImagePath = $state('');

  function patch(p: Partial<LiveElementOverride>): void {
    if (!layer || selectedTrackLocked || layer.locked) return;
    motionCraftLive.patchElementOverride(layer.id, p);
  }
</script>

<div class="ls-el-insp">
  <div class="ls-add-row">
    <button type="button" class="btn xs" disabled={selectedTrackLocked} onclick={() => motionCraftLive.addElement('text')}>
      + Texte
    </button>
    <button type="button" class="btn xs" disabled={selectedTrackLocked} onclick={() => motionCraftLive.addElement('badge')}>
      + Badge
    </button>
    <button type="button" class="btn xs" disabled={selectedTrackLocked} onclick={() => motionCraftLive.addElement('arrow')}>
      + Flèche
    </button>
    {#if motionCraftLive.canUndo || motionCraftLive.canRedo}
      <button type="button" class="btn xs" disabled={!motionCraftLive.canUndo} onclick={() => motionCraftLive.undo(localTimeSec)} title="Annuler (Ctrl+Z)">
        ↶
      </button>
      <button type="button" class="btn xs" disabled={!motionCraftLive.canRedo} onclick={() => motionCraftLive.redo(localTimeSec)} title="Rétablir (Ctrl+Y)">
        ↷
      </button>
    {/if}
  </div>

  {#if !layer}
    <div class="insp-hint">
      Clique sur n’importe quel titre, carte, barre ou médaillon dans le lecteur pour l’éditer en direct (8 poignées, rotation, couleurs, police, timing).
    </div>
    {#if motionCraftLive.layers.length > 0}
      <div class="flat-section-title">Éléments de la scène ({motionCraftLive.layers.length})</div>
      <div class="ls-quick-list">
        {#each motionCraftLive.layers as item (item.id)}
          <button
            type="button"
            class="ls-quick-item"
            class:is-hidden={item.hidden}
            onclick={() => motionCraftLive.selectElement(item.id)}
          >
            <span class="ls-quick-name">{item.label}</span>
            <span class="ls-quick-kind">{item.kind}</span>
          </button>
        {/each}
      </div>
    {/if}
  {:else}
    <div class="ls-el-head">
      <div class="ls-el-title-wrap">
        <span class="ls-el-name">{layer.label}</span>
        <span class="badge">{layer.kind}</span>
      </div>
      <div class="ls-el-tools">
        <button
          type="button"
          class="btn xs"
          title={layer.hidden ? 'Afficher' : 'Masquer'}
          onclick={() => motionCraftLive.removeOrHideElement(layer.id)}
        >
          {layer.hidden ? 'Aff.' : 'Masq.'}
        </button>
        <button
          type="button"
          class="btn xs"
          title={layer.locked ? 'Déverrouiller' : 'Verrouiller'}
          onclick={() => motionCraftLive.toggleLayerLocked(layer.id)}
        >
          {layer.locked ? 'Déver.' : 'Verr.'}
        </button>
        <button
          type="button"
          class="btn xs"
          title="Dupliquer"
          onclick={() => motionCraftLive.duplicateElement(layer.id)}
        >
          Dup.
        </button>
      </div>
    </div>

    {#if canEditTextInline}
      <div class="flat-section-title">Contenu</div>
      <textarea
        class="text-area"
        rows="2"
        value={String(ov.text ?? layer.text ?? '')}
        onchange={(e) => motionCraftLive.updateLayerContent(layer, e.currentTarget.value, localTimeSec)}
        disabled={selectedTrackLocked || layer.locked}
      ></textarea>
    {/if}

    <div class="flat-section-title">Position &amp; Transformation</div>
    <div class="ls-grid2">
      <label class="ls-field">
        <span>Décalage X (px)</span>
        <input class="text-input mono" type="number" step="4" value={Number(ov.dx ?? 0)} oninput={(e) => patch({ dx: Number(e.currentTarget.value) })} disabled={selectedTrackLocked || layer.locked} />
      </label>
      <label class="ls-field">
        <span>Décalage Y (px)</span>
        <input class="text-input mono" type="number" step="4" value={Number(ov.dy ?? 0)} oninput={(e) => patch({ dy: Number(e.currentTarget.value) })} disabled={selectedTrackLocked || layer.locked} />
      </label>
      <label class="ls-field">
        <span>Échelle X (%)</span>
        <input class="text-input mono" type="number" min="20" max="300" step="5" value={Math.round(Number(ov.scaleX ?? ov.scale ?? 1) * 100)} oninput={(e) => patch({ scaleX: Math.max(0.2, Number(e.currentTarget.value) / 100) })} disabled={selectedTrackLocked || layer.locked} />
      </label>
      <label class="ls-field">
        <span>Échelle Y (%)</span>
        <input class="text-input mono" type="number" min="20" max="300" step="5" value={Math.round(Number(ov.scaleY ?? ov.scale ?? 1) * 100)} oninput={(e) => patch({ scaleY: Math.max(0.2, Number(e.currentTarget.value) / 100) })} disabled={selectedTrackLocked || layer.locked} />
      </label>
      <label class="ls-field">
        <span>Rotation (°)</span>
        <input class="text-input mono" type="number" min="-180" max="180" step="1" value={Number(ov.rotationDeg ?? 0)} oninput={(e) => patch({ rotationDeg: Number(e.currentTarget.value) })} disabled={selectedTrackLocked || layer.locked} />
      </label>
      <label class="ls-field">
        <span>Opacité (%)</span>
        <input class="text-input mono" type="number" min="0" max="100" step="5" value={displayOpacityPct} oninput={(e) => patch({ opacity: Math.max(0, Math.min(1, Number(e.currentTarget.value) / 100)) })} disabled={selectedTrackLocked || layer.locked} />
      </label>
    </div>

    <div class="flat-section-title">Style &amp; Typographie</div>
    <div class="flat-row">
      <span class="k">Couleur texte</span>
      <input type="color" value={displayColor} oninput={(e) => patch({ color: e.currentTarget.value })} disabled={selectedTrackLocked || layer.locked} />
    </div>
    <div class="flat-row">
      <span class="k">Couleur fond</span>
      <div class="ls-inline">
        <input type="color" value={displayBgColor} oninput={(e) => patch({ bgColor: e.currentTarget.value })} disabled={selectedTrackLocked || layer.locked} />
        <button type="button" class="btn xs" onclick={() => patch({ bgColor: 'transparent' })} disabled={selectedTrackLocked || layer.locked}>Aucun</button>
      </div>
    </div>
    <div class="ls-grid2">
      <label class="ls-field">
        <span>Police (px)</span>
        <input class="text-input mono" type="number" min="10" max="240" step="2" value={displayFontSize} oninput={(e) => patch({ fontSizePx: Number(e.currentTarget.value) })} disabled={selectedTrackLocked || layer.locked} />
      </label>
      <label class="ls-field">
        <span>Arrondi (px)</span>
        <input class="text-input mono" type="number" min="0" max="120" step="2" value={displayRadius} oninput={(e) => patch({ borderRadiusPx: Number(e.currentTarget.value) })} disabled={selectedTrackLocked || layer.locked} />
      </label>
    </div>
    <div class="flat-row">
      <span class="k">Alignement</span>
      <div class="ls-inline">
        <button type="button" class="btn xs" class:primary={displayAlign === 'left'} onclick={() => patch({ textAlign: 'left' })}>G</button>
        <button type="button" class="btn xs" class:primary={displayAlign === 'center'} onclick={() => patch({ textAlign: 'center' })}>C</button>
        <button type="button" class="btn xs" class:primary={displayAlign === 'right'} onclick={() => patch({ textAlign: 'right' })}>D</button>
      </div>
    </div>

    {#if layer.kind === 'image'}
      <div class="flat-row">
        <span class="k">Image</span>
        <input class="text-input mono" placeholder="Chemin PNG/JPG" value={String(ov.imagePath ?? '')} onchange={(e) => patch({ imagePath: e.currentTarget.value.trim() })} disabled={selectedTrackLocked || layer.locked} />
      </div>
    {/if}

    <div class="flat-section-title">Timing &amp; Animation</div>
    <div class="ls-grid2">
      <label class="ls-field">
        <span>Début (s)</span>
        <input class="text-input mono" type="number" min="0" max={clipDur} step="0.05" value={Number(layer.startSec.toFixed(2))} oninput={(e) => patch({ startSec: Math.max(0, Math.min(clipDur - 0.15, Number(e.currentTarget.value))) })} disabled={selectedTrackLocked || layer.locked} />
      </label>
      <label class="ls-field">
        <span>Durée (s)</span>
        <input class="text-input mono" type="number" min="0.15" max={clipDur} step="0.05" value={Number(layer.durationSec.toFixed(2))} oninput={(e) => patch({ durationSec: Math.max(0.15, Number(e.currentTarget.value)) })} disabled={selectedTrackLocked || layer.locked} />
      </label>
    </div>
    <div class="flat-row">
      <span class="k">Entrée</span>
      <select class="text-select" style="height:24px;" value={String(ov.enterPreset ?? 'none')} onchange={(e) => patch({ enterPreset: e.currentTarget.value })} disabled={selectedTrackLocked || layer.locked}>
        <option value="none">Native</option>
        <option value="fade">Fondu</option>
        <option value="slide_up">Glissement haut</option>
        <option value="pop">Pop</option>
        <option value="spring">Ressort</option>
      </select>
    </div>
    <div class="flat-row">
      <span class="k">Sortie</span>
      <select class="text-select" style="height:24px;" value={String(ov.exitPreset ?? 'none')} onchange={(e) => patch({ exitPreset: e.currentTarget.value })} disabled={selectedTrackLocked || layer.locked}>
        <option value="none">Aucune</option>
        <option value="fade">Fondu</option>
        <option value="slide_down">Glissement bas</option>
        <option value="pop">Pop</option>
      </select>
    </div>

    <div class="ls-foot-actions">
      <button type="button" class="btn xs" onclick={() => motionCraftLive.reorderLayerZ(layer.id, 1)}>Avancer</button>
      <button type="button" class="btn xs" onclick={() => motionCraftLive.reorderLayerZ(layer.id, -1)}>Reculer</button>
      {#if !layer.isAdded}
        <button type="button" class="btn xs" onclick={() => motionCraftLive.resetElementOverride(layer.id)}>Réinit.</button>
      {:else}
        <button type="button" class="btn xs danger" onclick={() => motionCraftLive.removeOrHideElement(layer.id)}>Supprimer</button>
      {/if}
    </div>
  {/if}

  <details class="ls-img-add">
    <summary>+ Insérer une image dans cette scène</summary>
    <div class="ls-inline" style="margin-top:4px;">
      <input class="text-input mono" placeholder="Chemin PNG/JPG" bind:value={newImagePath} disabled={selectedTrackLocked} />
      <button
        type="button"
        class="btn xs primary"
        disabled={selectedTrackLocked || !newImagePath.trim()}
        onclick={() => {
          motionCraftLive.addElement('image', { imagePath: newImagePath.trim() });
          newImagePath = '';
        }}
      >
        Ajouter
      </button>
    </div>
  </details>
</div>

<style>
  .ls-el-insp { display: flex; flex-direction: column; gap: 6px; }
  .ls-add-row { display: flex; flex-wrap: wrap; gap: 4px; padding-bottom: 4px; border-bottom: 1px solid var(--separator); }
  .ls-el-head { display: flex; align-items: center; justify-content: space-between; gap: 6px; padding: 4px 0; }
  .ls-el-title-wrap { display: flex; align-items: center; gap: 5px; min-width: 0; }
  .ls-el-name { font-size: 11.5px; font-weight: 700; color: var(--text-primary); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ls-el-tools { display: inline-flex; gap: 3px; flex-shrink: 0; }
  .ls-grid2 { display: grid; grid-template-columns: 1fr 1fr; gap: 5px; }
  .ls-field { display: flex; flex-direction: column; gap: 2px; font-size: 10px; color: var(--text-muted); }
  .ls-inline { display: inline-flex; align-items: center; gap: 4px; }
  .ls-quick-list { display: flex; flex-direction: column; gap: 3px; }
  .ls-quick-item { display: flex; align-items: center; justify-content: space-between; padding: 5px 8px; border-radius: 6px; border: 1px solid var(--separator); background: var(--bg-surface); color: var(--text-primary); font-size: 11px; cursor: pointer; text-align: left; }
  .ls-quick-item:hover { border-color: var(--accent); }
  .ls-quick-item.is-hidden { opacity: 0.45; }
  .ls-quick-name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ls-quick-kind { font-size: 9.5px; color: var(--text-muted); text-transform: uppercase; }
  .ls-foot-actions { display: flex; gap: 4px; margin-top: 4px; }
  .ls-img-add { margin-top: 6px; padding-top: 6px; border-top: 1px solid var(--separator); font-size: 11px; color: var(--text-muted); }
  .ls-img-add summary { cursor: pointer; user-select: none; }
</style>
