/** Store unifié LiveScene v1 (Lots MC4.1 → LS3.1) :
 *  - 1 seule vérité vivante à 60 fps conservée entre les vues (zéro reset au switch Montage ↔ Scène)
 *  - Mutations DOM instantanées + mise à jour optimiste synchrone des calques/barres à 60 fps
 *  - Préchargement silencieux des scènes adjacentes (transition fluide sans écran de chargement)
 *  - Couche `sceneOverrides` séparée + Undo/Redo (Ctrl+Z / Ctrl+Y) */

import { bridge } from '../ipc';
import type { Composition } from '../types';
import { app } from '../state.svelte';
import { studio } from '../studio.svelte';
import { workspaceLeases } from '../workspaceLeases.svelte';

export type JsonObj = Record<string, unknown>;

export interface LiveElementComputedStyle {
  color: string;
  bgColor: string;
  fontSizePx: number;
  borderRadiusPx: number;
  textAlign: string;
  opacity: number;
}

export interface LiveElementOverride {
  dx?: number;
  dy?: number;
  scale?: number;
  scaleX?: number;
  scaleY?: number;
  rotationDeg?: number;
  opacity?: number;
  hidden?: boolean;
  locked?: boolean;
  color?: string;
  bgColor?: string;
  fontSizePx?: number;
  fontFamily?: string;
  fontWeight?: string;
  textAlign?: string;
  borderRadiusPx?: number;
  zIndex?: number;
  text?: string;
  imagePath?: string;
  imageUrl?: string;
  startSec?: number;
  durationSec?: number;
  enterPreset?: string;
  exitPreset?: string;
}

export interface LiveAddedElement extends LiveElementOverride {
  id: string;
  kind: 'text' | 'badge' | 'image' | 'arrow';
  label?: string;
  xPct?: number;
  yPct?: number;
  widthPx?: number;
  heightPx?: number;
}

export interface LiveSceneOverrides {
  elements: Record<string, LiveElementOverride>;
  added: LiveAddedElement[];
}

export interface LiveSceneLayerInfo {
  id: string;
  label: string;
  kind: string;
  isAdded: boolean;
  order: number;
  startSec: number;
  durationSec: number;
  hidden: boolean;
  locked: boolean;
  text: string;
  textPath: string | null;
  numPath: string | null;
  rect: { x: number; y: number; w: number; h: number };
  computedStyle?: LiveElementComputedStyle;
  override: LiveElementOverride;
}

export interface LiveSceneIndexItem {
  clipId: string;
  trackId: string;
  startUs: number;
  durationUs: number;
  component: string;
  linkedSfxClipIds: string[];
  updatedAtMs: number;
}

interface CachedSceneBundle {
  clipId: string;
  compositionId: string | null;
  compositionRevision: number | null;
  component: string;
  durationSec: number;
  width: number;
  height: number;
  params: JsonObj;
  overrides: LiveSceneOverrides;
  html: string;
  htmlStale?: boolean;
  linkedSfxClipIds: string[];
}

export const MOTION_CRAFT_COMPONENTS = [
  { id: 'kinetic_stat_hero', label: 'Compteur Statistique Héro' },
  { id: 'proportional_bar_duel', label: 'Duel de Barres Proportionnelles' },
  { id: 'workflow_pipeline_flow', label: 'Schéma Pipeline (ByteByteGo)' },
  { id: 'ui_zoom_spotlight', label: 'Zoom & Feutre sur Capture UI' },
  { id: 'clean_typo_punch', label: 'Typographie Pure / B-Roll' },
  { id: 'stacked_ui_cards', label: 'Cartes UI Inclinées (CodeHead)' },
  { id: 'split_verdict_matrix', label: 'Matrice Verdict Comparatif' },
  { id: 'chapter_card_clean', label: 'Carte de Chapitre Épurée' },
  { id: 'custom_html', label: 'Scène Libre HTML / SVG / GSAP' },
] as const;

export const MOTION_CRAFT_PREFIXES = MOTION_CRAFT_COMPONENTS.map((c) => `${c.id}_`);

export function isMotionCraftHaystack(haystack: string): boolean {
  const low = haystack.replace(/\\/g, '/').toLowerCase();
  return (
    low.includes('/motion_craft/') ||
    low.includes('/motion-craft-cache/') ||
    MOTION_CRAFT_PREFIXES.some((p) => low.includes(p))
  );
}

export function normalizeOverrides(raw: unknown): LiveSceneOverrides {
  const out: LiveSceneOverrides = { elements: {}, added: [] };
  if (raw && typeof raw === 'object') {
    const obj = raw as Record<string, unknown>;
    if (obj.elements && typeof obj.elements === 'object' && !Array.isArray(obj.elements)) {
      out.elements = JSON.parse(JSON.stringify(obj.elements)) as Record<string, LiveElementOverride>;
    }
    if (Array.isArray(obj.added)) {
      out.added = JSON.parse(JSON.stringify(obj.added)) as LiveAddedElement[];
    }
  }
  return out;
}

export function defaultParamsForComponent(compId: string): JsonObj {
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
    case 'custom_html':
      return {
        html: '<div data-tc-id="hero" data-tc-label="Titre Libre" data-tc-kind="text" style="font-size:78px;font-weight:900;text-align:center;">Scène HTML / GSAP Libre</div>',
        css: '',
        script: 'if (gsap) gsap.from("[data-tc-id=hero]", { y: 36, opacity: 0, duration: 0.6, ease: "power3.out" });',
        useGsap: true,
      };
    default:
      return {
        kicker: 'BENCHLAB',
        lines: ['Première ligne', 'Deuxième ligne'],
        accentWord: 'ligne',
      };
  }
}

