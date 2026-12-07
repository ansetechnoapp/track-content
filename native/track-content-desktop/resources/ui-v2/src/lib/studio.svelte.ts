import { bridge } from './ipc';
import { app } from './state.svelte';
import type {
  Composition,
  CompositionSaveStatus,
  SkillItem,
  SourcingItem,
  StudioBootstrapData,
  VideoMontageSkillsPayload,
} from './types';
import {
  buildUnifiedClips,
  computeAssetUsageCounts,
  computeControlledTrackIds,
  computeFoldedTemplateHiddenTrackIds,
  evaluateAnimatedProperty,
  formatDurationShort,
  formatTimecode,
  INSPECTOR_WIDTH_STORAGE_KEY,
  MAX_UNDO_HISTORY,
  MEDIA_WIDTH_STORAGE_KEY,
  readStoredWidth,
  TIMELINE_HEIGHT_KEY,
  TIMELINE_INSPECTOR_WIDTH_KEY,
  TIMELINE_WORKSPACE_WIDTH_KEY,
  writeStoredWidth,
} from './studio/studioHelpers';
import {
  addShareRangeAction,
  addTextPresetAction,
  applyTemplateAction,
  applyTemplateBrickAction,
  cancelExportAction,
  copyClipContextJsonAction,
  copyWorkAreaPromptAction,
  copySkillPromptAction,
  deleteSelectedClipAction,
  deleteSideAction,
  downloadSourcingItemAction,
  duplicateChronologyAction,
  duplicateClipAction,
  exportActiveCompositionAction,
  extractVideoAudioAction,
  hardDeleteSkillAction,
  importDroppedFilesAction,
  insertMediaAssetAction,
  loadSkillsSectionAction,
  moveClipsAction,
  pasteTrackAction,
  pickImportMediaAction,
  pinChronologyAction,
  renameChronologyAction,
  restoreAllSkillsAction,
  saveSkillAction,
  searchSourcingAction,
  setShareRangeAllTracksAction,
  setTrackFieldAction,
  shareSelectionAction,
  softDeleteSkillAction,
  toggleClipDisabledAction,
  toggleClipMuteSourceAction,
  toggleEffectOnClipAction,
  toggleShareClipAction,
  toggleShareRangeTrackAction,
  transferTrackAction,
} from './studio/studioActions';
import {
  readStoredPreviewVolume,
  StudioPlaybackController,
  type LoopMode,
  type PreviewQuality,
  type TimecodeDisplayMode,
} from './studio/studioPlayback';
import type {
  ClipVariationsState,
  ExtendedComposition,
  KeyframeEntry,
  MediaSortOrder,
  MediaSubTab,
  MediaTypeFilter,
  MediaViewMode,
  ShareTarget,
  SilenceReviewRange,
  SilenceReviewState,
  TemplateSubTab,
  TextTreatmentEntry,
  UnifiedClipRef,
} from './studio/studioTypes';

export { formatDurationShort, formatTimecode };
export type {
  ClipVariationsState,
  ExtendedComposition,
  KeyframeEntry,
  LoopMode,
  MediaSortOrder,
  MediaSubTab,
  MediaTypeFilter,
  MediaViewMode,
  PreviewQuality,
  ShareTarget,
  SilenceReviewRange,
  SilenceReviewState,
  TemplateSubTab,
  TextTreatmentEntry,
  TimecodeDisplayMode,
  UnifiedClipRef,
};

export class StudioState {
  data = $state<StudioBootstrapData | null>(null);
  loading = $state(false);
  saving = $state(false);
  dirty = $state(false);
  error = $state<string | null>(null);

  activeCompId = $state<string>('');
  leftTab = $state<string>('Médias');
  libraryDrawerOpen = $state(false);
  libraryTab = $state<'compositions' | 'renders'>('compositions');

  selectedClipId = $state<string | null>(null);
  selectedClipIds = $state<string[]>([]);
  playheadUs = $state(0);
  playing = $state(false);
  montageSoloMuted = $state(false);
  expandedPreviewOpen = $state(false);
  nativeFullscreen = $state(false);
  playbackRate = $state<number>(1);
  playbackSeekNonce = $state<number>(0);
  loopMode = $state<LoopMode>('off');
  masterVolume = $state<number>(readStoredPreviewVolume());
  monitorMono = $state<boolean>(false);
  monitorDim = $state<boolean>(false);
  timecodeDisplayMode = $state<TimecodeDisplayMode>('timecode');
  previewQuality = $state<PreviewQuality>('full');

  mediaWidthOverride = $state<number | null>(readStoredWidth(MEDIA_WIDTH_STORAGE_KEY));
  inspectorWidthOverride = $state<number | null>(readStoredWidth(INSPECTOR_WIDTH_STORAGE_KEY));
  timelineWorkspaceOpen = $state(false);
  timelineInspectorOpen = $state(false);
  timelineWorkspaceWidthOverride = $state<number | null>(readStoredWidth(TIMELINE_WORKSPACE_WIDTH_KEY));
  timelineInspectorWidthOverride = $state<number | null>(readStoredWidth(TIMELINE_INSPECTOR_WIDTH_KEY));
  timelineHeightOverride = $state<number | null>(readStoredWidth(TIMELINE_HEIGHT_KEY));

  silenceThresholdDb = $state(-36);
  silenceMinSec = $state(0.60);
  silencePaddingSec = $state(0.12);
  silenceBusy = $state(false);
  silenceError = $state<string | null>(null);
  silenceJobId = $state<string | null>(null);
  silenceReview = $state<SilenceReviewState | null>(null);

  mediaSubTab = $state<MediaSubTab>('project');
  mediaFilter = $state<MediaTypeFilter>('all');
  mediaSort = $state<MediaSortOrder>('default');
  mediaViewMode = $state<MediaViewMode>('auto');
  mediaSearch = $state('');
  selectedImageAssetIds = $state<string[]>([]);
  importingMedia = $state(false);

