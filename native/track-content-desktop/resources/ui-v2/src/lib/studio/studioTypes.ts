import type { Composition } from '../types';

export type MediaSubTab = 'project' | 'stock';
export type MediaTypeFilter = 'all' | 'video' | 'image' | 'audio';
export type MediaSortOrder = 'default' | 'name_asc' | 'duration_desc' | 'unused_first';
export type MediaViewMode = 'auto' | 'grid' | 'list';
export type TemplateSubTab = 'montages' | 'briques' | 'web_styles';

export interface UnifiedClipRef {
  clipId: string;
  kind: 'video' | 'image' | 'text' | 'graphic' | 'quiz' | 'audio';
  trackId: string;
  startUs: number;
  durationUs: number;
  label: string;
  assetId?: string;
  /** Point d'entrée dans le média source (`source_in_us`), absent pour les clips sans média. */
  sourceInUs?: number;
}

export type KeyframeInterpolationValue =
  | string
  | { kind: 'hold' }
  | { kind: 'linear' }
  | { kind: 'cubic_bezier'; x1: number; y1: number; x2: number; y2: number }
  | { CubicBezier: { x1: number; y1: number; x2: number; y2: number } };

export interface KeyframeEntry {
  keyframe_id: string;
  clip_id: string;
  property: string;
  frame: number;
  value: number;
  interpolation: KeyframeInterpolationValue;
}

export interface ClipVariationsState {
  flip_horizontal?: boolean;
  reframe_crop?: boolean;
  slow_zoom?: boolean;
  subtle_look?: boolean;
  mute_source_audio?: boolean;
}

export interface TextTreatmentEntry {
  clip_id: string;
  font_family?: string | null;
  font_weight?: number;
  role?: string;
  letter_spacing_px?: number;
  line_height?: number;
  max_width_percent?: number;
  wrap?: boolean;
  outline?: { color_hex: string; width_px: number } | null;
  shadow?: { color_hex: string; blur_px: number; offset_x_px: number; offset_y_px: number } | null;
  background?: {
    color_hex: string;
    padding_x_px: number;
    padding_y_px: number;
    radius_px: number;
  } | null;
  frame?: { color_hex: string; width_px: number; padding_px: number; radius_px: number } | null;
}

export type ExtendedComposition = Composition & {
  keyframes?: KeyframeEntry[];
  video_playback_rates?: Record<string, number>;
  clip_visual_variations?: Record<string, ClipVariationsState>;
  text_audio?: {
    treatments?: TextTreatmentEntry[];
    animations?: Array<{
      animation_id: string;
      clip_id: string;
      target?: 'block' | 'group' | 'token';
      target_id?: string | null;
      recipe?: string | null;
      keys?: Array<{ property: string; frame: number; value: number; interpolation?: string }>;
    }>;
    decorations?: Array<{
      clip_id: string;
      kind: string;
      token_ids?: string[];
      color_hex: string;
      thickness_px: number;
      offset_px?: number;
    }>;
    passages?: Array<{
      passage_id: string;
      start_us: number;
      end_us: number;
      linked_clip_ids?: string[];
      source_clip_ids?: string[];
      tokens?: Array<{ token_id: string; text: string; start_us: number; end_us: number; group_id?: string | null }>;
    }>;
    motion_elements?: MotionElementEntry[];
    creative?: { cost_profile?: string };
  };
};

/** Élément créatif (`creative_system.rs::MotionElement`) tel que l’aperçu le dessine. */
export interface MotionElementEntry {
  element_id: string;
  label: string;
  anchor: {
    kind: string;
    clip_id?: string | null;
    passage_id?: string | null;
    token_id?: string | null;
    start_us?: number | null;
    end_us?: number | null;
    offset_us?: number;
  };
  style: Record<string, unknown> & { kind: string };
  x_percent: number;
  y_percent: number;
  keys?: Array<{ property: string; frame: number; value: number; interpolation?: string }>;
}

export type ShareTarget =
  | { kind: 'range'; startUs: number; endUs: number; trackIds: string[] | null }
  | { kind: 'clip'; clipId: string };

export interface SilenceReviewRange {
  startUs: number;
  endUs: number;
  included: boolean;
}

export interface SilenceReviewState {
  jobId: string;
  projectId: string;
  compositionId: string;
  clipId: string;
  status: 'analyzing' | 'cancelling' | 'ready' | 'applying' | 'applied' | 'cancelled' | 'failed';
  ranges: SilenceReviewRange[];
  totalRemovedUs: number;
  selectedRemovedUs: number;
  blockers: string[];
  fullClipRemovalRequiresConfirmation: boolean;
  error: string | null;
}
