export type VisualsSection = 'visuals' | 'storyboard' | 'script_passages' | 'skills';
export type GalleryFilter = 'all' | 'timeline' | 'media' | 'web_references' | 'agent' | 'user_submitted';

export interface TimelineVisualClip {
  clipId: string;
  assetId: string;
  trackId: string;
  trackName: string;
  name: string;
  localPath: string;
  kind: 'image' | 'video';
  startUs: number;
  durationUs: number;
}

export interface ScriptVisualPassage {
  passage_id: string;
  act_id: string;
  act_label: string;
  start_char: number;
  end_char: number;
  start_us: number | null;
  end_us: number | null;
  timing_basis: 'manual' | 'estimated' | 'imported';
  timing_needs_review: boolean;
  text: string;
  meaning: string;
  intent: string;
  visual_role: string;
  target_medium: string;
  recommended_skill: string;
  visual_brief: string;
  word_cues: Array<{ start_us: number | null; end_us: number | null; text: string; key: boolean }>;
}

export interface ScriptVisualCandidate {
  candidate_id: string;
  kind: 'idea' | 'reference' | 'image' | 'video';
  origin: 'agent' | 'user_submitted' | 'unknown';
  label: string;
  rationale: string;
  source_url: string | null;
  local_path: string | null;
  rights_declared: boolean;
  media_is_fingerprintable: boolean;
  media_duration_us: number | null;
  recommended_role: 'unspecified' | 'recommended' | 'alternative';
  is_working_card?: boolean;
}

export interface ScriptVisualPlacement {
  placement_id: string;
  candidate_id: string;
  review_state: 'proposed' | 'approved' | 'reserved';
  passage_ids: string[];
  start_us: number;
  end_us: number;
  timing_basis: 'manual' | 'estimated' | 'imported';
  source_in_us: number;
  timing_needs_review: boolean;
}

export interface ScriptVisualDocument {
  document_id: string;
  project_id: string;
  composition_id: string | null;
  revision: number;
  draft_text: string | null;
  source: unknown | null;
  voice_reference: unknown | null;
  passages: ScriptVisualPassage[];
  candidates: ScriptVisualCandidate[];
  placements: ScriptVisualPlacement[];
}

export interface ScriptVisualCheckReport {
  passed: boolean;
  errors: Array<{ code: string; severity: string; message: string }>;
  warnings: Array<{ code: string; severity: string; message: string }>;
  metrics: Record<string, number>;
}

export interface VisualsStatePayload {
  document: ScriptVisualDocument;
  compositions: Array<{ composition_id: string; name: string }>;
  activeCompositionId: string | null;
  transferReceipts: unknown[];
  check: ScriptVisualCheckReport;
  candidateCount: number;
  placementCount: number;
  toIllustrateCount: number;
  passagesDerived?: boolean;
  timelineVisualClips?: TimelineVisualClip[];
  timelineVisualCount?: number;
}

export type ScriptVisualEdit =
  | { op: 'set_placement_review_state'; placement_id: string; review_state: 'proposed' | 'approved' | 'reserved' }
  | { op: 'replace_placement_candidate'; placement_id: string; candidate_id: string }
  | { op: 'create_placement_from_passage'; candidate_id: string; passage_id: string; start_us?: number; end_us?: number }
  | { op: 'create_free_placement'; candidate_id: string; start_us: number; end_us?: number }
  | { op: 'set_passage_timing'; passage_id: string; start_us: number; end_us: number; confirm_timing?: boolean }
  | { op: 'confirm_passage_timing'; passage_id: string }
  | { op: 'set_placement_bounds'; placement_id: string; start_us: number; end_us: number; source_in_us?: number }
  | { op: 'delete_placement'; placement_id: string }
  | { op: 'sync_passages_with_composition'; composition_id: string }
  | { op: 'refresh_voice_reference'; composition_id: string; voice_clip_id?: string }
  | { op: 'set_passage_visual_spec'; passage_id: string; act_id?: string; act_label?: string; visual_role?: string; target_medium?: string; recommended_skill?: string; visual_brief?: string }
  | { op: 'split_passage_into_beats'; passage_id: string; splits: unknown[] };