  sourcingProvider = $state<'pixabay' | 'pexels'>('pixabay');
  sourcingMediaType = $state<'videos' | 'photos'>('videos');
  sourcingQuery = $state('');
  sourcingBusy = $state(false);
  sourcingStatusMsg = $state('');
  sourcingReqId = $state('');
  sourcingItems = $state<SourcingItem[]>([]);

  templateSubTab = $state<TemplateSubTab>('montages');
  templateQuery = $state('');
  templateRatioFilter = $state<string>('all');
  templateTransparentBg = $state(false);

  effectCategory = $state<string>('all');
  effectSearch = $state('');

  skillGuideModal = $state<SkillItem | null>(null);
  skillEditModal = $state<{
    mode: 'create' | 'edit';
    item: Partial<SkillItem>;
    section?: 'video_montage' | 'text_motion' | 'audio';
  } | null>(null);

  undoStack = $state<Composition[]>([]);
  redoStack = $state<Composition[]>([]);
  clipboardClipIds = $state<string[]>([]);
  clipboardAttributesClipId = $state<string | null>(null);
  clipboardTrackId = $state<string | null>(null);

  toolMode = $state<'pointer' | 'split'>('pointer');
  mainTrackMagnet = $state(true);
  autoSnap = $state(true);
  previewAxisEnabled = $state(false);
  workArea = $state<{ inUs: number | null; outUs: number | null; trackIds: string[] | null }>({
    inUs: null,
    outUs: null,
    trackIds: null,
  });

  shareSelectionEnabled = $state(false);
  shareTargets = $state<ShareTarget[]>([]);
  linkPendingClipId = $state<string | null>(null);
  inspectorDomainTab = $state(0);
  timelineDragActive = $state(false);

  private deferredComposition: Composition | null = null;
  private playback = new StudioPlaybackController();
  pollTimer: number | null = null;
  private initialized = false;
  private previewCapture: (() => Promise<string | null>) | null = null;
  private silenceSelectionRevision = 0;
  private silenceStarting = false;
  private silenceUndoPending: { jobId: string; compositionId: string; revision: number } | null = null;

  registerPreviewCapture(fn: (() => Promise<string | null>) | null): void {
    this.previewCapture = fn;
  }

  async capturePreviewPng(): Promise<string | null> {
    return this.previewCapture ? this.previewCapture() : null;
  }

  setTimelineDragActive(active: boolean): void {
    this.timelineDragActive = active;
    if (!active && this.deferredComposition) {
      const pending = this.deferredComposition;
      this.deferredComposition = null;
      this.replaceComposition(pending);
    }
  }

  init(): void {
    if (this.initialized) return;
    this.initialized = true;
    app.onProjectChanged((projectId) => {
      void this.bootstrap(projectId);
    });
    bridge.onEvent((event, payload) => {
      if (event === 'studio.composition.updated' && payload && typeof payload === 'object') {
        const msg = payload as { projectId?: string; composition?: Composition };
        if (msg.composition && (!msg.projectId || msg.projectId === app.activeProject.projectId)) {
          if (this.timelineDragActive) {
            this.deferredComposition = msg.composition;
          } else {
            this.replaceComposition(msg.composition);
          }
        }
      } else if (event === 'studio.silence.changed' && !this.silenceStarting) {
        this.acceptSilenceSnapshot(payload, true);
      }
    });
    if (app.activeProject.projectId) {
      void this.bootstrap(app.activeProject.projectId);
    }
  }

  setColumnWidths(media: number | null, inspector: number | null): void {
    this.mediaWidthOverride = media;
    this.inspectorWidthOverride = inspector;
    writeStoredWidth(MEDIA_WIDTH_STORAGE_KEY, media);
    writeStoredWidth(INSPECTOR_WIDTH_STORAGE_KEY, inspector);
  }

  toggleTimelineWorkspacePanel(tab: 'Médias' | 'Texte' | 'Effects' | 'Séquences' | 'Skills' | 'Template'): void {
    if (this.timelineWorkspaceOpen && this.leftTab === tab) {
      this.timelineWorkspaceOpen = false;
      return;
    }
    this.timelineWorkspaceOpen = true;
    this.leftTab = tab;
  }

  toggleTimelineInspectorPanel(): void {
    this.timelineInspectorOpen = !this.timelineInspectorOpen;
  }

  setTimelinePanelWidths(workspace: number | null, inspector: number | null): void {
    this.timelineWorkspaceWidthOverride = workspace;
    this.timelineInspectorWidthOverride = inspector;
    writeStoredWidth(TIMELINE_WORKSPACE_WIDTH_KEY, workspace);
    writeStoredWidth(TIMELINE_INSPECTOR_WIDTH_KEY, inspector);
  }

  setTimelineHeightOverride(height: number | null): void {
    this.timelineHeightOverride = height;
    writeStoredWidth(TIMELINE_HEIGHT_KEY, height);
  }

  async setNativeFullscreen(fullscreen: boolean): Promise<void> {
    try {
      await bridge.call('window.command', {
        action: fullscreen ? 'enter_fullscreen' : 'exit_fullscreen',
      });
      this.nativeFullscreen = fullscreen;
    } catch (error) {
      app.notify(
        'error',
        error instanceof Error ? error.message : 'Impossible de modifier le plein écran.',
      );
    }
  }

  async analyzeClipSilences(): Promise<void> {
    const composition = this.activeComp;
    const clipId = this.selectedClipId;
    const selected = this.allClips.find((clip) => clip.clipId === clipId);
    if (!composition || !app.activeProject.projectId || !selected || !['audio', 'video'].includes(selected.kind)) {
      this.silenceError = 'Sélectionne un clip audio ou vidéo à analyser.';
      return;
    }
    this.silenceStarting = true;
    this.silenceBusy = true;
    this.silenceError = null;
    this.silenceReview = null;
    this.silenceJobId = null;
    try {
      const result = await bridge.call<SilenceReviewState>('studio.silence.analyze', {
        projectId: app.activeProject.projectId,
        compositionId: composition.composition_id,
        clipId,
        thresholdDb: this.silenceThresholdDb,
        minimumSilenceSeconds: this.silenceMinSec,
        edgePaddingSeconds: this.silencePaddingSec,
      });
      this.acceptSilenceSnapshot(result);
    } catch (error) {
      this.silenceBusy = false;
      this.silenceError = error instanceof Error ? error.message : 'Analyse des silences impossible.';
    } finally {
      this.silenceStarting = false;
      if (this.silenceAnalysisNeedsRefresh()) {
        void this.refreshSilenceStatus();
      }
    }
  }

