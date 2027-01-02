import {
  computeCommentLoopWindow,
  pickDefaultCompareVersionId,
} from '../components/studio/video-review/videoReviewHelpers';
import {
  buildRestoredDraft,
  collectVisibleFrameAnnotations,
  findNearestFrameIndex,
  nextLoopMode,
  nextPlaybackRate,
  readStoredAnnotations,
  resolveActiveLoopWindow,
  resolveCommentAnnotationShapes,
  undoAnnotationShape,
} from './videoReviewAnnotations';
import {
  applyImportFinishedAction,
  applyQuickShareFinishedAction,
  applyQuickShareProgressAction,
  cancelImportAction,
  cancelQuickShareAction,
  commentMutationAction,
  confirmImportAction,
  createBatchAction,
  createQuickShareUiState,
  dismissQuickShareBannerAction,
  ensureFrameIndexAction,
  ensureThumbnailsAction,
  exportCopyAction,
  loadLiveReviewAction,
  openCorrectionAction,
  openHistoryAction,
  pickImportFileAction,
  requestLiveProofAction,
  requestProofAction,
  returnToCorrectionOriginAction,
  reviewErrorMessage,
  saveCommentAction,
  saveCommentEditAction,
  saveDraftAction,
  setSourceModeAction,
  shareInstantAction,
  suspendComposerForSwitchAction,
  startQuickShareAction,
  syncQuickShareStatusAction,
  toggleBatchSelectionAction,
} from './videoReviewActions';
import { bridge } from './ipc';
import { app } from './state.svelte';
import { studio } from './studio.svelte';
import { discardDraftRpc, fetchVideoReviewState } from './videoReviewRpc';
import {
  commentMatchesFilter,
  findActiveTranscriptSegment,
  formatTimestamp,
  hasAnyTimelineContent,
  parseTimestamp,
} from './videoReviewLive';
export { formatTimestamp, parseTimestamp, commentMatchesFilter } from './videoReviewLive';
import type {
  CommentDraftRecord,
  CommentHistoryRow,
  CommentStatus,
  CorrectionReview,
  FitMode,
  FrameIndexReadyPayload,
  FrameIndexSnapshot,
  ImportFinishedPayload,
  PreparedProof,
  QuickShareFinishedPayload,
  QuickShareProgressPayload,
  QuickShareResolution,
  QuickShareUiState,
  RenderSummary,
  RenderVersion,
  ReviewAnnotationShape,
  ReviewAnnotationTool,
  ReviewCategoryTag,
  ReviewComment,
  ReviewCompareMode,
  ReviewFilter,
  ReviewFrameAnnotation,
  ReviewLoopMode,
  ReviewSourceMode,
  VideoReviewState,
} from './videoReviewTypes';

const DRAFT_SAVE_DELAY_MS = 600;

export class VideoReviewStore {
  renders = $state<RenderSummary[]>([]);
  renderId = $state('');
  versions = $state<RenderVersion[]>([]);
  versionId = $state('');
  comments = $state<ReviewComment[]>([]);
  storagePath = $state<string | null>(null);
  timestampsUs = $state<number[]>([]);
  frameIndexPending = $state(false);
  frameIndexError = $state<string | null>(null);
  thumbnails = $state<Record<string, string>>({});
  loading = $state(false);
  error = $state<string | null>(null);
  notice = $state<string | null>(null);
  mutationPending = $state(false);

  filter = $state<ReviewFilter>('all');
  selectedCommentId = $state<string | null>(null);
  composing = $state(false);
  proofLoading = $state(false);
  proofError = $state<string | null>(null);
  draftAnchor = $state<PreparedProof | null>(null);
  draftText = $state('');
  draftDirty = $state(false);
  draftSaving = $state(false);
  draftSaveError = $state<string | null>(null);
  editingComment = $state<{ commentId: string; revision: number; body: string } | null>(null);
  correctionReview = $state<CorrectionReview | null>(null);

  batchDialogOpen = $state(false);
  instructionGeneral = $state('');
  importDialogOpen = $state(false);
  importPath = $state<string | null>(null);
  importFileName = $state('');
  importTargetNew = $state(true);
  importRenderId = $state('');
  importRenderName = $state('');
  importFeedback = $state<string | null>(null);
  importBusy = $state(false);
  quickShare = $state<QuickShareUiState>(createQuickShareUiState());
  infoDialogVersionId = $state<string | null>(null);
  historyCommentId = $state<string | null>(null);
  historyRows = $state<CommentHistoryRow[]>([]);
  historyLoading = $state(false);
  historyError = $state<string | null>(null);