export function setNestedValue(root: JsonObj, dottedPath: string, value: unknown): JsonObj {
  const cloned = JSON.parse(JSON.stringify(root)) as JsonObj;
  const parts = dottedPath.split('.').filter(Boolean);
  if (parts.length === 0) return cloned;
  let cursor: unknown = cloned;
  for (let i = 0; i < parts.length - 1; i += 1) {
    const part = parts[i];
    const nextIsIdx = /^\d+$/.test(parts[i + 1]);
    if (Array.isArray(cursor)) {
      const idx = Number(part);
      if (!cursor[idx] || typeof cursor[idx] !== 'object') {
        cursor[idx] = nextIsIdx ? [] : {};
      }
      cursor = cursor[idx];
    } else if (cursor && typeof cursor === 'object') {
      const obj = cursor as JsonObj;
      if (!obj[part] || typeof obj[part] !== 'object') {
        obj[part] = nextIsIdx ? [] : {};
      }
      cursor = obj[part];
    }
  }
  const last = parts[parts.length - 1];
  if (Array.isArray(cursor)) {
    cursor[Number(last)] = value;
  } else if (cursor && typeof cursor === 'object') {
    (cursor as JsonObj)[last] = value;
  }
  return cloned;
}

const revDiffers = (a: number | null, b: number | null): boolean => a !== null && b !== null && a !== b;

class LiveSceneStore {
  clipId = $state<string | null>(null);
  compositionId = $state<string | null>(null);
  hasRecipe = $state<boolean>(false);
  component = $state<string>('clean_typo_punch');
  durationSec = $state<number>(3.0);
  originalDurationSec = $state<number>(3.0);
  sceneWidth = $state<number>(1920);
  sceneHeight = $state<number>(1080);
  params = $state<JsonObj>({});
  sceneOverrides = $state<LiveSceneOverrides>({ elements: {}, added: [] });
  layers = $state<LiveSceneLayerInfo[]>([]);
  linkedSfxClipIds = $state<string[]>([]);
  liveHtml = $state<string | null>(null);
  selectedElementId = $state<string | null>(null);
  mp4Dirty = $state<boolean>(false);
  loading = $state<boolean>(false);
  saving = $state<boolean>(false);
  baking = $state<boolean>(false);
  unpacking = $state<boolean>(false);
  loadError = $state<string | null>(null);
  statusMessage = $state<string | null>(null);
  dismissedClipId = $state<string | null>(null);
  paramsVersion = $state<number>(0);

  liveSceneIndex = $state<Record<string, LiveSceneIndexItem>>({});
  private indexedCompKey = '';
  private trackedCompId: string | null = null;
  private sceneCache = new Map<string, CachedSceneBundle>();
  private prefetchInflight = new Set<string>();
  private iframePosters = new Set<(msg: Record<string, unknown>) => void>();

  private undoStack = $state<string[]>([]);
  private redoStack = $state<string[]>([]);
  private loadSeq = 0;
  /** Révision de la composition lue pour la scène affichée : une seule relecture par révision. */
  private loadedRev: number | null = null;
  private saveTimer: number | null = null;
  private htmlTimer: number | null = null;

  get selectedBoxId(): string | null {
    return this.selectedElementId;
  }
  set selectedBoxId(val: string | null) {
    this.selectedElementId = val;
  }

  get selectedLayer(): LiveSceneLayerInfo | null {
    if (!this.selectedElementId) return null;
    return this.layers.find((l) => l.id === this.selectedElementId) ?? null;
  }

  private get hasUnsavedEdits(): boolean {
    return this.saving || this.saveTimer !== null;
  }

  get canUndo(): boolean {
    return this.undoStack.length > 0;
  }

  get canRedo(): boolean {
    return this.redoStack.length > 0;
  }

  get hasOverrides(): boolean {
    return (
      Object.keys(this.sceneOverrides.elements).length > 0 ||
      this.sceneOverrides.added.length > 0 ||
      Boolean(this.params.boxOffsets && Object.keys(this.params.boxOffsets as JsonObj).length > 0)
    );
  }

  get hasBoxOffsets(): boolean {
    return this.hasOverrides;
  }

  isKnownLiveSceneClip(clipId: string): boolean {
    return Boolean(this.liveSceneIndex[clipId]);
  }

  registerIframeBridge(poster: (msg: Record<string, unknown>) => void): () => void {
    this.iframePosters.add(poster);
    return () => this.iframePosters.delete(poster);
  }

  private broadcastToIframes(msg: Record<string, unknown>): void {
    for (const post of this.iframePosters) {
      try {
        post(msg);
      } catch {
        // ignore
      }
    }
  }

  /** Ne réinitialise QUE lorsque la composition active change réellement (jamais lors d'un switch de vue !). */
  syncCompositionContext(nextCompId: string | null): void {
    if (this.trackedCompId === null) {
      this.trackedCompId = nextCompId;
      return;
    }
    if (nextCompId !== this.trackedCompId) {
      this.trackedCompId = nextCompId;
      this.reset();
    }
  }

  reset(): void {
    if (this.saveTimer !== null) window.clearTimeout(this.saveTimer);
    if (this.htmlTimer !== null) window.clearTimeout(this.htmlTimer);
    this.saveTimer = null;
    this.htmlTimer = null;
    this.clipId = null;
    this.compositionId = null;
    this.hasRecipe = false;
    this.liveHtml = null;
    this.layers = [];
    this.selectedElementId = null;
    this.sceneOverrides = { elements: {}, added: [] };
    this.linkedSfxClipIds = [];
    this.mp4Dirty = false;
    this.loadError = null;
    this.statusMessage = null;
    this.dismissedClipId = null;
    this.undoStack = [];
    this.redoStack = [];
    this.sceneCache.clear();
    this.prefetchInflight.clear();
  }

