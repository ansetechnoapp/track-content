/**
 * Types de la Vue 5 — Atelier « Audio » (`audio_workshop`).
 *
 * Miroir strict de `src/editing_studio/text_audio.rs` (bus, traitements,
 * ancrages, ducking) et de `src/ui_bridge/studio_audio.rs` (état de l'atelier,
 * rendus audio du projet, monitoring). Les noms de champs JSON sont ceux du
 * pont.
 */

import type { AudioClip, Composition } from './types';

export type AudioLeftTab = 'sources' | 'audacity' | 'cues' | 'skills' | 'library' | 'voice';
export type AudioCompactPanel = 'sources' | 'preview' | 'mixer';
export type AudioSourceFilter = 'all' | 'voice' | 'music' | 'effects';
export type AudioSortOption = 'name' | 'duration' | 'type';
export type AudioBusId = 'voice' | 'music' | 'effects' | 'master';
export type AudioTrackKind = 'voiceover' | 'music' | 'effect';
/** Rangée logique de la timeline et de la console. */
export type AudioRowKind = 'voice' | 'music' | 'effects';
export type VoiceGeneratorProvider = 'edge_tts' | 'gemini';

export interface AudioBusGains {
  voice: number;
  music: number;
  effects: number;
  master: number;
}

export interface GainPoint {
  time_us: number;
  gain: number;
}

export type AudioAnchorKind = 'passage' | 'token' | 'time';

export interface AudioAnchor {
  kind: AudioAnchorKind;
  passage_id?: string | null;
  token_id?: string | null;
  event?: string | null;
  time_us?: number | null;
  offset_us: number;
}

export interface DuckingSettings {
  voice_clip_ids: string[];
  target_gain: number;
  attack_us: number;
  release_us: number;
}

export interface AudioTreatment {
  clip_id: string;
  envelope?: GainPoint[];
  anchor?: AudioAnchor | null;
  ducking?: DuckingSettings | null;
  muted?: boolean;
  solo?: boolean;
  locked?: boolean;
}

export interface VoiceoverGenerationMetadata {
  status: 'candidate' | 'validated';
  provider: 'edge_tts' | 'gemini';
  source_text: string;
  voice: string;
  language?: string;
  take: number;
  generation_id: string;
  settings?: Record<string, unknown>;
}

/** `AudioClip` du pont avec sa métadonnée de prise éventuelle. */
export interface AudioClipFull extends AudioClip {
  kind: AudioTrackKind;
  voiceover_generation?: VoiceoverGenerationMetadata | null;
}

export interface AudioPassageSummary {
  passageId: string;
  text: string;
  startUs: number;
  endUs: number;
  reviewState: string;
  linkedClipIds: string[];
  tokens: Array<{ tokenId: string; text: string; startUs: number; endUs: number }>;
}

export interface AudioMonitorState {
  mono: boolean;
  dim: boolean;
  listenLevel: number;
  listenMuted: boolean;
  meterAvailable: boolean;
  notice?: string;
}

export interface AudioRowFlags {
  muted: boolean;
  solo: boolean;
  locked: boolean;
  clipCount: number;
}

export interface AudioDuckingSummary {
  targetGain: number;
  attackUs: number;
  releaseUs: number;
  music: boolean;
  effects: boolean;
  voiceClipCount: number;
}

export interface ProjectAudioVoice {
  speakerNumber: number;
  speakerLabel: string;
  voiceKey: string;
  voiceId: string;
  voiceLabel: string;
  profile: string;
}

export interface ProjectAudioResult {
  requestId: string;
  purpose: string;
  engine: string;
  title: string;
  spokenText: string;
  audio: {
    path: string;
    mimeType: string;
    byteCount: number;
    durationSeconds: number;
    sha256: string;
  };
  localPath?: string;
  turnCount: number;
  voices: ProjectAudioVoice[];
  createdAt: string;
  reviewStatus?: string | null;
  reviewCompositionId?: string | null;
  wordTimingStatus?: string;
}

