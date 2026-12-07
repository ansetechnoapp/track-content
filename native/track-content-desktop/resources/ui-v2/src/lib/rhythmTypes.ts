export type RhythmToolChoice = 'broll' | 'recap' | 'sequencer';

export type BrollPacingStrategy =
  | { mode: 'voice_sync' }
  | { mode: 'cadence_us'; cadence_us: number }
  | { mode: 'fill_selection' };

export type VideoScalingMode = 'center_crop' | 'fit_blur_backdrop';
export type BrollUnderSupply = 'loop' | 'partial';

export interface BrollSource {
  asset: {
    asset_id: string;
    name: string;
    kind: string;
    path: string;
  };
  sceneChangeTimesUs: number[];
  warning: string | null;
}

export interface BrollPlan {
  targetTrackId: string;
  startUs: number;
  coverageEndUs: number;
  requestedDurationUs: number;
  coverageUs: number;
  clips: Array<{
    clip_id: string;
    asset_id: string;
    track_id: string;
    start_us: number;
    duration_us: number;
  }>;
  warnings: string[];
}

export type RecapStyle = 'flash_zapping' | 'filmstrip_slide' | 'grid_mosaic' | 'investigation_cards';
export type RecapPlacement = 'playhead' | 'composition_start';

export type SequencerLayout =
  | 'full_bleed'
  | 'detail_pair'
  | 'collage_three'
  | 'split_compare'
  | 'filmstrip'
  | 'annotated_card'
  | 'timeline_axis'
  | 'proof_stats'
  | 'reveal_cta';

