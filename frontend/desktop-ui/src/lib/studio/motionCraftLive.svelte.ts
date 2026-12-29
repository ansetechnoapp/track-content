/** Store unifié LiveScene v1 (Lots MC4.1 → LS3.1 + CapCut Option C+) :
 *  - 1 seule vérité vivante à 60 fps conservée entre les vues (zéro reset au switch Montage ↔ Scène)
 *  - Focus Scène in-place dans Montage vidéo (`focusedLiveSceneClipId`) façon Clip combiné CapCut
 *  - Alignement `sourceInSec` / `sceneDurationSec` sur les scènes coupées avec Ctrl+B
 *  - Couche `sceneOverrides` séparée ; Ctrl+Z / Ctrl+Y partagent la pile unique `studio.undoStack` */

import { untrack } from 'svelte';
import { bridge } from '../ipc';
import type { Composition } from '../types';
import { app } from '../state.svelte';
import { studio } from '../studio.svelte';
import { workspaceLeases } from '../workspaceLeases.svelte';
import { revealClipInTimeline, studioSelectionSync } from './studioSelectionSync.svelte';
import {
  MOTION_CRAFT_COMPONENTS,
  defaultParamsForComponent,
  mergeLayersWithOverrides,
  normalizeOverrides,
  revDiffers,
  sanitizeSceneParams,
  setNestedValue,
  type CachedSceneBundle,
  type JsonObj,
  type LiveAddedElement,
  type LiveElementOverride,
  type LiveSceneIndexItem,
  type LiveSceneLayerInfo,
  type LiveSceneOverrides,
} from './motionCraftModel';

export * from './motionCraftModel';

class LiveSceneStore {
  clipId = $state<string | null>(null);
  /** Clip LiveScene ouvert en mode Focus Scène in-place dans la timeline basse de Montage vidéo. */
  focusedLiveSceneClipId = $state<string | null>(null);
  compositionId = $state<string | null>(null);
  hasRecipe = $state<boolean>(false);
  component = $state<string>('clean_typo_punch');
  durationSec = $state<number>(3.0);
  originalDurationSec = $state<number>(3.0);
  /** Décalage source dans la scène entière (non nul sur la seconde moitié après Ctrl+B). */
  sourceInSec = $state<number>(0.0);
  /** Durée totale de la scène complète (avant découpe partielle). */
  sceneDurationSec = $state<number>(3.0);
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

