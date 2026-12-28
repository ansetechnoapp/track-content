import { bridge } from './ipc';
import { app } from './state.svelte';
import { studio } from './studio.svelte';
import type {
  DesignBoard,
  DesignComment,
  FrameReviewRightTab,
  TimelineImageEntry,
  TimelineTrackSummary,
  VideoCaptureFrame,
  VideoCaptureSource,
  DesignCommentKind,
  DesignAnchor,
} from './frameReviewTypes';

const CACHE_FRESH_MS = 20_000;

export interface ThumbnailExportReceipt {
  ok: boolean;
  dry_run: boolean;
  output_path: string;
  width: number;
  height: number;
  format: string;
  file_size_bytes: number;
  sha256: string;
  preset: string | null;
  world_id: string | null;
}

interface FrameReviewCacheEntry {
  board: DesignBoard | null;
  staleCache: boolean;
  timelineEntries: TimelineImageEntry[];
  timelineTracks: TimelineTrackSummary[];
  captureSources: VideoCaptureSource[];
  fetchedAt: number;
  compositionRevision: number;
}

export class FrameReviewStore {
  rightTab = $state<FrameReviewRightTab>('timeline_images');
  designMode = $state(false);
  openDesignMode() {
    this.designMode = true;
  }
  board = $state<DesignBoard | null>(null);
  comments = $state<DesignComment[]>([]);
  staleCache = $state(false);
  loading = $state(false);
  error = $state<string | null>(null);
  selectedRevisionId = $state('');
  selectedFrameId = $state('');
  draftKind = $state<DesignCommentKind>('note');
  draftAnchor = $state<DesignAnchor>({ type: 'general' });
  draftText = $state('');
  draftSaved = $state(false);
  timelineEntries = $state<TimelineImageEntry[]>([]);
  timelineTracks = $state<TimelineTrackSummary[]>([]);
  selectedTrackId = $state('');
  visibleTracksOnly = $state(false);
  timelineSort = $state<'chronological' | 'by_track'>('chronological');
  timelineQuery = $state('');
  gridZoom = $state(1);
  selectedTimelineItem = $state<TimelineImageEntry | null>(null);
  markerLabelDraft = $state('');
  captureSources = $state<VideoCaptureSource[]>([]);
  selectedVideoPath = $state('');
  captureMode = $state<'intelligent' | 'every_second'>('intelligent');
  captureFrames = $state<VideoCaptureFrame[]>([]);
  selectedCaptureIndex = $state<number | null>(null);
  totalCacheBytes = $state(0);
  extracting = $state(false);
  zoom = $state(1);
  comparing = $state(false);
  splitRatio = $state(0.42);
  timelineHeight = $state(270);
  thumbnailMode = $state(false);
  exportingThumbnail = $state(false);
  lastThumbnailExport = $state<ThumbnailExportReceipt | null>(null);

  private cache = new Map<string, FrameReviewCacheEntry>();
  private eventSubscribed = false;

  private reportError(error: unknown, fallback: string): void {
    const msg = error instanceof Error ? error.message : String(error || fallback);
    this.error = msg;
    app.notify('error', msg);
  }

  private initRealtimeSync(): void {
    if (this.eventSubscribed) return;
    this.eventSubscribed = true;
    bridge.onEvent((event, payload) => {
      if (event !== 'studio.composition.updated') return;
      const msg = (payload && typeof payload === 'object' ? payload : {}) as { projectId?: string };
      for (const k of this.cache.keys()) {
        if (!msg.projectId || k.startsWith(`${msg.projectId}::`)) {
          this.cache.delete(k);
        }
      }
      if (
        (!msg.projectId || msg.projectId === app.activeProject.projectId) &&
        app.isStudio &&
        app.studioView === 'frame_review' &&
        !this.extracting &&
        !studio.timelineDragActive
      ) {
        void this.refreshTimeline();
      }
    });
  }
  private activeKey = '';
  private inFlightKey: string | null = null;
  private inFlightPromise: Promise<void> | null = null;

