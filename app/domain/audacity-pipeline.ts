/**
 * Types du pipeline audio Audacity partagés entre l'interface et les services.
 * Données exclusivement sérialisables : aucun fichier, blob, objet Audacity,
 * timer ou référence de lecteur ne transite ici (règle Redux du projet).
 */

export type AudacityTake = {
  startSeconds: number;
  endSeconds: number;
  durationSeconds: number;
  trackId: string;
  trackName: string;
  sourceFingerprint?: string;
};

export type AudacityVariantReport = {
  profile: string;
  label: string;
  state: "processing" | "ready" | "failed";
  fileName: string;
  durationSeconds: number | null;
  durationDeltaMs: number | null;
  analysis: {
    before?: { maxVolumeDb: number | null; meanVolumeDb: number | null; clippingLikely?: boolean };
    after?: { maxVolumeDb: number | null; meanVolumeDb: number | null; clippingLikely?: boolean };
    saturationDetected?: boolean;
    humDetected?: boolean;
  } | null;
  engine: string;
  warnings: string[];
  fingerprint: string | null;
  reportFile: string;
};

export type AudacityTranscriptionReport = {
  state: "unavailable" | "incomplete" | "ready";
  segmentCount: number;
  cueCount: number;
  wordTimecodesComplete: boolean;
  wordTimecodesMonotonic: boolean;
  language: string;
  sourceFingerprint: string;
  engine: string;
  warnings: string[];
};

export type AudacityRunCapcutRecord = {
  status?: string;
  draftId?: string;
  projectPath?: string;
  variantProfile?: string;
  trackName?: string;
  textTrackName?: string;
  timelineCount?: number;
  appliedAt?: string;
  fingerprintBefore?: string;
};

export type AudioPipelineRun = {
  runId: string;
  projectId: string;
  takeId: string;
  state:
    | "idle"
    | "change-detected"
    | "exporting"
    | "analyzing"
    | "processing-variants"
    | "transcribing"
    | "awaiting-validation"
    | "approved"
    | "writing-capcut"
    | "verified"
    | "failed";
  startedAt: string;
  updatedAt: string;
  completedAt: string | null;
  selectedTrackName: string;
  take: AudacityTake;
  variants: AudacityVariantReport[];
  transcription: AudacityTranscriptionReport | null;
  capcut: AudacityRunCapcutRecord | null;
  error: string;
};

export type AudacityWatcherState = {
  watcherId: string;
  projectId: string;
  projectPath: string;
  title: string;
  appVersion: string;
  selectedTrackId: string;
  selectedTrackName: string;
  watcherEnabled: boolean;
  lastFingerprint: string;
  lastSeenAt: string;
  state: string;
  lastError: string;
  lastRunId: string;
  lastTakeId: string;
  updatedAt: string;
};

export type AudioPipelineStatus = {
  watcher: AudacityWatcherState | null;
  runs: AudioPipelineRun[];
  states: string[];
  concurrencyLimit: number;
};

export type AudacityProjectSummary = {
  projectPath: string;
  title: string;
  fileName: string;
  sizeBytes: number;
  modifiedAt: string;
  fingerprint: string;
};

export type AudacityProjectTrack = {
  trackId: string;
  name: string;
  kind: string;
  startSeconds: number;
  endSeconds: number;
};

export type AudacityLabelMark = {
  trackId: string;
  startSeconds: number;
  endSeconds: number;
  text: string;
};

export type AudacityClipInfo = {
  trackId: string;
  startSeconds: number;
  endSeconds: number;
  name: string;
};

export type AudacityProjectInfo = {
  projectPath: string;
  title: string;
  fingerprint: string;
  modifiedAt: string;
  sizeBytes: number;
  appVersion: string;
  tracks: AudacityProjectTrack[];
  labels: AudacityLabelMark[];
  clips: AudacityClipInfo[];
  open: boolean;
};

export type AudacityCapability = {
  appVersion: string;
  label: string;
  scriptPipeAvailable: boolean;
  audacityRunning: boolean;
  installed: boolean;
  capabilities: Record<string, boolean>;
  unsupported: string[];
};

export type AudacityHealth = {
  ready: boolean;
  service: string;
  installations: Array<{ appVersion: string; label: string; executable: string }>;
  running: boolean;
  scriptPipeAvailable: boolean;
  detectedVersion: string;
  adapters: AudacityCapability[];
  error?: string;
};

export type AudacityLinkPreflightRequest = {
  projectPath: string;
  title: string;
  fingerprint?: string;
  appVersion?: string;
};

export type AudacityLinkPreflight = {
  projectPath: string;
  title: string;
  fingerprint: string;
  appVersion: string;
  modifiedAt: string;
  sizeBytes: number;
  capabilities: AudacityCapability;
};

export type AudacityWatcher = AudacityWatcherState;

export type AudacityCapcutApplyResult = {
  runId: string;
  draftId: string;
  projectPath: string;
  variantProfile: string;
  trackName: string;
  textTrackName: string;
  timelineCount: number;
  audit: { ok: boolean; mirrorCount: number };
  idempotent: boolean;
};

export const AUDIO_PIPELINE_STATE_LABELS: Record<string, string> = {
  idle: "En veille",
  "change-detected": "Modification détectée",
  exporting: "Export de la prise",
  analyzing: "Analyse",
  "processing-variants": "Traitement des variantes",
  transcribing: "Transcription",
  "awaiting-validation": "Validation humaine requise",
  approved: "Validé",
  "writing-capcut": "Écriture CapCut",
  verified: "Vérifié",
  failed: "Échec",
};

export const AUDIO_PIPELINE_VARIANTS = [
  { key: "naturelle", label: "Naturelle", note: "Traitement modéré, priorité au timbre original." },
  { key: "claire", label: "Claire", note: "Présence et intelligibilité renforcées." },
  { key: "secours", label: "Secours", note: "Traitement plus fort, uniquement pour les prises difficiles." },
] as const;