export interface AudioStatePayload {
  projectId: string;
  compositionId: string;
  revision: number;
  buses: AudioBusGains;
  treatments: AudioTreatment[];
  passages: AudioPassageSummary[];
  monitor: AudioMonitorState;
  ducking: AudioDuckingSummary;
  rowFlags: Record<'voice' | 'music' | 'effects', AudioRowFlags>;
  projectResults: ProjectAudioResult[];
  projectResultsError: string | null;
  voice: {
    available: boolean;
    edgeAvailable?: boolean;
    geminiKeyConfigured?: boolean;
    geminiKeySource?: 'keyring' | 'env_process' | 'env_user' | 'none';
    geminiKeyMaskedHint?: string | null;
    dailyGeminiRequests?: number;
    activeChannelVoiceId?: string | null;
    notice: string;
  };
  audacity: { available: boolean; notice: string };
  meter: { available: boolean; notice: string };
}

export interface AudioStateResponse {
  composition?: Composition;
  audioState?: AudioStatePayload;
}

/** Run Audacity renvoyé par le registre de scripts agents. */
export interface AudacityRunSummary {
  runId?: string;
  scriptId?: string;
  status?: string;
  startedAt?: string;
  completedAt?: string;
  error?: string | null;
}

/** `studio.audio.audacity.status` — liaison persistée + historique des runs. */
export interface AudacityStatus {
  available: boolean;
  projectId: string;
  projectTitle: string;
  linkedPath: string | null;
  linkedTitle: string | null;
  linkedVersion: string | null;
  linkedTrackId: string | null;
  linkedTrackName: string | null;
  linkedFingerprint: string | null;
  runs: AudacityRunSummary[];
}

/** `studio.audio.audacity.validate` — validation locale du fichier `.aup3`. */
export interface AudacityValidation {
  valid: boolean;
  projectPath: string;
  fileTitle: string;
  projectTitle: string;
  error: string | null;
}

/** `studio.audio.audacity.plan` — projection sans exécution. */
export interface AudacityPlanResponse {
  scriptId: string;
  inputs: Record<string, string>;
  plan: unknown;
}

/** `studio.audio.audacity.run` — exécution acceptée, suivie en tâche de fond. */
export interface AudacityRunStarted {
  accepted: boolean;
  runId: string;
  run: AudacityRunSummary;
  requiresApproval: boolean;
}

/** Événement `studio.audio.audacity.changed` / `.error`. */
export interface AudacityRunEvent {
  projectId: string;
  runId?: string;
  terminal?: boolean;
  run?: AudacityRunSummary;
  error?: string;
}

export interface AudioMeterSnapshot {
  available: boolean;
  momentaryLufs?: number | null;
  shortTermLufs?: number | null;
  integratedLufs?: number | null;
  loudnessRangeLu?: number | null;
  truePeakDbtp?: number | null;
  phaseCorrelation?: number | null;
  voice?: { peakLeft: number; peakRight: number; rms: number };
  music?: { peakLeft: number; peakRight: number; rms: number };
  effects?: { peakLeft: number; peakRight: number; rms: number };
  master?: { peakLeft: number; peakRight: number; rms: number };
}

export interface SilenceRange {
  startUs: number;
  endUs: number;
  durationUs?: number;
}

export interface SilenceJobSnapshot {
  jobId: string;
  projectId: string;
  compositionId: string;
  clipId: string;
  status: string;
  thresholdDb: number;
  minimumSilenceSeconds: number;
  edgePaddingSeconds: number;
  ranges: SilenceRange[];
  totalRemovedUs: number;
  selectedRemovedUs: number;
  blockers?: string[];
  fullClipRemovalRequiresConfirmation: boolean;
  error: string | null;
}

export interface LoudnessTargetPreset {
  id: 'youtube' | 'podcast' | 'ebu_r128';
  label: string;
  targetLufs: number;
  maxTruePeak: number;
}

export interface DuckPreset {
  id: 'discrete' | 'standard' | 'strong';
  label: string;
  gain: number;
}
