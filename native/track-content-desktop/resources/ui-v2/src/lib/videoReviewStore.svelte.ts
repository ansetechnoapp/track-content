import {
  computeCommentLoopWindow,
  pickDefaultCompareVersionId,
  readStoredAnnotations,
  writeStoredAnnotations,
} from '../components/studio/video-review/videoReviewHelpers';
import { bridge } from './ipc';
import { app } from './state.svelte';
import { studio } from './studio.svelte';
import {
  commentMatchesFilter,
  findActiveTranscriptSegment,
  formatTimestamp,
  hasAnyTimelineContent,
  normalizeAnnotationPayload,
  parseTimestamp,
} from './videoReviewLive';
export { formatTimestamp, parseTimestamp, commentMatchesFilter } from './videoReviewLive';
import type {
  CommentDraftRecord,
  CommentHistoryRow,
  CommentReviewMeta,
  CommentStatus,
  CorrectionReview,
  FitMode,
  FrameIndexReadyPayload,
  FrameIndexSnapshot,
  ImportFinishedPayload,
  PreparedProof,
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

function errorMessage(error: unknown, fallback: string): string {
  return error instanceof Error ? error.message : fallback;
}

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
  private sourceModeExplicit = false;
  liveCompositionId = $state('');
  liveVersionId = $state('');
  liveIsAudioOnly = $state(false);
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

  fullscreenDrawerOpen = $state(false);
  voiceDictationNonce = $state(0);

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
      const state = await bridge.call<VideoReviewState>('studio.video_review.state', {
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
    } catch (error) {
      this.error = errorMessage(error, 'Chargement de la revue impossible.');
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
    void this.ensureThumbnails();
  }

  private applyFrameIndex(index: FrameIndexSnapshot): void {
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

  /** Indexation en tâche de fond côté Rust : réponse immédiate, résultat par événement. */
  async ensureFrameIndex(): Promise<void> {
    if (!this.projectId || !this.versionId) return;
    if (this.timestampsUs.length > 0) return;
    try {
      const result = await bridge.call<{
        ready: boolean;
        pending?: boolean;
        error?: string;
        frameIndex?: FrameIndexSnapshot;
      }>('studio.video_review.frame_index', {
        projectId: this.projectId,
        versionId: this.versionId,
      });
      if (result.ready && result.frameIndex) {
        this.applyFrameIndex(result.frameIndex);
        return;
      }
      if (result.error) {
        this.frameIndexError = result.error;
        this.frameIndexPending = false;
        return;
      }
      this.frameIndexPending = true;
      this.scheduleIndexPoll();
    } catch (error) {
      this.frameIndexError = errorMessage(error, 'Indexation des images impossible.');
      this.frameIndexPending = false;
    }
  }

  private scheduleIndexPoll(): void {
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

  private async ensureThumbnails(): Promise<void> {
    for (const render of this.renders) {
      const version = render.latest_version;
      if (!version) continue;
      if (this.thumbnails[version.version_id] || this.requestedThumbnails.has(version.version_id)) {
        continue;
      }
      this.requestedThumbnails.add(version.version_id);
      try {
        const result = await bridge.call<{ path: string }>('studio.video_review.render_thumbnail', {
          projectId: this.projectId,
          versionId: version.version_id,
        });
        this.thumbnails = { ...this.thumbnails, [version.version_id]: result.path };
      } catch {
        this.requestedThumbnails.delete(version.version_id);
      }
    }
  }

  private restoreDraft(draft: CommentDraftRecord | null): void {
    if (!draft || !draft.body.trim()) return;
    if (draft.version_id !== this.versionId) return;
    this.draftText = draft.body;
    if (draft.proof_path && draft.proof_sha256) {
      this.draftAnchor = {
        proofPath: draft.proof_path,
        proofSha256: draft.proof_sha256,
        frameIndex: draft.frame_index,
        pts: draft.pts,
        timeBaseNum: draft.time_base_num,
        timeBaseDen: draft.time_base_den,
        timestampUs: draft.timestamp_us,
      };
    }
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

  /** `FrameIndex::nearest` : image la plus proche d’un temps en secondes. */
  frameForTime(seconds: number): number {
    const timestamps = this.timestampsUs;
    if (timestamps.length === 0) return 0;
    const target = Math.round(Math.max(0, seconds) * 1_000_000);
    let low = 0;
    let high = timestamps.length;
    while (low < high) {
      const middle = (low + high) >> 1;
      if (timestamps[middle] < target) low = middle + 1;
      else high = middle;
    }
    const after = low < timestamps.length ? low : null;
    const before = low > 0 ? low - 1 : null;
    if (after === null) return before ?? 0;
    if (before === null) return after;
    return timestamps[after] - target < target - timestamps[before] ? after : before;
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

  /** `timeupdate` du `<video>` : n’altère pas le temps pendant une lecture. */
  syncFromVideo(seconds: number): void {
    this.currentTimeSeconds = seconds;
    this.currentFrameIndex = this.frameForTime(seconds);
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
    if (this.loopMode !== 'comment') return null;
    const selected = this.selectedCommentId
      ? this.comments.find((c) => c.comment_id === this.selectedCommentId)
      : null;
    if (selected?.meta?.endTimestampUs && selected.meta.endTimestampUs > selected.timestamp_us) {
      return {
        startSec: selected.timestamp_us / 1_000_000,
        endSec: selected.meta.endTimestampUs / 1_000_000,
      };
    }
    if (
      this.draftAnchor &&
      this.draftEndTimestampUs &&
      this.draftEndTimestampUs > this.draftAnchor.timestampUs
    ) {
      return {
        startSec: this.draftAnchor.timestampUs / 1_000_000,
        endSec: this.draftEndTimestampUs / 1_000_000,
      };
    }
    const anchorSec = selected
      ? selected.timestamp_us / 1_000_000
      : this.draftAnchor
        ? this.draftAnchor.timestampUs / 1_000_000
        : this.effectiveTimeSeconds;
    return computeCommentLoopWindow(anchorSec, this.effectiveDurationSeconds, 1.5);
  }

  annotationForComment(commentId: string): ReviewFrameAnnotation | null {
    return this.annotationsByComment[commentId] ?? null;
  }

  get visibleFrameAnnotations(): Array<{
    commentId: string;
    frameIndex: number;
    label: string;
    status: CommentStatus;
    annotation: ReviewFrameAnnotation;
  }> {
    const out: Array<{
      commentId: string;
      frameIndex: number;
      label: string;
      status: CommentStatus;
      annotation: ReviewFrameAnnotation;
    }> = [];
    for (const comment of this.visibleComments) {
      const annotation = this.annotationsByComment[comment.comment_id];
      if (!annotation) continue;
      const nearFrame = Math.abs(comment.frame_index - this.currentFrameIndex) <= 1;
      const isSelected =
        comment.comment_id === this.selectedCommentId &&
        Math.abs(comment.frame_index - this.currentFrameIndex) <= 15;
      if (nearFrame || isSelected) {
        out.push({
          commentId: comment.comment_id,
          frameIndex: comment.frame_index,
          label: comment.body.slice(0, 28),
          status: comment.status,
          annotation,
        });
      }
    }
    return out;
  }

  setPlaybackRate(rate: number): void {
    this.playbackRate = Math.max(0.25, Math.min(2, Number.isFinite(rate) ? rate : 1));
  }

  cyclePlaybackRate(): void {
    const r = this.playbackRate;
    if (r === 1) this.playbackRate = 1.5;
    else if (r === 1.5) this.playbackRate = 2;
    else if (r === 2) this.playbackRate = 0.25;
    else if (r === 0.25) this.playbackRate = 0.5;
    else this.playbackRate = 1;
    if (this.sourceMode === 'live') {
      studio.setPlaybackRate(this.playbackRate);
    }
  }

  cycleLoopMode(): void {
    if (this.loopMode === 'off') this.loopMode = 'all';
    else if (this.loopMode === 'all') this.loopMode = 'comment';
    else this.loopMode = 'off';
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
    this.stageFullscreen = Boolean(value);
  }

  toggleStageFullscreen(): void {
    this.stageFullscreen = !this.stageFullscreen;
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

  async requestProof(frameIndex: number): Promise<void> {
    if (!this.projectId || !this.versionId) return;
    this.proofLoading = true;
    this.proofError = null;
    try {
      const proof = await bridge.call<PreparedProof>('studio.video_review.request_proof', {
        projectId: this.projectId,
        versionId: this.versionId,
        frameIndex,
      });
      this.draftAnchor = proof;
      this.markDraftChanged();
    } catch (error) {
      this.proofError = errorMessage(error, 'L’image exacte n’a pas pu être extraite.');
    } finally {
      this.proofLoading = false;
    }
  }

  setSourceMode(mode: ReviewSourceMode): void {
    this.sourceModeExplicit = true;
    this.sourceMode = mode;
    if (mode === 'live' && studio.activeComp) {
      void this.loadLiveReview(studio.activeComp.composition_id);
    }
  }

  async loadLiveReview(compositionId?: string): Promise<void> {
    if (!this.projectId) return;
    try {
      const res = await bridge.call<{
        ok: boolean;
        version: RenderVersion;
        comments: ReviewComment[];
        draft: CommentDraftRecord | null;
        isAudioOnly: boolean;
        compositionId: string;
      }>('studio.video_review.live_state', {
        projectId: this.projectId,
        compositionId: compositionId || studio.activeComp?.composition_id || undefined,
      });
      this.liveCompositionId = res.compositionId;
      this.liveVersionId = res.version.version_id;
      this.liveIsAudioOnly = res.isAudioOnly;
      if (this.sourceMode === 'live') {
        this.versionId = res.version.version_id;
        this.comments = res.comments;
        this.restoreDraft(res.draft);
      }
    } catch (error) {
      this.error = errorMessage(error, 'Impossible de charger la projection live.');
    }
  }

  async requestLiveProof(timestampUs?: number): Promise<void> {
    if (!this.projectId || !this.liveCompositionId) return;
    const ts = Math.max(0, Math.round(timestampUs ?? studio.playheadUs));
    this.proofLoading = true;
    this.proofError = null;
    try {
      const res = await bridge.call<{
        versionId: string;
        sourceKind: string;
        proof: PreparedProof;
      }>('studio.video_review.request_live_proof', {
        projectId: this.projectId,
        compositionId: this.liveCompositionId,
        timestampUs: ts,
        endTimestampUs: this.draftEndTimestampUs,
        transcriptExcerpt: this.draftTranscriptExcerpt,
      });
      this.liveVersionId = res.versionId;
      this.versionId = res.versionId;
      this.draftAnchor = res.proof;
    } catch (error) {
      this.proofError = errorMessage(error, 'Impossible de capturer la preuve live.');
    } finally {
      this.proofLoading = false;
    }
  }

  undoLastShape(): void {
    if (this.draftShapes.length > 0) {
      this.draftShapes = this.draftShapes.slice(0, -1);
    }
    if (this.draftShapes.length === 0) {
      this.draftAnnotation = null;
    }
  }

  annotationShapesForComment(comment: ReviewComment): ReviewAnnotationShape[] {
    const metaShapes = comment.meta?.annotation?.shapes;
    if (metaShapes && metaShapes.length > 0) return metaShapes;
    const legacy = this.annotationsByComment[comment.comment_id];
    const normalized = normalizeAnnotationPayload(legacy);
    return normalized?.shapes ?? [];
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

  cancelComposer(): void {
    this.composing = false;
    this.draftAnchor = null;
    this.draftText = '';
    this.draftDirty = false;
    this.draftSaveError = null;
    this.proofError = null;
    this.draftAnnotation = null;
    this.draftShapes = [];
    this.draftEndTimestampUs = null;
    this.draftIsGlobal = false;
    this.draftCategoryTag = null;
    this.draftTargetClip = null;
    this.draftTranscriptExcerpt = null;
    this.annotationTool = 'none';
    this.clearDraftTimer();
    if (this.projectId && this.versionId) {
      void bridge
        .call('studio.video_review.draft.discard', {
          projectId: this.projectId,
          versionId: this.versionId,
        })
        .catch(() => undefined);
    }
  }

  markDraftChanged(): void {
    this.draftDirty = true;
    this.scheduleDraftSave();
  }

  private clearDraftTimer(): void {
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

  async saveDraft(): Promise<void> {
    const proof = this.draftAnchor;
    if (!proof || !this.projectId || !this.versionId) return;
    this.draftSaving = true;
    this.draftSaveError = null;
    try {
      await bridge.call('studio.video_review.save_draft', {
        projectId: this.projectId,
        versionId: this.versionId,
        proof,
        body: this.draftText,
      });
      this.draftDirty = false;
    } catch (error) {
      this.draftSaveError = errorMessage(error, 'La sauvegarde du brouillon a échoué.');
      this.draftDirty = true;
    } finally {
      this.draftSaving = false;
    }
  }

  retryDraftSave(): void {
    void this.saveDraft();
  }

  async saveComment(): Promise<void> {
    const proof = this.draftAnchor;
    if (!proof || !this.projectId || !this.versionId) return;
    if (this.draftText.trim().length === 0) return;
    if (this.proofLoading) {
      this.notice = 'L’image exacte se prépare encore; le texte reste dans le brouillon.';
      return;
    }
    if (this.draftDirty) {
      await this.saveDraft();
    }
    this.mutationPending = true;
    this.error = null;
    const beforeIds = new Set(this.comments.map((c) => c.comment_id));
    try {
      const shapesPayload =
        this.draftShapes.length > 0
          ? { shapes: this.draftShapes }
          : this.draftAnnotation
            ? { shapes: [this.draftAnnotation] }
            : null;
      const meta: CommentReviewMeta = {
        sourceKind:
          this.sourceMode === 'live'
            ? this.liveIsAudioOnly
              ? 'composition_audio'
              : 'composition_video'
            : 'render',
        compositionId: this.sourceMode === 'live' ? this.liveCompositionId || null : null,
        compositionRevision:
          this.sourceMode === 'live' ? (studio.activeComp?.revision ?? null) : null,
        endTimestampUs: this.draftEndTimestampUs,
        isGlobal: this.draftIsGlobal,
        categoryTag: this.draftCategoryTag,
        targetClipId: this.draftTargetClip?.clipId ?? null,
        targetTrackId: this.draftTargetClip?.trackId ?? null,
        offsetInClipUs: this.draftTargetClip?.offsetInClipUs ?? null,
        transcriptExcerpt: this.draftTranscriptExcerpt,
        annotation: shapesPayload,
      };
      const result = await bridge.call<{ comment?: ReviewComment; comments: ReviewComment[] }>(
        'studio.video_review.save_comment',
        {
          projectId: this.projectId,
          versionId: this.versionId,
          proof,
          body: this.draftText,
          meta,
        },
      );
      const createdId =
        result.comment?.comment_id ??
        result.comments.find((c) => !beforeIds.has(c.comment_id))?.comment_id;
      if (this.draftAnnotation && createdId) {
        this.annotationsByComment = {
          ...this.annotationsByComment,
          [createdId]: this.draftAnnotation,
        };
        writeStoredAnnotations(this.annotationsByComment);
      }
      this.comments = result.comments;
      this.composing = false;
      this.draftAnchor = null;
      this.draftText = '';
      this.draftDirty = false;
      this.draftAnnotation = null;
      this.draftShapes = [];
      this.draftEndTimestampUs = null;
      this.draftIsGlobal = false;
      this.draftCategoryTag = null;
      this.draftTargetClip = null;
      this.draftTranscriptExcerpt = null;
      this.annotationTool = 'none';
      this.clearDraftTimer();
    } catch (error) {
      this.error = errorMessage(error, 'Le commentaire n’a pas pu être enregistré.');
    } finally {
      this.mutationPending = false;
    }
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

  async saveCommentEdit(): Promise<void> {
    const editing = this.editingComment;
    if (!editing) return;
    this.mutationPending = true;
    try {
      const result = await bridge.call<{ comments: ReviewComment[] }>(
        'studio.video_review.comment.edit',
        {
          projectId: this.projectId,
          commentId: editing.commentId,
          revision: editing.revision,
          body: editing.body,
        },
      );
      this.comments = result.comments;
      this.editingComment = null;
    } catch (error) {
      this.error = errorMessage(error, 'La modification a échoué; relisez la révision.');
    } finally {
      this.mutationPending = false;
    }
  }

  async toggleBatchSelection(comment: ReviewComment): Promise<void> {
    const selected = !comment.selected_for_batch;
    this.comments = this.comments.map((item) =>
      item.comment_id === comment.comment_id ? { ...item, selected_for_batch: selected } : item,
    );
    try {
      const result = await bridge.call<{ comments: ReviewComment[] }>(
        'studio.video_review.comment.set_batch_selected',
        {
          projectId: this.projectId,
          commentId: comment.comment_id,
          revision: comment.revision,
          selected,
        },
      );
      this.comments = result.comments;
    } catch (error) {
      this.comments = this.comments.map((item) =>
        item.comment_id === comment.comment_id
          ? { ...item, selected_for_batch: comment.selected_for_batch }
          : item,
      );
      this.error = errorMessage(
        error,
        'Seule une remarque à corriger peut être sélectionnée pour un lot.',
      );
    }
  }

  private async commentMutation(
    method: string,
    comment: ReviewComment,
    versionId?: string,
  ): Promise<void> {
    this.mutationPending = true;
    try {
      const result = await bridge.call<{ comments: ReviewComment[] }>(method, {
        projectId: this.projectId,
        commentId: comment.comment_id,
        revision: comment.revision,
        versionId,
      });
      this.comments = result.comments;
    } catch (error) {
      this.error = errorMessage(error, 'L’action sur la remarque a échoué.');
    } finally {
      this.mutationPending = false;
    }
  }

  async resolveComment(comment: ReviewComment): Promise<void> {
    await this.commentMutation('studio.video_review.comment.resolve', comment);
  }

  async reopenComment(comment: ReviewComment): Promise<void> {
    await this.commentMutation('studio.video_review.comment.reopen', comment);
  }

  async withdrawComment(comment: ReviewComment): Promise<void> {
    await this.commentMutation('studio.video_review.comment.withdraw', comment);
  }

  selectCommentAtPlayhead(comment: ReviewComment): void {
    this.selectedCommentId = comment.comment_id;
    this.seekTimestamp(comment.timestamp_us);
  }

  async openHistory(comment: ReviewComment): Promise<void> {
    this.historyCommentId = comment.comment_id;
    this.historyRows = [];
    this.historyError = null;
    this.historyLoading = true;
    try {
      const result = await bridge.call<{ revisions: CommentHistoryRow[] }>(
        'studio.video_review.comment.history',
        { projectId: this.projectId, commentId: comment.comment_id },
      );
      this.historyRows = result.revisions;
    } catch (error) {
      this.historyError = errorMessage(error, 'L’historique du commentaire est indisponible.');
    } finally {
      this.historyLoading = false;
    }
  }

  closeHistory(): void {
    this.historyCommentId = null;
    this.historyRows = [];
    this.historyError = null;
    this.historyLoading = false;
  }

  async openCorrection(comment: ReviewComment): Promise<void> {
    try {
      const review = await bridge.call<CorrectionReview>('studio.video_review.correction_review', {
        projectId: this.projectId,
        commentId: comment.comment_id,
      });
      this.correctionReview = review;
      this.versionId = review.targetVersionId;
      await this.refresh();
      this.seekTimestamp(review.verificationTimeUs);
    } catch (error) {
      this.notice = errorMessage(error, 'La correction n’est pas encore disponible.');
    }
  }

  async returnToCorrectionOrigin(): Promise<void> {
    const review = this.correctionReview;
    if (!review) return;
    this.correctionReview = null;
    this.versionId = review.sourceVersionId;
    await this.refresh();
    this.seekTimestamp(review.sourceComment.timestamp_us);
  }

  closeCorrectionReview(): void {
    void this.returnToCorrectionOrigin();
  }

  async createBatch(): Promise<void> {
    const selected = this.selectedForBatch;
    if (selected.length === 0 || !this.versionId) return;
    this.mutationPending = true;
    try {
      const result = await bridge.call<{ comments: ReviewComment[] }>(
        'studio.video_review.batch.create',
        {
          projectId: this.projectId,
          baseVersionId: this.versionId,
          commentIds: selected.map((comment) => comment.comment_id),
          generalInstruction: this.instructionGeneral,
        },
      );
      this.comments = result.comments;
      this.batchDialogOpen = false;
      this.instructionGeneral = '';
      this.notice = `Demande de corrections créée pour ${selected.length} remarque(s).`;
    } catch (error) {
      this.error = errorMessage(error, 'La demande groupée n’a pas pu être créée.');
    } finally {
      this.mutationPending = false;
    }
  }

  async pickImportFile(): Promise<void> {
    try {
      const result = await bridge.call<{
        cancelled: boolean;
        path?: string;
        fileName?: string;
      }>('studio.video_review.import.pick_file', {});
      if (result.cancelled || !result.path) return;
      this.importPath = result.path;
      this.importFileName = result.fileName ?? 'Rendu MP4';
      this.importTargetNew = this.versions.length === 0;
      this.importRenderId = this.renderId;
      this.importRenderName = '';
      this.importFeedback = null;
      this.importDialogOpen = true;
    } catch (error) {
      this.notice = errorMessage(error, 'Le sélecteur de fichier est indisponible.');
    }
  }

  async confirmImport(): Promise<void> {
    const path = this.importPath;
    if (!path) return;
    if (this.importTargetNew && this.importRenderName.trim().length === 0) {
      this.importFeedback = 'Donnez un nom au nouveau rendu.';
      return;
    }
    if (!this.importTargetNew && !this.importRenderId) {
      this.importFeedback = 'Choisissez le rendu qui reçoit cette version.';
      return;
    }
    this.importBusy = true;
    this.importFeedback = 'Inspection FFmpeg du fichier en cours…';
    try {
      await bridge.call('studio.video_review.import.start', {
        projectId: this.projectId,
        path,
        targetNew: this.importTargetNew,
        renderName: this.importTargetNew ? this.importRenderName.trim() : undefined,
        renderId: this.importTargetNew ? undefined : this.importRenderId,
      });
    } catch (error) {
      this.importBusy = false;
      this.importFeedback = errorMessage(error, 'La présentation du rendu a échoué.');
    }
  }

  async cancelImport(): Promise<void> {
    this.importFeedback = 'Annulation de l’inspection en cours…';
    try {
      const result = await bridge.call<{ cancelled: boolean; message: string }>(
        'studio.video_review.import.cancel',
        {},
      );
      this.importFeedback = result.message;
      if (!result.cancelled) {
        this.importDialogOpen = false;
        this.importBusy = false;
      }
    } catch (error) {
      this.importDialogOpen = false;
      this.importBusy = false;
      this.notice = errorMessage(error, 'L’annulation a échoué.');
    }
  }

  private async applyImportFinished(payload: ImportFinishedPayload): Promise<void> {
    if (payload.projectId !== this.projectId) return;
    this.importBusy = false;
    if (payload.ok && payload.version) {
      this.importFeedback = `Version ${payload.version.version_number} présentée et vérifiée.`;
      this.importDialogOpen = false;
      this.importPath = null;
      if (payload.version.render_id) this.renderId = payload.version.render_id;
      this.versionId = payload.version.version_id;
      await this.refresh();
      this.notice = this.importFeedback;
    } else {
      this.importFeedback = payload.error ?? 'La présentation du rendu s’est interrompue.';
    }
  }

  async exportCopy(version: RenderVersion): Promise<void> {
    this.notice = null;
    try {
      const result = await bridge.call<{ cancelled: boolean; path?: string }>(
        'studio.video_review.version.export_copy',
        { projectId: this.projectId, versionId: version.version_id },
      );
      if (!result.cancelled && result.path) {
        this.notice = `Copie vérifiée : ${result.path}`;
      }
    } catch (error) {
      this.error = errorMessage(error, 'L’enregistrement d’une copie a échoué.');
    }
  }

  async shareInstant(): Promise<void> {
    if (!this.currentVersion) return;
    try {
      const receipt = await bridge.call<{ clipboardText: string; folder: string }>(
        'studio.video_review.share_instant',
        {
          projectId: this.projectId,
          projectTitle: this.projectTitle,
          renderId: this.renderId,
          versionId: this.versionId,
          frameIndex: this.currentFrameIndex,
        },
      );
      try {
        await navigator.clipboard.writeText(receipt.clipboardText);
      } catch {
        // Le presse-papiers WebView2 peut refuser l’écriture : le dossier reste affiché.
      }
      this.notice = `Instant partagé : ${receipt.folder}`;
    } catch (error) {
      this.notice = errorMessage(error, 'Le partage de cet instant a échoué.');
    }
  }

  /** Abonnement aux événements de fond (indexation, import). */
  init(): () => void {
    const unsubscribe = bridge.onEvent((event, payload) => {
      if (event === 'studio.video_review.frame_index_ready') {
        this.applyIndexReady(payload as FrameIndexReadyPayload);
      } else if (event === 'studio.video_review.import_finished') {
        void this.applyImportFinished(payload as ImportFinishedPayload);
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