  async cancelSilenceAnalysis(): Promise<void> {
    if (!this.silenceJobId) return;
    try {
      const result = await bridge.call<SilenceReviewState>('studio.silence.cancel', {
        projectId: app.activeProject.projectId,
        jobId: this.silenceJobId,
      });
      this.acceptSilenceSnapshot(result);
    } catch (error) {
      this.silenceError = error instanceof Error ? error.message : 'Annulation impossible.';
    }
  }

  setSilenceRangeIncluded(index: number, included: boolean): void {
    const review = this.silenceReview;
    if (!review || index < 0 || index >= review.ranges.length) return;
    const ranges = review.ranges.map((range, rangeIndex) =>
      rangeIndex === index ? { ...range, included } : range,
    );
    this.silenceReview = { ...review, ranges };
    void this.syncSilenceSelection(ranges);
  }

  setAllSilencesIncluded(included: boolean): void {
    const review = this.silenceReview;
    if (!review) return;
    const ranges = review.ranges.map((range) => ({ ...range, included }));
    this.silenceReview = { ...review, ranges };
    void this.syncSilenceSelection(ranges);
  }

  async applyClipSilences(confirmFullClip: boolean): Promise<void> {
    const review = this.silenceReview;
    const composition = this.activeComp;
    if (!review || !composition || !this.silenceJobId) return;
    const includedIndices = review.ranges.flatMap((range, index) => (range.included ? [index] : []));
    if (includedIndices.length === 0) {
      this.silenceError = 'Coche au moins une plage de silence à retirer.';
      return;
    }
    this.pushUndoSnapshot();
    this.silenceUndoPending = {
      jobId: review.jobId,
      compositionId: composition.composition_id,
      revision: composition.revision,
    };
    this.silenceError = null;
    this.silenceBusy = true;
    try {
      const result = await bridge.call<SilenceReviewState>('studio.silence.apply', {
        projectId: app.activeProject.projectId,
        jobId: review.jobId,
        includedIndices,
        confirmFullClip,
      });
      this.acceptSilenceSnapshot(result);
    } catch (error) {
      this.discardSilenceUndo(review.jobId);
      this.silenceBusy = false;
      this.silenceError = error instanceof Error ? error.message : 'Les coupes n’ont pas été appliquées.';
    }
  }

  private async syncSilenceSelection(ranges: SilenceReviewRange[]): Promise<void> {
    const review = this.silenceReview;
    if (!review || !this.silenceJobId || this.silenceBusy) return;
    const revision = ++this.silenceSelectionRevision;
    const includedIndices = ranges.flatMap((range, index) => (range.included ? [index] : []));
    this.silenceBusy = true;
    try {
      const result = await bridge.call<SilenceReviewState>('studio.silence.status', {
        projectId: app.activeProject.projectId,
        jobId: review.jobId,
        includedIndices,
      });
      if (revision === this.silenceSelectionRevision) this.acceptSilenceSnapshot(result);
    } catch (error) {
      if (revision === this.silenceSelectionRevision) {
        this.silenceBusy = false;
        this.silenceError =
          error instanceof Error ? error.message : 'Impossible d’actualiser les plages sélectionnées.';
      }
    }
  }

  private async refreshSilenceStatus(): Promise<void> {
    const jobId = this.silenceJobId;
    if (!jobId) return;
    try {
      const result = await bridge.call<SilenceReviewState>('studio.silence.status', {
        projectId: app.activeProject.projectId,
        jobId,
      });
      if (this.silenceJobId === jobId && this.silenceReview?.status === 'analyzing') {
        this.acceptSilenceSnapshot(result);
      }
    } catch (error) {
      if (this.silenceJobId !== jobId) return;
      this.silenceBusy = false;
      this.silenceError =
        error instanceof Error ? error.message : 'Impossible d’actualiser l’état de l’analyse.';
    }
  }

  private silenceAnalysisNeedsRefresh(): boolean {
    return this.silenceReview?.status === 'analyzing';
  }

  private acceptSilenceSnapshot(payload: unknown, fromPush = false): void {
    if (!payload || typeof payload !== 'object') return;
    const snapshot = payload as Partial<SilenceReviewState>;
    if (
      typeof snapshot.jobId !== 'string' ||
      typeof snapshot.projectId !== 'string' ||
      typeof snapshot.compositionId !== 'string' ||
      typeof snapshot.clipId !== 'string' ||
      !snapshot.status ||
      !Array.isArray(snapshot.ranges) ||
      snapshot.projectId !== app.activeProject.projectId
    ) {
      return;
    }
    if (this.silenceJobId && this.silenceJobId !== snapshot.jobId) return;
    const previous = this.silenceReview;
    if (
      fromPush &&
      previous?.jobId === snapshot.jobId &&
      previous.status === 'ready' &&
      snapshot.status === 'ready' &&
      typeof snapshot.error !== 'string'
    ) {
      return;
    }
    if (previous?.jobId === snapshot.jobId) {
      const rank: Record<SilenceReviewState['status'], number> = {
        analyzing: 0,
        cancelling: 1,
        ready: 2,
        applying: 3,
        applied: 4,
        cancelled: 4,
        failed: 4,
      };
      const reportsRecovery = typeof snapshot.error === 'string' && snapshot.error.length > 0;
      if (rank[snapshot.status] < rank[previous.status] && !reportsRecovery) return;
    }
    this.silenceJobId = snapshot.jobId;
    this.silenceReview = snapshot as SilenceReviewState;
    this.silenceBusy = ['analyzing', 'cancelling', 'applying'].includes(snapshot.status);
    this.silenceError = typeof snapshot.error === 'string' ? snapshot.error : null;
    if (this.silenceUndoPending?.jobId === snapshot.jobId) {
      if (snapshot.status === 'applied') this.silenceUndoPending = null;
      else if (snapshot.error || snapshot.status === 'failed') this.discardSilenceUndo(snapshot.jobId);
    }
  }

