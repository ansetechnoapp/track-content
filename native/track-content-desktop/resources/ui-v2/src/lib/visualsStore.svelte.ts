import { bridge } from './ipc';
import { app } from './state.svelte';
import { studio } from './studio.svelte';
import {
  persistVisualsTimelineHeight,
  readStoredVisualsTimelineHeight,
  resolveDefaultTransferTrackId,
} from '../components/studio/visuals/visualsTimelineHelpers';
import type {
  GalleryFilter,
  ScriptVisualEdit,
  VisualsSection,
  VisualsStatePayload,
} from './visualsTypes';

export type {
  ScriptVisualCandidate,
  ScriptVisualPassage,
  ScriptVisualPlacement,
} from './visualsTypes';

export const VISUALS_LAYOUT = {
  galleryMin: 300,
  galleryMax: 820,
  galleryRatio: 0.36,
  previewMin: 260,
  inspectorMin: 300,
  inspectorMax: 640,
  inspectorRatio: 0.30,
  timelineMin: 190,
  zoomMin: 0.01,
  zoomMax: 360,
  zoomDefault: 72,
  snapPx: 8,
  compactBelow: 876,
} as const;

const CACHE_FRESH_MS = 15_000;

export class VisualsStore {
  state = $state<VisualsStatePayload | null>(null);
  loading = $state(false);
  busy = $state(false);
  error = $state<string | null>(null);
  section = $state<VisualsSection>('visuals');
  compactPanel = $state<'gallery' | 'preview' | 'inspector'>('gallery');
  galleryFilter = $state<GalleryFilter>('all');
  gallerySearch = $state('');
  importUrlDraft = $state('');
  selectedCandidateId = $state<string | null>(null);
  selectedTimelineClipId = $state<string | null>(null);
  selectedPassageId = $state<string | null>(null);
  selectedPlacementId = $state<string | null>(null);
  externalRevisionPending = $state(false);
  timelinePxPerSec = $state(48);
  timelineHeightOverride = $state<number | null>(readStoredVisualsTimelineHeight());
  snapEnabled = $state(true);
  preparationExpanded = $state(true);
  targetTrackId = $state<string>('');
  scriptTrackLocked = $state(false);
  scriptTrackVisible = $state(true);
  researchTrackLocked = $state(false);
  researchTrackVisible = $state(true);

  private cache = new Map<string, { payload: VisualsStatePayload; fetchedAt: number; compositionRevision: number }>();
  private eventSubscribed = false;

  private currentCompositionRevision(): number {
    return studio.activeComp?.revision ?? -1;
  }

  private initRealtimeSync(): void {
    if (this.eventSubscribed) return;
    this.eventSubscribed = true;
    bridge.onEvent((event, payload) => {
      if (event !== 'studio.composition.updated') return;
      const msg = (payload && typeof payload === 'object' ? payload : {}) as { projectId?: string };
      for (const [k, v] of this.cache.entries()) {
        if (!msg.projectId || k.startsWith(`${msg.projectId}::`)) {
          this.cache.set(k, { ...v, compositionRevision: -1 });
        }
      }
      if (
        (!msg.projectId || msg.projectId === app.activeProject.projectId) &&
        app.isStudio &&
        app.studioView === 'script_visuals' &&
        !this.busy &&
        !studio.timelineDragActive
      ) {
        void this.ensureLoaded(app.activeProject.projectId, studio.activeCompId, true);
      }
    });
  }
  private activeKey = '';
  /** Compositions dont la préparation a déjà reçu son repli automatique initial. */
  private preparationInitializedKeys = new Set<string>();
  private inFlightKey: string | null = null;
  private inFlightPromise: Promise<void> | null = null;

  private cacheKey(projectId: string, compositionId: string): string {
    return `${projectId}::${compositionId}`;
  }