  currentFrameIndex = $state(0);
  currentTimeSeconds = $state(0);
  isPlaying = $state(false);
  volume = $state(0.8);
  muted = $state(false);
  fitMode = $state<FitMode>('fit');
  timeEntry = $state('');
  /** Jeton monotone : le composant Lecteur applique `currentTimeSeconds` à chaque incrément. */
  seekToken = $state(0);

  playbackRate = $state<number>(1);
  loopMode = $state<ReviewLoopMode>('off');
  compareMode = $state<ReviewCompareMode>('single');
  compareVersionId = $state<string>('');
  wipePercent = $state<number>(50);
  stageFullscreen = $state<boolean>(false);

  annotationTool = $state<ReviewAnnotationTool>('none');
  annotationColor = $state<string>('#22b8cf');
  draftAnnotation = $state<ReviewFrameAnnotation | null>(null);
  draftShapes = $state<ReviewAnnotationShape[]>([]);
  annotationsByComment = $state<Record<string, ReviewFrameAnnotation>>(readStoredAnnotations());

  sourceMode = $state<ReviewSourceMode>('live');
  sourceModeExplicit = false;
  liveCompositionId = $state('');
  liveVersionId = $state('');
  liveIsAudioOnly = $state(false);
  liveLoadToken = 0;
  draftEndTimestampUs = $state<number | null>(null);
  draftIsGlobal = $state(false);
  draftCategoryTag = $state<ReviewCategoryTag | null>(null);
  draftTargetClip = $state<{
    clipId: string;
    trackId: string;
    label: string;
    offsetInClipUs: number;
  } | null>(null);
  draftTranscriptExcerpt = $state<string | null>(null);

  fullscreenDrawerOpen = $state(false);
  voiceDictationNonce = $state(0);

  private reverseRaf: number | null = null;
  private reverseRate = 1;
  private requestedThumbnails = new Set<string>();
  private draftTimer: number | null = null;
  private indexPollTimer: number | null = null;

  get projectId(): string {
    return app.data?.activeProject.projectId ?? '';
  }

  get projectTitle(): string {
    return app.data?.activeProject.title ?? 'Montage';
  }

  get currentRender(): RenderSummary | null {
    return this.renders.find((render) => render.render_id === this.renderId) ?? null;
  }

  get currentVersion(): RenderVersion | null {
    return this.versions.find((version) => version.version_id === this.versionId) ?? null;
  }

  get frameCount(): number {
    return this.timestampsUs.length || (this.currentVersion?.frame_count ?? 0);
  }

  get visibleComments(): ReviewComment[] {
    return this.comments.filter((comment) => commentMatchesFilter(comment, this.filter));
  }

  get selectedForBatch(): ReviewComment[] {
    return this.comments.filter(
      (comment) => comment.selected_for_batch && comment.status === 'needs_correction',
    );
  }

  get canSaveComment(): boolean {
    return (
      this.draftAnchor !== null &&
      this.draftText.trim().length > 0 &&
      !this.proofLoading &&
      !this.draftDirty &&
      !this.draftSaving &&
      !this.mutationPending
    );
  }

  get hasActiveSource(): boolean {
    return this.sourceMode === 'live'
      ? Boolean(studio.activeComp && hasAnyTimelineContent(studio.activeComp))
      : this.currentVersion !== null;
  }

  get activeVersionId(): string {
    return this.sourceMode === 'live' ? this.liveVersionId : this.versionId;
  }

  get effectivePlaying(): boolean {
    return this.sourceMode === 'live' ? studio.playing : this.isPlaying;
  }

  get effectiveTimeSeconds(): number {
    return this.sourceMode === 'live' ? studio.playheadUs / 1_000_000 : this.currentTimeSeconds;
  }

  get effectiveDurationSeconds(): number {
    return this.sourceMode === 'live'
      ? Math.max(0, (studio.durationUs || 0) / 1_000_000)
      : this.durationSeconds;
  }