  private discardSilenceUndo(jobId: string): void {
    const pending = this.silenceUndoPending;
    if (!pending || pending.jobId !== jobId) return;
    this.undoStack = this.undoStack.filter(
      (snapshot) =>
        snapshot.composition_id !== pending.compositionId || snapshot.revision !== pending.revision,
    );
    this.silenceUndoPending = null;
  }

  get compositions(): Composition[] {
    return this.data?.compositions ?? [];
  }

  get activeComp(): ExtendedComposition | null {
    const list = this.compositions;
    if (list.length === 0) return null;
    return (list.find((c) => c.composition_id === this.activeCompId) ??
      list[0]) as ExtendedComposition;
  }

  get saveStatus(): CompositionSaveStatus {
    if (this.error) return 'error';
    if (this.loading) return 'loading';
    if (this.saving) return 'saving';
    if (this.dirty) return 'dirty';
    if (!this.activeComp) return 'none';
    return 'saved';
  }

  get hasRenderableContent(): boolean {
    const c = this.activeComp;
    if (!c) return false;
    return (
      c.video_clips.length > 0 ||
      c.image_clips.length > 0 ||
      c.text_clips.length > 0 ||
      c.graphic_clips.length > 0 ||
      c.quiz_clips.length > 0
    );
  }

  get canExport(): boolean {
    const c = this.activeComp;
    if (!c) return false;
    return (
      app.editingViewActive &&
      this.hasRenderableContent &&
      c.revision > 0 &&
      !this.dirty &&
      !this.saving &&
      !this.loading &&
      !this.importingMedia
    );
  }

  get exportTooltip(): string {
    if (app.renderStatus.running) return 'Annuler le rendu en cours';
    if (!app.editingViewActive) return 'Ouvre Texte/Audio ou Timeline pour exporter le montage actif.';
    if (this.importingMedia) return 'Attends la fin de l’import des médias avant d’exporter le montage.';
    if (this.dirty || this.saving) return 'Attends la sauvegarde du montage avant de l’exporter.';
    if (this.loading) return 'Attends le chargement du montage avant de l’exporter.';
    if (!this.hasRenderableContent) return 'Ajoute une vidéo, une image ou un titre au montage.';
    if (!this.activeComp || this.activeComp.revision <= 0) {
      return 'Enregistre une révision du montage avant de l’exporter.';
    }
    return 'Rendre le montage et ajouter la version à Bibliothèque → Rendus.';
  }

  get durationUs(): number {
    if (!this.activeComp) return 0;
    let maxEnd = 0;
    for (const clip of this.allClips) {
      const end = clip.startUs + clip.durationUs;
      if (end > maxEnd) maxEnd = end;
    }
    return maxEnd;
  }

  get allClips(): UnifiedClipRef[] {
    return buildUnifiedClips(this.activeComp);
  }

  get assetUsageCounts(): Record<string, number> {
    return computeAssetUsageCounts(this.activeComp);
  }

  get effectiveMediaView(): 'grid' | 'list' {
    if (this.mediaViewMode === 'grid') return 'grid';
    if (this.mediaViewMode === 'list') return 'list';
    return this.mediaFilter === 'audio' ? 'list' : 'grid';
  }

  setLeftTab(tab: string): void {
    if (tab === 'Bibliothèque') {
      this.libraryDrawerOpen = !this.libraryDrawerOpen;
      return;
    }
    this.libraryDrawerOpen = false;
    this.leftTab = tab;
  }

  async bootstrap(projectId?: string): Promise<void> {
    const pid = (projectId ?? app.activeProject.projectId).trim();
    this.loading = true;
    this.error = null;
    try {
      const res = await bridge.call<StudioBootstrapData>('studio.bootstrap', { projectId: pid });
      this.data = res;
      if (res.compositionWarning) {
        this.error = res.compositionWarning;
      }
      if (!res.compositions.some((c) => c.composition_id === this.activeCompId)) {
        this.activeCompId = res.compositions[0]?.composition_id ?? '';
        this.selectedClipId = null;
        this.selectedClipIds = [];
        this.playheadUs = 0;
        this.undoStack = [];
        this.redoStack = [];
        this.shareTargets = [];
      }
    } catch (err) {
      this.error = err instanceof Error ? err.message : 'Chargement du Studio impossible.';
    } finally {
      this.loading = false;
    }
  }

  selectComposition(compositionId: string): void {
    if (this.activeCompId === compositionId) return;
    this.stop();
    this.linkPendingClipId = null;
    this.activeCompId = compositionId;
    this.selectedClipId = null;
    this.selectedClipIds = [];
    this.playheadUs = 0;
    this.undoStack = [];
    this.redoStack = [];
    this.shareTargets = [];
  }

  get selectedClip(): UnifiedClipRef | null {
    if (!this.selectedClipId) return null;
    return this.allClips.find((c) => c.clipId === this.selectedClipId) ?? null;
  }

  get canDeleteSide(): boolean {
    const clip = this.selectedClip;
    if (!clip || this.selectedClipIds.length > 1) return false;
    return (
      this.playheadUs >= clip.startUs + 100_000 &&
      this.playheadUs <= clip.startUs + clip.durationUs - 100_000
    );
  }

  get linkedSelected(): boolean {
    const c = this.activeComp;
    if (!c || !this.selectedClipId || !c.linked_clip_groups) return false;
    return c.linked_clip_groups.some((group) => group.includes(this.selectedClipId!));
  }

