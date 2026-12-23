<script lang="ts">
  import { app } from '../../../lib/state.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import {
    MOTION_CRAFT_COMPONENTS,
    motionCraftLive,
    type JsonObj,
  } from '../../../lib/studio/motionCraftLive.svelte';

  let {
    selectedId,
    selectedTrackLocked,
  }: {
    selectedId: string;
    selectedTrackLocked: boolean;
  } = $props();

  let syncSfx = $state<boolean>(true);
  let forceRerender = $state<boolean>(false);
  let keepSourceOnUnpack = $state<boolean>(false);
  let advancedJson = $state<string>('{}');
  let advancedError = $state<string | null>(null);
  let showHumanSection = $state<boolean>(true);

  const comp = $derived(studio.activeComp);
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
  const rendering = $derived(motionCraftLive.baking);
  const unpacking = $derived(motionCraftLive.unpacking);
  const statusMessage = $derived(motionCraftLive.statusMessage);

  $effect(() => {
    const id = selectedId;
    if (id) {
      void motionCraftLive.loadClip(id, localTimeSec);
    }
  });

  // Synchronise automatiquement le JSON avancé dès qu'une modif vient du lecteur OU de l'Inspecteur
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

  async function rebuildClip(): Promise<void> {
    if (!selectedId || !comp || rendering || selectedTrackLocked) return;
    if (advancedError) {
      app.notify('error', `JSON invalide : ${advancedError}`);
      return;
    }
    const ok = await motionCraftLive.bakeMp4({ syncSfx, forceRerender, localTimeSec });
    if (ok) forceRerender = false;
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
  <div class="flat-section-title first" style="color:var(--accent);">SCÈNE MOTION CRAFT 30 FPS</div>

  {#if loading}
    <div class="insp-hint">Chargement de la recette du clip…</div>
  {:else if loadError}
    <div class="insp-warn">{loadError}</div>
  {:else}
    {#if !hasRecipe}
      <div class="insp-hint">
        Clip rendu avant MC3 (recette non attachée). Ajuste le gabarit ci-dessous et clique « Synchroniser MP4 » pour le rendre 100 % ré-éditable.
      </div>
    {:else if motionCraftLive.mp4Dirty}
      <div class="mc-dirty-note">
        Modifications visibles en direct sur le lecteur · clique « Synchroniser MP4 » avant l’export final.
      </div>
    {/if}

    <div class="flat-row">
      <span class="k">Composant</span>
      <select
        class="text-select"
        style="height:24px;"
        disabled={selectedTrackLocked || rendering}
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
        disabled={selectedTrackLocked || rendering}
        value={Number(durationSec.toFixed(2))}
        onchange={(e) => motionCraftLive.setDurationFromInspector(Number(e.currentTarget.value))}
      />
    </div>

    <div class="flat-row">
      <span class="k">Resync SFX liés</span>
      <label class="mc-check">
        <input type="checkbox" bind:checked={syncSfx} disabled={selectedTrackLocked || rendering} />
        <span>Auto</span>
      </label>
    </div>

    <div class="flat-section-title">Contenu de la scène</div>

    {#if component === 'kinetic_stat_hero'}
      <div class="flat-row">
        <span class="k">Sur-titre</span>
        <input class="text-input" value={String(params.eyebrow ?? '')} oninput={(e) => patchParam('eyebrow', e.currentTarget.value)} disabled={selectedTrackLocked} />
      </div>
      <div class="flat-row">
        <span class="k">Valeur cible</span>
        <input class="text-input mono" type="number" value={Number(params.targetValue ?? 0)} oninput={(e) => patchParam('targetValue', Number(e.currentTarget.value))} disabled={selectedTrackLocked} />
      </div>
      <div class="flat-row">
        <span class="k">Unité</span>
        <input class="text-input" value={String(params.unitLabel ?? '')} oninput={(e) => patchParam('unitLabel', e.currentTarget.value)} disabled={selectedTrackLocked} />
      </div>
      <div class="flat-row">
        <span class="k">Date source</span>
        <input class="text-input" value={String(params.sourceDate ?? '')} oninput={(e) => patchParam('sourceDate', e.currentTarget.value)} disabled={selectedTrackLocked} />
      </div>

    {:else if component === 'proportional_bar_duel'}
      <div class="flat-row">
        <span class="k">Titre</span>
        <input class="text-input" value={String(params.title ?? '')} oninput={(e) => patchParam('title', e.currentTarget.value)} disabled={selectedTrackLocked} />
      </div>
      <div class="flat-row">
        <span class="k">Source</span>
        <input class="text-input" value={String(params.sourceTag ?? '')} oninput={(e) => patchParam('sourceTag', e.currentTarget.value)} disabled={selectedTrackLocked} />
      </div>
      {#each itemsList as item, idx (idx)}
        <div class="studio-card mc-subcard">
          <div class="mc-subhead">Barre #{idx + 1}</div>
          <div class="mc-grid2">
            <input class="text-input" placeholder="Nom" value={String(item.name ?? '')} oninput={(e) => patchArrayItem('items', idx, 'name', e.currentTarget.value)} disabled={selectedTrackLocked} />
            <input class="text-input mono" placeholder="Affiché (ex. 50 €)" value={String(item.displayValue ?? '')} oninput={(e) => patchArrayItem('items', idx, 'displayValue', e.currentTarget.value)} disabled={selectedTrackLocked} />
          </div>
          <div class="mc-grid2">
            <input class="text-input mono" type="number" step="1" title="Valeur numérique" value={Number(item.value ?? 0)} oninput={(e) => patchArrayItem('items', idx, 'value', Number(e.currentTarget.value))} disabled={selectedTrackLocked} />
            <input class="text-input mono" type="number" step="0.1" min="0" title="Apparition (s)" placeholder="t (s)" value={Number(item.revealAtSec ?? 0)} onchange={(e) => patchArrayItem('items', idx, 'revealAtSec', Number(e.currentTarget.value))} disabled={selectedTrackLocked} />
          </div>
        </div>
      {/each}

    {:else if component === 'clean_typo_punch'}
      <div class="flat-row">
        <span class="k">Sur-titre</span>
        <input class="text-input" value={String(params.kicker ?? '')} oninput={(e) => patchParam('kicker', e.currentTarget.value)} disabled={selectedTrackLocked} />
      </div>
      <div class="flat-row">
        <span class="k">Mot accent</span>
        <input class="text-input" value={String(params.accentWord ?? '')} oninput={(e) => patchParam('accentWord', e.currentTarget.value)} disabled={selectedTrackLocked} />
      </div>
      <div class="mc-field-col">
        <span class="k">Lignes (1 par ligne, max 3)</span>
        <textarea
          class="text-area"
          rows="3"
          disabled={selectedTrackLocked}
          value={linesList.join('\n')}
          oninput={(e) => {
            const nextLines = e.currentTarget.value.split('\n').map((l) => l.trim()).filter(Boolean).slice(0, 3);
            if (nextLines.length > 0) patchParam('lines', nextLines);
          }}
        ></textarea>
      </div>

    {:else if component === 'stacked_ui_cards'}
      <div class="flat-row">
        <span class="k">Titre</span>
        <input class="text-input" value={String(params.title ?? '')} oninput={(e) => patchParam('title', e.currentTarget.value)} disabled={selectedTrackLocked} />
      </div>
      {#each cardsList as card, idx (idx)}
        <div class="studio-card mc-subcard">
          <div class="mc-subhead">Carte #{idx + 1}</div>
          <div class="mc-grid2">
            <input class="text-input" placeholder="Marque" value={String(card.name ?? '')} oninput={(e) => patchArrayItem('cards', idx, 'name', e.currentTarget.value)} disabled={selectedTrackLocked} />
            <input class="text-input" placeholder="Badge" value={String(card.badge ?? '')} oninput={(e) => patchArrayItem('cards', idx, 'badge', e.currentTarget.value)} disabled={selectedTrackLocked} />
          </div>
          <input class="text-input" placeholder="Titre" value={String(card.title ?? '')} oninput={(e) => patchArrayItem('cards', idx, 'title', e.currentTarget.value)} disabled={selectedTrackLocked} />
          <div class="mc-grid2">
            <input class="text-input mono" placeholder="Chiffre (ex. 16 $)" value={String(card.metric ?? '')} oninput={(e) => patchArrayItem('cards', idx, 'metric', e.currentTarget.value)} disabled={selectedTrackLocked} />
            <input class="text-input mono" type="number" step="0.1" min="0" title="Apparition (s)" value={Number(card.revealAtSec ?? 0)} onchange={(e) => patchArrayItem('cards', idx, 'revealAtSec', Number(e.currentTarget.value))} disabled={selectedTrackLocked} />
          </div>
        </div>
      {/each}

    {:else if component === 'workflow_pipeline_flow'}
      <div class="flat-row">
        <span class="k">Titre</span>
        <input class="text-input" value={String(params.title ?? '')} oninput={(e) => patchParam('title', e.currentTarget.value)} disabled={selectedTrackLocked} />
      </div>
      <div class="flat-row">
        <span class="k">Conclusion</span>
        <input class="text-input" value={String(params.conclusionBanner ?? '')} oninput={(e) => patchParam('conclusionBanner', e.currentTarget.value)} disabled={selectedTrackLocked} />
      </div>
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
            <select
              class="text-select"
              style="height:24px;"
              value={String(slide.highlightStyle ?? 'hand_drawn')}
              onchange={(e) => patchArrayItem('slides', idx, 'highlightStyle', e.currentTarget.value)}
              disabled={selectedTrackLocked}
            >
              <option value="hand_drawn">Feutre main levée</option>
              <option value="box">Cadre technique</option>
            </select>
            <input class="text-input" placeholder="Note feutre (ex. ×5 !)" value={String(slide.handNote ?? '')} oninput={(e) => patchArrayItem('slides', idx, 'handNote', e.currentTarget.value)} disabled={selectedTrackLocked} />
          </div>
          <div class="mc-grid4">
            <input class="text-input mono" type="number" title="Cible X" value={rect.x ?? 0} onchange={(e) => patchSlideRect(idx, 'x', Number(e.currentTarget.value))} disabled={selectedTrackLocked} />
            <input class="text-input mono" type="number" title="Cible Y" value={rect.y ?? 0} onchange={(e) => patchSlideRect(idx, 'y', Number(e.currentTarget.value))} disabled={selectedTrackLocked} />
            <input class="text-input mono" type="number" title="Largeur W" value={rect.w ?? 180} onchange={(e) => patchSlideRect(idx, 'w', Number(e.currentTarget.value))} disabled={selectedTrackLocked} />
            <input class="text-input mono" type="number" title="Hauteur H" value={rect.h ?? 60} onchange={(e) => patchSlideRect(idx, 'h', Number(e.currentTarget.value))} disabled={selectedTrackLocked} />
          </div>
        </div>
      {/each}

    {:else if component === 'chapter_card_clean'}
      <div class="flat-row">
        <span class="k">Numéro</span>
        <input class="text-input mono" value={String(params.chapterNumber ?? '01')} oninput={(e) => patchParam('chapterNumber', e.currentTarget.value)} disabled={selectedTrackLocked} />
      </div>
      <div class="flat-row">
        <span class="k">Titre</span>
        <input class="text-input" value={String(params.title ?? '')} oninput={(e) => patchParam('title', e.currentTarget.value)} disabled={selectedTrackLocked} />
      </div>
      <div class="flat-row">
        <span class="k">Sous-titre</span>
        <input class="text-input" value={String(params.subtitle ?? '')} oninput={(e) => patchParam('subtitle', e.currentTarget.value)} disabled={selectedTrackLocked} />
      </div>

    {:else if component === 'split_verdict_matrix'}
      <div class="flat-row">
        <span class="k">Titre</span>
        <input class="text-input" value={String(params.title ?? '')} oninput={(e) => patchParam('title', e.currentTarget.value)} disabled={selectedTrackLocked} />
      </div>
      <div class="insp-hint">Utilise « Paramètres JSON avancés » ci-dessous pour ajuster colonnes et cellules.</div>
    {/if}

    <button
      type="button"
      class="mc-section-toggle"
      onclick={() => (showHumanSection = !showHumanSection)}
    >
      <span>PRÉSENCE HUMAINE &amp; AMBIANCE</span>
      <span>{showHumanSection ? '▾' : '▸'}</span>
    </button>

    {#if showHumanSection}
      <div class="studio-card mc-subcard">
        <div class="mc-subhead">Fond B-Roll Humain (optionnel)</div>
        <input
          class="text-input mono"
          placeholder="Chemin image ou vidéo B-roll (.jpg/.png/.mp4)"
          value={String(backdropObj.mediaPath ?? '')}
          onchange={(e) => patchNested('backdrop', 'mediaPath', e.currentTarget.value.trim())}
          disabled={selectedTrackLocked}
        />
        <div class="flat-row">
          <span class="k">Voile sombre ({Math.round(Number(backdropObj.dimOpacity ?? 0.68) * 100)}%)</span>
          <input
            type="range"
            min="0.2"
            max="0.92"
            step="0.04"
            value={Number(backdropObj.dimOpacity ?? 0.68)}
            oninput={(e) => patchNested('backdrop', 'dimOpacity', Number(e.currentTarget.value))}
            disabled={selectedTrackLocked}
          />
        </div>
        <div class="flat-row">
          <span class="k">Flou fond ({Number(backdropObj.blurPx ?? 4)} px)</span>
          <input
            type="range"
            min="0"
            max="16"
            step="1"
            value={Number(backdropObj.blurPx ?? 4)}
            oninput={(e) => patchNested('backdrop', 'blurPx', Number(e.currentTarget.value))}
            disabled={selectedTrackLocked}
          />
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
            <input class="text-input" placeholder="Nom (ex. Fenrir)" value={String(speakerObj.name ?? '')} oninput={(e) => patchNested('speakerOverlay', 'name', e.currentTarget.value)} disabled={selectedTrackLocked} />
            <input class="text-input" placeholder="Rôle" value={String(speakerObj.role ?? '')} oninput={(e) => patchNested('speakerOverlay', 'role', e.currentTarget.value)} disabled={selectedTrackLocked} />
          </div>
          <input class="text-input mono" placeholder="Avatar PNG/JPG (optionnel)" value={String(speakerObj.avatarPath ?? '')} onchange={(e) => patchNested('speakerOverlay', 'avatarPath', e.currentTarget.value.trim())} disabled={selectedTrackLocked} />
          <div class="flat-row">
            <span class="k">Coin</span>
            <select
              class="text-select"
              style="height:24px;"
              value={String(speakerObj.position ?? 'bottom_left')}
              onchange={(e) => patchNested('speakerOverlay', 'position', e.currentTarget.value)}
              disabled={selectedTrackLocked}
            >
              <option value="bottom_left">Bas gauche</option>
              <option value="bottom_right">Bas droite</option>
            </select>
          </div>
        {/if}

        <div class="flat-row" style="margin-top:4px;">
          <span class="k">Grain &amp; vie caméra</span>
          <label class="mc-check">
            <input
              type="checkbox"
              checked={params.organicMotion !== false}
              onchange={(e) => patchParam('organicMotion', e.currentTarget.checked)}
              disabled={selectedTrackLocked}
            />
            <span>Organique</span>
          </label>
        </div>
      </div>
    {/if}

    <details class="mc-details">
      <summary>Paramètres JSON avancés</summary>
      <textarea
        class="text-area mono"
        rows="7"
        disabled={selectedTrackLocked || rendering}
        bind:value={advancedJson}
        onblur={applyAdvancedJson}
      ></textarea>
      {#if advancedError}
        <div class="insp-warn">{advancedError}</div>
      {/if}
    </details>

    {#if statusMessage}
      <div class="mc-ok">{statusMessage}</div>
    {/if}

    <button
      type="button"
      class="btn sm primary"
      style="width:100%; margin-top:8px;"
      disabled={selectedTrackLocked || rendering}
      onclick={() => void rebuildClip()}
    >
      {rendering
        ? 'Synchronisation MP4…'
        : motionCraftLive.mp4Dirty || !hasRecipe
          ? 'Synchroniser le MP4 (~3 s)'
          : 'MP4 synchronisé · Reconstruire'}
    </button>

    {#if hasRecipe}
      <div class="flat-section-title">Manipulation libre (Voie 1)</div>
      <div class="insp-hint">
        Convertit cette scène en pistes indépendantes sans chevauchement (Image, Texte, Graphique).
      </div>
      <div class="flat-row">
        <span class="k">Garder le MP4</span>
        <label class="mc-check">
          <input type="checkbox" bind:checked={keepSourceOnUnpack} disabled={selectedTrackLocked || unpacking} />
          <span>Conserver</span>
        </label>
      </div>
      <button
        type="button"
        class="btn sm"
        style="width:100%; margin-top:4px;"
        disabled={selectedTrackLocked || unpacking || rendering}
        onclick={() => void motionCraftLive.unpackToNativeLayers(keepSourceOnUnpack)}
      >
        {unpacking ? 'Éclatement en cours…' : 'Éclater en calques natifs (pistes dédiées)'}
      </button>
    {/if}
  {/if}
</div>

<style>
  .mc-insp {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .mc-check {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    color: var(--text-primary);
  }
  .mc-subcard {
    display: flex;
    flex-direction: column;
    gap: 5px;
    padding: 7px;
  }
  .mc-subhead {
    font-size: 10.5px;
    font-weight: 700;
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }
  .mc-grid2 {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 4px;
  }
  .mc-grid4 {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 4px;
  }
  .mc-field-col {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .mc-section-toggle {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    padding: 6px 0 2px;
    margin-top: 4px;
    border: none;
    border-top: 1px solid var(--separator);
    background: transparent;
    color: var(--accent);
    font-size: 10.5px;
    font-weight: 700;
    letter-spacing: 0.05em;
    cursor: pointer;
  }
  .mc-details {
    margin-top: 4px;
    font-size: 11px;
    color: var(--text-muted);
  }
  .mc-details summary {
    cursor: pointer;
    padding: 4px 0;
    user-select: none;
  }
  .mc-dirty-note {
    font-size: 10.5px;
    color: var(--accent);
    padding: 5px 7px;
    border-radius: 5px;
    background: var(--accent-soft);
  }
  .mc-ok {
    font-size: 11px;
    color: var(--accent);
    padding: 4px 6px;
    border-radius: 5px;
    background: var(--bg-surface);
    border: 1px solid var(--separator);
  }
</style>
