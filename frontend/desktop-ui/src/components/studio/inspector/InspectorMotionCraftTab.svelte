<script lang="ts">
  import { studio } from '../../../lib/studio.svelte';
  import { motionWorkspace } from '../../../lib/motionWorkspace.svelte';
  import {
    MOTION_CRAFT_COMPONENTS,
    motionCraftLive,
    type JsonObj,
  } from '../../../lib/studio/motionCraftLive.svelte';
  import LiveSceneElementInspector from './LiveSceneElementInspector.svelte';

  let {
    selectedId,
    selectedTrackLocked,
  }: {
    selectedId: string;
    selectedTrackLocked: boolean;
  } = $props();

  let subTab = $state<'element' | 'scene'>('element');
  let keepSourceOnUnpack = $state<boolean>(true);
  let advancedJson = $state<string>('{}');
  let advancedError = $state<string | null>(null);
  let showHumanSection = $state<boolean>(false);

  const selectedRef = $derived(studio.allClips.find((c) => c.clipId === selectedId) ?? null);
  const localTimeSec = $derived(
    selectedRef ? Math.max(0, (studio.playheadUs - selectedRef.startUs) / 1_000_000) : 0,
  );

  const isSynced = $derived(motionCraftLive.clipId === selectedId);
  const loading = $derived(!isSynced || motionCraftLive.loading);
  const loadError = $derived(isSynced ? motionCraftLive.loadError : null);
  const hasRecipe = $derived(isSynced ? motionCraftLive.hasRecipe : false);
  const component = $derived(motionCraftLive.component);
  const durationSec = $derived(motionCraftLive.durationSec);
  const params = $derived(motionCraftLive.params);
  const unpacking = $derived(motionCraftLive.unpacking);
  const orphanCount = $derived(
    isSynced ? Object.keys(motionCraftLive.sceneOverrides.orphanedElements ?? {}).length : 0,
  );

  $effect(() => {
    const id = selectedId;
    if (id) {
      void motionCraftLive.loadClip(id, localTimeSec);
    }
  });

  // Auto-focus l'onglet Élément dès que l'utilisateur clique un bloc dans le lecteur
  $effect(() => {
    if (motionCraftLive.selectedElementId) {
      subTab = 'element';
    }
  });

  $effect(() => {
    void motionCraftLive.paramsVersion;
    try {
      advancedJson = JSON.stringify(motionCraftLive.params, null, 2);
      advancedError = null;
    } catch {
      // ignore
    }
  });

  function cloneParams(): JsonObj {
    return JSON.parse(JSON.stringify(motionCraftLive.params)) as JsonObj;
  }

  function commitParams(next: JsonObj): void {
    motionCraftLive.setParamsFromInspector(next, localTimeSec);
  }

  function patchParam(key: string, value: unknown): void {
    const next = cloneParams();
    if (value === undefined) delete next[key];
    else next[key] = value;
    commitParams(next);
  }

  function patchArrayItem(arrayKey: string, idx: number, field: string, value: unknown): void {
    const next = cloneParams();
    const list = Array.isArray(next[arrayKey]) ? [...(next[arrayKey] as JsonObj[])] : [];
    const cur = { ...(list[idx] ?? {}) };
    cur[field] = value;
    list[idx] = cur;
    next[arrayKey] = list;
    commitParams(next);
  }

  function patchSlideRect(idx: number, coord: 'x' | 'y' | 'w' | 'h', value: number): void {
    const next = cloneParams();
    const slides = Array.isArray(next.slides) ? [...(next.slides as JsonObj[])] : [];
    const cur = { ...(slides[idx] ?? {}) };
    const rect = {
      ...((cur.targetRectPx as Record<string, number> | undefined) ?? { x: 400, y: 280, w: 200, h: 70 }),
    };
    rect[coord] = Number.isFinite(value) ? Math.max(0, Math.round(value)) : 0;
    cur.targetRectPx = rect;
    slides[idx] = cur;
    next.slides = slides;
    commitParams(next);
  }

  function patchNested(sectionKey: 'backdrop' | 'speakerOverlay', field: string, value: unknown): void {
    const next = cloneParams();
    const sec = { ...((next[sectionKey] as JsonObj | undefined) ?? {}) };
    sec[field] = value;
    next[sectionKey] = sec;
    commitParams(next);
  }

  function applyAdvancedJson(): void {
    try {
      const parsed = JSON.parse(advancedJson) as JsonObj;
      if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
        advancedError = 'Le JSON doit être un objet { ... }.';
        return;
      }
      advancedError = null;
      commitParams(parsed);
    } catch (err) {
      advancedError = err instanceof Error ? err.message : 'JSON invalide.';
    }
  }

  const backdropObj = $derived((params.backdrop as JsonObj | undefined) ?? {});
  const speakerObj = $derived((params.speakerOverlay as JsonObj | undefined) ?? {});
  const itemsList = $derived(Array.isArray(params.items) ? (params.items as JsonObj[]) : []);
  const cardsList = $derived(Array.isArray(params.cards) ? (params.cards as JsonObj[]) : []);
  const nodesList = $derived(Array.isArray(params.nodes) ? (params.nodes as JsonObj[]) : []);
  const slidesList = $derived(Array.isArray(params.slides) ? (params.slides as JsonObj[]) : []);
  const linesList = $derived(Array.isArray(params.lines) ? (params.lines as string[]) : []);