  selectClip(clipId: string | null, additive = false): void {
    if (!clipId) {
      this.selectedClipId = null;
      this.selectedClipIds = [];
      this.inspectorDomainTab = 0;
      return;
    }
    if (additive) {
      if (this.selectedClipIds.includes(clipId)) {
        this.selectedClipIds = this.selectedClipIds.filter((id) => id !== clipId);
        this.selectedClipId = this.selectedClipIds[0] ?? null;
      } else {
        this.selectedClipIds = [...this.selectedClipIds, clipId];
        this.selectedClipId = clipId;
      }
    } else {
      if (this.selectedClipId !== clipId) {
        this.inspectorDomainTab = 0;
      }
      this.selectedClipId = clipId;
      this.selectedClipIds = [clipId];
    }
  }

  evaluateProperty(clipId: string, property: string, localTimeUs: number): number {
    return evaluateAnimatedProperty(this.activeComp, clipId, property, localTimeUs);
  }

  pushUndo(): void {
    this.pushUndoSnapshot();
  }

  dropUndo(): void {
    this.undoStack = this.undoStack.slice(0, -1);
  }

  replaceComposition(next: Composition): void {
    if (!this.data) return;
    const prev = this.data.compositions.find((c) => c.composition_id === next.composition_id);
    const idx = this.data.compositions.findIndex((c) => c.composition_id === next.composition_id);
    if (idx >= 0) {
      const updated = [...this.data.compositions];
      updated[idx] = next;
      this.data = { ...this.data, compositions: updated };
    } else {
      this.data = { ...this.data, compositions: [next, ...this.data.compositions] };
    }
    if (prev && prev.revision !== next.revision && this.shareTargets.length > 0) {
      this.shareTargets = [];
      if (this.shareSelectionEnabled) {
        app.notify('info', 'Le montage a été modifié : la sélection à partager a été effacée.');
      }
    }
    this.activeCompId = next.composition_id;
    this.dirty = false;
    this.error = null;
  }

  private pushUndoSnapshot(): void {
    const current = this.activeComp;
    if (!current) return;
    const copy = structuredClone($state.snapshot(current)) as Composition;
    this.undoStack = [...this.undoStack.slice(-(MAX_UNDO_HISTORY - 1)), copy];
    this.redoStack = [];
  }

  private mutationTail: Promise<unknown> = Promise.resolve();

  private enqueueMutation<T>(task: () => Promise<T>): Promise<T> {
    const run = this.mutationTail.then(task, task);
    this.mutationTail = run.then(() => undefined, () => undefined);
    return run;
  }

  async mutate(
    method: string,
    params: Record<string, unknown> = {},
    recordUndo = true,
  ): Promise<Record<string, unknown> | null> {
    return this.enqueueMutation(async () => {
      const comp = this.activeComp;
      if (!comp) {
        app.notify('error', 'Crée ou sélectionne d’abord un montage.');
        return null;
      }
      if (recordUndo) this.pushUndoSnapshot();
      this.saving = true;
      this.error = null;
      try {
        const res = await bridge.call<Record<string, unknown>>(method, {
          projectId: app.activeProject.projectId,
          compositionId: comp.composition_id,
          ...params,
        });
        if (res?.composition) {
          this.replaceComposition(res.composition as Composition);
        }
        return res;
      } catch (err) {
        if (recordUndo) this.undoStack = this.undoStack.slice(0, -1);
        const message = err instanceof Error ? err.message : 'Modification impossible.';
        this.error = message;
        app.notify('error', message);
        return null;
      } finally {
        this.saving = false;
      }
    });
  }

  async updateClipExtended(clipId: string, patch: Record<string, unknown>): Promise<void> {
    await this.mutate('studio.composition.update_clip_extended', { clipId, ...patch });
  }

  async retrySave(): Promise<void> {
    return this.enqueueMutation(async () => {
      const comp = this.activeComp;
      if (!comp) return;
      this.saving = true;
      this.error = null;
      try {
        const res = await bridge.call<{ composition: Composition }>('studio.composition.restore', {
          projectId: app.activeProject.projectId,
          composition: $state.snapshot(comp),
        });
        if (res?.composition) this.replaceComposition(res.composition);
        app.notify('success', 'Montage enregistré.');
      } catch (err) {
        const msg = err instanceof Error ? err.message : 'Échec de l’enregistrement.';
        this.error = msg;
        app.notify('error', msg);
      } finally {
        this.saving = false;
      }
    });
  }

  async undo(): Promise<void> {
    return this.enqueueMutation(async () => {
      if (this.undoStack.length === 0) {
        app.notify('info', 'Aucune action à annuler.');
        return;
      }
      const current = this.activeComp;
      const prev = this.undoStack[this.undoStack.length - 1];
      this.undoStack = this.undoStack.slice(0, -1);
      if (current) {
        const redoCopy = structuredClone($state.snapshot(current)) as Composition;
        this.redoStack = [...this.redoStack.slice(-(MAX_UNDO_HISTORY - 1)), redoCopy];
      }
      this.saving = true;
      try {
        const res = await bridge.call<{ composition: Composition }>('studio.composition.restore', {
          projectId: app.activeProject.projectId,
          composition: prev,
        });
        if (res?.composition) this.replaceComposition(res.composition);
        app.notify('info', 'Dernière modification annulée.');
      } catch (err) {
        app.notify('error', err instanceof Error ? err.message : 'Annulation impossible.');
      } finally {
        this.saving = false;
      }
    });
  }