  get projectId(): string {
    return app.data?.activeProject.projectId ?? '';
  }

  get selectedRevision() {
    for (const scene of this.board?.scenes ?? []) {
      for (const frame of scene.frames) {
        const found = frame.revisions.find((revision) => revision.revision_id === this.selectedRevisionId);
        if (found) return found;
        if (frame.frame_id === this.selectedFrameId) return frame.current;
      }
    }
    return null;
  }

  private saveCache(key: string): void {
    this.cache.set(key, {
      board: this.board,
      staleCache: this.staleCache,
      timelineEntries: this.timelineEntries,
      timelineTracks: this.timelineTracks,
      captureSources: this.captureSources,
      fetchedAt: Date.now(),
      compositionRevision: studio.activeComp?.revision ?? -1,
    });
  }

  async ensureLoaded(
    projectId = this.projectId,
    compositionId = studio.activeCompId,
    force = false,
  ): Promise<void> {
    this.initRealtimeSync();
    const pid = projectId.trim();
    if (!pid) return;
    const key = `${pid}::${compositionId || ''}`;
    const cached = this.cache.get(key);
    if (key !== this.activeKey) {
      const projectChanged = !this.activeKey.startsWith(`${pid}::`);
      this.activeKey = key;
      this.error = null;
      if (cached) {
        this.board = cached.board;
        this.staleCache = cached.staleCache;
        this.timelineEntries = cached.timelineEntries;
        this.timelineTracks = cached.timelineTracks;
        this.captureSources = cached.captureSources;
        if (
          cached.timelineEntries.length > 0 &&
          (!this.selectedTimelineItem ||
            !cached.timelineEntries.some((entry) => entry.item_key === this.selectedTimelineItem?.item_key))
        ) {
          this.selectedTimelineItem = cached.timelineEntries[0];
        }
        if (projectChanged && !cached.captureSources.some((s) => s.path === this.selectedVideoPath)) {
          this.selectCaptureSource(cached.captureSources[0]?.path ?? '');
        }
      } else if (projectChanged) {
        this.selectCaptureSource('');
        this.selectedTimelineItem = null;
        this.selectedFrameId = '';
        this.selectedRevisionId = '';
      }
    }

    const currentRev = studio.activeComp?.revision ?? -1;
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
        await Promise.all([this.refreshBoard(), this.refreshTimeline(), this.refreshSources()]);
        if (this.activeKey === key) {
          this.saveCache(key);
        }
      } catch (error) {
        if (this.activeKey === key) {
          this.error = error instanceof Error ? error.message : 'Chargement impossible.';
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
    await this.ensureLoaded(this.projectId, studio.activeCompId, true);
  }

  async refreshBoard(): Promise<void> {
    const result = await bridge.call<{ board: DesignBoard; staleCache: boolean }>('studio.design.board', {
      projectId: this.projectId,
    });
    this.board = result.board;
    this.staleCache = result.staleCache;
    if (!this.selectedFrameId && result.board.scenes.length > 0) {
      const first = result.board.scenes[0].frames[0];
      if (first) {
        this.selectedFrameId = first.frame_id;
        this.selectedRevisionId = first.current.revision_id;
      }
    }
    if (this.selectedRevisionId) await this.refreshComments();
  }

  async refreshComments(): Promise<void> {
    if (!this.selectedRevisionId) {
      this.comments = [];
      return;
    }
    const result = await bridge.call<{ comments: DesignComment[] }>('studio.design.comments', {
      projectId: this.projectId,
      revisionId: this.selectedRevisionId,
    });
    this.comments = result.comments;
  }

  async refreshTimeline(): Promise<void> {
    const result = await bridge.call<{
      entries: TimelineImageEntry[];
      tracks: TimelineTrackSummary[];
    }>('studio.frame_review.timeline_images.list', {
      projectId: this.projectId,
      compositionId: studio.activeCompId || undefined,
      trackId: this.selectedTrackId,
      visibleTracksOnly: this.visibleTracksOnly,
      sort: this.timelineSort,
      query: this.timelineQuery,
    });
    this.timelineEntries = result.entries;
    this.timelineTracks = result.tracks;
    if (result.entries.length === 0) {
      this.selectedTimelineItem = null;
    } else if (
      !this.selectedTimelineItem ||
      !result.entries.some((entry) => entry.item_key === this.selectedTimelineItem?.item_key)
    ) {
      this.selectedTimelineItem = result.entries[0];
    }
  }

  async addMarkerForSelected(): Promise<void> {
    const item = this.selectedTimelineItem;
    if (item) await this.addMarkerAt(item.start_us, item.asset_name);
  }

  async addMarkerAt(timeUs: number, defaultLabel: string): Promise<void> {
    const compId = studio.activeCompId || studio.activeComp?.composition_id;
    if (!compId) return;
    const label = this.markerLabelDraft.trim() || defaultLabel || 'Repère';
    try {
      await bridge.call('studio.composition.add_marker', {
        projectId: this.projectId,
        compositionId: compId,
        timeUs,
        label,
      });
      this.markerLabelDraft = '';
      app.notify('success', `Marqueur « ${label} » ajouté.`);
    } catch (error) {
      this.reportError(error, 'Ajout de marqueur impossible.');
    }
  }

  async refreshSources(): Promise<void> {
    const result = await bridge.call<{ sources: VideoCaptureSource[] }>(
      'studio.frame_review.captures.sources',
      { projectId: this.projectId },
    );
    const deduped = [...new Map(result.sources.map((source) => [source.path, source])).values()];
    this.captureSources = deduped;
    if (!deduped.some((source) => source.path === this.selectedVideoPath)) {
      this.selectCaptureSource(deduped[0]?.path ?? '');
      await this.refreshCaptures();
    }
  }

  selectCaptureSource(path: string): void {
    this.selectedVideoPath = path;
    this.captureFrames = [];
    this.selectedCaptureIndex = null;
  }

  async refreshCaptures(): Promise<void> {
    const videoPath = this.selectedVideoPath;
    if (!videoPath) return;
    const result = await bridge.call<{
      total_cache_bytes: number;
      frames: VideoCaptureFrame[];
    }>('studio.frame_review.captures.list', {
      projectId: this.projectId,
      videoPath,
    });
    if (videoPath !== this.selectedVideoPath) return;
    this.totalCacheBytes = result.total_cache_bytes;
    this.captureFrames = result.frames;
    if (result.frames.length > 0 && this.selectedCaptureIndex === null) {
      this.selectedCaptureIndex = 0;
    }
  }

  async extractCaptures(): Promise<void> {
    if (!this.selectedVideoPath) return;
    this.extracting = true;
    this.error = null;
    try {
      const result = await bridge.call<{
        total_cache_bytes: number;
        frames: VideoCaptureFrame[];
      }>('studio.frame_review.captures.extract', {
        projectId: this.projectId,
        videoPath: this.selectedVideoPath,
        mode: this.captureMode,
      });
      this.totalCacheBytes = result.total_cache_bytes;
      this.captureFrames = result.frames;
      if (result.frames.length > 0) this.selectedCaptureIndex = 0;
    } catch (error) {
      this.reportError(error, 'Extraction impossible.');
    } finally {
      this.extracting = false;
    }
  }

  async purgeCaptures(): Promise<void> {
    if (!this.selectedVideoPath) return;
    try {
      const keptHashes = this.captureFrames.filter((frame) => frame.has_comment).map((frame) => frame.sha256);
      await bridge.call('studio.frame_review.captures.purge', {
        projectId: this.projectId,
        videoPath: this.selectedVideoPath,
        keptHashes,
      });
      await this.refreshCaptures();
    } catch (error) {
      this.reportError(error, 'Purge impossible.');
    }
  }

  async exportThumbnail(payload: Record<string, unknown>): Promise<ThumbnailExportReceipt | null> {
    if (!this.projectId) {
      app.notify('error', 'Sélectionne un projet actif avant d’exporter une miniature.');
      return null;
    }
    this.exportingThumbnail = true;
    this.error = null;
    try {
      const result = await bridge.call<ThumbnailExportReceipt>(
        'studio.frame_review.thumbnail_export',
        { projectId: this.projectId, ...payload },
      );
      this.lastThumbnailExport = result;
      app.notify(
        'success',
        `Miniature ${result.width}×${result.height} exportée (${result.format.toUpperCase()}).`,
      );
      return result;
    } catch (error) {
      this.reportError(error, 'Export de la miniature impossible.');
      return null;
    } finally {
      this.exportingThumbnail = false;
    }
  }

  async saveDraft(): Promise<void> {
    if (!this.projectId || !this.selectedRevisionId) return;
    this.error = null;
    try {
      await bridge.call('studio.design.save_draft', {
        projectId: this.projectId,
        revisionId: this.selectedRevisionId,
        kind: this.draftKind,
        anchor: this.draftAnchor,
        text: this.draftText,
        body: this.draftText,
      });
      this.draftSaved = true;
    } catch (error) {
      this.reportError(error, 'Sauvegarde du brouillon impossible.');
    }
  }

  async publishComment(): Promise<void> {
    if (!this.projectId || !this.selectedRevisionId || this.draftText.trim() === '') return;
    this.error = null;
    try {
      await bridge.call('studio.design.publish_comment', {
        projectId: this.projectId,
        revisionId: this.selectedRevisionId,
        kind: this.draftKind,
        anchor: this.draftAnchor,
        body: this.draftText,
      });
      this.draftText = '';
      this.draftSaved = false;
      await this.refreshBoard();
    } catch (error) {
      this.reportError(error, 'Publication de la remarque impossible.');
    }
  }

  async resolveComment(commentId: string, resolved: boolean): Promise<void> {
    this.error = null;
    try {
      await bridge.call('studio.design.resolve_comment', {
        projectId: this.projectId,
        commentId,
        resolved,
      });
      await this.refreshBoard();
    } catch (error) {
      this.reportError(error, 'Mise à jour de la remarque impossible.');
    }
  }

  async acceptCorrection(commentId: string): Promise<void> {
    this.error = null;
    try {
      await bridge.call('studio.design.accept_correction', {
        projectId: this.projectId,
        commentId,
      });
      app.notify('success', 'Correction acceptée.');
      await this.refreshBoard();
    } catch (error) {
      this.reportError(error, 'Impossible d’accepter cette correction.');
    }
  }

  async requestRework(commentId: string, body: string): Promise<void> {
    this.error = null;
    try {
      await bridge.call('studio.design.request_rework', {
        projectId: this.projectId,
        commentId,
        body,
      });
      app.notify('info', 'Demande de reprise envoyée.');
      await this.refreshBoard();
    } catch (error) {
      this.reportError(error, 'Impossible de demander une reprise.');
    }
  }

  async reopenComment(commentId: string): Promise<void> {
    this.error = null;
    try {
      await bridge.call('studio.design.reopen_comment', {
        projectId: this.projectId,
        commentId,
      });
      await this.refreshBoard();
    } catch (error) {
      this.reportError(error, 'Réouverture impossible.');
    }
  }

  async dismissComment(commentId: string): Promise<void> {
    this.error = null;
    try {
      await bridge.call('studio.design.dismiss_comment', {
        projectId: this.projectId,
        commentId,
      });
      app.notify('info', 'Remarque retirée.');
      await this.refreshBoard();
    } catch (error) {
      this.reportError(error, 'Impossible de retirer la remarque.');
    }
  }

  async approveBoard(): Promise<void> {
    this.error = null;
    try {
      await bridge.call('studio.design.approve_board', { projectId: this.projectId });
      app.notify('success', 'Planche de conception validée.');
      await this.refreshBoard();
    } catch (error) {
      this.reportError(error, 'Validation de la planche impossible.');
    }
  }

  selectRevision(frameId: string, revisionId: string): void {
    this.selectedFrameId = frameId;
    this.selectedRevisionId = revisionId;
    void this.refreshComments();
  }
}

export const frameReview = new FrameReviewStore();