  private hydrateResponse(response: VisualsStatePayload): void {
    this.state = response;
    const timelineClips = response.timelineVisualClips ?? [];
    if (response.document.candidates.length === 0 && timelineClips.length > 0 && this.galleryFilter === 'all') {
      this.galleryFilter = 'timeline';
    }
    if (
      this.selectedTimelineClipId &&
      !timelineClips.some((clip) => clip.clipId === this.selectedTimelineClipId)
    ) {
      this.selectedTimelineClipId = null;
    }
    if (!this.selectedTimelineClipId && timelineClips.length > 0) {
      this.selectedTimelineClipId = timelineClips[0].clipId;
    }
    // Repli automatique une seule fois par composition : à la première hydratation,
    // on replie la préparation si rien n'est placé et qu'aucun passage n'est écrit
    // (ou qu'ils sont dérivés de la timeline). Les hydratations suivantes ne ré-écrasent
    // jamais le choix de l'utilisateur, même s'il a déplié la section manuellement.
    const preparationKey = this.cacheKey(
      app.activeProject.projectId,
      response.activeCompositionId ?? studio.activeCompId ?? '',
    );
    if (!this.preparationInitializedKeys.has(preparationKey)) {
      this.preparationInitializedKeys.add(preparationKey);
      if (
        response.document.placements.length === 0 &&
        (response.document.passages.length === 0 || Boolean(response.passagesDerived))
      ) {
        this.preparationExpanded = false;
      }
    }
    if (
      this.selectedCandidateId &&
      !response.document.candidates.some((c) => c.candidate_id === this.selectedCandidateId)
    ) {
      this.selectedCandidateId = null;
    }
    if (!this.selectedCandidateId) {
      this.selectedCandidateId = response.document.candidates[0]?.candidate_id ?? null;
    }
    if (
      this.selectedPassageId &&
      !response.document.passages.some((p) => p.passage_id === this.selectedPassageId)
    ) {
      this.selectedPassageId = null;
    }
    if (!this.selectedPassageId) {
      this.selectedPassageId = response.document.passages[0]?.passage_id ?? null;
    }
    if (
      this.selectedPlacementId &&
      !response.document.placements.some((p) => p.placement_id === this.selectedPlacementId)
    ) {
      this.selectedPlacementId = null;
    }
    if (!this.selectedPlacementId && response.document.placements.length > 0) {
      this.selectedPlacementId = response.document.placements[0]?.placement_id ?? null;
    }
    const tracks = studio.activeComp?.tracks ?? [];
    if (!this.targetTrackId || !tracks.some((t) => t.track_id === this.targetTrackId)) {
      this.targetTrackId = resolveDefaultTransferTrackId(studio.activeComp);
    }
  }

  /**
   * Stale-While-Revalidate loader: returns cached visuals instantaneously (0 ms)
   * when revisiting the same project/composition and deduplicates concurrent RPCs.
   */
  async ensureLoaded(
    projectId = app.activeProject.projectId,
    compositionId = studio.activeCompId,
    force = false,
  ): Promise<void> {
    const pid = projectId.trim();
    if (!pid) {
      this.activeKey = '';
      this.state = null;
      return;
    }
    const cid = compositionId || '';
    this.initRealtimeSync();
    const key = this.cacheKey(pid, cid);
    const cached = this.cache.get(key);
    const switched = key !== this.activeKey;
    if (switched) {
      this.activeKey = key;
      this.error = null;
      if (cached) {
        this.hydrateResponse(cached.payload);
      } else {
        this.state = null;
      }
    } else if (!this.state && cached) {
      this.hydrateResponse(cached.payload);
    }

    const currentRev = this.currentCompositionRevision();
    if (!force && cached && cached.compositionRevision === currentRev && Date.now() - cached.fetchedAt < CACHE_FRESH_MS) {
      return;
    }
    if (this.inFlightPromise && this.inFlightKey === key) {
      return await this.inFlightPromise;
    }

    const run = (async () => {
      this.loading = true;
      this.error = null;
      try {
        const response = await bridge.call<VisualsStatePayload>('studio.visuals.state', {
          projectId: pid,
          compositionId: cid || undefined,
        });
        this.cache.set(key, { payload: response, fetchedAt: Date.now(), compositionRevision: this.currentCompositionRevision() });
        if (this.activeKey === key) {
          this.hydrateResponse(response);
        }
      } catch (error) {
        if (this.activeKey === key) {
          this.error = error instanceof Error ? error.message : String(error);
        }
      } finally {
        if (this.inFlightKey === key) {
          this.inFlightKey = null;
          this.inFlightPromise = null;
        }
        this.loading = false;
      }
    })();

    this.inFlightKey = key;
    this.inFlightPromise = run;
    await run;
  }

  async refresh(): Promise<void> {
    await this.ensureLoaded(app.activeProject.projectId, studio.activeCompId, true);
  }

  selectTimelineClip(clipId: string | null): void {
    this.selectedTimelineClipId = clipId;
    if (!clipId) return;
    studio.selectClip(clipId);
    const clip = (this.state?.timelineVisualClips ?? []).find((item) => item.clipId === clipId);
    if (clip) studio.seek(clip.startUs);
  }

  async syncFromScript(): Promise<void> {
    const projectId = app.activeProject.projectId;
    if (!projectId) return;
    this.busy = true;
    this.error = null;
    try {
      const response = await bridge.call<VisualsStatePayload>('studio.visuals.sync_from_script', {
        projectId,
        compositionId: studio.activeCompId || undefined,
      });
      this.hydrateResponse(response);
      app.notify('success', 'Passages synchronisés depuis la piste Script.');
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
    } finally {
      this.busy = false;
    }
  }

  async apply(operations: ScriptVisualEdit[]): Promise<void> {
    const projectId = app.activeProject.projectId;
    if (!projectId || !this.state) return;
    this.busy = true;
    this.error = null;
    try {
      const response = await bridge.call<{ document: VisualsStatePayload['document'] }>(
        'studio.visuals.apply',
        {
          projectId,
          documentId: this.state.document.document_id,
          compositionId: this.state.activeCompositionId,
          expectedRevision: this.state.document.revision,
          operations,
        },
      );
      this.state = { ...this.state, document: response.document };
      await this.refresh();
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      if (message.includes('external_revision_conflict') || message.includes('révision externe')) {
        this.externalRevisionPending = true;
      }
      this.error = message;
    } finally {
      this.busy = false;
    }
  }