  async redo(): Promise<void> {
    return this.enqueueMutation(async () => {
      if (this.redoStack.length === 0) {
        app.notify('info', 'Aucune action à rétablir.');
        return;
      }
      const current = this.activeComp;
      const next = this.redoStack[this.redoStack.length - 1];
      this.redoStack = this.redoStack.slice(0, -1);
      if (current) {
        const undoCopy = structuredClone($state.snapshot(current)) as Composition;
        this.undoStack = [...this.undoStack.slice(-(MAX_UNDO_HISTORY - 1)), undoCopy];
      }
      this.saving = true;
      try {
        const res = await bridge.call<{ composition: Composition }>('studio.composition.restore', {
          projectId: app.activeProject.projectId,
          composition: next,
        });
        if (res?.composition) this.replaceComposition(res.composition);
        app.notify('info', 'Modification rétablie.');
      } catch (err) {
        app.notify('error', err instanceof Error ? err.message : 'Rétablissement impossible.');
      } finally {
        this.saving = false;
      }
    });
  }

  async createComposition(aspectRatio: '16:9' | '9:16' = '16:9', customName?: string): Promise<void> {
    if (!app.activeProject.projectId) {
      app.notify('error', 'Sélectionne d’abord un projet actif.');
      return;
    }
    const name = customName?.trim() || `Montage ${this.compositions.length + 1}`;
    this.saving = true;
    try {
      const res = await bridge.call<{ composition: Composition }>('studio.composition.create', {
        projectId: app.activeProject.projectId,
        name,
        aspectRatio,
      });
      if (res?.composition) {
        this.replaceComposition(res.composition);
        app.notify('success', `Montage « ${res.composition.name} » créé.`);
      }
    } catch (err) {
      app.notify('error', err instanceof Error ? err.message : 'Création impossible.');
    } finally {
      this.saving = false;
    }
  }

  async deleteComposition(compositionId: string): Promise<void> {
    try {
      await bridge.call('studio.composition.delete', {
        projectId: app.activeProject.projectId,
        compositionId,
      });
      await this.bootstrap();
      app.notify('info', 'Montage supprimé.');
    } catch (err) {
      app.notify('error', err instanceof Error ? err.message : 'Suppression impossible.');
    }
  }

  async setAspectRatio(ratio: '16:9' | '9:16' | 'custom', width?: number, height?: number): Promise<void> {
    const params: Record<string, unknown> = { aspectRatio: ratio };
    if (ratio === 'custom' && width && height) {
      params.width = width;
      params.height = height;
    }
    const res = await this.mutate('studio.composition.update_meta', params);
    if (res) app.notify('success', `Format mis à jour (${ratio === 'custom' ? `${width}×${height}` : ratio}).`);
  }

  async setFraming(mode: 'fit' | 'fill' | 'blur' | 'solid_color', color?: string): Promise<void> {
    const res = await this.mutate('studio.composition.set_framing', {
      mode,
      clipId: this.selectedClipId ?? undefined,
      color,
    });
    if (res) app.notify('success', 'Cadrage appliqué.');
  }

  async splitAtPlayhead(allTracks = false): Promise<void> {
    const res = await this.mutate('studio.composition.split_at_playhead', {
      playheadUs: Math.round(this.playheadUs),
      clipId: allTracks ? undefined : (this.selectedClipId ?? undefined),
    });
    if (res) {
      const count = Number(res.splitCount ?? 1);
      app.notify('success', `${count} clip${count > 1 ? 's' : ''} coupé${count > 1 ? 's' : ''} au curseur.`);
    }
  }

  async splitClipAtTime(clipId: string, timeUs: number): Promise<void> {
    const res = await this.mutate('studio.composition.split_at_playhead', {
      playheadUs: Math.max(0, Math.round(timeUs)),
      clipId,
    });
    if (res) {
      app.notify('success', 'Clip coupé à l’emplacement cliqué.');
    }
  }

  copySelectedClips(): void {
    const ids =
      this.selectedClipIds.length > 0
        ? [...this.selectedClipIds]
        : this.selectedClipId
          ? [this.selectedClipId]
          : [];
    if (ids.length === 0) return;
    this.clipboardClipIds = ids;
    app.notify('info', `${ids.length} clip(s) copié(s) dans le presse-papiers.`);
  }

  async cutSelectedClips(): Promise<void> {
    this.copySelectedClips();
    await this.deleteSelectedClip(false);
  }

  async pasteClipsAtPlayhead(): Promise<void> {
    if (this.clipboardClipIds.length === 0) {
      app.notify('info', 'Presse-papiers vide.');
      return;
    }
    const res = await this.mutate('studio.composition.paste_clips', {
      clipIds: this.clipboardClipIds,
      playheadUs: Math.round(this.playheadUs),
    });
    const pasted = Array.isArray(res?.pastedClipIds) ? (res.pastedClipIds as string[]) : [];
    if (pasted.length > 0) {
      this.selectedClipIds = pasted;
      this.selectedClipId = pasted[0];
      app.notify('success', `${pasted.length} clip(s) collé(s) au curseur.`);
    }
  }

  copyClipAttributes(): void {
    if (!this.selectedClipId) return;
    this.clipboardAttributesClipId = this.selectedClipId;
    app.notify('info', 'Attributs du clip copiés (effets, variations, cadrage, vitesse).');
  }

  async pasteClipAttributes(): Promise<void> {
    if (!this.clipboardAttributesClipId) {
      app.notify('info', 'Aucun attribut copié.');
      return;
    }
    const targets =
      this.selectedClipIds.length > 0
        ? this.selectedClipIds
        : this.selectedClipId
          ? [this.selectedClipId]
          : [];
    if (targets.length === 0) return;
    const res = await this.mutate('studio.composition.paste_attributes', {
      sourceClipId: this.clipboardAttributesClipId,
      targetClipIds: targets,
    });
    if (res) app.notify('success', 'Attributs appliqués à la sélection.');
  }

  async copyClipContextJson(clipId: string): Promise<void> {
    await copyClipContextJsonAction(this, clipId);
  }

  async copyWorkAreaPrompt(
    kind: 'animate_still' | 'find_broll' | 'audio_cuts' | 'full_context',
  ): Promise<void> {
    await copyWorkAreaPromptAction(this, kind);
  }