  async syncCompositionLiveScenes(projectId: string | null, compositionId: string | null, revision?: number): Promise<void> {
    if (!projectId || !compositionId) {
      this.liveSceneIndex = {};
      this.indexedCompKey = '';
      return;
    }
    const key = `${projectId}::${compositionId}::${revision ?? 0}`;
    if (key === this.indexedCompKey) return;
    this.indexedCompKey = key;
    try {
      const res = await bridge.call<{ scenes?: LiveSceneIndexItem[] }>('studio.motion.craft.list_live_scenes', {
        projectId,
        compositionId,
      });
      const next: Record<string, LiveSceneIndexItem> = {};
      for (const s of res?.scenes ?? []) {
        if (s && s.clipId) next[s.clipId] = s;
      }
      this.liveSceneIndex = next;
      const cur = this.compositionId === compositionId ? next[this.clipId ?? ''] : undefined;
      if (cur) void this.loadClip(cur.clipId, (studio.playheadUs - cur.startUs) / 1_000_000);
    } catch {
      // ignore transient errors
    }
  }

  private snapshotForUndo(): string {
    return JSON.stringify({ params: this.params, overrides: this.sceneOverrides });
  }

  private pushUndoCheckpoint(): void {
    const snap = this.snapshotForUndo();
    const last = this.undoStack[this.undoStack.length - 1];
    if (snap === last) return;
    this.undoStack = [...this.undoStack.slice(-39), snap];
    this.redoStack = [];
  }

  private syncLayersOptimistically(): void {
    const ov = this.sceneOverrides;
    const nextLayers: LiveSceneLayerInfo[] = [];
    const seenIds = new Set<string>();

    for (const layer of this.layers) {
      if (layer.isAdded) {
        const added = ov.added.find((a) => a.id === layer.id);
        if (!added) continue;
        seenIds.add(layer.id);
        nextLayers.push({
          ...layer,
          label: added.label || layer.label,
          startSec: typeof added.startSec === 'number' ? added.startSec : layer.startSec,
          durationSec: typeof added.durationSec === 'number' ? added.durationSec : layer.durationSec,
          hidden: Boolean(added.hidden),
          locked: Boolean(added.locked),
          text: typeof added.text === 'string' ? added.text : layer.text,
          override: { ...added },
        });
      } else {
        const elOv = ov.elements[layer.id] ?? {};
        seenIds.add(layer.id);
        nextLayers.push({
          ...layer,
          startSec: typeof elOv.startSec === 'number' ? elOv.startSec : layer.startSec,
          durationSec: typeof elOv.durationSec === 'number' ? elOv.durationSec : layer.durationSec,
          hidden: Boolean(elOv.hidden),
          locked: Boolean(elOv.locked),
          text: typeof elOv.text === 'string' ? elOv.text : layer.text,
          override: { ...elOv },
        });
      }
    }

    for (const added of ov.added) {
      if (seenIds.has(added.id)) continue;
      nextLayers.push({
        id: added.id,
        label: added.label || added.kind,
        kind: added.kind,
        isAdded: true,
        order: nextLayers.length,
        startSec: typeof added.startSec === 'number' ? added.startSec : 0,
        durationSec: typeof added.durationSec === 'number' ? added.durationSec : this.durationSec,
        hidden: Boolean(added.hidden),
        locked: Boolean(added.locked),
        text: String(added.text ?? ''),
        textPath: null,
        numPath: null,
        rect: { x: 0, y: 0, w: 0, h: 0 },
        override: { ...added },
      });
    }

    this.layers = nextLayers;
  }

  undo(localTimeSec = 0): void {
    if (this.undoStack.length === 0) return;
    const current = this.snapshotForUndo();
    const prev = this.undoStack[this.undoStack.length - 1];
    this.undoStack = this.undoStack.slice(0, -1);
    this.redoStack = [...this.redoStack.slice(-39), current];
    try {
      const parsed = JSON.parse(prev) as { params: JsonObj; overrides: LiveSceneOverrides };
      const paramsChanged = JSON.stringify(parsed.params) !== JSON.stringify(this.params);
      this.params = parsed.params;
      this.sceneOverrides = normalizeOverrides(parsed.overrides);
      this.paramsVersion += 1;
      this.syncLayersOptimistically();
      this.updateCacheForCurrent(paramsChanged);
      this.broadcastToIframes({ type: 'ls-set-overrides', overrides: this.sceneOverrides });
      if (paramsChanged) this.scheduleHtmlRefresh(localTimeSec);
      this.scheduleSaveRecipe();
    } catch {
      // ignore
    }
  }

  redo(localTimeSec = 0): void {
    if (this.redoStack.length === 0) return;
    const current = this.snapshotForUndo();
    const next = this.redoStack[this.redoStack.length - 1];
    this.redoStack = this.redoStack.slice(0, -1);
    this.undoStack = [...this.undoStack.slice(-39), current];
    try {
      const parsed = JSON.parse(next) as { params: JsonObj; overrides: LiveSceneOverrides };
      const paramsChanged = JSON.stringify(parsed.params) !== JSON.stringify(this.params);
      this.params = parsed.params;
      this.sceneOverrides = normalizeOverrides(parsed.overrides);
      this.paramsVersion += 1;
      this.syncLayersOptimistically();
      this.updateCacheForCurrent(paramsChanged);
      this.broadcastToIframes({ type: 'ls-set-overrides', overrides: this.sceneOverrides });
      if (paramsChanged) this.scheduleHtmlRefresh(localTimeSec);
      this.scheduleSaveRecipe();
    } catch {
      // ignore
    }
  }