  async transfer(placementId: string, trackId: string): Promise<void> {
    const projectId = app.activeProject.projectId;
    if (!projectId || !this.state) return;
    this.busy = true;
    this.error = null;
    try {
      await bridge.call<unknown>('studio.visuals.transfer', {
        projectId,
        documentId: this.state.document.document_id,
        compositionId: this.state.activeCompositionId,
        placementId,
        trackId,
      });
      await Promise.all([studio.bootstrap(), this.refresh()]);
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
    } finally {
      this.busy = false;
    }
  }

  async batchTransfer(trackId: string): Promise<void> {
    const projectId = app.activeProject.projectId;
    if (!projectId || !this.state) return;
    const ids = this.state.document.placements.map((placement) => placement.placement_id);
    this.busy = true;
    this.error = null;
    try {
      await bridge.call<unknown>('studio.visuals.batch_transfer', {
        projectId,
        documentId: this.state.document.document_id,
        compositionId: this.state.activeCompositionId,
        placementIds: ids,
        trackId,
        confirmedBounds: true,
      });
      await Promise.all([studio.bootstrap(), this.refresh()]);
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
    } finally {
      this.busy = false;
    }
  }

  setTimelineHeight(px: number | null): void {
    const next = px === null ? null : Math.max(190, Math.min(620, Math.round(px)));
    this.timelineHeightOverride = next;
    if (next !== null) persistVisualsTimelineHeight(next);
  }

  setTimelineZoom(nextPxPerSec: number): void {
    this.timelinePxPerSec = Math.max(2, Math.min(360, nextPxPerSec));
  }

  selectPassage(passageId: string | null): void {
    this.selectedPassageId = passageId;
    studio.selectClip(null);
  }

  selectPlacement(placementId: string | null): void {
    this.selectedPlacementId = placementId;
    if (placementId) {
      const pl = this.state?.document.placements.find((p) => p.placement_id === placementId);
      if (pl?.candidate_id) this.selectedCandidateId = pl.candidate_id;
    }
    studio.selectClip(null);
  }

  async splitSelectedPlacement(playheadUs: number): Promise<void> {
    if (!this.selectedPlacementId || !this.state) return;
    const p = this.state.document.placements.find((x) => x.placement_id === this.selectedPlacementId);
    if (!p) return;
    if (playheadUs <= p.start_us + 50_000 || playheadUs >= p.end_us - 50_000) return;
    const secondOp: ScriptVisualEdit =
      p.passage_ids.length > 0
        ? {
            op: 'create_placement_from_passage',
            passage_id: p.passage_ids[0],
            candidate_id: p.candidate_id,
            start_us: playheadUs,
            end_us: p.end_us,
          }
        : {
            op: 'create_free_placement',
            candidate_id: p.candidate_id,
            start_us: playheadUs,
            end_us: p.end_us,
          };
    await this.apply([
      {
        op: 'set_placement_bounds',
        placement_id: p.placement_id,
        start_us: p.start_us,
        end_us: playheadUs,
        source_in_us: p.source_in_us,
      },
      secondOp,
    ]);
  }

  async deleteSelectedPlacement(): Promise<void> {
    if (!this.selectedPlacementId) return;
    const id = this.selectedPlacementId;
    this.selectedPlacementId = null;
    await this.apply([{ op: 'delete_placement', placement_id: id }]);
  }

  async pickLocalMedia(): Promise<void> {
    const projectId = app.activeProject.projectId;
    if (!projectId || !this.state) return;
    this.busy = true;
    this.error = null;
    try {
      await bridge.call<{ candidate: unknown; document: VisualsStatePayload['document'] }>(
        'studio.visuals.pick_local_media',
        {
          projectId,
          compositionId: this.state.activeCompositionId,
          passageIds: this.selectedPassageId ? [this.selectedPassageId] : [],
        },
      );
      await this.refresh();
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
    } finally {
      this.busy = false;
    }
  }

  async importUrl(): Promise<void> {
    const projectId = app.activeProject.projectId;
    if (!projectId || !this.state || !this.importUrlDraft.trim()) return;
    this.busy = true;
    this.error = null;
    try {
      await bridge.call<{ candidate: unknown; document: VisualsStatePayload['document'] }>(
        'studio.visuals.import_url',
        {
          projectId,
          compositionId: this.state.activeCompositionId,
          url: this.importUrlDraft.trim(),
          passageIds: this.selectedPassageId ? [this.selectedPassageId] : [],
        },
      );
      this.importUrlDraft = '';
      await this.refresh();
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
    } finally {
      this.busy = false;
    }
  }
}

export const visuals = new VisualsStore();