  get effectiveFps(): number {
    if (this.sourceMode === 'live' && studio.activeComp?.fps_num && studio.activeComp?.fps_den) {
      return Math.max(1, studio.activeComp.fps_num / studio.activeComp.fps_den);
    }
    if (this.currentVersion?.fps_num && this.currentVersion?.fps_den) {
      return Math.max(1, this.currentVersion.fps_num / this.currentVersion.fps_den);
    }
    return 30;
  }

  get currentFrameLabel(): string {
    const sec = this.effectiveTimeSeconds;
    const frameIdx =
      this.sourceMode === 'live'
        ? Math.floor(sec * this.effectiveFps)
        : this.currentFrameIndex;
    return `${formatTimestamp(sec)} · image ${frameIdx + 1}`;
  }

  get durationSeconds(): number {
    return (this.currentVersion?.duration_us ?? 0) / 1_000_000;
  }

  get canCompare(): boolean {
    return this.versions.length >= 2;
  }

  get compareVersion(): RenderVersion | null {
    const found = this.versions.find(
      (v) => v.version_id === this.compareVersionId && v.version_id !== this.versionId,
    );
    if (found) return found;
    const fallbackId = pickDefaultCompareVersionId(this.versions, this.currentVersion);
    return this.versions.find((v) => v.version_id === fallbackId) ?? null;
  }

  get activeLoopWindow(): { startSec: number; endSec: number } | null {
    const selected = this.selectedCommentId
      ? (this.comments.find((c) => c.comment_id === this.selectedCommentId) ?? null)
      : null;
    return resolveActiveLoopWindow({
      loopMode: this.loopMode,
      selectedComment: selected,
      draftAnchorTimestampUs: this.draftAnchor?.timestampUs ?? null,
      draftEndTimestampUs: this.draftEndTimestampUs,
      effectiveTimeSeconds: this.effectiveTimeSeconds,
      effectiveDurationSeconds: this.effectiveDurationSeconds,
      computeWindow: computeCommentLoopWindow,
    });
  }

  get visibleFrameAnnotations(): Array<{
    commentId: string;
    frameIndex: number;
    label: string;
    status: CommentStatus;
    annotation: ReviewFrameAnnotation;
  }> {
    return collectVisibleFrameAnnotations(
      this.visibleComments,
      this.annotationsByComment,
      this.currentFrameIndex,
      this.selectedCommentId,
    );
  }

  async refresh(): Promise<void> {
    if (!this.projectId) {
      this.renders = [];
      this.versions = [];
      this.comments = [];
      this.storagePath = null;
      return;
    }
    this.loading = true;
    this.error = null;
    try {
      const state = await fetchVideoReviewState({
        projectId: this.projectId,
        renderId: this.renderId,
        versionId: this.versionId,
      });
      this.applyState(state);
      if (studio.activeComp && hasAnyTimelineContent(studio.activeComp) && !this.sourceModeExplicit) {
        this.sourceMode = 'live';
        await this.loadLiveReview(studio.activeComp.composition_id);
      } else if (!studio.activeComp || !hasAnyTimelineContent(studio.activeComp)) {
        this.sourceMode = 'render';
      }
      void syncQuickShareStatusAction(this);
    } catch (error) {
      this.error = reviewErrorMessage(error, 'Chargement de la revue impossible.');
    } finally {
      this.loading = false;
    }
  }

  private applyState(state: VideoReviewState): void {
    const previousVersion = this.versionId;
    this.renders = state.renders;
    this.renderId = state.renderId;
    this.versions = state.versions;
    this.versionId = state.versionId;
    this.comments = state.comments;
    this.storagePath = state.storagePath;
    this.thumbnails = { ...this.thumbnails, ...state.thumbnails };
    this.frameIndexError = state.frameIndexError;
    if (state.frameIndex) {
      this.applyFrameIndex(state.frameIndex);
    } else {
      this.timestampsUs = [];
      this.frameIndexPending = state.frameIndexPending;
      if (state.frameIndexPending) void this.ensureFrameIndex();
    }
    if (previousVersion !== state.versionId) {
      this.resetPlayhead();
      this.cancelCommentEdit();
      this.correctionReview = null;
    }
    if (this.versions.length < 2) {
      this.compareMode = 'single';
      this.compareVersionId = '';
    } else if (
      !this.compareVersionId ||
      this.compareVersionId === this.versionId ||
      !this.versions.some((v) => v.version_id === this.compareVersionId)
    ) {
      this.compareVersionId = pickDefaultCompareVersionId(this.versions, this.currentVersion);
    }
    this.restoreDraft(state.draft);
    void ensureThumbnailsAction(this, this.requestedThumbnails);
  }