  private updateCacheForCurrent(markHtmlStale = false): void {
    if (!this.clipId || !this.liveHtml) return;
    const cacheKey = `${this.compositionId ?? ''}::${this.clipId}`;
    this.sceneCache.set(cacheKey, {
      clipId: this.clipId,
      compositionId: this.compositionId,
      compositionRevision: this.loadedRev,
      component: this.component,
      durationSec: this.durationSec,
      width: this.sceneWidth,
      height: this.sceneHeight,
      params: JSON.parse(JSON.stringify(this.params)) as JsonObj,
      overrides: JSON.parse(JSON.stringify(this.sceneOverrides)) as LiveSceneOverrides,
      html: this.liveHtml,
      htmlStale: markHtmlStale,
      linkedSfxClipIds: [...this.linkedSfxClipIds],
    });
  }

  private prefetchAdjacentLiveScenes(currentClipId: string): void {
    const pid = app.activeProject.projectId;
    const cid = studio.activeCompId || null;
    if (!pid || !cid) return;
    const sorted = Object.values(this.liveSceneIndex).sort((a, b) => a.startUs - b.startUs);
    const idx = sorted.findIndex((s) => s.clipId === currentClipId);
    if (idx < 0) return;
    const rev = studio.activeComp?.revision ?? null;
    const candidates = [sorted[idx + 1], sorted[idx + 2], sorted[idx - 1]].filter(
      (s): s is LiveSceneIndexItem => Boolean(s),
    );
    for (const item of candidates) {
      const cacheKey = `${cid}::${item.clipId}`;
      const existing = this.sceneCache.get(cacheKey);
      if ((existing && !existing.htmlStale && !revDiffers(existing.compositionRevision, rev)) || this.prefetchInflight.has(cacheKey)) continue;
      this.prefetchInflight.add(cacheKey);
      void bridge
        .call<Record<string, unknown>>('studio.motion.craft.preview_html', {
          projectId: pid,
          compositionId: cid,
          clipId: item.clipId,
          initialTimeSec: 0,
          interactive: true,
          mediaUrlTemplate: bridge.mediaUrlTemplate(),
        })
        .then((res) => {
          if (res?.found && typeof res.html === 'string' && res.html.length > 0) {
            this.sceneCache.set(cacheKey, {
              clipId: item.clipId,
              compositionId: cid,
              compositionRevision: rev,
              component: String(res.component ?? item.component),
              durationSec: Number(res.durationSec ?? item.durationUs / 1_000_000),
              width: Number(res.width ?? studio.activeComp?.width ?? 1920),
              height: Number(res.height ?? studio.activeComp?.height ?? 1080),
              params:
                res.params && typeof res.params === 'object'
                  ? (JSON.parse(JSON.stringify(res.params)) as JsonObj)
                  : {},
              overrides: normalizeOverrides(res.sceneOverrides),
              html: res.html,
              htmlStale: false,
              linkedSfxClipIds: Array.isArray(res.linkedSfxClipIds)
                ? (res.linkedSfxClipIds as string[])
                : [],
            });
          }
        })
        .catch(() => undefined)
        .finally(() => {
          this.prefetchInflight.delete(cacheKey);
        });
    }
  }

  private async refreshCacheHtmlOnly(targetClipId: string, initialTimeSec: number): Promise<void> {
    const pid = app.activeProject.projectId;
    const cid = studio.activeCompId || null;
    if (!pid || !targetClipId || this.clipId !== targetClipId) return;
    try {
      const res = await bridge.call<Record<string, unknown>>('studio.motion.craft.preview_html', {
        projectId: pid,
        compositionId: cid || undefined,
        clipId: targetClipId,
        component: this.component,
        durationSec: Math.max(0.8, Math.min(20, Number(this.durationSec) || 3)),
        params: this.sanitizeParams(this.params),
        sceneOverrides: this.sceneOverrides,
        initialTimeSec: Math.max(0, initialTimeSec),
        interactive: true,
        mediaUrlTemplate: bridge.mediaUrlTemplate(),
      });
      if (this.clipId !== targetClipId) return;
      if (res?.found && typeof res.html === 'string' && res.html.length > 0) {
        const cacheKey = `${cid ?? ''}::${targetClipId}`;
        const prev = this.sceneCache.get(cacheKey);
        if (prev) {
          prev.html = res.html;
          prev.htmlStale = false;
        }
      }
    } catch {
      // ignore
    }
  }

