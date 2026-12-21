import {
  readStoredAnnotations,
  writeStoredAnnotations,
} from '../components/studio/video-review/videoReviewHelpers';
import { normalizeAnnotationPayload } from './videoReviewLive';
import type {
  ReviewAnnotationShape,
  ReviewComment,
  ReviewFrameAnnotation,
} from './videoReviewTypes';

export { readStoredAnnotations, writeStoredAnnotations };

export function buildAnnotationPayload(
  draftShapes: ReviewAnnotationShape[],
  draftAnnotation: ReviewFrameAnnotation | null,
): { shapes: ReviewAnnotationShape[] } | null {
  if (draftShapes.length > 0) {
    return { shapes: draftShapes };
  }
  if (draftAnnotation) {
    return { shapes: [draftAnnotation] };
  }
  return null;
}

export function resolveCommentAnnotationShapes(
  comment: ReviewComment,
  annotationsByComment: Record<string, ReviewFrameAnnotation>,
): ReviewAnnotationShape[] {
  const metaShapes = comment.meta?.annotation?.shapes;
  if (metaShapes && metaShapes.length > 0) {
    return metaShapes;
  }
  const legacy = annotationsByComment[comment.comment_id];
  const normalized = normalizeAnnotationPayload(legacy);
  return normalized?.shapes ?? [];
}

export function undoAnnotationShape(
  draftShapes: ReviewAnnotationShape[],
  draftAnnotation: ReviewFrameAnnotation | null,
): { shapes: ReviewAnnotationShape[]; annotation: ReviewFrameAnnotation | null } {
  const nextShapes = draftShapes.length > 0 ? draftShapes.slice(0, -1) : draftShapes;
  return {
    shapes: nextShapes,
    annotation: nextShapes.length === 0 ? null : draftAnnotation,
  };
}

export function persistCommentAnnotation(
  annotationsByComment: Record<string, ReviewFrameAnnotation>,
  commentId: string,
  annotation: ReviewFrameAnnotation,
): Record<string, ReviewFrameAnnotation> {
  const next = {
    ...annotationsByComment,
    [commentId]: annotation,
  };
  writeStoredAnnotations(next);
  return next;
}

export function findNearestFrameIndex(timestampsUs: number[], seconds: number): number {
  if (timestampsUs.length === 0) return 0;
  const target = Math.round(Math.max(0, seconds) * 1_000_000);
  let low = 0;
  let high = timestampsUs.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    if (timestampsUs[middle] < target) low = middle + 1;
    else high = middle;
  }
  const after = low < timestampsUs.length ? low : null;
  const before = low > 0 ? low - 1 : null;
  if (after === null) return before ?? 0;
  if (before === null) return after;
  return timestampsUs[after] - target < target - timestampsUs[before] ? after : before;
}

export function nextPlaybackRate(current: number): number {
  if (current === 1) return 1.5;
  if (current === 1.5) return 2;
  if (current === 2) return 0.25;
  if (current === 0.25) return 0.5;
  return 1;
}

export function nextLoopMode(current: 'off' | 'all' | 'comment'): 'off' | 'all' | 'comment' {
  if (current === 'off') return 'all';
  if (current === 'all') return 'comment';
  return 'off';
}

export function collectVisibleFrameAnnotations(
  visibleComments: ReviewComment[],
  annotationsByComment: Record<string, ReviewFrameAnnotation>,
  currentFrameIndex: number,
  selectedCommentId: string | null,
): Array<{
  commentId: string;
  frameIndex: number;
  label: string;
  status: ReviewComment['status'];
  annotation: ReviewFrameAnnotation;
}> {
  const out: Array<{
    commentId: string;
    frameIndex: number;
    label: string;
    status: ReviewComment['status'];
    annotation: ReviewFrameAnnotation;
  }> = [];
  for (const comment of visibleComments) {
    const annotation = annotationsByComment[comment.comment_id];
    if (!annotation) continue;
    const nearFrame = Math.abs(comment.frame_index - currentFrameIndex) <= 1;
    const isSelected =
      comment.comment_id === selectedCommentId &&
      Math.abs(comment.frame_index - currentFrameIndex) <= 15;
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

export function buildRestoredDraft(
  draft: {
    version_id: string;
    body: string;
    proof_path?: string | null;
    proof_sha256?: string | null;
    frame_index: number;
    pts: number;
    time_base_num: number;
    time_base_den: number;
    timestamp_us: number;
  } | null,
  activeVersionId: string,
): {
  text: string;
  anchor: {
    proofPath: string;
    proofSha256: string;
    frameIndex: number;
    pts: number;
    timeBaseNum: number;
    timeBaseDen: number;
    timestampUs: number;
  } | null;
} | null {
  if (!draft || !draft.body.trim() || draft.version_id !== activeVersionId) return null;
  const anchor =
    draft.proof_path && draft.proof_sha256
      ? {
          proofPath: draft.proof_path,
          proofSha256: draft.proof_sha256,
          frameIndex: draft.frame_index,
          pts: draft.pts,
          timeBaseNum: draft.time_base_num,
          timeBaseDen: draft.time_base_den,
          timestampUs: draft.timestamp_us,
        }
      : null;
  return { text: draft.body, anchor };
}

export function resolveActiveLoopWindow(params: {
  loopMode: 'off' | 'all' | 'comment';
  selectedComment: ReviewComment | null;
  draftAnchorTimestampUs: number | null;
  draftEndTimestampUs: number | null;
  effectiveTimeSeconds: number;
  effectiveDurationSeconds: number;
  computeWindow: (anchorSec: number, durationSec: number, paddingSec: number) => {
    startSec: number;
    endSec: number;
  } | null;
}): { startSec: number; endSec: number } | null {
  if (params.loopMode !== 'comment') return null;
  const selected = params.selectedComment;
  if (selected?.meta?.endTimestampUs && selected.meta.endTimestampUs > selected.timestamp_us) {
    return {
      startSec: selected.timestamp_us / 1_000_000,
      endSec: selected.meta.endTimestampUs / 1_000_000,
    };
  }
  if (
    params.draftAnchorTimestampUs !== null &&
    params.draftEndTimestampUs &&
    params.draftEndTimestampUs > params.draftAnchorTimestampUs
  ) {
    return {
      startSec: params.draftAnchorTimestampUs / 1_000_000,
      endSec: params.draftEndTimestampUs / 1_000_000,
    };
  }
  const anchorSec = selected
    ? selected.timestamp_us / 1_000_000
    : params.draftAnchorTimestampUs !== null
      ? params.draftAnchorTimestampUs / 1_000_000
      : params.effectiveTimeSeconds;
  return params.computeWindow(anchorSec, params.effectiveDurationSeconds, 1.5);
}