  applyFrameIndex(index: FrameIndexSnapshot): void {
    this.timestampsUs = index.timestampsUs;
    this.frameIndexPending = false;
    this.frameIndexError = null;
    this.currentFrameIndex = Math.min(this.currentFrameIndex, Math.max(0, index.frameCount - 1));
    this.currentTimeSeconds = this.timeForFrame(this.currentFrameIndex);
    if (this.indexPollTimer !== null) {
      window.clearTimeout(this.indexPollTimer);
      this.indexPollTimer = null;
    }
  }

  async ensureFrameIndex(): Promise<void> {
    await ensureFrameIndexAction(this);
  }

  scheduleIndexPoll(): void {
    if (this.indexPollTimer !== null) return;
    this.indexPollTimer = window.setTimeout(() => {
      this.indexPollTimer = null;
      void this.ensureFrameIndex();
    }, 1500);
  }

  private applyIndexReady(payload: FrameIndexReadyPayload): void {
    if (payload.projectId !== this.projectId || payload.versionId !== this.versionId) return;
    if (payload.ok && payload.frameIndex) {
      this.applyFrameIndex(payload.frameIndex);
    } else {
      this.frameIndexPending = false;
      this.frameIndexError = payload.error ?? 'Indexation des images impossible.';
    }
  }

  restoreDraft(draft: CommentDraftRecord | null): void {
    const restored = buildRestoredDraft(draft, this.versionId);
    if (!restored) return;
    this.draftText = restored.text;
    if (restored.anchor) this.draftAnchor = restored.anchor;
    this.draftDirty = false;
  }

  async selectRender(renderId: string): Promise<void> {
    if (renderId === this.renderId) return;
    this.renderId = renderId;
    this.versionId = '';
    await this.refresh();
  }

  async selectVersion(versionId: string): Promise<void> {
    if (versionId === this.versionId) return;
    this.versionId = versionId;
    await this.refresh();
  }

  private resetPlayhead(): void {
    this.stopReverse();
    this.currentFrameIndex = 0;
    this.currentTimeSeconds = 0;
    this.isPlaying = false;
    this.timeEntry = '';
    this.seekToken += 1;
  }

  timeForFrame(index: number): number {
    const timestamp = this.timestampsUs[index];
    return timestamp === undefined ? 0 : timestamp / 1_000_000;
  }

  frameForTime(seconds: number): number {
    return findNearestFrameIndex(this.timestampsUs, seconds);
  }

  seekFrame(index: number): void {
    if (this.frameCount === 0) return;
    this.stopReverse();
    const clamped = Math.max(0, Math.min(this.frameCount - 1, index));
    this.currentFrameIndex = clamped;
    this.currentTimeSeconds = this.timeForFrame(clamped);
    this.seekToken += 1;
  }

  seekSeconds(seconds: number): void {
    if (this.sourceMode === 'live') {
      studio.seek(Math.round(Math.max(0, seconds) * 1_000_000));
      return;
    }
    this.stopReverse();
    const duration = (this.currentVersion?.duration_us ?? 0) / 1_000_000;
    const target = Math.max(0, duration > 0 ? Math.min(duration, seconds) : seconds);
    this.currentFrameIndex = this.frameForTime(target);
    this.currentTimeSeconds = target;
    this.seekToken += 1;
  }

  seekTimestamp(timestampUs: number): void {
    if (this.sourceMode === 'live') {
      studio.seek(Math.max(0, timestampUs));
      return;
    }
    this.stopReverse();
    const target = Math.max(0, timestampUs) / 1_000_000;
    this.currentFrameIndex = this.frameForTime(target);
    this.currentTimeSeconds = target;
    this.seekToken += 1;
  }

  step(delta: number): void {
    if (this.sourceMode === 'live') {
      const stepUs = Math.round((1_000_000 / this.effectiveFps) * delta);
      studio.seek(Math.max(0, studio.playheadUs + stepUs));
      return;
    }
    this.seekFrame(this.currentFrameIndex + delta);
  }