  async loadClip(targetClipId: string, initialTimeSec = 0, force = false): Promise<void> {
    const pid = app.activeProject.projectId;
    const cid = studio.activeCompId || null;
    if (!pid || !targetClipId) return;
    const cacheKey = `${cid ?? ''}::${targetClipId}`;
    const currentRev = studio.activeComp?.revision ?? null;
    let cached = !force ? this.sceneCache.get(cacheKey) : undefined;
    if (cached && revDiffers(cached.compositionRevision, currentRev)) cached = undefined;
    const shown = !force && this.clipId === targetClipId && this.compositionId === cid && Boolean(this.liveHtml);
    // Scène à l'écran mais composition plus récente : relecture silencieuse, jamais par-dessus une retouche.
    const recheck = shown && revDiffers(this.loadedRev, currentRev);

    if (shown && (recheck ? this.hasUnsavedEdits : !cached?.htmlStale)) {
      if (!recheck) this.prefetchAdjacentLiveScenes(targetClipId);
      return;
    }

    if (cached && !cached.htmlStale) {
      const sameClip = this.clipId === targetClipId;
      this.clipId = targetClipId;
      this.compositionId = cid;
      this.hasRecipe = true;
      this.component = cached.component;
      this.durationSec = cached.durationSec;
      this.originalDurationSec = cached.durationSec;
      this.sceneWidth = cached.width;
      this.sceneHeight = cached.height;
      this.params = JSON.parse(JSON.stringify(cached.params)) as JsonObj;
      this.sceneOverrides = JSON.parse(JSON.stringify(cached.overrides)) as LiveSceneOverrides;
      this.linkedSfxClipIds = [...cached.linkedSfxClipIds];
      this.loadedRev = cached.compositionRevision;
      this.liveHtml = cached.html;
      if (!sameClip) {
        this.selectedElementId = null;
        this.layers = [];
        this.undoStack = [];
        this.redoStack = [];
      }
      this.loadError = null;
      this.paramsVersion += 1;
      this.prefetchAdjacentLiveScenes(targetClipId);
      return;
    }

    const seq = ++this.loadSeq;
    this.loadedRev = currentRev;
    if (!recheck) {
      this.loading = true;
      this.loadError = null;
      this.statusMessage = null;
    }
    if (this.clipId !== targetClipId) {
      this.selectedElementId = null;
      this.layers = [];
      this.undoStack = [];
      this.redoStack = [];
    }
    this.clipId = targetClipId;
    this.compositionId = cid;

    const clipRef = studio.allClips.find((c) => c.clipId === targetClipId);
    const clipDurSec = Number(((clipRef?.durationUs ?? 3_000_000) / 1_000_000).toFixed(3));

    try {
      const res = await bridge.call<Record<string, unknown>>('studio.motion.craft.preview_html', {
        projectId: pid,
        compositionId: cid || undefined,
        clipId: targetClipId,
        initialTimeSec: Math.max(0, initialTimeSec),
        interactive: true,
        mediaUrlTemplate: bridge.mediaUrlTemplate(),
      });
      if (seq !== this.loadSeq || (recheck && this.hasUnsavedEdits)) return;
      if (res?.found && typeof res.html === 'string' && res.html.length > 0) {
        const signature = () => `${this.component}|${this.durationSec}|${this.snapshotForUndo()}`;
        const before = signature();
        this.hasRecipe = true;
        this.component = String(res.component ?? 'clean_typo_punch');
        this.durationSec = Number(res.durationSec ?? clipDurSec);
        this.originalDurationSec = clipDurSec;
        this.sceneWidth = Number(res.width ?? studio.activeComp?.width ?? 1920);
        this.sceneHeight = Number(res.height ?? studio.activeComp?.height ?? 1080);
        this.params =
          res.params && typeof res.params === 'object'
            ? (JSON.parse(JSON.stringify(res.params)) as JsonObj)
            : {};
        this.sceneOverrides = normalizeOverrides(res.sceneOverrides);
        this.linkedSfxClipIds = Array.isArray(res.linkedSfxClipIds)
          ? (res.linkedSfxClipIds as string[])
          : [];
        this.mp4Dirty = Boolean(res.mp4Dirty);
        // Scène inchangée (simple retouche de la timeline) : on ne recharge pas l'iframe.
        if (!recheck || signature() !== before) {
          this.liveHtml = res.html;
          this.paramsVersion += 1;
        }
        this.updateCacheForCurrent(false);
        this.prefetchAdjacentLiveScenes(targetClipId);
      } else {
        this.hasRecipe = false;
        this.liveHtml = null;
        this.layers = [];
        this.sceneOverrides = { elements: {}, added: [] };
        this.mp4Dirty = false;
        const lowLabel = (clipRef?.label ?? '').toLowerCase();
        const guessed =
          MOTION_CRAFT_COMPONENTS.find((c) => lowLabel.includes(c.id))?.id ?? 'clean_typo_punch';
        this.component = guessed;
        this.durationSec = clipDurSec;
        this.originalDurationSec = clipDurSec;
        this.params = defaultParamsForComponent(guessed);
        this.paramsVersion += 1;
      }
    } catch (err) {
      if (seq !== this.loadSeq || recheck) return;
      this.loadError = err instanceof Error ? err.message : String(err);
      this.liveHtml = null;
    } finally {
      if (seq === this.loadSeq) this.loading = false;
    }
  }

  private sanitizeParams(raw: JsonObj): JsonObj {
    const clean = JSON.parse(JSON.stringify(raw)) as JsonObj;
    const bd = clean.backdrop as JsonObj | undefined;
    if (bd && (!bd.mediaPath || String(bd.mediaPath).trim() === '')) {
      delete clean.backdrop;
    }
    const sp = clean.speakerOverlay as JsonObj | undefined;
    if (sp && (sp.enabled === false || !sp.name || String(sp.name).trim() === '')) {
      delete clean.speakerOverlay;
    }
    return clean;
  }

  private scheduleSaveRecipe(): void {
    if (this.saveTimer !== null) window.clearTimeout(this.saveTimer);
    const targetClipId = this.clipId;
    if (!targetClipId) return;
    this.saveTimer = window.setTimeout(() => {
      this.saveTimer = null;
      void this.saveRecipeNow(targetClipId);
    }, 200);
  }

  private scheduleHtmlRefresh(initialTimeSec: number): void {
    if (this.htmlTimer !== null) window.clearTimeout(this.htmlTimer);
    const targetClipId = this.clipId;
    if (!targetClipId) return;
    this.htmlTimer = window.setTimeout(() => {
      this.htmlTimer = null;
      void this.refreshLiveHtmlNow(targetClipId, initialTimeSec);
    }, 120);
  }

