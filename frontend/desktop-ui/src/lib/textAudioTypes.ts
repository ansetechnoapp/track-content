/**
 * Types de la Vue 4 — Atelier « Texte » (`text_audio_workshop`).
 *
 * Miroir strict de `src/editing_studio/text_audio.rs` (sérialisation `serde`) et de
 * `src/ui_bridge/studio_text_audio.rs`. Les noms de champs JSON sont ceux du domaine.
 */

import type { Composition, TextClip } from './types';

export type PassageReviewState = 'to_prepare' | 'in_progress' | 'needs_review' | 'reviewed';
export type TimingSource = 'imported' | 'estimated';
export type TextRole = 'narration' | 'subtitle' | 'graphic';
export type TextRecipe =
  | 'fade'
  | 'slide'
  | 'group_reveal'
  | 'word_reveal'
  | 'word_emphasis'
  | 'frame_reveal';
export type TextAnimationTarget = 'block' | 'group' | 'token';
export type TextAnimationProperty =
  | 'position_x'
  | 'position_y'
  | 'scale_x'
  | 'scale_y'
  | 'rotation_degrees'
  | 'opacity'
  | 'reveal_progress';
export type TextDecorationKind = 'underline' | 'arrow';
export type CurveKind = 'hold' | 'linear' | 'cubic_bezier';

export interface TextAccent {
  token_ids: string[];
  reason?: string;
}

export interface PassageToken {
  token_id: string;
  text: string;
  start_us: number;
  end_us: number;
  timing_source?: TimingSource;
  group_id?: string | null;
}

/** `TextPassage` côté Rust. */
export interface ScriptPassage {
  passage_id: string;
  text: string;
  script_start_char?: number | null;
  script_end_char?: number | null;
  start_us: number;
  end_us: number;
  timing_source?: TimingSource;
  intent?: string;
  accents?: TextAccent[];
  placement_notes?: string;
  review_state: PassageReviewState;
  linked_clip_ids: string[];
  source_clip_ids: string[];
  tokens: PassageToken[];
  source_outdated?: boolean;
  timeline_outdated?: boolean;
  timeline_changed_clip_ids?: string[];
}

export interface OutlineStyle {
  color_hex: string;
  width_px: number;
}

export interface ShadowStyle {
  color_hex: string;
  blur_px: number;
  offset_x_px: number;
  offset_y_px: number;
}

export interface BackgroundStyle {
  color_hex: string;
  padding_x_px: number;
  padding_y_px: number;
  radius_px?: number;
}

export interface FrameStyle {
  color_hex: string;
  width_px: number;
  padding_px: number;
  radius_px?: number;
}

export interface TextTreatment {
  clip_id: string;
  role?: TextRole;
  font_family?: string | null;
  font_weight?: number;
  line_height?: number;
  letter_spacing_px?: number;
  max_width_percent?: number;
  wrap?: boolean;
  outline?: OutlineStyle | null;
  shadow?: ShadowStyle | null;
  background?: BackgroundStyle | null;
  frame?: FrameStyle | null;
}

export interface TextDecoration {
  decoration_id: string;
  clip_id: string;
  kind: TextDecorationKind;
  token_ids?: string[];
  color_hex: string;
  thickness_px: number;
  offset_px?: number;
}

export interface TextAnimationKey {
  property: TextAnimationProperty;
  frame: number;
  value: number;
  interpolation?: string;
}

export interface TextAnimation {
  animation_id: string;
  clip_id: string;
  target: TextAnimationTarget;
  target_id?: string | null;
  recipe?: TextRecipe | null;
  keys?: TextAnimationKey[];
}

export interface ReviewIssue {
  issue_id: string;
  text: string;
  resolved?: boolean;
}

export interface ReviewRecord {
  review_id: string;
  revision: number;
  passage_id?: string | null;
  author?: string;
  observation?: string;
  issues?: ReviewIssue[];
}

export interface CreativeDirection {
  intention?: string;
  pack_id?: string | null;
  constraints?: string[];
  cost_profile?: string;
}

export interface TextAudioStudio {
  script: string;
  script_revision: number;
  script_timeline_sync: boolean;
  passage_source_track_id?: string | null;
  passages: ScriptPassage[];
  treatments: TextTreatment[];
  decorations: TextDecoration[];
  animations: TextAnimation[];
  revisions?: unknown[];
  reviews: ReviewRecord[];
  creative?: CreativeDirection;
  motion_elements?: unknown[];
  [key: string]: unknown;
}