  toggleShareSelection(): void {
    this.shareSelectionEnabled = !this.shareSelectionEnabled;
    if (!this.shareSelectionEnabled) this.linkPendingClipId = null;
  }

  toggleShareRangeTrack(index: number, trackId: string): void {
    toggleShareRangeTrackAction(this, index, trackId);
  }

  setShareRangeAllTracks(index: number): void {
    setShareRangeAllTracksAction(this, index);
  }

  addShareRange(startUs: number, endUs: number): void {
    addShareRangeAction(this, startUs, endUs);
  }

  toggleShareClip(clipId: string): void {
    toggleShareClipAction(this, clipId);
  }

  removeShareTarget(index: number): void {
    this.shareTargets = this.shareTargets.filter((_, i) => i !== index);
  }

  clearShareTargets(): void {
    this.shareTargets = [];
  }

  async shareSelection(): Promise<void> {
    await shareSelectionAction(this);
  }

  async pickImportMedia(): Promise<void> {
    await pickImportMediaAction(this);
  }

  async importDroppedFiles(
    files: FileList | File[],
    opts?: { startUs?: number; trackId?: string; createTrack?: boolean; insertOnTimeline?: boolean },
  ): Promise<void> {
    await importDroppedFilesAction(this, files, opts);
  }

  async insertMediaAsset(
    opts: {
      assetId?: string;
      sourcePath?: string;
      kind?: string;
      startUs?: number;
      trackId?: string;
      createTrackOnDrop?: boolean;
    },
  ): Promise<void> {
    await insertMediaAssetAction(this, opts);
  }

  async addTextPreset(
    presetKind: string,
    startUs?: number,
    trackId?: string,
    createTrackOnDrop = false,
  ): Promise<void> {
    await addTextPresetAction(this, presetKind, startUs, trackId, createTrackOnDrop);
  }

  async toggleEffectOnClip(effectKind: string, targetClipId?: string): Promise<void> {
    await toggleEffectOnClipAction(this, effectKind, targetClipId);
  }

  async applyTemplate(
    templateId: string,
    opts?: { startUs?: number; transparentBackground?: boolean },
  ): Promise<void> {
    await applyTemplateAction(this, templateId, opts);
  }

  async applyTemplateBrick(
    templateId: string,
    trackName: string,
    startUs?: number,
    targetTrackId?: string,
    createTrackOnDrop = false,
  ): Promise<void> {
    await applyTemplateBrickAction(this, templateId, trackName, startUs, targetTrackId, createTrackOnDrop);
  }

  toggleWorkAreaTrack(trackId: string): void {
    const allIds = this.activeComp?.tracks.map((t) => t.track_id) ?? [];
    const selected = this.workArea.trackIds ?? allIds;
    const next = selected.includes(trackId)
      ? selected.filter((id) => id !== trackId)
      : [...selected, trackId];
    if (next.length === 0 || next.length === allIds.length) {
      this.workArea = { ...this.workArea, trackIds: null };
      return;
    }
    this.workArea = { ...this.workArea, trackIds: allIds.filter((id) => next.includes(id)) };
  }

  async setTrackField(
    trackIds: string[],
    field: 'locked' | 'visible' | 'muted',
    value: boolean,
  ): Promise<void> {
    await setTrackFieldAction(this, trackIds, field, value);
  }

  foldedTemplateHiddenTrackIds(): Set<string> {
    return computeFoldedTemplateHiddenTrackIds(this.activeComp, this.allClips);
  }

  controlledTrackIds(trackId: string): string[] {
    return computeControlledTrackIds(this.activeComp, this.allClips, trackId);
  }

  async toggleTrackField(trackId: string, field: 'locked' | 'visible' | 'muted'): Promise<void> {
    const track = this.activeComp?.tracks.find((item) => item.track_id === trackId);
    if (!track) return;
    await this.setTrackField(this.controlledTrackIds(trackId), field, !track[field]);
  }

  seekWorkAreaIn(): void {
    if (this.workArea.inUs !== null) this.seek(this.workArea.inUs);
  }

  seekWorkAreaOut(): void {
    if (this.workArea.outUs !== null) this.seek(this.workArea.outUs);
  }

  async deleteSide(side: 'left' | 'right'): Promise<void> {
    await deleteSideAction(this, side);
  }

  async deleteSelectedClip(ripple = false): Promise<void> {
    await deleteSelectedClipAction(this, ripple);
  }

  async duplicateClip(targetClipId?: string): Promise<void> {
    await duplicateClipAction(this, targetClipId);
  }

  async toggleClipDisabled(targetClipId?: string): Promise<void> {
    await toggleClipDisabledAction(this, targetClipId);
  }

  async toggleClipMuteSource(targetClipId?: string): Promise<void> {
    await toggleClipMuteSourceAction(this, targetClipId);
  }

  async toggleLinkSelection(targetClipId?: string): Promise<void> {
    const clipIds = this.selectedClipIds;
    const clipId = targetClipId ?? this.selectedClipId ?? undefined;
    const res = await this.mutate('studio.composition.toggle_link', { clipIds, clipId });
    if (res) app.notify('success', 'Liaison de clips mise à jour.');
  }

  async moveOrTrimClip(
    clipId: string,
    opts: { startUs?: number; durationUs?: number; trackId?: string; sourceInUs?: number },
  ): Promise<void> {
    await this.mutate('studio.composition.update_clip', { clipId, ...opts });
  }

  async moveClips(opts: {
    clipIds: string[];
    deltaUs: number;
    anchorClipId?: string;
    targetTrackId?: string;
    createTrackOnDrop?: boolean;
    insertTrackAtIndex?: number;
  }): Promise<void> {
    await moveClipsAction(this, opts);
  }

  async addTrackAtEnd(): Promise<string | null> {
    const before = new Set(this.activeComp?.tracks.map((t) => t.track_id) ?? []);
    await this.mutate('studio.composition.add_track', {});
    const tracks = this.activeComp?.tracks ?? [];
    const added = tracks.find((t) => !before.has(t.track_id));
    return added?.track_id ?? tracks.at(-1)?.track_id ?? null;
  }