  async saveRecipeNow(targetClipId?: string): Promise<void> {
    const cidClip = targetClipId ?? this.clipId;
    const pid = app.activeProject.projectId;
    const compId = studio.activeCompId;
    if (!pid || !cidClip) return;
    this.saving = true;
    try {
      workspaceLeases.touchHumanActivity(pid, 'timeline_all', compId || '*');
      const res = await bridge.call<{ composition?: Composition }>('studio.motion.craft.save_recipe', {
        projectId: pid,
        compositionId: compId || undefined,
        clipId: cidClip,
        component: this.component,
        durationSec: Math.max(0.8, Math.min(20, Number(this.durationSec) || 3)),
        params: this.sanitizeParams(this.params),
        sceneOverrides: this.sceneOverrides,
      });
      this.hasRecipe = true;
      this.mp4Dirty = true;
      const saved = res?.composition;
      if (saved) {
        // Seule cette scène a changé : les autres copies à jour suivent la nouvelle révision.
        for (const b of this.sceneCache.values()) {
          if (b.clipId === cidClip || b.compositionRevision === saved.revision - 1) b.compositionRevision = saved.revision;
        }
        if (this.clipId === cidClip) this.loadedRev = saved.revision;
        studio.replaceComposition(saved, { activate: false });
      }
    } catch (err) {
      app.notify('error', err instanceof Error ? err.message : 'Sauvegarde recette impossible.');
    } finally {
      this.saving = false;
    }
  }

  async refreshLiveHtmlNow(targetClipId: string, initialTimeSec: number): Promise<void> {
    const pid = app.activeProject.projectId;
    const compId = studio.activeCompId;
    if (!pid || !targetClipId || this.clipId !== targetClipId) return;
    try {
      const res = await bridge.call<Record<string, unknown>>('studio.motion.craft.preview_html', {
        projectId: pid,
        compositionId: compId || undefined,
        clipId: targetClipId,
        component: this.component,
        durationSec: Math.max(0.8, Math.min(20, Number(this.durationSec) || 3)),
        params: this.sanitizeParams(this.params),
        sceneOverrides: this.sceneOverrides,
        initialTimeSec: Math.max(0, initialTimeSec),
        interactive: true,
        mediaUrlTemplate: bridge.mediaUrlTemplate(),
      });
      if (this.clipId !== targetClipId) return;
      if (res?.found && typeof res.html === 'string' && res.html.length > 0) {
        this.liveHtml = res.html;
        this.updateCacheForCurrent(false);
      }
    } catch {
      // ignore transient preview errors while typing
    }
  }

  selectElement(id: string | null): void {
    this.selectedElementId = id;
    this.broadcastToIframes({ type: 'ls-select', elementId: id });
  }

  /** Modifie un élément EN DIRECT (0 rechargement d'iframe, 60fps synchrone dans la sous-timeline, persistance auto). */
  patchElementOverride(elementId: string, patch: Partial<LiveElementOverride>, skipUndo = false): void {
    if (!elementId) return;
    if (!skipUndo) this.pushUndoCheckpoint();
    const next = normalizeOverrides(this.sceneOverrides);
    const addedIdx = next.added.findIndex((a) => a.id === elementId);
    if (addedIdx >= 0) {
      const merged = { ...next.added[addedIdx], ...patch };
      if (patch.imagePath && patch.imagePath.trim()) {
        merged.imageUrl = bridge.mediaUrl(patch.imagePath.trim());
      }
      next.added[addedIdx] = merged;
    } else {
      const cur = { ...(next.elements[elementId] ?? {}), ...patch };
      if (patch.imagePath && patch.imagePath.trim()) {
        cur.imageUrl = bridge.mediaUrl(patch.imagePath.trim());
      }
      next.elements[elementId] = cur;
    }
    this.sceneOverrides = next;
    this.paramsVersion += 1;
    this.mp4Dirty = true;
    this.syncLayersOptimistically();
    this.updateCacheForCurrent(false);
    this.broadcastToIframes({ type: 'ls-set-overrides', overrides: next });
    this.scheduleSaveRecipe();
  }

  /** Édite le texte ou chiffre d'un élément directement depuis l'Inspecteur `Élément`. */
  updateLayerContent(layer: LiveSceneLayerInfo, nextValue: string, localTimeSec = 0): void {
    if (layer.isAdded) {
      this.patchElementOverride(layer.id, { text: nextValue });
      return;
    }
    if (layer.numPath) {
      const num = Number(nextValue.replace(/[^\d.-]/g, ''));
      if (!Number.isFinite(num)) return;
      const nextParams = setNestedValue(this.params, layer.numPath, num);
      this.setParamsFromInspector(nextParams, localTimeSec);
      return;
    }
    if (layer.textPath) {
      const nextParams = setNestedValue(this.params, layer.textPath, nextValue);
      this.setParamsFromInspector(nextParams, localTimeSec);
      return;
    }
    this.patchElementOverride(layer.id, { text: nextValue });
  }

