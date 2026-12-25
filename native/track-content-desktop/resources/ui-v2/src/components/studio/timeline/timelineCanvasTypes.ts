export type CanvasTimelineClipKind =
  | 'video'
  | 'image'
  | 'audio'
  | 'voice'
  | 'music'
  | 'sfx'
  | 'text'
  | 'template'
  | 'proposal'
  | 'script'
  | 'visual';

export interface CanvasTimelineFade {
  inUs: number;
  outUs: number;
}

export interface CanvasTimelineKeyframe {
  id: string;
  timeUs: number;
  label?: string;
}

export interface CanvasTimelineEnvelopePoint {
  id: string;
  timeUs: number;
  value: number;
}

export interface CanvasTimelineClip {
  id: string;
  trackId: string;
  kind: CanvasTimelineClipKind;
  startUs: number;
  durationUs: number;
  label: string;
  sublabel?: string;
  badge?: string;
  colorToken?: string;
  selected?: boolean;
  locked?: boolean;
  muted?: boolean;
  disabled?: boolean;
  dashed?: boolean;
  candidate?: boolean;
  waveformPeaks?: number[];
  sourceInUs?: number;
  assetDurationUs?: number;
  waveformGain?: number;
  thumbUrl?: string;
  keyframes?: CanvasTimelineKeyframe[];
  fades?: CanvasTimelineFade;
  envelopePoints?: CanvasTimelineEnvelopePoint[];
  transitionInLabel?: string | null;
  transitionOutLabel?: string | null;
  ghost?: boolean;
  playbackRate?: number | null;
}

export interface CanvasTimelineMarker {
  id: string;
  kind: 'cue' | 'silence' | 'chapter' | 'lease' | 'work_area' | 'share_range';
  startUs: number;
  endUs?: number;
  label?: string;
  colorToken?: string;
}

export interface CanvasTimelineTrack {
  id: string;
  label: string;
  kind: 'video' | 'audio' | 'text' | 'template' | 'reference' | 'markers';
  heightPx: number;
  muted?: boolean;
  locked?: boolean;
  hidden?: boolean;
  colorToken?: string;
  clips: CanvasTimelineClip[];
  markers?: CanvasTimelineMarker[];
}

export type CanvasHitTargetKind =
  | 'clip_body'
  | 'trim_left'
  | 'trim_right'
  | 'fade_in'
  | 'fade_out'
  | 'keyframe'
  | 'envelope_point'
  | 'marker'
  | 'empty_track';

export interface CanvasHitTarget {
  kind: CanvasHitTargetKind;
  trackId: string;
  trackIndex: number;
  clipId?: string;
  markerId?: string;
  pointId?: string;
  timeUs: number;
}

export interface CanvasSelectionRect {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}