</script>

<div class="mc-insp">
  <div class="mc-head-bar">
    <div class="mc-seg">
      <button type="button" class="mc-seg-btn" class:active={subTab === 'element'} onclick={() => (subTab = 'element')}>
        Élément
      </button>
      <button type="button" class="mc-seg-btn" class:active={subTab === 'scene'} onclick={() => (subTab = 'scene')}>
        Scène
      </button>
    </div>
    {#if hasRecipe}
      <button
        type="button"
        class="btn xs primary"
        onclick={() => motionWorkspace.openLiveScene(selectedId)}
        title="Ouvrir l’atelier Scène vivante (calques + sous-timeline voix)"
      >
        ◈ Atelier
      </button>
    {/if}
  </div>

  {#if orphanCount > 0}
    <div class="mc-orphans" title="L’élément retouché n’existe plus dans la scène régénérée par l’agent.">
      <span>{orphanCount} retouche{orphanCount > 1 ? 's' : ''} humaine{orphanCount > 1 ? 's' : ''} non rattachée{orphanCount > 1 ? 's' : ''}</span>
      <button
        type="button"
        class="btn xs"
        disabled={selectedTrackLocked}
        onclick={() => motionCraftLive.clearOrphanedOverrides()}
      >Nettoyer</button>
    </div>
  {/if}

  {#if loading}
    <div class="insp-hint">Chargement de la scène vivante…</div>
  {:else if loadError}
    <div class="insp-warn">{loadError}</div>
  {:else if subTab === 'element' && hasRecipe}
    <LiveSceneElementInspector {selectedTrackLocked} />
  {:else}
    {#if !hasRecipe}
      <div class="insp-hint">
        Clip rendu avant LiveScene : choisis son gabarit et enregistre pour l’éditer à 60 fps.
      </div>
    {:else}
      <div class="mc-live-pill">
        Enregistrement auto · Rendu auto à l’export
      </div>
    {/if}

    <div class="flat-row">
      <span class="k">Composant</span>
      <select
        class="text-select"
        style="height:24px;"
        disabled={selectedTrackLocked}
        value={component}
        onchange={(e) => motionCraftLive.setComponentFromInspector(e.currentTarget.value, localTimeSec)}
      >
        {#each MOTION_CRAFT_COMPONENTS as c (c.id)}
          <option value={c.id}>{c.label}</option>
        {/each}
      </select>
    </div>

    <div class="flat-row">
      <span class="k">Durée (s)</span>
      <input
        class="text-input mono"
        style="height:24px;"
        type="number"
        min="0.8"
        max="20"
        step="0.1"
        disabled={selectedTrackLocked}
        value={Number(durationSec.toFixed(2))}
        onchange={(e) => motionCraftLive.setDurationFromInspector(Number(e.currentTarget.value))}
      />
    </div>

    <div class="flat-section-title">Contenu de la scène</div>

    {#if component === 'custom_html'}
      <div class="mc-field-col">
        <span class="k">HTML / SVG (annoter data-tc-id)</span>
        <textarea class="text-area mono" rows="6" value={String(params.html ?? '')} oninput={(e) => patchParam('html', e.currentTarget.value)} disabled={selectedTrackLocked}></textarea>
      </div>
      <div class="mc-field-col">
        <span class="k">CSS</span>
        <textarea class="text-area mono" rows="4" value={String(params.css ?? '')} oninput={(e) => patchParam('css', e.currentTarget.value)} disabled={selectedTrackLocked}></textarea>
      </div>
      <div class="mc-field-col">
        <span class="k">Script GSAP 3.14.2</span>
        <textarea class="text-area mono" rows="4" value={String(params.script ?? '')} oninput={(e) => patchParam('script', e.currentTarget.value)} disabled={selectedTrackLocked}></textarea>
      </div>

    {:else if component === 'kinetic_stat_hero'}
      <div class="flat-row"><span class="k">Sur-titre</span><input class="text-input" value={String(params.eyebrow ?? '')} oninput={(e) => patchParam('eyebrow', e.currentTarget.value)} disabled={selectedTrackLocked} /></div>
      <div class="flat-row"><span class="k">Valeur cible</span><input class="text-input mono" type="number" value={Number(params.targetValue ?? 0)} oninput={(e) => patchParam('targetValue', Number(e.currentTarget.value))} disabled={selectedTrackLocked} /></div>
      <div class="flat-row"><span class="k">Unité</span><input class="text-input" value={String(params.unitLabel ?? '')} oninput={(e) => patchParam('unitLabel', e.currentTarget.value)} disabled={selectedTrackLocked} /></div>
      <div class="flat-row"><span class="k">Date source</span><input class="text-input" value={String(params.sourceDate ?? '')} oninput={(e) => patchParam('sourceDate', e.currentTarget.value)} disabled={selectedTrackLocked} /></div>

    {:else if component === 'proportional_bar_duel'}
      <div class="flat-row"><span class="k">Titre</span><input class="text-input" value={String(params.title ?? '')} oninput={(e) => patchParam('title', e.currentTarget.value)} disabled={selectedTrackLocked} /></div>
      <div class="flat-row"><span class="k">Source</span><input class="text-input" value={String(params.sourceTag ?? '')} oninput={(e) => patchParam('sourceTag', e.currentTarget.value)} disabled={selectedTrackLocked} /></div>
      {#each itemsList as item, idx (idx)}
        <div class="studio-card mc-subcard">
          <div class="mc-subhead">Barre #{idx + 1}</div>
          <div class="mc-grid2">
            <input class="text-input" placeholder="Nom" value={String(item.name ?? '')} oninput={(e) => patchArrayItem('items', idx, 'name', e.currentTarget.value)} disabled={selectedTrackLocked} />
            <input class="text-input mono" placeholder="Affiché" value={String(item.displayValue ?? '')} oninput={(e) => patchArrayItem('items', idx, 'displayValue', e.currentTarget.value)} disabled={selectedTrackLocked} />
          </div>
          <div class="mc-grid2">
            <input class="text-input mono" type="number" step="1" value={Number(item.value ?? 0)} oninput={(e) => patchArrayItem('items', idx, 'value', Number(e.currentTarget.value))} disabled={selectedTrackLocked} />
            <input class="text-input mono" type="number" step="0.1" min="0" value={Number(item.revealAtSec ?? 0)} onchange={(e) => patchArrayItem('items', idx, 'revealAtSec', Number(e.currentTarget.value))} disabled={selectedTrackLocked} />
          </div>
        </div>
      {/each}

    {:else if component === 'clean_typo_punch'}
      <div class="flat-row"><span class="k">Sur-titre</span><input class="text-input" value={String(params.kicker ?? '')} oninput={(e) => patchParam('kicker', e.currentTarget.value)} disabled={selectedTrackLocked} /></div>
      <div class="flat-row"><span class="k">Mot accent</span><input class="text-input" value={String(params.accentWord ?? '')} oninput={(e) => patchParam('accentWord', e.currentTarget.value)} disabled={selectedTrackLocked} /></div>
      <div class="mc-field-col">
        <span class="k">Lignes (1 par ligne, max 3)</span>
        <textarea class="text-area" rows="3" disabled={selectedTrackLocked} value={linesList.join('\n')} oninput={(e) => {
          const nextLines = e.currentTarget.value.split('\n').map((l) => l.trim()).filter(Boolean).slice(0, 3);
          if (nextLines.length > 0) patchParam('lines', nextLines);
        }}></textarea>
      </div>

    {:else if component === 'stacked_ui_cards'}
      <div class="flat-row"><span class="k">Titre</span><input class="text-input" value={String(params.title ?? '')} oninput={(e) => patchParam('title', e.currentTarget.value)} disabled={selectedTrackLocked} /></div>
      {#each cardsList as card, idx (idx)}
        <div class="studio-card mc-subcard">
          <div class="mc-subhead">Carte #{idx + 1}</div>
          <div class="mc-grid2">
            <input class="text-input" placeholder="Marque" value={String(card.name ?? '')} oninput={(e) => patchArrayItem('cards', idx, 'name', e.currentTarget.value)} disabled={selectedTrackLocked} />
            <input class="text-input" placeholder="Badge" value={String(card.badge ?? '')} oninput={(e) => patchArrayItem('cards', idx, 'badge', e.currentTarget.value)} disabled={selectedTrackLocked} />
          </div>
          <input class="text-input" placeholder="Titre" value={String(card.title ?? '')} oninput={(e) => patchArrayItem('cards', idx, 'title', e.currentTarget.value)} disabled={selectedTrackLocked} />
          <div class="mc-grid2">
            <input class="text-input mono" placeholder="Chiffre" value={String(card.metric ?? '')} oninput={(e) => patchArrayItem('cards', idx, 'metric', e.currentTarget.value)} disabled={selectedTrackLocked} />
            <input class="text-input mono" type="number" step="0.1" min="0" value={Number(card.revealAtSec ?? 0)} onchange={(e) => patchArrayItem('cards', idx, 'revealAtSec', Number(e.currentTarget.value))} disabled={selectedTrackLocked} />
          </div>
        </div>
      {/each}

    {:else if component === 'workflow_pipeline_flow'}
      <div class="flat-row"><span class="k">Titre</span><input class="text-input" value={String(params.title ?? '')} oninput={(e) => patchParam('title', e.currentTarget.value)} disabled={selectedTrackLocked} /></div>
      <div class="flat-row"><span class="k">Conclusion</span><input class="text-input" value={String(params.conclusionBanner ?? '')} oninput={(e) => patchParam('conclusionBanner', e.currentTarget.value)} disabled={selectedTrackLocked} /></div>
      {#each nodesList as node, idx (idx)}
        <div class="mc-grid2">
          <input class="text-input" placeholder={`Nœud ${idx + 1}`} value={String(node.label ?? '')} oninput={(e) => patchArrayItem('nodes', idx, 'label', e.currentTarget.value)} disabled={selectedTrackLocked} />
          <input class="text-input" placeholder="Sous-libellé" value={String(node.sublabel ?? '')} oninput={(e) => patchArrayItem('nodes', idx, 'sublabel', e.currentTarget.value)} disabled={selectedTrackLocked} />
        </div>
      {/each}

    {:else if component === 'ui_zoom_spotlight'}
      {#each slidesList as slide, idx (idx)}
        {@const rect = (slide.targetRectPx as Record<string, number> | undefined) ?? { x: 0, y: 0, w: 180, h: 60 }}
        <div class="studio-card mc-subcard">
          <div class="mc-subhead">Capture #{idx + 1}</div>
          <input class="text-input" placeholder="Libellé" value={String(slide.label ?? '')} oninput={(e) => patchArrayItem('slides', idx, 'label', e.currentTarget.value)} disabled={selectedTrackLocked} />
          <input class="text-input mono" placeholder="Chemin PNG" value={String(slide.imagePath ?? '')} onchange={(e) => patchArrayItem('slides', idx, 'imagePath', e.currentTarget.value)} disabled={selectedTrackLocked} />
          <div class="mc-grid2">
            <select class="text-select" style="height:24px;" value={String(slide.highlightStyle ?? 'hand_drawn')} onchange={(e) => patchArrayItem('slides', idx, 'highlightStyle', e.currentTarget.value)} disabled={selectedTrackLocked}>
              <option value="hand_drawn">Feutre main levée</option>
              <option value="box">Cadre technique</option>
            </select>
            <input class="text-input" placeholder="Note feutre" value={String(slide.handNote ?? '')} oninput={(e) => patchArrayItem('slides', idx, 'handNote', e.currentTarget.value)} disabled={selectedTrackLocked} />
          </div>
          <div class="mc-grid4">
            <input class="text-input mono" type="number" value={rect.x ?? 0} onchange={(e) => patchSlideRect(idx, 'x', Number(e.currentTarget.value))} disabled={selectedTrackLocked} />
            <input class="text-input mono" type="number" value={rect.y ?? 0} onchange={(e) => patchSlideRect(idx, 'y', Number(e.currentTarget.value))} disabled={selectedTrackLocked} />
            <input class="text-input mono" type="number" value={rect.w ?? 180} onchange={(e) => patchSlideRect(idx, 'w', Number(e.currentTarget.value))} disabled={selectedTrackLocked} />
            <input class="text-input mono" type="number" value={rect.h ?? 60} onchange={(e) => patchSlideRect(idx, 'h', Number(e.currentTarget.value))} disabled={selectedTrackLocked} />
          </div>
        </div>
      {/each}

    {:else if component === 'chapter_card_clean'}
      <div class="flat-row"><span class="k">Numéro</span><input class="text-input mono" value={String(params.chapterNumber ?? '01')} oninput={(e) => patchParam('chapterNumber', e.currentTarget.value)} disabled={selectedTrackLocked} /></div>
      <div class="flat-row"><span class="k">Titre</span><input class="text-input" value={String(params.title ?? '')} oninput={(e) => patchParam('title', e.currentTarget.value)} disabled={selectedTrackLocked} /></div>
      <div class="flat-row"><span class="k">Sous-titre</span><input class="text-input" value={String(params.subtitle ?? '')} oninput={(e) => patchParam('subtitle', e.currentTarget.value)} disabled={selectedTrackLocked} /></div>

    {:else if component === 'split_verdict_matrix'}
      <div class="flat-row"><span class="k">Titre</span><input class="text-input" value={String(params.title ?? '')} oninput={(e) => patchParam('title', e.currentTarget.value)} disabled={selectedTrackLocked} /></div>
    {/if}

    <button type="button" class="mc-section-toggle" onclick={() => (showHumanSection = !showHumanSection)}>
      <span>PRÉSENCE HUMAINE &amp; AMBIANCE</span>
      <span>{showHumanSection ? '▾' : '▸'}</span>
    </button>

    {#if showHumanSection}
      <div class="studio-card mc-subcard">
        <div class="mc-subhead">Fond B-Roll Humain</div>
        <input class="text-input mono" placeholder="Chemin image ou vidéo B-roll" value={String(backdropObj.mediaPath ?? '')} onchange={(e) => patchNested('backdrop', 'mediaPath', e.currentTarget.value.trim())} disabled={selectedTrackLocked} />
        <div class="flat-row">
          <span class="k">Voile ({Math.round(Number(backdropObj.dimOpacity ?? 0.68) * 100)}%)</span>
          <input type="range" min="0.2" max="0.92" step="0.04" value={Number(backdropObj.dimOpacity ?? 0.68)} oninput={(e) => patchNested('backdrop', 'dimOpacity', Number(e.currentTarget.value))} disabled={selectedTrackLocked} />
        </div>
        <div class="flat-row">
          <span class="k">Flou ({Number(backdropObj.blurPx ?? 4)} px)</span>
          <input type="range" min="0" max="16" step="1" value={Number(backdropObj.blurPx ?? 4)} oninput={(e) => patchNested('backdrop', 'blurPx', Number(e.currentTarget.value))} disabled={selectedTrackLocked} />
        </div>

        <div class="mc-subhead" style="margin-top:6px;">Médaillon Duo / Présentateur</div>
        <div class="flat-row">
          <span class="k">Afficher</span>
          <label class="mc-check">
            <input
              type="checkbox"
              checked={Boolean(speakerObj.enabled !== false && speakerObj.name)}
              onchange={(e) => {
                const on = e.currentTarget.checked;
                const next = cloneParams();
                const sp = { ...((next.speakerOverlay as JsonObj | undefined) ?? {}) };
                sp.enabled = on;
                if (on && !sp.name) sp.name = 'Kore';
                next.speakerOverlay = sp;
                commitParams(next);
              }}
              disabled={selectedTrackLocked}
            />
            <span>Actif</span>
          </label>
        </div>
        {#if speakerObj.enabled !== false && speakerObj.name}
          <div class="mc-grid2">
            <input class="text-input" placeholder="Nom" value={String(speakerObj.name ?? '')} oninput={(e) => patchNested('speakerOverlay', 'name', e.currentTarget.value)} disabled={selectedTrackLocked} />
            <input class="text-input" placeholder="Rôle" value={String(speakerObj.role ?? '')} oninput={(e) => patchNested('speakerOverlay', 'role', e.currentTarget.value)} disabled={selectedTrackLocked} />
          </div>
          <div class="flat-row">
            <span class="k">Coin</span>
            <select class="text-select" style="height:24px;" value={String(speakerObj.position ?? 'bottom_left')} onchange={(e) => patchNested('speakerOverlay', 'position', e.currentTarget.value)} disabled={selectedTrackLocked}>
              <option value="bottom_left">Bas gauche</option>
              <option value="bottom_right">Bas droite</option>
            </select>
          </div>
        {/if}
      </div>
    {/if}

    <details class="mc-details">
      <summary>Code / Paramètres JSON</summary>
      <textarea class="text-area mono" rows="6" disabled={selectedTrackLocked} bind:value={advancedJson} onblur={applyAdvancedJson}></textarea>
      {#if advancedError}<div class="insp-warn">{advancedError}</div>{/if}
    </details>

    {#if !hasRecipe}
      <button type="button" class="btn sm primary" style="width:100%; margin-top:6px;" disabled={selectedTrackLocked} onclick={() => void motionCraftLive.saveRecipeNow()}>
        Activer l’édition LiveScene
      </button>
    {:else}
      <details class="mc-details">
        <summary>Conversion en pistes natives (Voie 1)</summary>
        <div class="flat-row" style="margin-top:4px;">
          <span class="k">Garder le bloc source</span>
          <label class="mc-check"><input type="checkbox" bind:checked={keepSourceOnUnpack} /><span>Oui</span></label>
        </div>
        <button type="button" class="btn sm" style="width:100%; margin-top:4px;" disabled={selectedTrackLocked || unpacking} onclick={() => void motionCraftLive.unpackToNativeLayers(keepSourceOnUnpack)}>
          {unpacking ? 'Éclatement…' : 'Éclater en pistes natives'}
        </button>
      </details>
    {/if}
  {/if}
</div>

<style>
  .mc-insp { display: flex; flex-direction: column; gap: 6px; }
  .mc-head-bar { display: flex; align-items: center; justify-content: space-between; gap: 6px; padding-bottom: 4px; border-bottom: 1px solid var(--separator); }
  .mc-seg { display: inline-flex; padding: 2px; border-radius: 6px; background: var(--bg-surface); border: 1px solid var(--separator); gap: 2px; }
  .mc-seg-btn { border: none; background: transparent; color: var(--text-muted); font-size: 11px; font-weight: 600; padding: 3px 9px; border-radius: 4px; cursor: pointer; }
  .mc-seg-btn.active { background: var(--accent-soft); color: var(--accent); }
  .mc-live-pill { font-size: 10.5px; color: var(--accent); padding: 4px 7px; border-radius: 5px; background: var(--accent-soft); }
  .mc-orphans { display: flex; align-items: center; justify-content: space-between; gap: 6px; padding: 4px 7px; border-radius: 5px; font-size: 10.5px; color: var(--warning); background: var(--warning-soft); }
  .mc-check { display: inline-flex; align-items: center; gap: 6px; font-size: 11px; color: var(--text-primary); }
  .mc-subcard { display: flex; flex-direction: column; gap: 5px; padding: 7px; }
  .mc-subhead { font-size: 10.5px; font-weight: 700; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.04em; }
  .mc-grid2 { display: grid; grid-template-columns: 1fr 1fr; gap: 4px; }
  .mc-grid4 { display: grid; grid-template-columns: repeat(4, 1fr); gap: 4px; }
  .mc-field-col { display: flex; flex-direction: column; gap: 4px; }
  .mc-section-toggle { display: flex; align-items: center; justify-content: space-between; width: 100%; padding: 6px 0 2px; margin-top: 4px; border: none; border-top: 1px solid var(--separator); background: transparent; color: var(--accent); font-size: 10.5px; font-weight: 700; letter-spacing: 0.05em; cursor: pointer; }
  .mc-details { margin-top: 4px; font-size: 11px; color: var(--text-muted); }
  .mc-details summary { cursor: pointer; padding: 4px 0; user-select: none; }
</style>