  goFirst(): void {
    if (this.sourceMode === 'live') {
      studio.seek(0);
      return;
    }
    this.seekFrame(0);
  }

  goLast(): void {
    if (this.sourceMode === 'live') {
      studio.seek(Math.max(0, studio.durationUs));
      return;
    }
    this.seekFrame(Math.max(0, this.frameCount - 1));
  }

  syncFromVideo(seconds: number): void {
    this.currentTimeSeconds = seconds;
    this.currentFrameIndex = this.frameForTime(seconds);
  }

  annotationForComment(commentId: string): ReviewFrameAnnotation | null {
    return this.annotationsByComment[commentId] ?? null;
  }

  setPlaybackRate(rate: number): void {
    this.playbackRate = Math.max(0.25, Math.min(2, Number.isFinite(rate) ? rate : 1));
  }

  cyclePlaybackRate(): void {
    this.playbackRate = nextPlaybackRate(this.playbackRate);
    if (this.sourceMode === 'live') {
      studio.setPlaybackRate(this.playbackRate);
    }
  }

  cycleLoopMode(): void {
    this.loopMode = nextLoopMode(this.loopMode);
  }

  setCompareMode(mode: ReviewCompareMode): void {
    if (mode !== 'single' && !this.canCompare) {
      this.compareMode = 'single';
      return;
    }
    this.compareMode = mode;
    if (mode !== 'single') {
      this.annotationTool = 'none';
      if (!this.compareVersionId || this.compareVersionId === this.versionId) {
        this.compareVersionId = pickDefaultCompareVersionId(this.versions, this.currentVersion);
      }
    }
  }

  setCompareVersion(versionId: string): void {
    this.compareVersionId = versionId;
  }

  setWipePercent(pct: number): void {
    this.wipePercent = Math.max(5, Math.min(95, Number.isFinite(pct) ? pct : 50));
  }

  setStageFullscreen(value: boolean): void {
    const next = Boolean(value);
    this.stageFullscreen = next;
    if (!next) {
      this.fullscreenDrawerOpen = false;
    }
  }

  toggleStageFullscreen(): void {
    this.setStageFullscreen(!this.stageFullscreen);
  }

  openCorrectionCompare(): void {
    if (!this.correctionReview) return;
    this.compareVersionId = this.correctionReview.sourceVersionId;
    this.setCompareMode('wipe');
  }

  stopReverse(): void {
    if (this.reverseRaf !== null) {
      window.cancelAnimationFrame(this.reverseRaf);
      this.reverseRaf = null;
    }
    this.reverseRate = 1;
  }

  shuttleForward(): void {
    this.stopReverse();
    if (!this.isPlaying) {
      this.playbackRate = 1;
      this.setPlaying(true);
      return;
    }
    if (this.playbackRate < 1.5) this.playbackRate = 1.5;
    else if (this.playbackRate < 2) this.playbackRate = 2;
  }

  shuttleStop(): void {
    this.stopReverse();
    this.setPlaying(false);
    this.playbackRate = 1;
  }

  shuttleReverse(): void {
    if (this.isPlaying) this.setPlaying(false);
    if (this.reverseRaf !== null) {
      this.reverseRate = 2;
      return;
    }
    this.reverseRate = 1;
    let lastTs = performance.now();
    const tickRev = (now: number) => {
      const dtSec = Math.min(0.1, Math.max(0, (now - lastTs) / 1000));
      lastTs = now;
      const next = Math.max(0, this.currentTimeSeconds - dtSec * this.reverseRate);
      this.currentTimeSeconds = next;
      this.currentFrameIndex = this.frameForTime(next);
      this.seekToken += 1;
      if (next <= 0) {
        this.stopReverse();
        return;
      }
      this.reverseRaf = window.requestAnimationFrame(tickRev);
    };
    this.reverseRaf = window.requestAnimationFrame(tickRev);
  }

  setAnnotationTool(tool: ReviewAnnotationTool): void {
    if (tool !== 'none') {
      this.stopReverse();
      this.isPlaying = false;
    }
    this.annotationTool = tool;
  }

  setDraftAnnotation(annotation: ReviewFrameAnnotation | null): void {
    this.draftAnnotation = annotation;
    if (annotation !== null && !this.composing && this.currentVersion && this.timestampsUs.length > 0) {
      this.beginComment();
    }
  }