  setSelection(clipIds: string[]): void {
    this.selectedClipIds = [...new Set(clipIds)];
    this.selectedClipId = this.selectedClipIds.at(-1) ?? null;
  }

  async insertTrackRelative(referenceTrackId: string, above: boolean): Promise<void> {
    await this.mutate('studio.composition.insert_track', { referenceTrackId, above });
  }

  async duplicateTrack(trackId: string): Promise<void> {
    const res = await this.mutate('studio.composition.duplicate_track', { trackId });
    if (res) app.notify('success', 'Piste dupliquée.');
  }

  copyTrack(trackId: string): void {
    this.clipboardTrackId = trackId;
    app.notify('info', 'Piste copiée dans le presse-papiers.');
  }

  async pasteTrack(
    targetTrackId: string,
    mode: 'duplicate_preserve' | 'duplicate_playhead' | 'merge',
  ): Promise<void> {
    if (!this.clipboardTrackId) return;
    await pasteTrackAction(this, this.clipboardTrackId, targetTrackId, mode);
  }

  async extractVideoAudio(targetClipId?: string): Promise<void> {
    await extractVideoAudioAction(this, targetClipId);
  }

  async transferTrack(
    trackId: string,
    mode: 'copy' | 'move',
    targetCompositionId?: string,
  ): Promise<void> {
    await transferTrackAction(this, trackId, mode, targetCompositionId);
  }

  async renameTrack(trackId: string, name: string): Promise<void> {
    const trimmed = name.trim();
    if (!trimmed) return;
    await this.mutate('studio.composition.rename_track', { trackId, name: trimmed });
  }

  async moveTrack(trackId: string, index: number): Promise<void> {
    await this.mutate('studio.composition.move_track', { trackId, index });
  }

  async deleteTrack(trackId: string): Promise<void> {
    await this.mutate('studio.composition.delete_track', { trackId });
  }

  async addMarkerAtPlayhead(label = 'Repère'): Promise<void> {
    const res = await this.mutate('studio.composition.add_marker', {
      timeUs: Math.round(this.playheadUs),
      label,
    });
    if (res) app.notify('success', 'Marqueur ajouté sur la règle.');
  }

  async addMarkerAtTime(timeUs: number, label: string): Promise<void> {
    await this.mutate('studio.composition.add_marker', {
      timeUs: Math.max(0, Math.round(timeUs)),
      label,
    });
  }

  async deleteMarker(markerId: string): Promise<void> {
    await this.mutate('studio.composition.delete_marker', { markerId });
  }

  async renameChronology(compositionId: string, name: string): Promise<void> {
    await renameChronologyAction(this, compositionId, name);
  }

  async duplicateChronology(compositionId: string): Promise<void> {
    await duplicateChronologyAction(this, compositionId);
  }

  async pinChronology(compositionId: string): Promise<void> {
    await pinChronologyAction(this, compositionId);
  }

  skillSections = $state<Record<string, VideoMontageSkillsPayload>>({});

  skillsPayload(section: string): VideoMontageSkillsPayload | null {
    if (section === 'video_montage') return this.data?.videoMontageSkills ?? null;
    return this.skillSections[section] ?? null;
  }

  async loadSkillsSection(section: string): Promise<void> {
    await loadSkillsSectionAction(this, section);
  }

  async saveSkill(
    payload: Partial<SkillItem>,
    isEdit: boolean,
    section = 'video_montage',
  ): Promise<void> {
    await saveSkillAction(this, payload, isEdit, section);
  }

  async softDeleteSkill(id: string, deleted: boolean, section = 'video_montage'): Promise<void> {
    await softDeleteSkillAction(this, id, deleted, section);
  }

  async restoreAllSkills(section = 'video_montage'): Promise<void> {
    await restoreAllSkillsAction(this, section);
  }

  async hardDeleteSkill(id: string, section = 'video_montage'): Promise<void> {
    await hardDeleteSkillAction(this, id, section);
  }

  async copySkillPrompt(skillId: string, section = 'video_montage'): Promise<void> {
    await copySkillPromptAction(this, skillId, section);
  }

  async searchSourcing(): Promise<void> {
    await searchSourcingAction(this);
  }

  async downloadSourcingItem(mediaId: string): Promise<void> {
    await downloadSourcingItemAction(this, mediaId);
  }

  async exportActiveComposition(): Promise<void> {
    await exportActiveCompositionAction(this);
  }

  async cancelExport(): Promise<void> {
    await cancelExportAction();
  }

  setPlaybackRate(rate: number): void {
    this.playback.setPlaybackRate(this, rate);
  }

  cycleLoopMode(): void {
    this.playback.cycleLoopMode(this);
  }

  setMasterVolume(vol: number): void {
    this.playback.setMasterVolume(this, vol);
  }

  toggleMasterMuted(): void {
    this.playback.toggleMasterMuted(this);
  }

  toggleMonitorMono(): void {
    this.playback.toggleMonitorMono(this);
  }

  toggleMonitorDim(): void {
    this.playback.toggleMonitorDim(this);
  }

  toggleTimecodeDisplayMode(): void {
    this.playback.toggleTimecodeDisplayMode(this);
  }

  shuttleForward(): void {
    this.playback.shuttleForward(this);
  }

  shuttleStop(): void {
    this.playback.shuttleStop(this);
  }

  shuttleReverse(): void {
    this.playback.shuttleReverse(this);
  }

  togglePlay(): void {
    this.playback.togglePlay(this);
  }

  play(): void {
    this.playback.play(this);
  }

  pause(): void {
    this.playback.pause(this);
  }

  stop(): void {
    this.playback.stop(this);
  }

  stepFrame(delta: number): void {
    this.playback.stepFrame(this, delta);
  }

  seek(us: number): void {
    this.playback.seek(this, us);
  }
}

export const studio = new StudioState();
