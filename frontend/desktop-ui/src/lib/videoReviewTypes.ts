/**
 * Types de la Vue 10 « Lecteur vidéo », alignés sur `editing_studio::store`
 * (`Render`, `Version`, `Comment`, `CommentDraft`, `CorrectionBatch`,
 * `CorrectionItem`) et `editing_studio::media::FrameIndex`.
 */

/** `ReviewFilter` — 5 onglets exacts de `review_panel_ui`. */
export type ReviewFilter = 'all' | 'needs_correction' | 'in_progress' | 'to_verify' | 'resolved';

/** `studio_comments.status`. */
export type CommentStatus =
  | 'needs_correction'
  | 'sent'
  | 'in_progress'
  | 'to_verify'
  | 'resolved'
  | 'blocked'
  | 'withdrawn';

/** Modes du lecteur (`Cadre` / `100 %`). */
export type FitMode = 'fit' | 'actual';

/** Résolution légère autorisée pour le Partage rapide (toujours au plus 360p). */
export type QuickShareResolution = 240 | 360;

export interface RenderVersion {
  version_id: string;
  render_id: string;
  version_number: number;
  previous_version_id: string | null;
  storage_path: string;
  sha256: string;
  duration_us: number;
  width: number;
  height: number;
  frame_count: number;
  fps_num: number;
  fps_den: number;
  time_base_num: number;
  time_base_den: number;
  codec: string;
  origin: string;
  artifact_id: string | null;
  correction_batch_id: string | null;
  created_at_ms: number;
}

export interface RenderSummary {
  render_id: string;
  project_id: string;
  name: string;
  created_at_ms: number;
  latest_version: RenderVersion | null;
  open_comment_count: number;
}

export interface CorrectionItem {
  batch_id: string;
  comment_id: string;
  comment_revision: number;
  result_status: string | null;
  explanation: string | null;
  verification_frame_index: number | null;
  verification_pts: number | null;
  verification_time_us: number | null;
  blocked_reason: string | null;
  batch_status: string;
  agent_id: string | null;
  lease_expires_at_ms: number | null;
}

export interface ReviewComment {
  comment_id: string;
  version_id: string;
  frame_index: number;
  pts: number;
  time_base_num: number;
  time_base_den: number;
  timestamp_us: number;
  proof_path: string;
  proof_sha256: string;
  body: string;
  status: CommentStatus;
  revision: number;
  selected_for_batch: boolean;
  created_at_ms: number;
  updated_at_ms: number;
  correction?: CorrectionItem | null;
  meta?: CommentReviewMeta | null;
}

/** `PreparedProof` — ancre figée par l’extraction FFmpeg exacte. */
export interface PreparedProof {
  proofPath: string;
  proofSha256: string;
  frameIndex: number;
  pts: number;
  timeBaseNum: number;
  timeBaseDen: number;
  timestampUs: number;
}

/** `CommentDraft` relu depuis `studio_drafts`. */
export interface CommentDraftRecord {
  project_id: string;
  version_id: string;
  frame_index: number;
  pts: number;
  time_base_num: number;
  time_base_den: number;
  timestamp_us: number;
  proof_path: string;
  proof_sha256: string;
  body: string;
  updated_at_ms: number;
}

/** `FrameIndex` aplati : une suite exacte de `timestamp_us` par image. */
export interface FrameIndexSnapshot {
  fpsNum: number;
  fpsDen: number;
  timeBaseNum: number;
  timeBaseDen: number;
  durationUs: number;
  frameCount: number;
  timestampsUs: number[];
}

export interface VideoReviewState {
  renders: RenderSummary[];
  renderId: string;
  versions: RenderVersion[];
  versionId: string;
  comments: ReviewComment[];
  draft: CommentDraftRecord | null;
  frameIndex: FrameIndexSnapshot | null;
  frameIndexError: string | null;
  frameIndexPending: boolean;
  storagePath: string | null;
  thumbnails: Record<string, string>;
}

