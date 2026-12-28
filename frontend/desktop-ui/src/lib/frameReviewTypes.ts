export type FrameReviewRightTab = 'timeline_images' | 'design_board' | 'video_captures';
export type DesignBoardColumns = 2 | 3 | 4;
export type DesignCommentKind = 'correct' | 'redo' | 'note';
export type DesignAnchor =
  | { type: 'general' }
  | { type: 'point'; x: number; y: number }
  | { type: 'region'; x: number; y: number; width: number; height: number };

export interface DesignRevision {
  revision_id: string;
  revision_number: number;
  width: number;
  height: number;
  intent: string;
  visual_rationale?: string;
  motion_plan?: string;
  image_available: boolean;
  previous_revision_id: string | null;
  sha256: string;
  relative_path: string;
}

export interface DesignFrame {
  frame_id: string;
  sequence: number;
  revisions: DesignRevision[];
  current: DesignRevision;
  pending_corrections: number;
  working_corrections: number;
  corrections_to_verify: number;
}

export interface DesignScene {
  scene_id: string;
  sequence: number;
  title: string;
  state: string;
  frames: DesignFrame[];
}

export interface DesignBoard {
  project_id: string;
  project_title: string;
  revision: number;
  approval_current: boolean;
  can_approve: boolean;
  block_reason: string | null;
  scenes: DesignScene[];
}

export interface DesignComment {
  comment_id: string;
  revision_id: string;
  frame_id: string;
  kind: DesignCommentKind;
  anchor: DesignAnchor;
  body: string;
  status: string;
  revision: number;
  corrected_revision_id?: string | null;
  created_at_ms: number;
}

export interface TimelineImageEntry {
  item_key: string;
  select_clip_id: string;
  track_id: string;
  track_name: string;
  track_visible: boolean;
  track_locked: boolean;
  asset_id: string;
  asset_name: string;
  asset_path: string;
  width: number;
  height: number;
  start_us: number;
  duration_us: number;
  disabled: boolean;
  effect_count: number;
  source: unknown;
}

export interface TimelineTrackSummary {
  track_id: string;
  track_name: string;
  visible: boolean;
  image_count: number;
  video_clip_count: number;
}

export interface VideoCaptureSource {
  label: string;
  path: string;
}

export interface VideoCaptureFrame {
  frame_number: number;
  timestamp_us: number;
  timecode_str: string;
  file_path: string;
  sha256: string;
  file_size_bytes: number;
  has_comment: boolean;
}