  /** Élément survolé, dans l'aperçu ou dans la sous-timeline. */
  hoveredElementId = $state<string | null>(null);
  /** Avance quand une scène entre dans le cache : `sceneCache` n'est pas réactif. */
  private cacheVersion = $state<number>(0);
  /** Un seul instantané d'annulation par geste, jusqu'à la fin de son enregistrement. */
  private pendingGestureUndoPushed = false;
  private saveInFlight: Promise<void> | null = null;
  private sceneProjectId = '';
  private loadSeq = 0;
  /** Révision de la composition lue pour la scène affichée : une seule relecture par révision. */
  private loadedRev: number | null = null;
  private saveTimer: number | null = null;
  private htmlTimer: number | null = null;
  private lastHumanLeaseTouchMs = 0;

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
    return studio.canUndo;
  }

  get canRedo(): boolean {
    return studio.canRedo;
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

  /** Le MP4 du clip ne montre plus la scène actuelle : seule l'iframe vivante dit vrai. */
  isSceneDirty(clipId: string): boolean {
    if (this.clipId === clipId && this.hasRecipe) return this.mp4Dirty;
    void this.cacheVersion;
    const cached = this.sceneCache.get(`${studio.activeCompId || ''}::${clipId}`);
    if (cached && !revDiffers(cached.compositionRevision, studio.activeComp?.revision ?? null)) return Boolean(cached.mp4Dirty);
    return Boolean(this.liveSceneIndex[clipId]?.mp4Dirty);
  }

  /** Prochaine scène déjà en cache qui démarre dans la fenêtre donnée : elle est pré-montée hors écran. */
  standbyScene(currentClipId: string, playheadUs: number, aheadUs = 5_000_000): { clipId: string; html: string; width: number; height: number } | null {
    void this.cacheVersion;
    const next = Object.values(this.liveSceneIndex)
      .filter((s) => s.clipId !== currentClipId && s.startUs > playheadUs && s.startUs - playheadUs <= aheadUs)
      .sort((a, b) => a.startUs - b.startUs)[0];
    if (!next) return null;
    const cached = this.sceneCache.get(`${studio.activeCompId || ''}::${next.clipId}`);
    if (!cached || cached.htmlStale || revDiffers(cached.compositionRevision, studio.activeComp?.revision ?? null)) return null;
    return { clipId: next.clipId, html: cached.html, width: cached.width, height: cached.height };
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

  /** Protège la timeline contre une écriture agent concurrente dès le début d'un geste souris. */
  private touchHumanLeaseThrottled(): void {
    const now = Date.now();
    if (now - this.lastHumanLeaseTouchMs < 1000) return;
    const pid = this.sceneProjectId || app.activeProject.projectId;
    if (!pid) return;
    this.lastHumanLeaseTouchMs = now;
    workspaceLeases.touchHumanActivity(pid, 'timeline_all', this.compositionId || studio.activeCompId || '*');
  }

  /** Bascule vers la manipulation du cadre externe du clip (position/échelle/cadrage natif). */
  dismissLiveClip(clipId: string): void {
    this.selectedElementId = null;
    this.hoveredElementId = null;
    this.dismissedClipId = clipId;
    this.broadcastToIframes({ type: 'ls-select', elementId: null });
  }

  /** Option C+ : ouvre la sous-timeline LiveScene sur place dans la zone basse de Montage vidéo. */
  openInPlaceLiveScene(clipId: string): void {
    const comp = studio.activeComp;
    if (!comp || !clipId) return;
    const vclip = comp.video_clips.find((v) => v.clip_id === clipId);
    if (!vclip) return;
    this.focusedLiveSceneClipId = clipId;
    this.dismissedClipId = null;
    studio.selectClip(clipId);
    const clipEnd = vclip.start_us + vclip.duration_us;
    if (studio.playheadUs < vclip.start_us || studio.playheadUs >= clipEnd) {
      studio.seek(vclip.start_us + Math.min(250_000, Math.round(vclip.duration_us * 0.2)));
    }
    const localSec = Math.max(0, (studio.playheadUs - vclip.start_us) / 1_000_000);
    void this.loadClip(clipId, localSec);
  }

  /** Quitte le mode Focus Scène in-place pour revenir immédiatement au montage principal. */
  closeInPlaceLiveScene(): void {
    this.focusedLiveSceneClipId = null;
    this.selectElement(null);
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
    untrack(() => void this.flushPendingSave());
    if (this.htmlTimer !== null) window.clearTimeout(this.htmlTimer);
    this.htmlTimer = null;
    this.hoveredElementId = null;
    this.clipId = null;
    this.focusedLiveSceneClipId = null;
    this.compositionId = null;
    this.hasRecipe = false;
    this.sourceInSec = 0;
    this.sceneDurationSec = 3.0;
    this.liveHtml = null;
    this.layers = [];
    this.selectedElementId = null;
    this.sceneOverrides = { elements: {}, added: [] };
    this.linkedSfxClipIds = [];
    this.mp4Dirty = false;
    this.loadError = null;
    this.statusMessage = null;
    this.dismissedClipId = null;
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

  /** Ce qui oblige à recharger l'iframe ; les retouches, elles, s'appliquent en direct. */
  private sceneSignature(): string {
    return JSON.stringify([this.component, this.durationSec, this.sourceInSec, this.sceneDurationSec, this.params]);
  }

  private ensureGestureUndoSnapshot(): void {
    if (this.pendingGestureUndoPushed || !this.hasRecipe) return;
    studio.recordExternalUndoSnapshot();
    this.pendingGestureUndoPushed = true;
  }

  private syncLayersOptimistically(): void {
    this.layers = mergeLayersWithOverrides(this.layers, this.sceneOverrides, Math.max(this.durationSec, this.sceneDurationSec));
  }

  /** Applique une nouvelle couche de retouches partout : store, cache, iframe et enregistrement. */
  private commitOverrides(next: LiveSceneOverrides): void {
    this.touchHumanLeaseThrottled();
    this.sceneOverrides = next;
    this.paramsVersion += 1;
    this.mp4Dirty = true;
    this.syncLayersOptimistically();
    this.updateCacheForCurrent(false);
    this.broadcastToIframes({ type: 'ls-set-overrides', overrides: next });
    this.scheduleSaveRecipe();
  }

  undo(): void {
    void studio.undo();
  }

  redo(): void {
    void studio.redo();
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
      sourceInSec: this.sourceInSec,
      sceneDurationSec: this.sceneDurationSec,
      width: this.sceneWidth,
      height: this.sceneHeight,
      params: JSON.parse(JSON.stringify(this.params)) as JsonObj,
      overrides: JSON.parse(JSON.stringify(this.sceneOverrides)) as LiveSceneOverrides,
      html: this.liveHtml,
      htmlStale: markHtmlStale,
      mp4Dirty: this.mp4Dirty,
      linkedSfxClipIds: [...this.linkedSfxClipIds],
    });
    this.cacheVersion += 1;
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
            const durSec = Number(res.durationSec ?? item.durationUs / 1_000_000);
            this.sceneCache.set(cacheKey, {
              clipId: item.clipId,
              compositionId: cid,
              compositionRevision: rev,
              component: String(res.component ?? item.component),
              durationSec: durSec,
              sourceInSec: Number(res.sourceInSec ?? 0),
              sceneDurationSec: Number(res.sceneDurationSec ?? durSec),
              width: Number(res.width ?? studio.activeComp?.width ?? 1920),
              height: Number(res.height ?? studio.activeComp?.height ?? 1080),
              params:
                res.params && typeof res.params === 'object'
                  ? (JSON.parse(JSON.stringify(res.params)) as JsonObj)
                  : {},
              overrides: normalizeOverrides(res.sceneOverrides),
              html: res.html,
              htmlStale: false,
              mp4Dirty: Boolean(res.mp4Dirty),
              linkedSfxClipIds: Array.isArray(res.linkedSfxClipIds)
                ? (res.linkedSfxClipIds as string[])
                : [],
            });
            this.cacheVersion += 1;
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
        params: sanitizeSceneParams(this.params),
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
    // Une retouche en attente appartient à la scène quittée : on l'écrit avant de changer de paramètres.
    if (this.clipId && this.clipId !== targetClipId) untrack(() => void this.flushPendingSave());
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
      this.sceneProjectId = pid;
      this.hasRecipe = true;
      this.component = cached.component;
      this.durationSec = cached.durationSec;
      this.originalDurationSec = cached.durationSec;
      this.sourceInSec = Math.max(0, Number(cached.sourceInSec ?? 0));
      this.sceneDurationSec = Math.max(cached.durationSec, Number(cached.sceneDurationSec ?? cached.durationSec));
      this.sceneWidth = cached.width;
      this.sceneHeight = cached.height;
      this.params = JSON.parse(JSON.stringify(cached.params)) as JsonObj;
      this.sceneOverrides = JSON.parse(JSON.stringify(cached.overrides)) as LiveSceneOverrides;
      this.linkedSfxClipIds = [...cached.linkedSfxClipIds];
      this.mp4Dirty = Boolean(cached.mp4Dirty);
      this.loadedRev = cached.compositionRevision;
      this.liveHtml = cached.html;
      if (!sameClip) {
        this.selectedElementId = null;
        this.hoveredElementId = null;
        this.layers = [];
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
      this.hoveredElementId = null;
      this.layers = [];
      // Jamais la scène précédente sous le nom de la nouvelle : le MP4 reste visible en attendant.
      this.liveHtml = null;
      this.mp4Dirty = Boolean(this.liveSceneIndex[targetClipId]?.mp4Dirty);
    }
    this.clipId = targetClipId;
    this.compositionId = cid;
    this.sceneProjectId = pid;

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
        const sceneBefore = this.sceneSignature();
        const overridesBefore = JSON.stringify(this.sceneOverrides);
        const durSec = Number(res.durationSec ?? clipDurSec);
        const srcIn = Math.max(0, Number(res.sourceInSec ?? (clipRef?.sourceInUs ?? 0) / 1_000_000));
        const scDur = Math.max(durSec, Number(res.sceneDurationSec ?? (srcIn + durSec)));
        this.hasRecipe = true;
        this.component = String(res.component ?? 'clean_typo_punch');
        this.durationSec = durSec;
        this.originalDurationSec = clipDurSec;
        this.sourceInSec = srcIn;
        this.sceneDurationSec = scDur;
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
        if (!recheck || this.sceneSignature() !== sceneBefore) {
          this.liveHtml = res.html;
          this.paramsVersion += 1;
        } else if (JSON.stringify(this.sceneOverrides) !== overridesBefore) {
          // Annulation d'une retouche : l'iframe la rejoue sur place, sans se recharger.
          this.paramsVersion += 1;
          this.syncLayersOptimistically();
          this.broadcastToIframes({ type: 'ls-set-overrides', overrides: this.sceneOverrides });
          this.broadcastToIframes({ type: 'ls-seek', timeSec: Math.max(0, initialTimeSec) });
        }
        this.updateCacheForCurrent(false);
        this.prefetchAdjacentLiveScenes(targetClipId);
      } else {
        this.hasRecipe = false;
        this.liveHtml = null;
        this.layers = [];
        this.sceneOverrides = { elements: {}, added: [] };
        this.mp4Dirty = false;
        this.sourceInSec = 0;
        this.sceneDurationSec = clipDurSec;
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

  private scheduleSaveRecipe(): void {
    if (this.saveTimer !== null) window.clearTimeout(this.saveTimer);
    const targetClipId = this.clipId;
    if (!targetClipId) return;
    this.saveTimer = window.setTimeout(() => {
      this.saveTimer = null;
      void this.saveRecipeNow(targetClipId);
    }, 200);
  }

  /** Écrit sans attendre une retouche encore en minuterie : sinon elle effacerait l'annulation qui suit. */
  async flushPendingSave(): Promise<void> {
    if (this.saveTimer !== null) {
      window.clearTimeout(this.saveTimer);
      this.saveTimer = null;
      if (this.clipId) await this.saveRecipeNow(this.clipId);
    } else if (this.saveInFlight) {
      await this.saveInFlight;
    }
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
    const pid = this.sceneProjectId || app.activeProject.projectId;
    const compId = this.compositionId || studio.activeCompId;
    if (!pid || !cidClip) return;
    const run = this.persistRecipe(pid, compId, cidClip);
    this.saveInFlight = run;
    await run;
    if (this.saveInFlight === run) this.saveInFlight = null;
  }

  private async persistRecipe(pid: string, compId: string, cidClip: string): Promise<void> {
    this.saving = true;
    try {
      this.lastHumanLeaseTouchMs = Date.now();
      workspaceLeases.touchHumanActivity(pid, 'timeline_all', compId || '*');
      const res = await bridge.call<{ composition?: Composition }>('studio.motion.craft.save_recipe', {
        projectId: pid,
        compositionId: compId || undefined,
        clipId: cidClip,
        component: this.component,
        durationSec: Math.max(0.8, Math.min(20, Number(this.durationSec) || 3)),
        params: sanitizeSceneParams(this.params),
        sceneOverrides: this.sceneOverrides,
      });
      if (this.clipId === cidClip) {
        this.hasRecipe = true;
        this.mp4Dirty = true;
      }
      const saved = res?.composition;
      if (saved && pid === app.activeProject.projectId) {
        // Seule cette scène a changé : les autres copies à jour suivent la nouvelle révision.
        for (const b of this.sceneCache.values()) {
          if (b.clipId === cidClip || b.compositionRevision === saved.revision - 1) b.compositionRevision = saved.revision;
          if (b.clipId === cidClip) b.mp4Dirty = true;
        }
        this.cacheVersion += 1;
        if (this.clipId === cidClip) this.loadedRev = saved.revision;
        studio.replaceComposition(saved, { activate: false });
      }
    } catch (err) {
      app.notify('error', err instanceof Error ? err.message : 'Sauvegarde recette impossible.');
    } finally {
      this.saving = false;
      this.pendingGestureUndoPushed = false;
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
        params: sanitizeSceneParams(this.params),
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
  patchElementOverride(elementId: string, patch: Partial<LiveElementOverride>): void {
    if (!elementId) return;
    this.touchHumanLeaseThrottled();
    this.ensureGestureUndoSnapshot();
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
    this.commitOverrides(next);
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
    this.touchHumanLeaseThrottled();
    this.ensureGestureUndoSnapshot();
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
      startSec: this.sourceInSec,
      durationSec: Math.max(0.5, Number(this.durationSec) || 3),
      ...defaults[kind],
      ...extra,
    };
    if (item.imagePath && !item.imageUrl) {
      item.imageUrl = bridge.mediaUrl(item.imagePath);
    }
    next.added.push(item);
    this.commitOverrides(next);
    this.selectElement(id);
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
    this.touchHumanLeaseThrottled();
    this.ensureGestureUndoSnapshot();
    const next = normalizeOverrides(this.sceneOverrides);
    const idx = next.added.findIndex((a) => a.id === elementId);
    if (idx >= 0) {
      next.added.splice(idx, 1);
      if (this.selectedElementId === elementId) this.selectedElementId = null;
    } else {
      const cur = next.elements[elementId] ?? {};
      next.elements[elementId] = { ...cur, hidden: !cur.hidden };
    }
    this.commitOverrides(next);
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
    this.touchHumanLeaseThrottled();
    this.ensureGestureUndoSnapshot();
    const next = normalizeOverrides(this.sceneOverrides);
    delete next.elements[elementId];
    this.commitOverrides(next);
  }

  /** Oublie les retouches dont l'élément n'existe plus dans la scène régénérée. */
  clearOrphanedOverrides(): void {
    if (!this.sceneOverrides.orphanedElements) return;
    this.touchHumanLeaseThrottled();
    this.ensureGestureUndoSnapshot();
    const next = normalizeOverrides(this.sceneOverrides);
    delete next.orphanedElements;
    this.commitOverrides(next);
  }

  /** Survol depuis la sous-timeline : n'écrit à l'iframe que si l'élément change. */
  hoverElement(id: string | null): void {
    if (this.hoveredElementId === id) return;
    this.hoveredElementId = id;
    this.broadcastToIframes({ type: 'ls-hover', elementId: id });
  }

  resetBoxOffsets(localTimeSec = 0): void {
    this.touchHumanLeaseThrottled();
    this.ensureGestureUndoSnapshot();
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
    this.touchHumanLeaseThrottled();
    this.ensureGestureUndoSnapshot();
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
    this.touchHumanLeaseThrottled();
    this.ensureGestureUndoSnapshot();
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
    this.touchHumanLeaseThrottled();
    this.ensureGestureUndoSnapshot();
    this.durationSec = Math.max(0.8, Math.min(20, Number(nextDuration) || 3));
    this.sceneDurationSec = Math.max(this.durationSec, this.sourceInSec + this.durationSec);
    this.mp4Dirty = true;
    this.updateCacheForCurrent(true);
    if (this.hasRecipe) {
      this.scheduleSaveRecipe();
    }
  }

  applyRuntimeMessage(data: Record<string, unknown>, localTimeSec = 0): void {
    const type = String(data.type ?? '');
    if (type === 'ls-gesture-active') {
      this.touchHumanLeaseThrottled();
      return;
    }
    if (type === 'ls-ready' || type === 'ls-layers') {
      if (Array.isArray(data.layers)) {
        this.layers = data.layers as LiveSceneLayerInfo[];
      }
      return;
    }
    if (type === 'ls-select') {
      this.selectedElementId = typeof data.elementId === 'string' ? data.elementId : null;
      // `byUser` : un écho de nos propres `ls-select` ne doit pas voler la sélection d'un autre clip.
      if (this.selectedElementId && this.clipId && data.byUser === true) {
        if (studio.selectedClipId !== this.clipId) studio.selectClip(this.clipId);
        studioSelectionSync.selectFromPreview(this.clipId, this.selectedElementId);
        revealClipInTimeline(this.clipId);
      }
      return;
    }
    if (type === 'ls-hover') {
      const id = typeof data.elementId === 'string' ? data.elementId : null;
      this.hoveredElementId = id;
      studioSelectionSync.setHovered(
        id && this.clipId ? { clipId: this.clipId, subElementId: id, origin: 'preview' } : null,
      );
      return;
    }
    if (type === 'ls-override-patch') {
      this.touchHumanLeaseThrottled();
      this.ensureGestureUndoSnapshot();
      if (data.overrides) {
        const orphanedElements = this.sceneOverrides.orphanedElements;
        this.sceneOverrides = normalizeOverrides(data.overrides);
        if (orphanedElements) this.sceneOverrides.orphanedElements = orphanedElements;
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
      this.touchHumanLeaseThrottled();
      this.ensureGestureUndoSnapshot();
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
      this.touchHumanLeaseThrottled();
      this.ensureGestureUndoSnapshot();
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
    const hadPendingEdit = this.saveTimer !== null;
    if (this.saveTimer !== null) {
      window.clearTimeout(this.saveTimer);
      this.saveTimer = null;
    }
    // Cuisson silencieuse : ne doit jamais empiler un instantané d'annulation supplémentaire.
    const recordUndo = false;
    this.baking = true;
    this.statusMessage = null;
    const targetClipId = this.clipId;
    try {
      const pid = app.activeProject.projectId;
      if (pid) {
        this.lastHumanLeaseTouchMs = Date.now();
        workspaceLeases.touchHumanActivity(pid, 'timeline_all', studio.activeCompId || '*');
      }
      const durChanged = Math.abs(this.durationSec - this.originalDurationSec) >= 0.05;
      const payload: Record<string, unknown> = {
        clipId: targetClipId,
        component: this.component,
        params: sanitizeSceneParams(this.params),
        sceneOverrides: this.sceneOverrides,
        // L'écran montre déjà l'état voulu par l'humain : on l'écrit tel quel, retouches retirées comprises.
        overridePolicy: 'reset_all',
        syncSfx: opts?.syncSfx ?? true,
        forceRerender: opts?.forceRerender ?? false,
      };
      if (durChanged) {
        payload.durationSec = Math.max(0.8, Math.min(20, Number(this.durationSec) || 3));
      }
      const res = (await studio.mutate('studio.motion.craft.update_clip', payload, recordUndo)) as Record<
        string,
        unknown
      > | null;
      if (res?.ok) {
        this.hasRecipe = true;
        this.mp4Dirty = false;
        this.originalDurationSec = this.durationSec;
        this.statusMessage = 'Rendu MP4 mis à jour.';
        this.pendingGestureUndoPushed = false;
        await this.refreshLiveHtmlNow(targetClipId, opts?.localTimeSec ?? 0);
        return true;
      }
      if (hadPendingEdit && this.clipId === targetClipId) this.scheduleSaveRecipe();
      return false;
    } finally {
      this.baking = false;
    }
  }
}

export const motionCraftLive = new LiveSceneStore();
studio.registerPendingEditFlush(() => motionCraftLive.flushPendingSave());
