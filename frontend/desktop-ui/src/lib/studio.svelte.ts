import { bridge } from './ipc';
import { app } from './state.svelte';
import { studioProxies } from './studio/studioProxies.svelte';
import { studioLiveSync } from './studioLiveSync.svelte';
import type {
  Composition,
  CompositionSaveStatus,
  HubMediaItem,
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
  applyCompositionOrder,
  pinChronologyAction,
  type CompositionOrderPayload,
  renameChronologyAction,
  reorderChronologiesAction,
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
  acceptSilenceSnapshotAction,
  analyzeClipSilencesAction,
  applyClipSilencesAction,
  cancelSilenceAnalysisAction,
  discardSilenceUndoAction,
  refreshSilenceStatusAction,
  setAllSilencesIncludedAction,
  setSilenceRangeIncludedAction,
  syncSilenceSelectionAction,
  type StudioSilenceHost,
} from './studio/studioSilence';
import {
  addMarkerAtPlayheadAction,
  addMarkerAtTimeAction,
  addTrackAtEndAction,
  bootstrapStudioAction,
  copyClipAttributesAction,
  copySelectedClipsAction,
  copyTrackAction,
  createCompositionAction,
  cutSelectedClipsAction,
  deleteCompositionAction,
  deleteMarkerAction,
  deleteTrackAction,
  duplicateTrackAction,
  insertTrackRelativeAction,
  moveOrTrimClipAction,
  moveTrackAction,
  pasteClipAttributesAction,
  pasteClipsAtPlayheadAction,
  redoAction,
  renameTrackAction,
  retrySaveAction,
  selectCompositionAction,
  setAspectRatioAction,
  setFramingAction,
  splitAtPlayheadAction,
  splitClipAtTimeAction,
  toggleLinkSelectionAction,
  toggleWorkAreaTrackAction,
  undoAction,
  type StudioClipboardHistoryHost,
} from './studio/studioClipboardHistory';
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

  private deferredComposition: { composition: Composition; fromCli: boolean } | null = null;
  pushCount = 0;
  private playback = new StudioPlaybackController();
  pollTimer: number | null = null;
  private initialized = false;
  private previewCapture: (() => Promise<string | null>) | null = null;
  private silenceSelectionRevision = 0;
  private silenceStarting = false;
  private silenceUndoPending: { jobId: string; compositionId: string; revision: number } | null = null;

  private pendingEditFlush: (() => Promise<void>) | null = null;

  /** Un éditeur à enregistrement différé (LiveScene) écrit sa retouche avant toute annulation. */
  registerPendingEditFlush(fn: () => Promise<void>): void {
    this.pendingEditFlush = fn;
  }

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
      this.applyPushedComposition(pending.composition, pending.fromCli);
    }
  }

  init(): void {
    studioProxies.init();
    if (this.initialized) return;
    this.initialized = true;
    app.onProjectChanged((projectId) => {
      void this.bootstrap(projectId);
    });
    bridge.onEvent((event, payload) => {
      if (event === 'studio.composition.updated' && payload && typeof payload === 'object') {
        const msg = payload as { projectId?: string; composition?: Composition; source?: string };
        if (msg.composition && (!msg.projectId || msg.projectId === app.activeProject.projectId)) {
          this.pushCount += 1;
          if (this.timelineDragActive) {
            this.deferredComposition = { composition: msg.composition, fromCli: msg.source === 'cli' };
          } else {
            this.applyPushedComposition(msg.composition, msg.source === 'cli');
          }
        }
      } else if (event === 'studio.compositions.reordered' && payload && typeof payload === 'object') {
        const msg = payload as CompositionOrderPayload & { projectId?: string };
        if (!msg.projectId || msg.projectId === app.activeProject.projectId) {
          this.pushCount += 1;
          applyCompositionOrder(this, msg);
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

  private silenceHost(): StudioSilenceHost {
    return this as unknown as StudioSilenceHost;
  }

  private clipboardHost(): StudioClipboardHistoryHost {
    return this as unknown as StudioClipboardHistoryHost;
  }

  async analyzeClipSilences(): Promise<void> {
    await analyzeClipSilencesAction(this.silenceHost());
  }

  async cancelSilenceAnalysis(): Promise<void> {
    await cancelSilenceAnalysisAction(this.silenceHost());
  }

  setSilenceRangeIncluded(index: number, included: boolean): void {
    setSilenceRangeIncludedAction(this.silenceHost(), index, included);
  }

  setAllSilencesIncluded(included: boolean): void {
    setAllSilencesIncludedAction(this.silenceHost(), included);
  }

  async applyClipSilences(confirmFullClip: boolean): Promise<void> {
    await applyClipSilencesAction(this.silenceHost(), confirmFullClip);
  }

  private async syncSilenceSelection(ranges: SilenceReviewRange[]): Promise<void> {
    await syncSilenceSelectionAction(this.silenceHost(), ranges);
  }

  private async refreshSilenceStatus(): Promise<void> {
    await refreshSilenceStatusAction(this.silenceHost());
  }

  private acceptSilenceSnapshot(payload: unknown, fromPush = false): void {
    acceptSilenceSnapshotAction(this.silenceHost(), payload, fromPush);
  }

  private discardSilenceUndo(jobId: string): void {
    discardSilenceUndoAction(this.silenceHost(), jobId);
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
    await bootstrapStudioAction(this.clipboardHost(), projectId);
  }

  selectComposition(compositionId: string): void {
    selectCompositionAction(this.clipboardHost(), compositionId);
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

  selectClip(clipId: string | null, additive = false, isolate = false): void {
    if (!clipId) {
      this.selectedClipId = null;
      this.selectedClipIds = [];
      this.inspectorDomainTab = 0;
      return;
    }
    const group = !isolate
      ? (this.activeComp?.linked_clip_groups ?? []).find((g) => g.includes(clipId))
      : undefined;
    const targetIds = group && group.length >= 2 ? [...group] : [clipId];
    if (additive) {
      const allPresent = targetIds.every((id) => this.selectedClipIds.includes(id));
      if (allPresent) {
        const removeSet = new Set(targetIds);
        this.selectedClipIds = this.selectedClipIds.filter((id) => !removeSet.has(id));
        this.selectedClipId = this.selectedClipIds[0] ?? null;
      } else {
        this.selectedClipIds = [...new Set([...this.selectedClipIds, ...targetIds])];
        this.selectedClipId = clipId;
      }
    } else {
      if (this.selectedClipId !== clipId) {
        this.inspectorDomainTab = 0;
      }
      this.selectedClipId = clipId;
      this.selectedClipIds = targetIds;
    }
  }

  evaluateProperty(clipId: string, property: string, localTimeUs: number): number {
    return evaluateAnimatedProperty(this.activeComp, clipId, property, localTimeUs);
  }

  pushUndo(): void {
    this.pushUndoSnapshot();
  }

  /** Instantané pris par un éditeur qui n'écrit pas via `mutate` (LiveScene) ; recettes comprises. */
  recordExternalUndoSnapshot(): void {
    this.pushUndoSnapshot();
  }

  get canUndo(): boolean {
    return this.undoStack.length > 0;
  }

  get canRedo(): boolean {
    return this.redoStack.length > 0;
  }

  dropUndo(): void {
    this.undoStack = this.undoStack.slice(0, -1);
  }

  /** Une écriture CLI sur une autre chronologie ne change l'écran que si l'on suit l'agent. */
  private applyPushedComposition(next: Composition, fromCli: boolean): void {
    const elsewhere = next.composition_id !== this.activeComp?.composition_id;
    this.replaceComposition(next, {
      activate: !(fromCli && elsewhere) || studioLiveSync.isActivelyFollowing,
    });
  }

  replaceComposition(next: Composition, opts: { activate?: boolean } = {}): void {
    if (!this.data) return;
    const known = this.data.compositions.find((c) => c.composition_id === next.composition_id);
    // Réponse ou push arrivé en retard : l'écran montre déjà une révision plus récente.
    if (known && next.revision < known.revision) return;
    // Lu avant l'insertion : sans identifiant actif, l'écran montre la tête de liste.
    const shownId = this.activeComp?.composition_id;
    const activate = (opts.activate ?? true) || !shownId;
    const prev = known;
    const idx = this.data.compositions.findIndex((c) => c.composition_id === next.composition_id);
    if (idx >= 0) {
      const updated = [...this.data.compositions];
      updated[idx] = next;
      this.data = { ...this.data, compositions: updated };
    } else {
      this.data = { ...this.data, compositions: [next, ...this.data.compositions] };
    }
    if (
      next.composition_id === shownId &&
      prev &&
      prev.revision !== next.revision &&
      this.shareTargets.length > 0
    ) {
      this.shareTargets = [];
      if (this.shareSelectionEnabled) {
        app.notify('info', 'Le montage a été modifié : la sélection à partager a été effacée.');
      }
    }
    if (!activate) {
      this.activeCompId = shownId ?? '';
      return;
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
    await retrySaveAction(this.clipboardHost());
  }

  async undo(): Promise<void> {
    await this.pendingEditFlush?.();
    await undoAction(this.clipboardHost());
  }

  async redo(): Promise<void> {
    await this.pendingEditFlush?.();
    await redoAction(this.clipboardHost());
  }

  async createComposition(aspectRatio: '16:9' | '9:16' = '16:9', customName?: string): Promise<void> {
    await createCompositionAction(this.clipboardHost(), aspectRatio, customName);
  }

  async deleteComposition(compositionId: string): Promise<void> {
    await deleteCompositionAction(this.clipboardHost(), compositionId);
  }

  async setAspectRatio(ratio: '16:9' | '9:16' | 'custom', width?: number, height?: number): Promise<void> {
    await setAspectRatioAction(this.clipboardHost(), ratio, width, height);
  }

  async setFraming(mode: 'fit' | 'fill' | 'blur' | 'solid_color', color?: string): Promise<void> {
    await setFramingAction(this.clipboardHost(), mode, color);
  }

  async splitAtPlayhead(allTracks = false): Promise<void> {
    await splitAtPlayheadAction(this.clipboardHost(), allTracks);
  }

  async splitClipAtTime(clipId: string, timeUs: number): Promise<void> {
    await splitClipAtTimeAction(this.clipboardHost(), clipId, timeUs);
  }

  copySelectedClips(): void {
    copySelectedClipsAction(this.clipboardHost());
  }

  async cutSelectedClips(): Promise<void> {
    await cutSelectedClipsAction(this.clipboardHost());
  }

  async pasteClipsAtPlayhead(): Promise<void> {
    await pasteClipsAtPlayheadAction(this.clipboardHost());
  }

  copyClipAttributes(): void {
    copyClipAttributesAction(this.clipboardHost());
  }

  async pasteClipAttributes(): Promise<void> {
    await pasteClipAttributesAction(this.clipboardHost());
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

  async insertMediaBatch(
    items: Array<{ assetId?: string; sourcePath?: string; kind?: string }>,
    opts?: { startUs?: number; trackId?: string },
  ): Promise<string[]> {
    if (items.length === 0) return [];
    const res = await this.mutate('studio.composition.insert_media_batch', {
      items,
      startUs: Math.round(opts?.startUs ?? this.playheadUs),
      trackId: opts?.trackId,
    });
    if (res && Array.isArray(res.hubMedia) && this.data) {
      this.data = { ...this.data, hubMedia: res.hubMedia as HubMediaItem[] };
    }
    return Array.isArray(res?.createdClipIds) ? (res.createdClipIds as string[]) : [];
  }

  async refreshHubMedia(): Promise<void> {
    const projectId = app.activeProject.projectId;
    if (!projectId) return;
    try {
      const res = await bridge.call<{ hubMedia?: unknown[] }>('studio.media.hub.list', {
        projectId,
      });
      if (Array.isArray(res?.hubMedia) && this.data) {
        this.data = { ...this.data, hubMedia: res.hubMedia as HubMediaItem[] };
      }
    } catch {
      // ignore transient refresh failure
    }
  }

  async pickReplaceAsset(assetId: string): Promise<void> {
    const comp = this.activeComp;
    if (!comp || !assetId) return;
    try {
      const res = await bridge.call<{
        cancelled?: boolean;
        composition?: Composition;
        hubMedia?: unknown[];
      }>('studio.media.pick_replace_asset', {
        projectId: app.activeProject.projectId,
        compositionId: comp.composition_id,
        assetId,
      });
      if (res?.cancelled) return;
      if (res?.composition) {
        this.pushUndoSnapshot();
        this.replaceComposition(res.composition);
      }
      if (Array.isArray(res?.hubMedia) && this.data) {
        this.data = { ...this.data, hubMedia: res.hubMedia as HubMediaItem[] };
      }
      app.notify('success', 'Média relocalisé dans le montage.');
    } catch (err) {
      app.notify('error', err instanceof Error ? err.message : 'Relocalisation impossible.');
    }
  }

  async syncMissingAssetsByName(): Promise<void> {
    const comp = this.activeComp;
    if (!comp) return;
    const res = await this.mutate('studio.composition.sync_assets', {
      matchByName: true,
      dryRun: false,
    });
    const report = res?.report as { updated_count?: number } | undefined;
    const count = report?.updated_count ?? 0;
    app.notify(
      count > 0 ? 'success' : 'info',
      count > 0
        ? `${count} média(s) manquant(s) resynchronisé(s).`
        : 'Aucun média manquant trouvé automatiquement par nom.',
    );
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
    toggleWorkAreaTrackAction(this.clipboardHost(), trackId);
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
    await toggleLinkSelectionAction(this.clipboardHost(), targetClipId);
  }

  async moveOrTrimClip(
    clipId: string,
    opts: { startUs?: number; durationUs?: number; trackId?: string; sourceInUs?: number },
  ): Promise<void> {
    await moveOrTrimClipAction(this.clipboardHost(), clipId, opts);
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

  async moveSelectedClips(deltaUs: number): Promise<void> {
    const clipIds =
      this.selectedClipIds.length > 0
        ? [...this.selectedClipIds]
        : this.selectedClipId
          ? [this.selectedClipId]
          : [];
    if (clipIds.length === 0 || deltaUs === 0) return;
    await this.moveClips({
      clipIds,
      deltaUs: Math.round(deltaUs),
      anchorClipId: clipIds[0],
    });
  }

  async addTrackAtEnd(): Promise<string | null> {
    return addTrackAtEndAction(this.clipboardHost());
  }

  setSelection(clipIds: string[]): void {
    this.selectedClipIds = [...new Set(clipIds)];
    this.selectedClipId = this.selectedClipIds.at(-1) ?? null;
  }

  async insertTrackRelative(referenceTrackId: string, above: boolean): Promise<void> {
    await insertTrackRelativeAction(this.clipboardHost(), referenceTrackId, above);
  }

  async duplicateTrack(trackId: string): Promise<void> {
    await duplicateTrackAction(this.clipboardHost(), trackId);
  }

  copyTrack(trackId: string): void {
    copyTrackAction(this.clipboardHost(), trackId);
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
    await renameTrackAction(this.clipboardHost(), trackId, name);
  }

  async moveTrack(trackId: string, index: number): Promise<void> {
    await moveTrackAction(this.clipboardHost(), trackId, index);
  }

  async deleteTrack(trackId: string): Promise<void> {
    await deleteTrackAction(this.clipboardHost(), trackId);
  }

  async addMarkerAtPlayhead(label = 'Repère'): Promise<void> {
    await addMarkerAtPlayheadAction(this.clipboardHost(), label);
  }

  async addMarkerAtTime(timeUs: number, label: string): Promise<void> {
    await addMarkerAtTimeAction(this.clipboardHost(), timeUs, label);
  }

  async deleteMarker(markerId: string): Promise<void> {
    await deleteMarkerAction(this.clipboardHost(), markerId);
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

  async reorderChronologies(compositionIds: string[]): Promise<void> {
    await reorderChronologiesAction(this, compositionIds);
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