  clearDraftAnnotation(): void {
    this.draftAnnotation = null;
    this.draftShapes = [];
    this.draftEndTimestampUs = null;
    this.draftIsGlobal = false;
    this.draftCategoryTag = null;
    this.draftTargetClip = null;
    this.draftTranscriptExcerpt = null;
    this.annotationTool = 'none';
  }

  setPlaying(playing: boolean): void {
    if (playing) this.stopReverse();
    this.isPlaying = playing;
  }

  togglePlay(): void {
    if (this.sourceMode === 'live') {
      studio.togglePlay();
      return;
    }
    if (this.frameCount === 0 && !this.currentVersion) return;
    if (this.reverseRaf !== null) {
      this.stopReverse();
      this.isPlaying = false;
      return;
    }
    this.isPlaying = !this.isPlaying;
  }

  setVolume(value: number): void {
    this.volume = Math.max(0, Math.min(1, value));
    if (this.volume > 0 && this.muted) this.muted = false;
  }

  toggleMuted(): void {
    this.muted = !this.muted;
  }

  setFitMode(mode: FitMode): void {
    this.fitMode = mode;
  }

  submitTimeEntry(): boolean {
    const seconds = parseTimestamp(this.timeEntry);
    if (seconds === null) {
      this.notice = 'Saisissez un temps en secondes, MM:SS.mmm ou HH:MM:SS.mmm.';
      return false;
    }
    this.seekSeconds(seconds);
    this.notice = null;
    return true;
  }

  requestProof(frameIndex: number): Promise<void> {
    return requestProofAction(this, frameIndex);
  }

  setSourceMode(mode: ReviewSourceMode): void {
    setSourceModeAction(this, mode);
  }

  loadLiveReview(compositionId?: string): Promise<boolean> {
    return loadLiveReviewAction(this, compositionId);
  }

  requestLiveProof(timestampUs?: number): Promise<void> {
    return requestLiveProofAction(this, timestampUs);
  }

  undoLastShape(): void {
    const next = undoAnnotationShape(this.draftShapes, this.draftAnnotation);
    this.draftShapes = next.shapes;
    this.draftAnnotation = next.annotation;
  }

  annotationShapesForComment(comment: ReviewComment): ReviewAnnotationShape[] {
    return resolveCommentAnnotationShapes(comment, this.annotationsByComment);
  }

  beginComment(): void {
    if (this.sourceMode === 'live') {
      if (!studio.activeComp || !hasAnyTimelineContent(studio.activeComp)) {
        this.notice = 'Ajoutez du contenu dans la timeline pour commenter en direct.';
        return;
      }
      studio.playing = false;
      this.isPlaying = false;
      this.composing = true;
      this.selectedCommentId = null;
      this.correctionReview = null;
      const seg = findActiveTranscriptSegment(studio.activeComp, studio.playheadUs);
      if (seg && !this.draftTranscriptExcerpt) {
        this.draftTranscriptExcerpt = seg.text;
      }
      void this.requestLiveProof(studio.playheadUs);
      return;
    }
    if (!this.currentVersion) {
      this.notice = 'Ouvrez un rendu pour rédiger une remarque.';
      return;
    }
    if (this.timestampsUs.length === 0) {
      this.notice = 'L’indexation précise n’est pas encore prête.';
      return;
    }
    this.stopReverse();
    this.isPlaying = false;
    this.composing = true;
    this.selectedCommentId = null;
    this.correctionReview = null;
    void this.requestProof(this.currentFrameIndex);
  }

  async useCurrentFrameImage(): Promise<void> {
    if (this.sourceMode === 'live') {
      await this.requestLiveProof(studio.playheadUs);
      return;
    }
    await this.requestProof(this.currentFrameIndex);
  }

  suspendComposerForSwitch(): void {
    suspendComposerForSwitchAction(this);
  }

  cancelComposer(): void {
    this.composing = false;
    this.draftAnchor = null;
    this.draftText = '';
    this.draftDirty = false;
    this.draftSaveError = null;
    this.proofError = null;
    this.clearDraftAnnotation();
    this.clearDraftTimer();
    if (this.projectId && this.versionId) {
      void discardDraftRpc({
        projectId: this.projectId,
        versionId: this.versionId,
      }).catch(() => undefined);
    }
  }

  markDraftChanged(): void {
    this.draftDirty = true;
    this.scheduleDraftSave();
  }