  addElement(kind: 'text' | 'badge' | 'image' | 'arrow', extra?: Partial<LiveAddedElement>): string {
    this.pushUndoCheckpoint();
    const id = `added_${kind}_${Date.now().toString(36)}`;
    const next = normalizeOverrides(this.sceneOverrides);
    const defaults: Record<typeof kind, Partial<LiveAddedElement>> = {
      text: { label: 'Texte libre', text: 'Nouveau texte', fontSizePx: 54, color: '#F8FAFC', bgColor: 'transparent', enterPreset: 'fade' },
      badge: { label: 'Badge', text: 'NOUVEAU', fontSizePx: 26, color: '#111318', bgColor: '#F59E0B', borderRadiusPx: 999, enterPreset: 'pop' },
      arrow: { label: 'Flèche', color: '#F59E0B', widthPx: 220, enterPreset: 'fade' },
      image: { label: 'Image libre', widthPx: 420, heightPx: 260, borderRadiusPx: 14, enterPreset: 'fade' },
    };
    const item: LiveAddedElement = {
      id,
      kind,
      xPct: 50,
      yPct: 50,
      startSec: 0,
      durationSec: Math.max(0.5, Number(this.durationSec) || 3),
      ...defaults[kind],
      ...extra,
    };
    if (item.imagePath && !item.imageUrl) {
      item.imageUrl = bridge.mediaUrl(item.imagePath);
    }
    next.added.push(item);
    this.sceneOverrides = next;
    this.paramsVersion += 1;
    this.mp4Dirty = true;
    this.syncLayersOptimistically();
    this.updateCacheForCurrent(false);
    this.broadcastToIframes({ type: 'ls-set-overrides', overrides: next });
    this.selectElement(id);
    this.scheduleSaveRecipe();
    return id;
  }

  duplicateElement(elementId: string): void {
    const next = normalizeOverrides(this.sceneOverrides);
    const added = next.added.find((a) => a.id === elementId);
    if (added) {
      this.addElement(added.kind, {
        ...JSON.parse(JSON.stringify(added)),
        id: undefined,
        label: `${added.label ?? added.kind} (copie)`,
        dx: Number(added.dx ?? 0) + 32,
        dy: Number(added.dy ?? 0) + 28,
      });
      return;
    }
    const layer = this.layers.find((l) => l.id === elementId);
    if (!layer) return;
    this.addElement('text', {
      label: `${layer.label} (copie)`,
      text: layer.text || layer.label,
      dx: Number(layer.override?.dx ?? 0) + 36,
      dy: Number(layer.override?.dy ?? 0) + 36,
      startSec: layer.startSec,
      durationSec: layer.durationSec,
    });
  }

  removeOrHideElement(elementId: string): void {
    this.pushUndoCheckpoint();
    const next = normalizeOverrides(this.sceneOverrides);
    const idx = next.added.findIndex((a) => a.id === elementId);
    if (idx >= 0) {
      next.added.splice(idx, 1);
      if (this.selectedElementId === elementId) this.selectedElementId = null;
    } else {
      const cur = next.elements[elementId] ?? {};
      next.elements[elementId] = { ...cur, hidden: !cur.hidden };
    }
    this.sceneOverrides = next;
    this.paramsVersion += 1;
    this.mp4Dirty = true;
    this.syncLayersOptimistically();
    this.updateCacheForCurrent(false);
    this.broadcastToIframes({ type: 'ls-set-overrides', overrides: next });
    this.scheduleSaveRecipe();
  }

  toggleLayerLocked(elementId: string): void {
    const layer = this.layers.find((l) => l.id === elementId);
    this.patchElementOverride(elementId, { locked: !layer?.locked });
  }

  reorderLayerZ(elementId: string, delta: number): void {
    const layer = this.layers.find((l) => l.id === elementId);
    const curZ = Number(layer?.override?.zIndex ?? 10);
    this.patchElementOverride(elementId, { zIndex: Math.max(1, Math.min(80, curZ + delta)) });
  }

  resetElementOverride(elementId: string): void {
    this.pushUndoCheckpoint();
    const next = normalizeOverrides(this.sceneOverrides);
    delete next.elements[elementId];
    this.sceneOverrides = next;
    this.paramsVersion += 1;
    this.mp4Dirty = true;
    this.syncLayersOptimistically();
    this.updateCacheForCurrent(false);
    this.broadcastToIframes({ type: 'ls-set-overrides', overrides: next });
    this.scheduleSaveRecipe();
  }

  resetBoxOffsets(localTimeSec = 0): void {
    this.pushUndoCheckpoint();
    const nextParams = JSON.parse(JSON.stringify(this.params)) as JsonObj;
    delete nextParams.boxOffsets;
    this.params = nextParams;
    this.sceneOverrides = { elements: {}, added: [] };
    this.paramsVersion += 1;
    this.mp4Dirty = true;
    this.syncLayersOptimistically();
    this.updateCacheForCurrent(true);
    this.broadcastToIframes({ type: 'ls-set-overrides', overrides: this.sceneOverrides });
    this.scheduleSaveRecipe();
    this.scheduleHtmlRefresh(localTimeSec);
  }

  setParamsFromInspector(nextParams: JsonObj, localTimeSec = 0): void {
    this.pushUndoCheckpoint();
    this.params = JSON.parse(JSON.stringify(nextParams)) as JsonObj;
    this.paramsVersion += 1;
    this.mp4Dirty = true;
    this.statusMessage = null;
    this.updateCacheForCurrent(true);
    if (this.hasRecipe) {
      this.scheduleSaveRecipe();
      this.scheduleHtmlRefresh(localTimeSec);
    }
  }

  setComponentFromInspector(nextComp: string, localTimeSec = 0): void {
    this.pushUndoCheckpoint();
    this.component = nextComp;
    if (!this.hasRecipe || nextComp === 'custom_html') {
      this.params = defaultParamsForComponent(nextComp);
    }
    this.paramsVersion += 1;
    this.mp4Dirty = true;
    this.updateCacheForCurrent(true);
    if (this.hasRecipe) {
      this.scheduleSaveRecipe();
      this.scheduleHtmlRefresh(localTimeSec);
    }
  }

  setDurationFromInspector(nextDuration: number): void {
    this.durationSec = Math.max(0.8, Math.min(20, Number(nextDuration) || 3));
    this.mp4Dirty = true;
    this.updateCacheForCurrent(true);
    if (this.hasRecipe) {
      this.scheduleSaveRecipe();
    }
  }