export interface ScriptTimelineSegment {
  clipId: string;
  trackId: string;
  startUs: number;
  endUs: number;
  text: string;
  charStart: number;
  charEnd: number;
  kind: 'text_clip' | 'audio_narration';
}

export interface ScriptTimelineProjection {
  text: string;
  segments: ScriptTimelineSegment[];
}

export interface TextAudioDiagnostic {
  item_id?: string;
  severity?: string;
  message?: string;
  clip_ids?: string[];
  [key: string]: unknown;
}

export interface TextAudioTimelineRow {
  id: string;
  label: string;
  trackId: string | null;
  clipId?: string;
  kind: 'track' | 'unassigned' | 'missing_track';
}

export interface CreativeEngineCapability {
  id: string;
  label: string;
  previewAvailable: boolean;
  renderAvailable: boolean;
  motionExportAvailable: boolean;
  maxMotionElements: number;
}

export interface CreativeCostProfileEntry {
  id: string;
  label: string;
  previewShortSidePx: number;
}

export interface CreativePack {
  pack_id: string;
  direction_id: string;
  title: string;
  summary: string;
  elements?: Array<{ kind: string; label: string; note: string }>;
}

export interface CreativeDemo {
  demo_id: string;
  pack_id: string;
  title: string;
  summary: string;
  duration_us: number;
  synthetic: boolean;
}

export interface CreativeCatalogPayload {
  catalog: {
    source?: string;
    directions?: Array<{ direction_id: string; title: string; summary: string }>;
    packs?: CreativePack[];
    demos?: CreativeDemo[];
  } | null;
  costProfiles: CreativeCostProfileEntry[];
  engines: CreativeEngineCapability[];
  proposalsAvailable: boolean;
  proposalsNotice: string;
}

export interface TextAudioStatePayload {
  compositionId: string;
  projectId: string;
  revision: number;
  renderEngine: string;
  textAudio: TextAudioStudio;
  projection: ScriptTimelineProjection;
  diagnostics: TextAudioDiagnostic[];
  creativeCatalog: CreativeCatalogPayload;
  timelineRows: TextAudioTimelineRow[];
}

export interface TextAudioResponse {
  composition?: Composition;
  textAudioState?: TextAudioStatePayload;
  selectedPassageId?: string;
  deletedClipIds?: string[];
}

export interface CapcutCaptionStatus {
  available: boolean;
  linkedDraftId: string | null;
  linkedCapcutTitle: string | null;
  notice: string;
  textClipCount: number;
  segments: Array<{
    clipId: string;
    text: string;
    startSeconds: number;
    durationSeconds: number;
  }>;
}

/**
 * `TextAudioEdit` — enum interne de `text_audio.rs`
 * (`#[serde(tag = "action", rename_all = "snake_case")]`).
 */
export type TextAudioEdit =
  | { action: 'set_script'; text: string }
  | { action: 'set_voiceover_script'; clip_id: string; text: string }
  | { action: 'set_passage_source_track'; track_id?: string | null }
  | { action: 'set_script_timeline_sync'; enabled: boolean }
  | {
      action: 'generate_clips_from_manual_script';
      track_id?: string | null;
      start_us?: number | null;
      replace_existing?: boolean | null;
    }
  | { action: 'clear_text_track'; track_id?: string | null }
  | { action: 'reconcile_script_live'; text: string; auto_ripple?: boolean | null }
  | { action: 'add_text_clip'; clip: TextClip; treatment?: TextTreatment | null }
  | { action: 'update_text_clip'; clip: TextClip }
  | { action: 'remove_text_clip'; clip_id: string }
  | { action: 'set_creative_direction'; direction: CreativeDirection }
  | { action: 'upsert_passage'; passage: ScriptPassage }
  | { action: 'delete_passage'; passage_id: string }
  | { action: 'set_review_state'; passage_id: string; state: PassageReviewState }
  | { action: 'set_treatment'; treatment: TextTreatment }
  | { action: 'remove_treatment'; clip_id: string }
  | { action: 'set_decoration'; decoration: TextDecoration }
  | { action: 'remove_decoration'; decoration_id: string }
  | { action: 'set_animation'; animation: TextAnimation }
  | { action: 'set_animations'; animations: TextAnimation[] }
  | { action: 'remove_animation'; animation_id: string }
  | { action: 'add_review'; record: ReviewRecord }
  | { action: 'resolve_issue'; review_id: string; issue_id: string; resolved: boolean };

export type TextAudioLeftTab = 'script' | 'text' | 'captions' | 'skills' | 'library';
