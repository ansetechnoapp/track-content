import { bridge } from './ipc';
import type {
  CommentDraftRecord,
  CommentHistoryRow,
  CommentReviewMeta,
  CorrectionReview,
  FrameIndexSnapshot,
  PreparedProof,
  QuickShareResolution,
  QuickShareStatusSnapshot,
  RenderVersion,
  ReviewComment,
  ReviewSourceMode,
  VideoReviewState,
} from './videoReviewTypes';

export interface FrameIndexRpcResult {
  ready: boolean;
  pending?: boolean;
  error?: string;
  frameIndex?: FrameIndexSnapshot;
}

export interface LiveReviewRpcResult {
  ok: boolean;
  version: RenderVersion;
  comments: ReviewComment[];
  draft: CommentDraftRecord | null;
  isAudioOnly: boolean;
  compositionId: string;
}

export interface LiveProofRpcResult {
  versionId: string;
  sourceKind: string;
  proof: PreparedProof;
}

export interface PickImportFileResult {
  cancelled: boolean;
  path?: string;
  fileName?: string;
}

export interface CancelImportResult {
  cancelled: boolean;
  message: string;
}

export interface ExportCopyResult {
  cancelled: boolean;
  path?: string;
}

export interface ShareInstantResult {
  clipboardText: string;
  folder: string;
}

export interface StartQuickShareResult {
  ok?: boolean;
  started?: boolean;
  cancelled?: boolean;
  runId?: string;
  resolution?: number;
  width?: number;
  height?: number;
  outputPath?: string;
}

export interface CancelQuickShareResult {
  ok?: boolean;
  cancelled: boolean;
  message: string;
}

export function fetchVideoReviewState(params: {
  projectId: string;
  renderId: string;
  versionId: string;
}): Promise<VideoReviewState> {
  return bridge.call<VideoReviewState>('studio.video_review.state', params);
}

export function fetchFrameIndex(params: {
  projectId: string;
  versionId: string;
}): Promise<FrameIndexRpcResult> {
  return bridge.call<FrameIndexRpcResult>('studio.video_review.frame_index', params);
}

export function fetchProof(params: {
  projectId: string;
  versionId: string;
  frameIndex: number;
}): Promise<PreparedProof> {
  return bridge.call<PreparedProof>('studio.video_review.request_proof', params);
}

export function fetchLiveReviewState(params: {
  projectId: string;
  compositionId?: string;
}): Promise<LiveReviewRpcResult> {
  return bridge.call<LiveReviewRpcResult>('studio.video_review.live_state', params);
}

export function fetchLiveProof(params: {
  projectId: string;
  compositionId: string;
  timestampUs: number;
  endTimestampUs: number | null;
  transcriptExcerpt: string | null;
}): Promise<LiveProofRpcResult> {
  return bridge.call<LiveProofRpcResult>('studio.video_review.request_live_proof', params);
}

export function discardDraftRpc(params: {
  projectId: string;
  versionId: string;
}): Promise<unknown> {
  return bridge.call('studio.video_review.draft.discard', params);
}

export function saveDraftRpc(params: {
  projectId: string;
  versionId: string;
  proof: PreparedProof;
  body: string;
}): Promise<unknown> {
  return bridge.call('studio.video_review.save_draft', params);
}

export function saveCommentRpc(params: {
  projectId: string;
  versionId: string;
  proof: PreparedProof;
  body: string;
  meta: CommentReviewMeta;
}): Promise<{ comment?: ReviewComment; comments: ReviewComment[] }> {
  return bridge.call<{ comment?: ReviewComment; comments: ReviewComment[] }>(
    'studio.video_review.save_comment',
    params,
  );
}

export function editCommentRpc(params: {
  projectId: string;
  commentId: string;
  revision: number;
  body: string;
}): Promise<{ comments: ReviewComment[] }> {
  return bridge.call<{ comments: ReviewComment[] }>('studio.video_review.comment.edit', params);
}

