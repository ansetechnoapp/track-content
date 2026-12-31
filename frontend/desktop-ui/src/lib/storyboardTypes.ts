export type StoryboardDistance = 'film' | 'act' | 'plan';
export type StoryboardScopeKind = 'film' | 'act' | 'selection' | 'plan' | 'region' | 'words';
export type StoryboardCommentKind = 'note' | 'correct' | 'redo';
export type StoryboardPauseMode = 'off' | 'hook_only' | 'full_board';

export interface StoryboardTimingCue {
  offsetMs: number;
  action: string;
  element: string;
}

export interface StoryboardKeyframeSpec {
  index: number;
  timeOffsetMs: number;
  label: string;
  caption: string;
  imagePath: string;
  sourceKind: 'still' | 'video_frame' | 'live_scene_still' | 'intention_card' | string;
  overlayNote: string;
}

export interface StoryboardVideoOverlaySpec {
  sourceRole: 'a_roll' | 'b_roll' | string;
  videoPath: string;
  sampleTimeSec: number;
  cropOrZoom: string;
  overlayText: string;
  overlayGraphic: string;
  worldOrGrade: string;
  subjectMaskEffect: string;
}

export interface StoryboardPlanView {
  planId: string;
  sequence: number;
  actId: string;
  actLabel: string;
  passageIds: string[];
  startUs: number;
  endUs: number;
  durationUs: number;
  title: string;
  narrationExcerpt: string;
  formatId: string;
  targetMedium: string;
  intent: string;
  focus: string;
  onScreenText: string;
  motionNote: string;
  transitionOut: string;
  soundCue: string;
  hesitationNote: string;
  isWorkingCard: boolean;
  candidateId: string | null;
  mediaPath: string | null;
  mediaSha256: string | null;
  rightsDeclared: boolean;
  previewImagePath: string | null;
  timingCues: StoryboardTimingCue[];
  keyframes: StoryboardKeyframeSpec[];
  videoOverlay: StoryboardVideoOverlaySpec | null;
  fingerprint: string;
  approvalStatus: 'unreviewed' | 'agent_audited' | 'hesitant' | 'needs_revision' | 'human_approved' | string;
  humanApproved: boolean;
  humanOpened: boolean;
  openCommentCount: number;
  warningCodes: string[];
}

export interface StoryboardActSummary {
  actId: string;
  actLabel: string;
  planCount: number;
  approvedCount: number;
  unopenedCount: number;
  hesitantCount: number;
  issueCount: number;
  startUs: number;
  endUs: number;
  fullyApproved: boolean;
}

export interface StoryboardAnchor {
  type: 'general' | 'point' | 'region';
  x?: number;
  y?: number;
  width?: number;
  height?: number;
}

export interface StoryboardWordRange {
  startChar?: number;
  endChar?: number;
  startUs?: number;
  endUs?: number;
  text: string;
}

export interface StoryboardCommentRecord {
  commentId: string;
  projectId: string;
  compositionId: string;
  scopeKind: StoryboardScopeKind;
  targetIds: string[];
  actId: string | null;
  planId: string | null;
  kind: StoryboardCommentKind;
  status: string;
  revision: number;
  body: string;
  anchor: StoryboardAnchor | null;
  wordRange: StoryboardWordRange | null;
  claimedBy: string | null;
  leaseExpiresAtMs: number | null;
  agentExplanation: string | null;
  beforeFingerprint: string | null;
  afterFingerprint: string | null;
  createdAtMs: number;
  updatedAtMs: number;
}

export interface StoryboardDiagnostic {
  code: string;
  severity: string;
  message: string;
  planIds: string[];
}

export interface StoryboardCheckReport {
  passed: boolean;
  readyForProduction: boolean;
  pauseRequired: boolean;
  workingCardCount: number;
  missingLicenseCount: number;
  unapprovedCount: number;
  hesitantCount: number;
  errors: StoryboardDiagnostic[];
  warnings: StoryboardDiagnostic[];
}

export interface StoryboardBoardState {
  schemaVersion: number;
  projectId: string;
  compositionId: string;
  aspectRatio: string;
  totalDurationUs: number;
  unifiedShortMode: boolean;
  pauseAfterStoryboard: boolean;
  storyboardPauseMode?: StoryboardPauseMode;
  plans: StoryboardPlanView[];
  acts: StoryboardActSummary[];
  comments: StoryboardCommentRecord[];
  attentionPlanIds: string[];
  diffSinceVisitCount: number;
  driftCount: number;
  check: StoryboardCheckReport;
}

export interface StoryboardDiffItem {
  planId: string;
  sequence: number;
  title: string;
  beforeFingerprint: string;
  afterFingerprint: string;
  beforePreviewPath: string | null;
  afterPreviewPath: string | null;
  beforeSummary: string;
  afterSummary: string;
  relatedCommentBody: string | null;
  agentExplanation: string | null;
}

export interface StoryboardDriftItem {
  planId: string;
  sequence: number;
  kind: string;
  message: string;
  startUs: number;
  endUs: number;
}

export interface StoryboardAnimaticSlide {
  planId: string;
  sequence: number;
  actLabel: string;
  startUs: number;
  endUs: number;
  title: string;
  narrationExcerpt: string;
  imagePath: string;
  approvalStatus: string;
  modificationBadges: string[];
}

export interface StoryboardAnimaticPlan {
  projectId: string;
  compositionId: string;
  totalDurationUs: number;
  voiceAudioPath: string | null;
  voiceStartUs: number;
  slides: StoryboardAnimaticSlide[];
}

export interface StoryboardZipExportReport {
  ok?: boolean;
  cancelled?: boolean;
  projectId?: string;
  compositionId?: string;
  aspectRatio?: string;
  planFingerprintsHash?: string;
  totalPlans?: number;
  imageCount?: number;
  outputPath?: string;
  archiveSizeBytes?: number;
  sha256?: string;
}

export interface StoryboardZipPickOutputResult {
  ok?: boolean;
  cancelled?: boolean;
  outputPath?: string;
}

export interface StoryboardZipStartResult {
  ok?: boolean;
  started?: boolean;
  cancelled?: boolean;
  runId?: string;
  totalPlans?: number;
  outputPath?: string;
}

export interface StoryboardZipProgressPayload {
  projectId: string;
  runId: string;
  running: boolean;
  donePlans: number;
  totalPlans: number;
  message: string;
  outputPath?: string;
}

export interface StoryboardZipFinishedPayload {
  projectId: string;
  runId: string;
  running: boolean;
  ok: boolean;
  cancelled?: boolean;
  totalPlans?: number;
  imageCount?: number;
  outputPath?: string;
  archiveSizeBytes?: number;
  sha256?: string;
  error?: string | null;
}

export interface StoryboardZipStatusSnapshot {
  projectId: string;
  activeProjectId?: string | null;
  busyOtherProject?: boolean;
  runId: string;
  running: boolean;
  donePlans: number;
  totalPlans: number;
  message: string;
  outputPath: string | null;
  imageCount: number | null;
  archiveSizeBytes: number | null;
  error: string | null;
}
