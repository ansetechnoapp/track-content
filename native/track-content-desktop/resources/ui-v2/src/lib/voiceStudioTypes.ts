/**
 * Contrats TypeScript partagés du Voice Studio 0 € (Lot V2).
 * Déportés hors de `voiceStudio.svelte.ts` pour respecter les plafonds de modularité.
 */

export interface VoiceStudioStatus {
  available: boolean;
  edgeAvailable: boolean;
  geminiKeyConfigured: boolean;
  geminiKeySource: 'keyring' | 'env_process' | 'env_user' | 'none';
  geminiKeyMaskedHint?: string | null;
  dailyGeminiRequests: number;
  activeChannelVoiceId?: string | null;
  activeChannelId?: string | null;
  channelVoicePrimary?: ChannelVoicePreset[];
  channelVoiceFallback?: ChannelVoicePreset | null;
  channelVoiceMaxPrimary?: number;
  notice: string;
  recentSessions?: VoiceSessionSummary[];
  recentBatches?: VoiceBatchSummary[];
  storageStats?: VoiceStorageStats | null;
  retentionPolicy?: VoiceRetentionPolicy | null;
}

/** Recette vocale d'une niche : Top Gemini (`primary`, rang 1..5) ou secours Edge. */
export interface ChannelVoicePreset {
  presetId: string;
  channelId: string;
  role: 'primary' | 'fallback';
  rank: number;
  label: string;
  provider: 'gemini' | 'edge_tts';
  model: string;
  mode: 'solo' | 'duo';
  voiceId: string;
  secondaryVoiceId?: string | null;
  defaultStyle: string;
  masteringProfile: VoiceMasteringProfile;
  trimSilencesMs: number;
  edgeProfile?: 'standard' | 'narratif' | 'dynamique' | null;
  edgeRatePercent?: number | null;
  sourceSessionId?: string | null;
  notes: string;
}

export interface ChannelVoiceRoster {
  channelId: string;
  channelVoicePrimary: ChannelVoicePreset[];
  channelVoiceFallback?: ChannelVoicePreset | null;
  channelVoiceMaxPrimary: number;
}

export interface EdgeVoiceItem {
  id: string;
  label: string;
  language: string;
  gender: string;
}

export interface GeminiStudioVoice {
  id: string;
  name: string;
  gender: string;
  tone: string;
  recommendedFor: string;
  defaultTag: string;
}

export interface VoiceProfile {
  profileId: string;
  accountId: string;
  channelId: string;
  provider: string;
  voiceId: string;
  displayName: string;
  mode: string;
  baseVoice?: string | null;
  designPrompt?: string | null;
  defaultStyle?: string | null;
  samplePath?: string | null;
  isChannelDefault: boolean;
}

export interface StylePreset {
  label: string;
  prompt: string;
}

export type VoiceMasteringProfile =
  | 'documentary_warm'
  | 'podcast_close'
  | 'clean_broadcast'
  | 'raw';

export interface VoiceOralAudit {
  score: number;
  longSentenceCount: number;
  inlineTagCount: number;
  strippedIncompatibleTags: number;
  styleDriftRisk: boolean;
  warnings: string[];
}

export type VoiceReviewStatus = 'inbox' | 'shortlist' | 'approved' | 'rejected';
export type VoiceReviewFilter = 'active' | VoiceReviewStatus;

export interface VoiceSessionSummary {
  sessionId: string;
  projectId: string;
  compositionId: string;
  provider: string;
  model: string;
  voiceId: string;
  mode?: 'solo' | 'duo' | string;
  secondaryVoiceId?: string | null;
  masteringProfile?: VoiceMasteringProfile | string | null;
  style?: string | null;
  status: string;
  totalChunks: number;
  completedChunks: number;
  outputWavPath?: string | null;
  outputFileExists?: boolean;
  durationSec?: number | null;
  measuredLufs?: number | null;
  truePeakDb?: number | null;
  lastError?: string | null;
  createdAtMs?: number;
  updatedAtMs?: number;
  batchId?: string | null;
  purpose?: string;
  pinned?: boolean;
  insertedCount?: number;
  fingerprint?: string | null;
  displayLabel?: string | null;
  sourceText?: string | null;
  reviewStatus?: VoiceReviewStatus;
  reviewNote?: string;
}

export interface VoiceBatchSummary {
  batchId: string;
  projectId: string;
  compositionId: string;
  provider: string;
  model: string;
  purpose: string;
  status: string;
  totalItems: number;
  completedItems: number;
  failedItems: number;
  pacingMs: number;
  concurrency: number;
  createdAtMs: number;
  updatedAtMs: number;
}

export interface VoiceGenerationPlan {
  provider: string;
  model: string;
  purpose: string;
  mode: string;
  voiceCount: number;
  charCount: number;
  wordCount: number;
  estimatedDurationSec: number;
  chunkTargetChars: number;
  chunksPerVoice: number;
  totalRequests: number;
  concurrency: number;
  pacingMs: number;
  estimatedWaitSec: number;
  auditionTextTooLong: boolean;
  warnings: string[];
  oralAudit?: VoiceOralAudit;
}

export interface VoiceBatchGenerationParams extends Record<string, unknown> {
  projectId: string;
  compositionId?: string;
  provider: 'edge_tts' | 'gemini';
  model?: string;
  mode: 'solo' | 'duo';
  purpose: 'audition' | 'full_narration' | 'segment';
  voiceIds: string[];
  secondaryVoiceId?: string;
  text: string;
  style?: string;
  edgeProfile?: 'standard' | 'narratif' | 'dynamique';
  edgeRatePercent?: number;
  trimSilencesMs: number;
  normalizeLufs: boolean;
  skipDuplicates: boolean;
  userAuthorization: string;
  masteringProfile: VoiceMasteringProfile;
}

export interface VoiceRetentionPolicy {
  accountId: string;
  mode: 'manual' | 'auto' | string;
  retentionDays: number;
  maxTakesPerProject: number;
  protectPinned: boolean;
  protectInserted: boolean;
  lastAutoCleanupMs: number;
  updatedAtMs: number;
}

export interface VoiceStorageStats {
  totalSessions: number;
  completedSessions: number;
  pinnedSessions: number;
  insertedSessions: number;
  uninsertedSessions: number;
  totalDiskBytes: number;
  previewCacheBytes: number;
}

export interface VoiceCleanupReport {
  dryRun: boolean;
  policy: VoiceRetentionPolicy;
  statsBefore: VoiceStorageStats;
  eligibleSessionIds: string[];
  deletedSessionIds: string[];
  skippedActiveIds: string[];
  estimatedReclaimBytes: number;
  reclaimedBytes: number;
  orphanDirsCleaned: number;
}

export interface VoiceSamplePreview {
  cached: boolean;
  wavPath: string;
  durationSec?: number | null;
  provider: string;
  voiceId: string;
}

export interface VoiceBatchAccepted {
  accepted?: boolean;
  batchId?: string;
  plan?: VoiceGenerationPlan;
  queuedSessionIds?: string[];
  reusedSessionIds?: string[];
  totalItems?: number;
}

export const ACTIVE_SESSION_STATUSES: readonly string[] = ['queued', 'running'];
export const RESUMEABLE_SESSION_STATUSES: readonly string[] = ['paused_quota', 'interrupted'];