export function setCommentBatchSelectedRpc(params: {
  projectId: string;
  commentId: string;
  revision: number;
  selected: boolean;
}): Promise<{ comments: ReviewComment[] }> {
  return bridge.call<{ comments: ReviewComment[] }>(
    'studio.video_review.comment.set_batch_selected',
    params,
  );
}

export function runCommentMutationRpc(
  method: string,
  params: {
    projectId: string;
    commentId: string;
    revision: number;
    versionId?: string;
  },
): Promise<{ comments: ReviewComment[] }> {
  return bridge.call<{ comments: ReviewComment[] }>(method, params);
}

export function fetchCommentHistory(params: {
  projectId: string;
  commentId: string;
}): Promise<{ revisions: CommentHistoryRow[] }> {
  return bridge.call<{ revisions: CommentHistoryRow[] }>(
    'studio.video_review.comment.history',
    params,
  );
}

export function fetchCorrectionReview(params: {
  projectId: string;
  commentId: string;
}): Promise<CorrectionReview> {
  return bridge.call<CorrectionReview>('studio.video_review.correction_review', params);
}

export function createCorrectionBatchRpc(params: {
  projectId: string;
  baseVersionId: string;
  commentIds: string[];
  generalInstruction: string;
}): Promise<{ comments: ReviewComment[] }> {
  return bridge.call<{ comments: ReviewComment[] }>('studio.video_review.batch.create', params);
}

export function pickImportFileRpc(): Promise<PickImportFileResult> {
  return bridge.call<PickImportFileResult>('studio.video_review.import.pick_file', {});
}

export function startImportRpc(params: {
  projectId: string;
  path: string;
  targetNew: boolean;
  renderName?: string;
  renderId?: string;
}): Promise<unknown> {
  return bridge.call('studio.video_review.import.start', params);
}

export function cancelImportRpc(): Promise<CancelImportResult> {
  return bridge.call<CancelImportResult>('studio.video_review.import.cancel', {});
}

export function exportVersionCopyRpc(params: {
  projectId: string;
  versionId: string;
}): Promise<ExportCopyResult> {
  return bridge.call<ExportCopyResult>('studio.video_review.version.export_copy', params);
}

export function shareInstantRpc(params: {
  projectId: string;
  projectTitle: string;
  renderId: string;
  versionId: string;
  frameIndex: number;
}): Promise<ShareInstantResult> {
  return bridge.call<ShareInstantResult>('studio.video_review.share_instant', params);
}

export function fetchRenderThumbnailRpc(params: {
  projectId: string;
  versionId: string;
}): Promise<{ path: string }> {
  return bridge.call<{ path: string }>('studio.video_review.render_thumbnail', params);
}

export function startQuickShareRpc(params: {
  projectId: string;
  resolution: QuickShareResolution;
  sourceMode: ReviewSourceMode;
  compositionId?: string;
  versionId?: string;
}): Promise<StartQuickShareResult> {
  return bridge.call<StartQuickShareResult>('studio.video_review.quick_share.start', params);
}

export function cancelQuickShareRpc(): Promise<CancelQuickShareResult> {
  return bridge.call<CancelQuickShareResult>('studio.video_review.quick_share.cancel', {});
}

export function fetchQuickShareStatusRpc(params: {
  projectId: string;
}): Promise<QuickShareStatusSnapshot> {
  return bridge.call<QuickShareStatusSnapshot>('studio.video_review.quick_share.status', params);
}

export interface PushVisionOutboxResult {
  started?: boolean;
  message?: string;
  missionId?: string;
  projectId?: string;
  projectSlot?: string;
  backendUsed?: string;
  deduplicated?: boolean;
  resolution?: number;
  previewBytes?: number;
  storyboardBytes?: number;
  totalBinaryBytes?: number;
  evictedProjects?: string[];
  warnings?: string[];
}

export function pushVisionOutboxRpc(params: {
  projectId: string;
  compositionId?: string;
  resolution: QuickShareResolution;
  includeStoryboard?: boolean;
  force?: boolean;
}): Promise<PushVisionOutboxResult> {
  return bridge.call<PushVisionOutboxResult>('vision.outbox.push', params);
}
