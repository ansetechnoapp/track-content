<script lang="ts">
  import { bridge } from '../../../lib/ipc';
  import { app } from '../../../lib/state.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { workspaceLeases } from '../../../lib/workspaceLeases.svelte';

  let {
    selectedId,
    selectedTrackLocked,
  }: {
    selectedId: string;
    selectedTrackLocked: boolean;
  } = $props();

  const COMPONENTS = [
    { id: 'kinetic_stat_hero', label: 'Compteur Statistique Héro' },
    { id: 'proportional_bar_duel', label: 'Duel de Barres Proportionnelles' },
    { id: 'workflow_pipeline_flow', label: 'Schéma Pipeline (ByteByteGo)' },
    { id: 'ui_zoom_spotlight', label: 'Zoom & Feutre sur Capture UI' },
    { id: 'clean_typo_punch', label: 'Typographie Pure / B-Roll' },
    { id: 'stacked_ui_cards', label: 'Cartes UI Inclinées (CodeHead)' },
    { id: 'split_verdict_matrix', label: 'Matrice Verdict Comparatif' },
    { id: 'chapter_card_clean', label: 'Carte de Chapitre Épurée' },
  ] as const;

  type JsonObj = Record<string, unknown>;

  let loading = $state(false);
  let rendering = $state(false);
  let unpacking = $state(false);
  let keepSourceOnUnpack = $state(false);
  let loadError = $state<string | null>(null);
  let statusMessage = $state<string | null>(null);
  let hasRecipe = $state(false);
  let component = $state<string>('clean_typo_punch');
  let durationSec = $state<number>(3.0);
  let syncSfx = $state<boolean>(true);
  let forceRerender = $state<boolean>(false);
  let params = $state<JsonObj>({});
  let advancedJson = $state<string>('{}');
  let advancedError = $state<string | null>(null);
  let showHumanSection = $state<boolean>(true);

  const comp = $derived(studio.activeComp);
  const selectedRef = $derived(studio.allClips.find((c) => c.clipId === selectedId) ?? null);

  function defaultParamsFor(compId: string): JsonObj {
    switch (compId) {
      case 'kinetic_stat_hero':
        return {
          eyebrow: 'BENCHLAB',
          targetValue: 10000,
          unitLabel: 'UNITÉS / MOIS',
          sourceDate: '23.12.2026',
          brands: [{ name: 'Zapier' }, { name: 'Make' }, { name: 'n8n' }],
        };
      case 'proportional_bar_duel':
        return {
          sourceTag: 'TARIFS AFFICHÉS',
          title: 'Comparatif 10 000 unités',
          items: [
            { name: 'Zapier', value: 129, displayValue: '129 $', revealAtSec: 0.4 },
            { name: 'n8n', value: 50, displayValue: '50 €', revealAtSec: 1.4 },
            { name: 'Make', value: 16, displayValue: '16 $', revealAtSec: 2.2 },
          ],
        };
      case 'workflow_pipeline_flow':
        return {
          title: 'Un même workflow de 5 étapes',
          nodes: [
            { label: 'Webhook', sublabel: 'Déclencheur' },
            { label: 'Filtre', sublabel: 'Condition' },
            { label: 'IA / LLM', sublabel: 'Traitement' },
            { label: 'CRM', sublabel: 'Mise à jour' },
            { label: 'Slack', sublabel: 'Alerte' },
          ],
          counters: [
            { name: 'n8n', unit: 'exécution', mode: 'fixed_one' },
            { name: 'Zapier', unit: 'tâches', mode: 'per_step' },
          ],
          conclusionBanner: 'EXÉCUTION ≠ TÂCHE ≠ CRÉDIT',
        };
      case 'ui_zoom_spotlight':
        return {
          slides: [
            {
              imagePath: '',
              label: 'Capture tarifaire officielle',
              sourceDate: '23.12.2026',
              zoomScale: 1.65,
              highlightStyle: 'hand_drawn',
              handNote: '×5 ici !',
              targetRectPx: { x: 400, y: 280, w: 220, h: 80 },
            },
          ],
        };
      case 'stacked_ui_cards':
        return {
          eyebrow: '3 MODÈLES',
          title: 'Chaque plateforme compte autrement',
          cards: [
            { name: 'Make', title: 'Facturé par opération', badge: 'CRÉDITS', metric: '16 $', detail: '1 module = 1 crédit' },
            { name: 'Zapier', title: 'Facturé par action', badge: 'TÂCHES', metric: '129 $', detail: '1 action = 1 tâche' },
            { name: 'n8n', title: 'Facturé par workflow', badge: 'EXÉCUTIONS', metric: '50 €', detail: '1 run = 1 exécution' },
          ],
        };
      case 'split_verdict_matrix':
        return {
          title: 'Verdict comparatif',
          featureHeader: 'Critère',
          columns: [{ name: 'n8n' }, { name: 'Make' }, { name: 'Zapier' }],
          rows: [
            { feature: 'Auto-hébergeable', cells: [{ status: 'yes' }, { status: 'no' }, { status: 'no' }] },
            { feature: '1 run = 1 unité', cells: [{ status: 'yes' }, { status: 'no', text: '5 crédits' }, { status: 'no', text: '5 tâches' }] },
          ],
        };
      case 'chapter_card_clean':
        return {
          chapterLabel: 'CHAPITRE',
          chapterNumber: '01',
          title: 'Le vrai coût en production',
          subtitle: 'Mesuré sur des workflows réels',
        };
      default:
        return {
          kicker: 'BENCHLAB',
          lines: ['Première ligne', 'Deuxième ligne'],
          accentWord: 'ligne',
        };
    }
  }

  function inferComponentFromLabel(label: string): string {
    const low = label.toLowerCase();
    for (const c of COMPONENTS) {
      if (low.includes(c.id)) return c.id;
    }
    return 'clean_typo_punch';
  }

  function syncAdvancedJsonFromParams(next: JsonObj): void {
    try {
      advancedJson = JSON.stringify(next, null, 2);
      advancedError = null;
    } catch {
      // ignore
    }
  }

  function cloneParams(): JsonObj {
    return JSON.parse(JSON.stringify(params)) as JsonObj;
  }

  function patchParam(key: string, value: unknown): void {
    const next = cloneParams();
    if (value === undefined) {
      delete next[key];
    } else {
      next[key] = value;
    }
    params = next;
    syncAdvancedJsonFromParams(next);
  }

  function patchArrayItem(arrayKey: string, idx: number, field: string, value: unknown): void {
    const next = cloneParams();
    const list = Array.isArray(next[arrayKey]) ? [...(next[arrayKey] as JsonObj[])] : [];
    const cur = { ...(list[idx] ?? {}) };
    cur[field] = value;
    list[idx] = cur;
    next[arrayKey] = list;
    params = next;
    syncAdvancedJsonFromParams(next);
  }

  function patchSlideRect(idx: number, coord: 'x' | 'y' | 'w' | 'h', value: number): void {
    const next = cloneParams();
    const slides = Array.isArray(next.slides) ? [...(next.slides as JsonObj[])] : [];
    const cur = { ...(slides[idx] ?? {}) };
    const rect = { ...((cur.targetRectPx as Record<string, number> | undefined) ?? { x: 400, y: 280, w: 200, h: 70 }) };
    rect[coord] = Number.isFinite(value) ? Math.max(0, Math.round(value)) : 0;
    cur.targetRectPx = rect;
    slides[idx] = cur;
    next.slides = slides;
    params = next;
    syncAdvancedJsonFromParams(next);
  }

  function patchNested(sectionKey: 'backdrop' | 'speakerOverlay', field: string, value: unknown): void {
    const next = cloneParams();
    const sec = { ...((next[sectionKey] as JsonObj | undefined) ?? {}) };
    sec[field] = value;
    next[sectionKey] = sec;
    params = next;
    syncAdvancedJsonFromParams(next);
  }

  async function loadClipRecipe(clipId: string): Promise<void> {
    const pid = app.activeProject.projectId;
    const cid = studio.activeCompId;
    if (!pid || !clipId) return;
    loading = true;
    loadError = null;
    statusMessage = null;
    try {
      const res = await bridge.call<Record<string, unknown>>('studio.motion.craft.get_recipe', {
        projectId: pid,
        compositionId: cid || undefined,
        clipId,
      });
      const rec = res?.recipe as JsonObj | null | undefined;
      if (rec && typeof rec === 'object') {
        hasRecipe = true;
        component = String(rec.component ?? 'clean_typo_punch');
        durationSec = Number(rec.durationSec ?? ((selectedRef?.durationUs ?? 3_000_000) / 1_000_000));
        const recParams = (rec.params && typeof rec.params === 'object' ? rec.params : {}) as JsonObj;
        params = JSON.parse(JSON.stringify(recParams)) as JsonObj;
        syncAdvancedJsonFromParams(params);
      } else {
        hasRecipe = false;
        const guessed = inferComponentFromLabel(selectedRef?.label ?? '');
        component = guessed;
        durationSec = Number(((selectedRef?.durationUs ?? 3_000_000) / 1_000_000).toFixed(2));
        params = defaultParamsFor(guessed);
        syncAdvancedJsonFromParams(params);
      }
    } catch (err) {
      loadError = err instanceof Error ? err.message : String(err);
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    const id = selectedId;
    if (id) {
      void loadClipRecipe(id);
    }
  });

  function applyAdvancedJson(): void {
    try {
      const parsed = JSON.parse(advancedJson) as JsonObj;
      if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
        advancedError = 'Le JSON doit être un objet { ... }.';
        return;
      }
      params = parsed;
      advancedError = null;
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
    rendering = true;
    statusMessage = null;
    try {
      if (app.activeProject.projectId) {
        workspaceLeases.touchHumanActivity(app.activeProject.projectId, 'timeline_all', studio.activeCompId || '*');
      }
      const cleanParams = JSON.parse(JSON.stringify(params)) as JsonObj;
      const bd = cleanParams.backdrop as JsonObj | undefined;
      if (bd && (!bd.mediaPath || String(bd.mediaPath).trim() === '')) {
        delete cleanParams.backdrop;
      }
      const sp = cleanParams.speakerOverlay as JsonObj | undefined;
      if (sp && (sp.enabled === false || !sp.name || String(sp.name).trim() === '')) {
        delete cleanParams.speakerOverlay;
      }
      const res = await studio.mutate('studio.motion.craft.update_clip', {
        clipId: selectedId,
        component,
        durationSec: Math.max(0.8, Math.min(20, Number(durationSec) || 3)),
        params: cleanParams,
        syncSfx,
        forceRerender,
      });
      if (res?.ok) {
        hasRecipe = true;
        forceRerender = false;
        statusMessage = 'Scène recalculée et mise à jour sur la timeline.';
      }
    } finally {
      rendering = false;
    }
  }

  async function unpackToNativeLayers(): Promise<void> {
    if (!selectedId || !comp || unpacking || selectedTrackLocked) return;
    unpacking = true;
    statusMessage = null;
    try {
      if (app.activeProject.projectId) {
        workspaceLeases.touchHumanActivity(app.activeProject.projectId, 'timeline_all', studio.activeCompId || '*');
      }
      const res = (await studio.mutate('studio.motion.craft.unpack_layers', {
        clipId: selectedId,
        keepSourceClip: keepSourceOnUnpack,
        groupLayers: false,
      })) as Record<string, unknown> | null;
      if (res?.ok) {
        const created = Array.isArray(res.createdClipIds) ? (res.createdClipIds as string[]) : [];
        if (created.length > 0) studio.selectClip(created[0]);
        app.notify('success', `Clip éclaté en ${created.length} calques natifs manipulables à la souris.`);
      }
    } finally {
      unpacking = false;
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
  <div class="flat-section-title first" style="color:var(--accent);">SCÈNE MOTION CRAFT 30 FPS</div>

  {#if loading}
    <div class="insp-hint">Chargement de la recette du clip…</div>
  {:else if loadError}
    <div class="insp-warn">{loadError}</div>
  {:else}
    {#if !hasRecipe}
      <div class="insp-hint">
        Clip rendu avant MC3 (recette non attachée). Ajuste le gabarit ci-dessous et clique « Recalculer la scène » pour le rendre 100 % ré-éditable.
      </div>
    {/if}

    <div class="flat-row">
      <span class="k">Composant</span>
      <select
        class="text-select"
        style="height:24px;"
        disabled={selectedTrackLocked || rendering}
        value={component}
        onchange={(e) => {
          component = e.currentTarget.value;
          if (!hasRecipe) {
            params = defaultParamsFor(component);
            syncAdvancedJsonFromParams(params);
          }
        }}
      >
        {#each COMPONENTS as c (c.id)}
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
        value={durationSec}
        onchange={(e) => (durationSec = Math.max(0.8, Math.min(20, Number(e.currentTarget.value) || 3)))}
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
        <input class="text-input" value={String(params.eyebrow ?? '')} onchange={(e) => patchParam('eyebrow', e.currentTarget.value)} disabled={selectedTrackLocked} />
      </div>
      <div class="flat-row">
        <span class="k">Valeur cible</span>
        <input class="text-input mono" type="number" value={Number(params.targetValue ?? 0)} onchange={(e) => patchParam('targetValue', Number(e.currentTarget.value))} disabled={selectedTrackLocked} />
      </div>
      <div class="flat-row">
        <span class="k">Unité</span>
        <input class="text-input" value={String(params.unitLabel ?? '')} onchange={(e) => patchParam('unitLabel', e.currentTarget.value)} disabled={selectedTrackLocked} />
      </div>
      <div class="flat-row">
        <span class="k">Date source</span>
        <input class="text-input" value={String(params.sourceDate ?? '')} onchange={(e) => patchParam('sourceDate', e.currentTarget.value)} disabled={selectedTrackLocked} />
      </div>

    {:else if component === 'proportional_bar_duel'}
      <div class="flat-row">
        <span class="k">Titre</span>
        <input class="text-input" value={String(params.title ?? '')} onchange={(e) => patchParam('title', e.currentTarget.value)} disabled={selectedTrackLocked} />
      </div>
      <div class="flat-row">
        <span class="k">Source</span>
        <input class="text-input" value={String(params.sourceTag ?? '')} onchange={(e) => patchParam('sourceTag', e.currentTarget.value)} disabled={selectedTrackLocked} />
      </div>
      {#each itemsList as item, idx (idx)}
        <div class="studio-card mc-subcard">
          <div class="mc-subhead">Barre #{idx + 1}</div>
          <div class="mc-grid2">
            <input class="text-input" placeholder="Nom" value={String(item.name ?? '')} onchange={(e) => patchArrayItem('items', idx, 'name', e.currentTarget.value)} disabled={selectedTrackLocked} />
            <input class="text-input mono" placeholder="Affiché (ex. 50 €)" value={String(item.displayValue ?? '')} onchange={(e) => patchArrayItem('items', idx, 'displayValue', e.currentTarget.value)} disabled={selectedTrackLocked} />
          </div>
          <div class="mc-grid2">
            <input class="text-input mono" type="number" step="1" title="Valeur numérique" value={Number(item.value ?? 0)} onchange={(e) => patchArrayItem('items', idx, 'value', Number(e.currentTarget.value))} disabled={selectedTrackLocked} />
            <input class="text-input mono" type="number" step="0.1" min="0" title="Apparition (s)" placeholder="t (s)" value={Number(item.revealAtSec ?? 0)} onchange={(e) => patchArrayItem('items', idx, 'revealAtSec', Number(e.currentTarget.value))} disabled={selectedTrackLocked} />
          </div>
        </div>
      {/each}

    {:else if component === 'clean_typo_punch'}
      <div class="flat-row">
        <span class="k">Sur-titre</span>
        <input class="text-input" value={String(params.kicker ?? '')} onchange={(e) => patchParam('kicker', e.currentTarget.value)} disabled={selectedTrackLocked} />
      </div>
      <div class="flat-row">
        <span class="k">Mot accent</span>
        <input class="text-input" value={String(params.accentWord ?? '')} onchange={(e) => patchParam('accentWord', e.currentTarget.value)} disabled={selectedTrackLocked} />
      </div>
      <div class="mc-field-col">
        <span class="k">Lignes (1 par ligne, max 3)</span>
        <textarea
          class="text-area"
          rows="3"
          disabled={selectedTrackLocked}
          value={linesList.join('\n')}
          onchange={(e) => {
            const nextLines = e.currentTarget.value.split('\n').map((l) => l.trim()).filter(Boolean).slice(0, 3);
            if (nextLines.length > 0) patchParam('lines', nextLines);
          }}
        ></textarea>
      </div>

    {:else if component === 'stacked_ui_cards'}
      <div class="flat-row">
        <span class="k">Titre</span>
        <input class="text-input" value={String(params.title ?? '')} onchange={(e) => patchParam('title', e.currentTarget.value)} disabled={selectedTrackLocked} />
      </div>
      {#each cardsList as card, idx (idx)}
        <div class="studio-card mc-subcard">
          <div class="mc-subhead">Carte #{idx + 1}</div>
          <div class="mc-grid2">
            <input class="text-input" placeholder="Marque" value={String(card.name ?? '')} onchange={(e) => patchArrayItem('cards', idx, 'name', e.currentTarget.value)} disabled={selectedTrackLocked} />
            <input class="text-input" placeholder="Badge" value={String(card.badge ?? '')} onchange={(e) => patchArrayItem('cards', idx, 'badge', e.currentTarget.value)} disabled={selectedTrackLocked} />
          </div>
          <input class="text-input" placeholder="Titre" value={String(card.title ?? '')} onchange={(e) => patchArrayItem('cards', idx, 'title', e.currentTarget.value)} disabled={selectedTrackLocked} />
          <div class="mc-grid2">
            <input class="text-input mono" placeholder="Chiffre (ex. 16 $)" value={String(card.metric ?? '')} onchange={(e) => patchArrayItem('cards', idx, 'metric', e.currentTarget.value)} disabled={selectedTrackLocked} />
            <input class="text-input mono" type="number" step="0.1" min="0" title="Apparition (s)" value={Number(card.revealAtSec ?? 0)} onchange={(e) => patchArrayItem('cards', idx, 'revealAtSec', Number(e.currentTarget.value))} disabled={selectedTrackLocked} />
          </div>
        </div>
      {/each}

    {:else if component === 'workflow_pipeline_flow'}
      <div class="flat-row">
        <span class="k">Titre</span>
        <input class="text-input" value={String(params.title ?? '')} onchange={(e) => patchParam('title', e.currentTarget.value)} disabled={selectedTrackLocked} />
      </div>
      <div class="flat-row">
        <span class="k">Conclusion</span>
        <input class="text-input" value={String(params.conclusionBanner ?? '')} onchange={(e) => patchParam('conclusionBanner', e.currentTarget.value)} disabled={selectedTrackLocked} />
      </div>
      {#each nodesList as node, idx (idx)}
        <div class="mc-grid2">
          <input class="text-input" placeholder={`Nœud ${idx + 1}`} value={String(node.label ?? '')} onchange={(e) => patchArrayItem('nodes', idx, 'label', e.currentTarget.value)} disabled={selectedTrackLocked} />
          <input class="text-input" placeholder="Sous-libellé" value={String(node.sublabel ?? '')} onchange={(e) => patchArrayItem('nodes', idx, 'sublabel', e.currentTarget.value)} disabled={selectedTrackLocked} />
        </div>
      {/each}

    {:else if component === 'ui_zoom_spotlight'}
      {#each slidesList as slide, idx (idx)}
        {@const rect = (slide.targetRectPx as Record<string, number> | undefined) ?? { x: 0, y: 0, w: 180, h: 60 }}
        <div class="studio-card mc-subcard">
          <div class="mc-subhead">Capture #{idx + 1}</div>
          <input class="text-input" placeholder="Libellé" value={String(slide.label ?? '')} onchange={(e) => patchArrayItem('slides', idx, 'label', e.currentTarget.value)} disabled={selectedTrackLocked} />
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
            <input class="text-input" placeholder="Note feutre (ex. ×5 !)" value={String(slide.handNote ?? '')} onchange={(e) => patchArrayItem('slides', idx, 'handNote', e.currentTarget.value)} disabled={selectedTrackLocked} />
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
        <input class="text-input mono" value={String(params.chapterNumber ?? '01')} onchange={(e) => patchParam('chapterNumber', e.currentTarget.value)} disabled={selectedTrackLocked} />
      </div>
      <div class="flat-row">
        <span class="k">Titre</span>
        <input class="text-input" value={String(params.title ?? '')} onchange={(e) => patchParam('title', e.currentTarget.value)} disabled={selectedTrackLocked} />
      </div>
      <div class="flat-row">
        <span class="k">Sous-titre</span>
        <input class="text-input" value={String(params.subtitle ?? '')} onchange={(e) => patchParam('subtitle', e.currentTarget.value)} disabled={selectedTrackLocked} />
      </div>

    {:else if component === 'split_verdict_matrix'}
      <div class="flat-row">
        <span class="k">Titre</span>
        <input class="text-input" value={String(params.title ?? '')} onchange={(e) => patchParam('title', e.currentTarget.value)} disabled={selectedTrackLocked} />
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
            onchange={(e) => patchNested('backdrop', 'dimOpacity', Number(e.currentTarget.value))}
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
            onchange={(e) => patchNested('backdrop', 'blurPx', Number(e.currentTarget.value))}
            disabled={selectedTrackLocked}
          />
        </div>

        <div class="mc-subhead" style="margin-top:6px;">Médaillon Duo / Présentateur</div>
        <div class="flat-row">
          <span class="k">Afficher</span>
          <label class="mc-check">
            <input
              type="checkbox"
              checked={Boolean(speakerObj.enabled && speakerObj.name)}
              onchange={(e) => {
                const on = e.currentTarget.checked;
                patchNested('speakerOverlay', 'enabled', on);
                if (on && !speakerObj.name) {
                  patchNested('speakerOverlay', 'name', 'Kore');
                }
              }}
              disabled={selectedTrackLocked}
            />
            <span>Actif</span>
          </label>
        </div>
        {#if speakerObj.enabled}
          <div class="mc-grid2">
            <input class="text-input" placeholder="Nom (ex. Fenrir)" value={String(speakerObj.name ?? '')} onchange={(e) => patchNested('speakerOverlay', 'name', e.currentTarget.value)} disabled={selectedTrackLocked} />
            <input class="text-input" placeholder="Rôle" value={String(speakerObj.role ?? '')} onchange={(e) => patchNested('speakerOverlay', 'role', e.currentTarget.value)} disabled={selectedTrackLocked} />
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
      {rendering ? 'Recalcul 30 fps en cours…' : 'Recalculer la scène (~3 s)'}
    </button>

    {#if hasRecipe}
      <div class="flat-section-title">Manipulation libre (Voie 1)</div>
      <div class="insp-hint">
        Glisse directement les éléments ou double-clique les textes sur le lecteur, ou éclate cette scène en pistes natives (Image, Texte, Graphique).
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
        onclick={() => void unpackToNativeLayers()}
      >
        {unpacking ? 'Éclatement en cours…' : 'Éclater en calques natifs (60 fps)'}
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
  .mc-ok {
    font-size: 11px;
    color: var(--accent);
    padding: 4px 6px;
    border-radius: 5px;
    background: var(--bg-surface);
    border: 1px solid var(--separator);
  }
</style>