  applyRuntimeMessage(data: Record<string, unknown>, localTimeSec = 0): void {
    const type = String(data.type ?? '');
    if (type === 'ls-ready' || type === 'ls-layers') {
      if (Array.isArray(data.layers)) {
        this.layers = data.layers as LiveSceneLayerInfo[];
      }
      return;
    }
    if (type === 'ls-select') {
      this.selectedElementId = typeof data.elementId === 'string' ? data.elementId : null;
      return;
    }
    if (type === 'ls-override-patch') {
      this.pushUndoCheckpoint();
      if (data.overrides) {
        this.sceneOverrides = normalizeOverrides(data.overrides);
      }
      if (Array.isArray(data.layers)) {
        this.layers = data.layers as LiveSceneLayerInfo[];
      }
      this.paramsVersion += 1;
      this.mp4Dirty = true;
      this.updateCacheForCurrent(false);
      this.scheduleSaveRecipe();
      return;
    }
    if (type === 'ls-text-patch') {
      this.pushUndoCheckpoint();
      if (typeof data.numPath === 'string') {
        const num = Number(data.value);
        if (Number.isFinite(num)) {
          this.params = setNestedValue(this.params, data.numPath, num);
        }
      } else if (typeof data.textPath === 'string') {
        this.params = setNestedValue(this.params, data.textPath, String(data.value ?? ''));
      }
      if (typeof data.elementId === 'string') {
        this.layers = this.layers.map((l) =>
          l.id === data.elementId ? { ...l, text: String(data.value ?? l.text) } : l,
        );
      }
      this.paramsVersion += 1;
      this.mp4Dirty = true;
      this.updateCacheForCurrent(true);
      this.scheduleSaveRecipe();
      if (this.clipId) {
        void this.refreshCacheHtmlOnly(this.clipId, localTimeSec);
      }
      return;
    }
    if (type === 'ls-target-rect-patch' && typeof data.slideIndex === 'number') {
      this.pushUndoCheckpoint();
      const next = JSON.parse(JSON.stringify(this.params)) as JsonObj;
      const slides = Array.isArray(next.slides) ? [...(next.slides as JsonObj[])] : [];
      if (slides[data.slideIndex]) {
        slides[data.slideIndex] = { ...slides[data.slideIndex], targetRectPx: data.targetRectPx };
        next.slides = slides;
        this.params = next;
        this.paramsVersion += 1;
        this.mp4Dirty = true;
        this.updateCacheForCurrent(true);
        this.scheduleSaveRecipe();
        if (this.clipId) {
          void this.refreshCacheHtmlOnly(this.clipId, localTimeSec);
        }
      }
    }
  }

  async bakeMp4(opts?: { syncSfx?: boolean; forceRerender?: boolean; localTimeSec?: number }): Promise<boolean> {
    if (!this.clipId || this.baking) return false;
    if (this.saveTimer !== null) {
      window.clearTimeout(this.saveTimer);
      this.saveTimer = null;
    }
    this.baking = true;
    this.statusMessage = null;
    const targetClipId = this.clipId;
    try {
      const pid = app.activeProject.projectId;
      if (pid) {
        workspaceLeases.touchHumanActivity(pid, 'timeline_all', studio.activeCompId || '*');
      }
      const durChanged = Math.abs(this.durationSec - this.originalDurationSec) >= 0.05;
      const payload: Record<string, unknown> = {
        clipId: targetClipId,
        component: this.component,
        params: this.sanitizeParams(this.params),
        sceneOverrides: this.sceneOverrides,
        syncSfx: opts?.syncSfx ?? true,
        forceRerender: opts?.forceRerender ?? false,
      };
      if (durChanged) {
        payload.durationSec = Math.max(0.8, Math.min(20, Number(this.durationSec) || 3));
      }
      const res = (await studio.mutate('studio.motion.craft.update_clip', payload)) as Record<
        string,
        unknown
      > | null;
      if (res?.ok) {
        this.hasRecipe = true;
        this.mp4Dirty = false;
        this.originalDurationSec = this.durationSec;
        this.statusMessage = 'Rendu MP4 mis à jour.';
        await this.refreshLiveHtmlNow(targetClipId, opts?.localTimeSec ?? 0);
        return true;
      }
      return false;
    } finally {
      this.baking = false;
    }
  }

  async unpackToNativeLayers(keepSourceClip = true): Promise<boolean> {
    if (!this.clipId || this.unpacking) return false;
    if (this.saveTimer !== null) {
      window.clearTimeout(this.saveTimer);
      this.saveTimer = null;
      await this.saveRecipeNow(this.clipId);
    }
    this.unpacking = true;
    this.statusMessage = null;
    const targetClipId = this.clipId;
    try {
      const pid = app.activeProject.projectId;
      if (pid) {
        workspaceLeases.touchHumanActivity(pid, 'timeline_all', studio.activeCompId || '*');
      }
      const res = (await studio.mutate('studio.motion.craft.unpack_layers', {
        clipId: targetClipId,
        keepSourceClip,
        groupLayers: false,
      })) as Record<string, unknown> | null;
      if (res?.ok) {
        const created = Array.isArray(res.createdClipIds) ? (res.createdClipIds as string[]) : [];
        this.reset();
        if (created.length > 0) studio.selectClip(created[0]);
        else studio.selectClip(null);
        app.notify('success', `Scène éclatée en ${created.length} calques indépendants.`);
        return true;
      }
      return false;
    } finally {
      this.unpacking = false;
    }
  }
}

export const motionCraftLive = new LiveSceneStore();