  clearDraftTimer(): void {
    if (this.draftTimer !== null) {
      window.clearTimeout(this.draftTimer);
      this.draftTimer = null;
    }
  }

  private scheduleDraftSave(): void {
    this.clearDraftTimer();
    this.draftTimer = window.setTimeout(() => {
      this.draftTimer = null;
      void this.saveDraft();
    }, DRAFT_SAVE_DELAY_MS);
  }

  saveDraft(): Promise<void> {
    return saveDraftAction(this);
  }

  retryDraftSave(): void {
    void this.saveDraft();
  }

  saveComment(): Promise<void> {
    return saveCommentAction(this);
  }

  startCommentEdit(comment: ReviewComment): void {
    this.editingComment = {
      commentId: comment.comment_id,
      revision: comment.revision,
      body: comment.body,
    };
  }

  setEditingBody(body: string): void {
    if (!this.editingComment) return;
    this.editingComment = { ...this.editingComment, body };
  }

  cancelCommentEdit(): void {
    this.editingComment = null;
  }

  saveCommentEdit(): Promise<void> {
    return saveCommentEditAction(this);
  }

  toggleBatchSelection(comment: ReviewComment): Promise<void> {
    return toggleBatchSelectionAction(this, comment);
  }

  resolveComment(comment: ReviewComment): Promise<void> {
    return commentMutationAction(this, 'studio.video_review.comment.resolve', comment);
  }

  reopenComment(comment: ReviewComment): Promise<void> {
    return commentMutationAction(this, 'studio.video_review.comment.reopen', comment);
  }

  withdrawComment(comment: ReviewComment): Promise<void> {
    return commentMutationAction(this, 'studio.video_review.comment.withdraw', comment);
  }

  selectCommentAtPlayhead(comment: ReviewComment): void {
    this.selectedCommentId = comment.comment_id;
    this.seekTimestamp(comment.timestamp_us);
  }

  openHistory(comment: ReviewComment): Promise<void> {
    return openHistoryAction(this, comment);
  }

  closeHistory(): void {
    this.historyCommentId = null;
    this.historyRows = [];
    this.historyError = null;
    this.historyLoading = false;
  }

  openCorrection(comment: ReviewComment): Promise<void> {
    return openCorrectionAction(this, comment);
  }

  returnToCorrectionOrigin(): Promise<void> {
    return returnToCorrectionOriginAction(this);
  }

  closeCorrectionReview(): void {
    void this.returnToCorrectionOrigin();
  }

  createBatch(): Promise<void> {
    return createBatchAction(this);
  }

  pickImportFile(): Promise<void> {
    return pickImportFileAction(this);
  }

  confirmImport(): Promise<void> {
    return confirmImportAction(this);
  }

  cancelImport(): Promise<void> {
    return cancelImportAction(this);
  }

  exportCopy(version: RenderVersion): Promise<void> {
    return exportCopyAction(this, version);
  }

  shareInstant(): Promise<void> {
    return shareInstantAction(this);
  }

  startQuickShare(resolution: QuickShareResolution): Promise<void> {
    return startQuickShareAction(this, resolution);
  }

  cancelQuickShare(): Promise<void> {
    return cancelQuickShareAction(this);
  }

  dismissQuickShareBanner(): void {
    dismissQuickShareBannerAction(this);
  }

  init(): () => void {
    const unsubscribe = bridge.onEvent((event, payload) => {
      if (event === 'studio.video_review.frame_index_ready') {
        this.applyIndexReady(payload as FrameIndexReadyPayload);
      } else if (event === 'studio.video_review.import_finished') {
        void applyImportFinishedAction(this, payload as ImportFinishedPayload);
      } else if (event === 'studio.video_review.quick_share_progress') {
        applyQuickShareProgressAction(this, payload as QuickShareProgressPayload);
      } else if (event === 'studio.video_review.quick_share_finished') {
        applyQuickShareFinishedAction(this, payload as QuickShareFinishedPayload);
      }
    });
    void this.refresh();
    return () => {
      this.stopReverse();
      unsubscribe();
      this.clearDraftTimer();
      if (this.indexPollTimer !== null) {
        window.clearTimeout(this.indexPollTimer);
        this.indexPollTimer = null;
      }
    };
  }
}

export const videoReview = new VideoReviewStore();