export interface CorrectionReview {
  sourceVersionId: string;
  sourceComment: ReviewComment;
  targetVersionId: string;
  verificationTimeUs: number;
  explanation: string | null;
  resultStatus: string | null;
  batchId: string;
}

export interface CommentHistoryRow {
  revision: number;
  body: string;
  createdAtMs: number;
}

export interface FrameIndexReadyPayload {
  projectId: string;
  versionId: string;
  ok: boolean;
  frameIndex?: FrameIndexSnapshot;
  error?: string;
}

export interface ImportFinishedPayload {
  projectId: string;
  ok: boolean;
  version?: RenderVersion;
  error?: string;
}

export interface QuickShareProgressPayload {
  projectId: string;
  runId: string;
  running: boolean;
  resolution: QuickShareResolution | number;
  progress: number;
  message: string;
  outputPath?: string;
}

export interface QuickShareFinishedPayload {
  projectId: string;
  runId: string;
  running: boolean;
  ok: boolean;
  cancelled?: boolean;
  resolution: QuickShareResolution | number;
  width?: number;
  height?: number;
  outputPath?: string;
  sizeBytes?: number;
  durationMs?: number;
  error?: string | null;
}

export interface QuickShareStatusSnapshot {
  projectId: string;
  activeProjectId?: string | null;
  busyOtherProject?: boolean;
  runId: string;
  running: boolean;
  resolution: number;
  progress: number;
  message: string;
  outputPath: string | null;
  sizeBytes: number | null;
  error: string | null;
}

export interface QuickShareUiState {
  running: boolean;
  busyOtherProject: boolean;
  resolution: QuickShareResolution;
  progress: number;
  message: string;
  lastPath: string | null;
  lastSizeBytes: number | null;
  error: string | null;
}

export interface ShareInstantReceipt {
  folder: string;
  manifestPath: string;
  summaryPath: string;
  clipboardText: string;
  targetLabel: string;
}

/** Mode source du lecteur de revue : montage en direct ou rendu exporté. */
export type ReviewSourceMode = 'live' | 'render';

/** Catégorie de remarque pour le routage Agent-First. */
export type ReviewCategoryTag = 'visual' | 'audio' | 'pacing' | 'text' | 'motion' | 'fact_check';

/** Mode d'affichage du lecteur de revue. */
export type ReviewCompareMode = 'single' | 'wipe' | 'side_by_side';

/** Mode de boucle du lecteur de revue. */
export type ReviewLoopMode = 'off' | 'all' | 'comment';

/** Outil d'annotation visuelle actif sur le lecteur. */
export type ReviewAnnotationTool = 'none' | 'pin' | 'arrow' | 'box' | 'circle' | 'freehand';

/** Forme vectorielle d'annotation ancrée en pourcentage (0..100) du cadre. */
export type ReviewAnnotationShape =
  | { kind: 'pin'; xPct: number; yPct: number; color: string }
  | { kind: 'arrow'; x1Pct: number; y1Pct: number; x2Pct: number; y2Pct: number; color: string }
  | { kind: 'box'; xPct: number; yPct: number; wPct: number; hPct: number; color: string }
  | { kind: 'circle'; xPct: number; yPct: number; rxPct: number; ryPct: number; color: string }
  | { kind: 'freehand'; points: Array<[number, number]>; color: string };

export interface ReviewAnnotationPayload {
  shapes: ReviewAnnotationShape[];
}

export interface CommentReviewMeta {
  sourceKind: 'render' | 'composition_video' | 'composition_audio' | string;
  compositionId?: string | null;
  compositionRevision?: number | null;
  endTimestampUs?: number | null;
  isGlobal: boolean;
  categoryTag?: ReviewCategoryTag | null;
  targetClipId?: string | null;
  targetTrackId?: string | null;
  offsetInClipUs?: number | null;
  transcriptExcerpt?: string | null;
  annotation?: ReviewAnnotationPayload | null;
  annotatedProofPath?: string | null;
}

/** Compatibilité descendante avec l'ancien type mono-forme. */
export type ReviewFrameAnnotation = ReviewAnnotationShape;
