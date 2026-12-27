/** Contrats TypeScript alignés sur `src/ui_bridge/protocol.rs`, `handlers.rs`, `studio_data.rs`, `studio_lot1a.rs` et `workspace_data.rs`. */

export type ScreenId =
  | 'editing_studio'
  | 'home'
  | 'planner_canvas'
  | 'governance'
  | 'skills_hub'
  | 'agent_scripts'
  | 'production'
  | 'settings'
  | 'browser'
  | 'motion'
  | 'projects'
  | 'import';

export type DockSide = 'right' | 'bottom';
export type Appearance = 'dark' | 'light' | 'auto';
export type Density = 'standard' | 'compact';

export type ActivityBarPosition = 'bottom' | 'side' | 'top' | 'hidden';
export type ActivityDrawerId = 'studio' | 'projects' | 'agents' | 'workspaces' | 'activity';

export interface ActivityBarState {
  position: ActivityBarPosition;
  activeDrawer: ActivityDrawerId;
  hiddenDrawers: ActivityDrawerId[];
  showBadges: boolean;
}

export interface ProjectRow {
  folder_id: string;
  project_id: string;
  title: string;
  draft_id: string | null;
  archived: boolean;
  link_status: string;
  observed_capcut_title: string | null;
  link_issue: string | null;
}

export interface LayoutState {
  panelVisible: boolean;
  panelDock: DockSide;
  panelExpanded: boolean;
  panelWidth: number;
  panelHeight: number;
  activityBar?: ActivityBarState;
}

export interface ActiveProject {
  projectId: string;
  folderId: string;
  title: string;
  draftId: string;
}

export type WorkspaceAutonomyMode = 'autopilot' | 'guided' | 'review_all';

export interface WorkspaceCollaborationPreferences {
  autonomyMode: WorkspaceAutonomyMode;
  preferredLanguage: string;
  decisionStyle: 'concise' | 'detailed';
  autoOpenReviewTimecode: boolean;
  agentDirectives: string[];
}

export interface ChannelDna {
  editorialPromise: string;
  targetAudience: string;
  targetDurationSec: number;
  targetCutIntervalSec: number;
  targetLufs: number;
  defaultWorldId: string | null;
  defaultRecipeId: string | null;
  toneKeywords: string[];
  avoidRules: string[];
  preferredSkills: string[];
  referenceNotes: string;
}

export interface WorkspaceAccountSummary {
  accountId: string;
  handle: string;
  displayName: string;
  email: string;
  avatarColor: string;
  collabPreferences: WorkspaceCollaborationPreferences;
  hasPin: boolean;
  isDefault: boolean;
}

export type WorkspacePlatform = 'youtube' | 'tiktok';
export type NicheLinkRole = 'core' | 'adjacent' | 'experiment';

export interface ChannelNicheBinding {
  nicheId: string;
  nicheSlug: string;
  nicheName: string;
  nicheTopic: string;
  accentColor: string;
  role: NicheLinkRole;
  sharePct: number;
  isPrimary: boolean;
  position: number;
  notes: string;
  projectCount: number;
}

export interface ChannelParentBinding {
  channelId: string;
  channelSlug: string;
  channelName: string;
  platform: WorkspacePlatform;
  cefSessionId: string | null;
  externalChannelId: string | null;
  externalHandle: string | null;
  role: NicheLinkRole;
  sharePct: number;
  isPrimary: boolean;
}

export interface ChannelNicheLinkRecord {
  channelId: string;
  nicheId: string;
  accountId: string;
  role: NicheLinkRole;
  sharePct: number;
  isPrimary: boolean;
  position: number;
  notes: string;
  linkedAtMs: number;
}

export interface WorkspaceChannelSummary {
  channelId: string;
  accountId: string;
  slug: string;
  name: string;
  nicheTopic: string;
  language: string;
  targetFormat: string;
  description: string;
  accentColor: string;
  dna: ChannelDna;
  isDefault: boolean;
  archived: boolean;
  projectCount: number;
  platform: WorkspacePlatform;
  /** Session du navigateur reliée à la chaîne ; jamais remplacée par la session principale. */
  cefSessionId: string | null;
  externalChannelId: string | null;
  externalHandle: string | null;
  linkedNiches?: ChannelNicheBinding[];
  parentChannels?: ChannelParentBinding[];
}

export interface WorkspaceBootstrapSummary {
  activeAccount: WorkspaceAccountSummary;
  activeChannel: WorkspaceChannelSummary;
  accounts: WorkspaceAccountSummary[];
  channels: WorkspaceChannelSummary[];
  projectChannelMap: Record<
    string,
    { channelId: string; accountId: string; role: 'production' | 'benchmark' }
  >;
  channelNicheLinks?: ChannelNicheLinkRecord[];
  locked: boolean;
  accountCount: number;
  channelCount: number;
  projectCount: number;
}

export type SettingsDashboardTab =
  | 'overview'
  | 'connections'
  | 'google_drive'
  | 'appearance'
  | 'system';

export interface DriveScopeConfig {
  export_editing_context: boolean;
  export_contact_sheet: boolean;
  include_documents: boolean;
  generate_gemini_index: boolean;
  include_media_images?: boolean;
  include_media_video?: boolean;
  include_media_audio?: boolean;
  max_media_file_mb?: number;
}

export interface DriveConfig {
  backend: string;
  fallback_to_desktop: boolean;
  auto_sync_enabled: boolean;
  auto_sync_interval_secs: number;
  desktop_root_path: string;
  api_v3_client_id: string;
  api_v3_root_folder_id: string;
  api_v3_convert_google_docs: boolean;
  default_direction?: string;
  scope: DriveScopeConfig;
}

export interface DriveDetection {
  drive_desktop_installed: boolean;
  drive_desktop_running?: boolean;
  detected_mounts?: string[];
  suggested_root?: string | null;
  configured_root_accessible: boolean;
  api_v3_token_present: boolean;
  api_v3_client_secret_present?: boolean;
  summary: string;
}

export interface GeminiProposalItem {
  file_name: string;
  relative_path: string;
  title: string;
  summary: string;
  already_imported: boolean;
  imported_composition_name?: string | null;
  track_count?: number;
  clip_count?: number;
  duration_ms?: number;
}

export interface RenderStatus {
  projectId: string;
  runId: string;
  running: boolean;
  progress: number;
  message: string;
  error: string | null;
  cancelRequested: boolean;
  completedFileName: string | null;
  completedVersionId: string | null;
}

export type StudioViewOverrides = Record<string, Record<string, boolean>>;

export type ReferenceMediaOrigin =
  | 'project_references'
  | 'composition_assets'
  | 'niche_youtube_references';

export interface ReferenceMediaCandidate {
  id: string;
  label: string;
  path: string;
  sha256?: string;
  durationUs: number;
  width: number;
  height: number;
  fpsNum: number;
  fpsDen: number;
  origin: ReferenceMediaOrigin;
  sourceType?: 'local' | 'youtube';
  youtubeVideoId?: string;
  embedUrl?: string;
  thumbnailUrl?: string;
  creatorTitle?: string;
  referenceTier?: string;
  outlierRatio?: number;
  publishedAtMs?: number;
  recommendedRank?: number | null;
}

export interface ComparisonShareReceipt {
  folder: string;
  manifestPath: string;
  summaryPath: string;
  clipboardText: string;
  targetLabel: string;
  extraFramePaths: Array<{ label: string; path: string }>;
}

export interface BootstrapData {
  app: {
    name: string;
    version: string;
    uiMode: string;
    dataDir: string;
    bridgePort?: number;
  };
  navigation: {
    activeScreen: string;
    activeStudioView: string;
  };
  layout: LayoutState;
  studioViewOverrides?: StudioViewOverrides;
  renderStatus?: RenderStatus;
  activeProject: ActiveProject;
  projects: {
    active: ProjectRow[];
    archived: ProjectRow[];
  };
  workspace: WorkspaceBootstrapSummary;
  settings: {
    appearance: Appearance;
    density: Density;
    browserRestoreTabs: boolean;
  };
  drive: {
    config: DriveConfig;
    detection: DriveDetection;
    projectState: unknown;
  };
}

export interface HomeProjectContext {
  projectKind: 'fixture' | 'active' | 'registry_only' | 'none';
  hasBusinessData: boolean;
  projectId: string;
  title: string;
  folderId: string;
  draftId?: string | null;
}

export interface HomePlanTask {
  task_id: string;
  title: string;
  status: string;
  worker_id?: string | null;
  depends_on?: string[];
  last_error?: string | null;
}

export interface HomeDashboardPlan {
  runId: string;
  title: string;
  recipe: string;
  status: string;
  total: number;
  completed: number;
  running: number;
  awaitingReview: number;
  needsAttention: number;
  waiting: number;
  tasks: HomePlanTask[];
}

export interface HomePlanSummary {
  run_id: string;
  project_id?: string | null;
  title: string;
  recipe: string;
  status: string;
  created_at_ms?: number;
  updated_at_ms?: number;
}

export interface HomeOperationDetail {
  operation_id: string;
  tool_id: string;
  status: string;
  updated_at?: string;
  created_at_ms?: number;
  summary?: string;
  draft_id?: string | null;
  duration_ms?: number | null;
  error?: string | null;
  inputs?: unknown;
  settings?: unknown;
  outputs?: unknown;
}

export interface HomeArtifactDetail {
  artifact_id: string;
  label?: string;
  kind?: string;
  path?: string;
  mime_type?: string | null;
  tool_id?: string | null;
  storage_ref?: string | null;
  sha256?: string | null;
  prompt?: string | null;
  created_at_ms?: number;
}

export interface HomeScriptRun {
  runId?: string;
  scriptId?: string;
  status?: string;
  startedAt?: string;
  completedAt?: string;
  error?: string;
  logs?: string[];
  steps?: unknown[];
  outputs?: unknown;
}

export interface HomeIssueItem {
  kind: string;
  id: string;
  label: string;
  status: string;
}

export interface SitesProviderInfo {
  id: string;
  label: string;
  supportsApiKey: boolean;
  apiKeySaved: boolean;
  supportsSearch: boolean;
}

export interface SitesJobEntry {
  job_id: string;
  project_id: string;
  provider_id: string;
  action: string;
  status: string;
  message?: string | null;
  error?: string | null;
  progress?: number | null;
  result?: unknown;
  created_at_ms?: number;
  updated_at_ms?: number;
}

export interface SitesFavoriteItem {
  title: string;
  url: string;
}

export interface HomeSitesState {
  projectId: string;
  providers: SitesProviderInfo[];
  jobs: SitesJobEntry[];
  bookmarks?: {
    siteContent?: SitesFavoriteItem[];
    syncState?: string;
    error?: string | null;
    totalCount?: number;
  };
}

export type HomeHistorySource = 'plan' | 'script' | 'operation' | 'artifact';

export interface HomeUnifiedHistoryRow {
  source: HomeHistorySource;
  key: string;
  recordId: string;
  title: string;
  detail: string;
  status: string;
  timestampMs: number;
  raw: unknown;
}

export interface HomeStudioSnapshot {
  compositionCount: number;
  timelineClipCount: number;
  visualClipCount: number;
  audioClipCount: number;
  textClipCount: number;
  owningChannelId: string | null;
  owningChannelName: string | null;
}

export interface HomeSummary {
  projectId: string;
  projectContext?: HomeProjectContext;
  studioSnapshot?: HomeStudioSnapshot | null;
  counts: {
    operationsTotal: number;
    artifactsTotal: number;
    scriptsTotal: number;
    activeScripts: number;
    unresolvedIssues: number;
    recentPlansTotal?: number;
  };
  dashboardPlan?: HomeDashboardPlan | null;
  planRuns?: HomePlanSummary[];
  recentPlanRuns?: HomePlanSummary[];
  operations: HomeOperationDetail[];
  artifacts: HomeArtifactDetail[];
  scriptRuns: HomeScriptRun[];
  scriptBridgeAvailable?: boolean;
  issues: HomeIssueItem[];
}

export interface DossierSummary {
  folderId: string;
  title: string;
  contentType: string;
}

export interface DossierPromptFile {
  fileName: string;
  title: string;
  content: string;
  isScene: boolean;
}

export interface DossierView {
  project: DossierSummary;
  documents: Record<string, string>;
  prompts: DossierPromptFile[];
  revisionsCount: number;
  usersSha256: string;
}

export interface SystemDiagnostics {
  bridgePort: number;
  bridgeUrl: string;
  wsUrl: string;
  dataDir: string;
  projectRoot: string;
  mediaRoot: string;
  templatesHub: string;
  pid: number;
}

export type ToastKind = 'info' | 'success' | 'warning' | 'error';

export type BrowserSurfaceKind = 'navigator';

export interface BrowserSession {
  id: string;
  name: string;
}

export interface BrowserPage {
  id: number;
  url: string;
  title: string;
  sessionId: string;
  subtitle: string;
  discarded: boolean;
  detached: boolean;
  faviconKey: string | null;
}

export interface BrowserViewportRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface BrowserBookmarkItem {
  id: string;
  title: string;
  url: string;
  folder?: string;
}

export interface BrowserExtensionItem {
  id: string;
  name: string;
  version: string;
  source: 'webstore' | 'local_dir' | 'local_crx';
  enabled: boolean;
  loaded: boolean;
}

export interface BrowserExtensionsState {
  items: BrowserExtensionItem[];
  pendingRestart: boolean;
  busy: boolean;
  lastError: string | null;
}

export interface BrowserSnapshot {
  surface: BrowserSurfaceKind;
  railCollapsed: boolean;
  dockOverlayOpen: boolean;
  principalView: boolean;
  tabsLocked: boolean;
  activeSessionId: string | null;
  catalogNeedsRetry: boolean;
  catalogBusy: boolean;
  catalogWriteBlocked: boolean;
  sessions: BrowserSession[];
  pages: BrowserPage[];
  activePageId: number | null;
  flow: {
    active: boolean;
    controlled: boolean;
    nativeNavigationReady: boolean;
    navigationReady: boolean;
    navigationLocked: boolean;
    controlsReady: boolean;
    /** Le passage en mode capture est demandé, le sélecteur n’est pas encore prêt. */
    captureArming: boolean;
    picking: boolean;
    selectedCount: number;
    downloadRetryAvailable: boolean;
    presentationPhase: 'hidden' | 'preparing' | 'visible' | 'error';
    presentationError: string | null;
    closingTimedOut: boolean;
    lastError: string | null;
    status: string;
    controllerNotice: string | null;
    controllerError: string | null;
    targetProject: {
      projectId: string;
      title: string;
      importBlockReason: string | null;
    } | null;
    projectWarning: string | null;
    importBlockReason: string | null;
    pendingImport: { projectId: string; operationId: string } | null;
    importReport: { operation_id: string; saved_count: number; failed_count: number } | null;
  };
  bookmarks: {
    state: string;
    lastError: string | null;
    retryAvailable: boolean;
    migrationState: string;
    migrationTransferred: number;
    migrationTotal: number;
    migrationError: string | null;
    items?: BrowserBookmarkItem[];
  };
  extensions?: BrowserExtensionsState;
  footerErrors: {
    messages: Array<{ source: string; key: string; message: string }>;
    showRetryBrowser: boolean;
  };
  /** Compteurs croissants : relire l’état ne consomme jamais une demande. */
  signals: {
    projectSelector: number;
    mediaImported: number;
    importedProjectId: string;
  };
}

export type PopoverKind =
  | 'app-menu'
  | 'section-selector'
  | 'create-menu'
  | 'studio-views'
  | 'drive'
  | 'context'
  | 'work-panel-add'
  | 'new-tab'
  | 'messages'
  | 'proj-kebab'
  | 'activity-bar-menu'
  | 'activity-bar-overflow'
  | 'workspace-switcher';

export interface PopoverState {
  kind: PopoverKind;
  left: number;
  right: number;
  top: number;
  align?: 'start' | 'end';
  anchorTop?: number;
  anchorBottom?: number;
  anchorLeft?: number;
  anchorRight?: number;
  extra: { id?: string; project?: ProjectRow; overflowDrawers?: ActivityDrawerId[] } | null;
  transient?: boolean;
}

// ── Vue 1 : Montage vidéo (Composition & Lot 1A) ──────────────────────────────

export type CompositionSaveStatus = 'none' | 'loading' | 'saving' | 'dirty' | 'saved' | 'error';

export interface CompositionTrack {
  track_id: string;
  name: string;
  visible: boolean;
  muted: boolean;
  locked: boolean;
}

export interface CompositionAsset {
  asset_id: string;
  kind: 'video' | 'image' | 'audio' | string;
  name: string;
  path: string;
  sha256: string;
  duration_us: number;
  width: number;
  height: number;
  fps_num?: number;
  fps_den?: number;
  waveform_path?: string | null;
  missing?: boolean;
}

export interface VideoClip {
  clip_id: string;
  asset_id: string;
  track_id: string;
  start_us: number;
  source_in_us: number;
  duration_us: number;
}

export interface ImageClip {
  clip_id: string;
  asset_id: string;
  track_id: string;
  start_us: number;
  duration_us: number;
  design_frame_id?: string | null;
  scene_id?: string | null;
  auto_timing?: boolean;
}

export type ClipMaskShape = 'rectangle' | 'rounded_rect' | 'ellipse';

export interface CompositionClipMask {
  shape: ClipMaskShape;
  x_percent: number;
  y_percent: number;
  width_percent: number;
  height_percent: number;
  corner_radius_px: number;
  feather_px: number;
  invert: boolean;
}

export interface ClipTransformGroup {
  group_id: string;
  name: string;
  member_clip_ids: string[];
}

export type RigNumber =
  | number
  | {
      from: number;
      to: number;
      phase?: 'intro' | 'progress' | 'outro';
      easing?: 'linear' | 'ease_out' | 'snappy' | 'spring';
    }
  | {
      base: number;
      amp: number;
      freq?: number;
      phase_offset?: number;
    };

export type VectorRigElement =
  | {
      kind: 'rect';
      x?: RigNumber;
      y?: RigNumber;
      w: RigNumber;
      h: RigNumber;
      rx?: number;
      fill?: string | null;
      stroke?: string | null;
      stroke_width?: number;
      alpha?: RigNumber;
    }
  | {
      kind: 'circle';
      cx: RigNumber;
      cy: RigNumber;
      r: RigNumber;
      fill?: string | null;
      stroke?: string | null;
      stroke_width?: number;
      alpha?: RigNumber;
    }
  | {
      kind: 'line';
      x1: RigNumber;
      y1: RigNumber;
      x2: RigNumber;
      y2: RigNumber;
      stroke?: string | null;
      stroke_width?: number;
      alpha?: RigNumber;
    }
  | {
      kind: 'grid';
      x?: number;
      y?: number;
      w?: number;
      h?: number;
      cols: number;
      rows: number;
      gap?: number;
      rx?: number;
      fill?: string | null;
      wave_fill?: string | null;
      center_fill?: string | null;
      settle_fill?: string | null;
      active_fill?: string | null;
      active_col?: number | null;
      active_row?: number | null;
      wave_speed?: number;
    }
  | {
      kind: 'bars';
      x?: number;
      y?: number;
      w?: number;
      h?: number;
      count: number;
      gap?: number;
      orientation?: string;
      mode?: string;
      fill?: string | null;
      track_fill?: string | null;
      rx?: number;
      values?: number[];
    }
  | {
      kind: 'nodes';
      x?: number;
      y?: number;
      w?: number;
      h?: number;
      count: number;
      orientation?: string;
      node_rx?: number;
      fill?: string | null;
      stroke?: string | null;
      accent?: string | null;
      pulse_speed?: number;
    }
  | {
      kind: 'viewfinder';
      corner_size?: number;
      stroke?: string | null;
      stroke_width?: number;
      rec_dot?: boolean;
    }
  | {
      kind: 'split_backdrop';
      split_percent?: number;
      orientation?: string;
      left_color?: string | null;
      right_color?: string | null;
    }
  | {
      kind: 'path';
      d: string;
      view_box?: [number, number, number, number] | null;
      fill?: string | null;
      stroke?: string | null;
      stroke_width?: number;
      line_cap?: 'round' | 'butt' | 'square';
      trim_start?: RigNumber;
      trim_end?: RigNumber;
      alpha?: RigNumber;
    };

export interface VectorRigSpec {
  version: number;
  elements: VectorRigElement[];
}

export interface TextClipBoxStyle {
  width_percent?: number | null;
  height_percent?: number | null;
  background_color_hex?: string | null;
  border_color_hex?: string | null;
  border_width_px?: number | null;
  corner_radius_px?: number | null;
  padding_x_px?: number | null;
  padding_y_px?: number | null;
  procedural_flag_pattern?: string | null;
  procedural_pattern?: string | null;
  vector_rig?: VectorRigSpec | null;
  html_widget?: { html_template?: string; css_template?: string } | null;
  code_motion?: CodeMotionSpec | null;
}

/** Animation HTML/JS gelée (`code_motion.rs`), jouée dans une iframe isolée. */
export interface CodeMotionSpec {
  engine: string;
  entrySource: string;
  deterministicSeed?: number;
}

export interface TextClip {
  clip_id: string;
  track_id: string;
  start_us: number;
  duration_us: number;
  text: string;
  font_size_px: number;
  color_hex: string;
  x_percent: number;
  y_percent: number;
  alignment: string;
  bold: boolean;
  box_style?: TextClipBoxStyle | null;
}

export interface GraphicClip {
  clip_id: string;
  track_id: string;
  start_us: number;
  duration_us: number;
  label: string;
  color_hex: string;
  x_percent: number;
  y_percent: number;
  box_style?: TextClipBoxStyle | null;
  placeholder_label?: string | null;
}

export interface QuizClip {
  clip_id: string;
  track_id: string;
  start_us: number;
  duration_us: number;
  background_color?: string;
  accent_color?: string;
  secondary_color?: string;
  cta_text?: string;
  draft?: {
    question?: string;
    country?: string;
    options?: string[];
    [key: string]: unknown;
  };
}

export interface AudioClip {
  clip_id: string;
  asset_id: string;
  track_id: string;
  kind: string;
  start_us: number;
  source_in_us: number;
  duration_us: number;
  gain: number;
  fade_in_us: number;
  fade_out_us: number;
  narration_text: string;
}

export interface CompositionSequence {
  sequence_id: string;
  name: string;
  clip_ids: string[];
}

export interface CompositionClipEffect {
  effect_id: string;
  kind: string;
  intensity: number;
  enabled: boolean;
}

export interface TimelineMarker {
  marker_id: string;
  time_us: number;
  label: string;
}

export interface TemplateInstanceMetadata {
  instance_id: string;
  template_id: string;
  template_version?: number;
  category?: string;
  master_clip_id: string;
  member_clip_ids: string[];
  role_clip_ids?: Record<string, string[]>;
  generated_keyframe_ids?: string[];
  tracks_generated_keyframes?: boolean;
  track_ids: Record<string, string>;
  parameters?: Record<string, unknown>;
  parameter_kinds?: Record<string, unknown>;
  is_collapsed?: boolean;
  start_us?: number;
  duration_us?: number;
}

/** Slot d’un séquenceur d’images (`image_sequencer.rs::SequencerSlot`). */
export interface ImageSequencerSlot {
  slot_id: string;
  index: number;
  asset_id?: string | null;
  custom_label?: string;
  duration_us: number;
  crop_mode?: string;
  manual_timing?: boolean;
}

/** Séquenceur d’images de la macro timeline (`image_sequencer.rs::ImageSequencerInstance`). */
export interface ImageSequencerInstance {
  instance_id: string;
  track_id: string;
  start_us: number;
  duration_us: number;
  layout?: string;
  pacing_mode?: string;
  cadence_us?: number;
  motion_style?: string;
  transition_style?: string;
  effect_style?: string;
  accent_color?: string;
  is_collapsed?: boolean;
  slots?: ImageSequencerSlot[];
}

export interface ClipTransition {
  transition_id: string;
  from_clip_id: string;
  to_clip_id: string;
  track_id: string;
  kind: string;
  duration_us: number;
}

export interface Composition {
  composition_id: string;
  project_id: string;
  name: string;
  revision: number;
  width: number;
  height: number;
  fps_num: number;
  fps_den: number;
  aspect_ratio: string;
  render_engine?: string;
  tracks: CompositionTrack[];
  assets: CompositionAsset[];
  video_clips: VideoClip[];
  image_clips: ImageClip[];
  text_clips: TextClip[];
  graphic_clips: GraphicClip[];
  quiz_clips: QuizClip[];
  audio_clips: AudioClip[];
  sequences: CompositionSequence[];
  timeline_markers: TimelineMarker[];
  template_instances?: TemplateInstanceMetadata[];
  image_sequencers?: ImageSequencerInstance[];
  clip_effects?: Record<string, CompositionClipEffect[]>;
  clip_blend_modes?: Record<string, string>;
  clip_transitions?: ClipTransition[];
  video_playback_rates?: Record<string, number>;
  linked_clip_groups?: string[][];
  disabled_clip_ids?: string[];
  source_audio_muted_clip_ids?: string[];
  video_fit_modes?: Record<string, string>;
  visual_fit_modes?: Record<string, string>;
  canvas_background_modes?: Record<string, string>;
  canvas_background_colors?: Record<string, string>;
  clip_masks?: Record<string, CompositionClipMask>;
  transform_groups?: ClipTransformGroup[];
  clip_stage_meta?: Record<string, ClipStageMeta>;
  stage_actions?: StageActionClip[];
  stage_camera?: StageCameraTrack;
  stage_world?: StageWorldConfig | null;
  stage_lights?: StageLight[];
}

export type StageTextureKind =
  | 'none'
  | 'paper_grain'
  | 'film_grain'
  | 'subtle_grid'
  | 'halftone'
  | 'scanlines';

export type StageLightPreset =
  | 'warm_key'
  | 'cool_rim'
  | 'dramatic_spot'
  | 'ambient_paper'
  | 'neon_accent';

export type StageLightBlendMode = 'screen' | 'overlay' | 'soft_light' | 'add';

export interface StageLightKey {
  frame: number;
  x_percent: number;
  y_percent: number;
  intensity?: number;
  radius_percent?: number;
}

export interface StageLight {
  light_id: string;
  name: string;
  preset: StageLightPreset;
  color_hex: string;
  intensity: number;
  radius_percent: number;
  softness: number;
  blend_mode: StageLightBlendMode;
  enabled: boolean;
  unified_easing: StageUnifiedEasing;
  keyframes: StageLightKey[];
}

export interface StageWorldConfig {
  world_id: string;
  background_hex: string;
  gradient_hex?: string | null;
  texture_kind: StageTextureKind;
  texture_opacity: number;
  blend_with_original: number;
  warmth: number;
  contrast: number;
  saturation: number;
  vignette: number;
  grain: number;
}

export interface StageWorldPresetInfo {
  world_id: string;
  title: string;
  category: string;
  summary: string;
  config: StageWorldConfig;
  default_lights: StageLight[];
}

export type StageSemanticRole = 'background' | 'prop' | 'character' | 'title';

export type StageActionKind =
  | 'rise_in'
  | 'slide_left'
  | 'slide_right'
  | 'drop_in'
  | 'scale_pop'
  | 'zoom_push'
  | 'float_idle'
  | 'head_tilt'
  | 'breathing'
  | 'subtle_nod'
  | 'lean_in';

/** Micro-rig personnage : 3 repères normalisés 0..100 % dans la boîte du calque. */
export interface CharacterBodyRig {
  head: [number, number];
  shoulders: [number, number];
  pelvis: [number, number];
  auto_fitted?: boolean;
  enabled?: boolean;
}

export type StageUnifiedEasing = 'smooth' | 'snappy' | 'expo_out' | 'linear' | 'overshoot';

export interface ClipStageMeta {
  role: StageSemanticRole;
  z_depth: number;
  ground_offset_y: number;
  behind_characters: boolean;
  body_rig?: CharacterBodyRig | null;
}

export interface StageActionClip {
  action_id: string;
  target_clip_id: string;
  kind: StageActionKind;
  start_us: number;
  duration_us: number;
  easing: StageUnifiedEasing;
  intensity: number;
}

export type StageFocusMode =
  | { mode: 'all_sharp' }
  | { mode: 'clip'; clip_id: string }
  | { mode: 'manual_z'; z: number };

export interface StageCameraKey {
  frame: number;
  pan_x: number;
  pan_y: number;
  zoom: number;
  tilt_deg: number;
}

export interface StageCameraTrack {
  focus_mode: StageFocusMode;
  aperture: number;
  unified_easing: StageUnifiedEasing;
  keyframes: StageCameraKey[];
}

export interface HubMediaItem {
  name: string;
  category: string;
  kind: 'video' | 'image' | 'audio';
  path: string;
  sizeBytes: number;
}

export interface TextPreset {
  kind: string;
  label: string;
  sample: string;
  previewText: string;
  fontSizePx: number;
  colorHex: string;
  bgHex: string | null;
  borderHex: string | null;
  pill: boolean;
  outlineHex: string | null;
}

export type SkillSectionId =
  | 'video_montage'
  | 'text_motion'
  | 'audio'
  | 'visual_research'
  | 'workflow_delivery';

export interface SkillItem {
  id: string;
  name_fr: string;
  category_fr: string;
  summary_fr: string;
  intent_fr: string;
  use_when_fr: string;
  not_when_fr?: string;
  entry_command?: string;
  prompt_template_fr: string;
  markdown_guide: string;
  built_in?: boolean;
  is_user_managed?: boolean;
}

export interface VideoMontageSkillsPayload {
  section: string;
  label?: string;
  items: SkillItem[];
  softDeletedIds: string[];
  permanentlyDeletedCount?: number;
}

export interface EffectCatalogItem {
  kind: string;
  label: string;
  category: string;
  description: string;
}

export interface BlendModeItem {
  mode: string;
  label: string;
}

export interface TemplateItem {
  id: string;
  version?: string;
  kind?: string;
  category: string;
  name: string;
  description?: string;
  duration_seconds_default?: number;
  supported_aspect_ratios?: string[];
}

export interface TemplateBrick {
  templateId: string;
  templateName: string;
  category: string;
  trackName: string;
  clipCount: number;
  durationSeconds: number;
  supportedAspectRatios: string[];
}

export interface WebStyleItem {
  id?: string;
  name?: string;
  label?: string;
  category?: string;
  description?: string;
  preview?: string;
  [key: string]: unknown;
}

export interface SourcingProviderStatus {
  pixabay: { keySaved: boolean };
  pexels: { keySaved: boolean };
}

export interface SourcingItem {
  mediaId: string;
  title: string;
  tags?: string;
  mimeType: string;
  durationSeconds?: number;
  width?: number;
  height?: number;
  creator?: string;
  thumbnailUrl?: string;
  sourceUrl?: string;
  dlReqId?: string;
  dlStatus?: string;
  localPath?: string;
}

export interface RenderSummary {
  render_id: string;
  title?: string;
  latest_version_number?: number;
  updated_at?: string;
  status?: string;
}

export interface StudioBootstrapData {
  projectId: string;
  compositions: Composition[];
  renders?: RenderSummary[];
  compositionWarning: string | null;
  compositionState?: {
    loading: boolean;
    saving: boolean;
    dirty: boolean;
    error: string | null;
  };
  hubMedia: HubMediaItem[];
  templates: {
    total: number;
    offset?: number;
    limit?: number;
    items: TemplateItem[];
  };
  templateBricks: TemplateBrick[];
  webStyles: WebStyleItem[] | Record<string, unknown>;
  skills: Array<{ section: string; label: string; items: SkillItem[] }>;
  videoMontageSkills: VideoMontageSkillsPayload;
  textPresets: TextPreset[];
  sourcingProviders: SourcingProviderStatus;
  effects: EffectCatalogItem[];
  blendModes: BlendModeItem[];
}

// ── Atelier Nouvelle production (Screen::Production) ─────────────────────────

export type ProductionInputKind = 'text' | 'file' | 'directory' | 'file_or_directory';

export interface ProductionInputDef {
  key: string;
  label: string;
  kind: ProductionInputKind;
  required: boolean;
  agent_can_create: boolean;
  description: string;
}

export interface ProductionTaskDef {
  id: string;
  title: string;
  executor: string;
  executorLabel: string;
  depends_on: string[];
  local_operation?: string | null;
  localOperationLabel?: string | null;
}

export interface ProductionRecipe {
  id: string;
  title: string;
  version: number;
  approach: string;
  media_mode: string;
  mediaModeLabel: string;
  summary: string;
  requiredCount: number;
  tasksCount: number;
  inputs: ProductionInputDef[];
  tasks: ProductionTaskDef[];
}

export interface SoundEffectSegment {
  scene_id?: string | null;
  start_ms?: number | null;
  end_ms?: number | null;
  keywords?: string[];
  note?: string | null;
}

export interface SoundEffectCue {
  cue_count?: number;
  keywords?: string[];
  segments?: SoundEffectSegment[];
}

export interface PlannedTaskDto {
  id: string;
  sequence: number;
  title: string;
  executor: string;
  status: string;
  depends_on: string[];
  locks: string[];
  estimated_ram_mb?: number | null;
  estimated_cpu_threads?: number | null;
  duration_ms?: number | null;
  local_operation?: string | null;
  error?: string | null;
  result_json?: string | null;
  review_note?: string | null;
}

export interface RunPlanDto {
  run_id: string;
  recipe_id: string;
  recipe_version: number;
  approach: string;
  media_mode: string;
  project_id?: string | null;
  project_title?: string | null;
  brief: string;
  status: string;
  created_at?: string;
  updated_at?: string;
  tasks: PlannedTaskDto[];
}

export interface RunSummaryDto {
  run_id: string;
  recipe_id: string;
  project_id?: string | null;
  project_title?: string | null;
  status: string;
  created_at?: string;
}

export interface ProductionBootstrapPayload {
  recipes: ProductionRecipe[];
  projectId: string;
  projectTitle: string | null;
  projectCheckError: string | null;
  latestPlan: RunPlanDto | null;
  recentRuns: RunSummaryDto[];
  workerActive: boolean;
}


export type AgentScriptsTab = 'catalogue' | 'actives' | 'inspector' | 'console' | 'history';
export type AgentScriptsScope = 'active_project' | 'desktop_global' | 'all_projects';
export type AgentScriptsOrigin = 'general' | 'opentoonz' | 'vectorize';

export interface AgentScriptInputDef {
  id: string;
  label?: string;
  type?: string;
  required?: boolean;
  hidden?: boolean;
  placeholder?: string;
  choices?: string[];
  minimum?: number;
  maximum?: number;
  integer?: boolean;
  step?: number;
  defaultValue?: unknown;
}

export interface AgentScriptResources {
  memoryMb?: number;
  threads?: number;
  locks?: string[];
}

export interface AgentScriptDefinition {
  id: string;
  name?: string;
  family?: string;
  type?: 'task' | 'workflow' | 'utility' | 'template' | string;
  description?: string;
  risk?: 'read' | 'write' | 'render' | string;
  estimatedDurationSeconds?: number;
  agentRole?: string;
  resources?: AgentScriptResources;
  inputs?: AgentScriptInputDef[];
  outputs?: string[];
  executionDisabledReason?: string | null;
  requires_human_approval?: boolean;
}

export interface AgentScriptPlan {
  schema_version?: string;
  script: AgentScriptDefinition;
  requires_human_approval?: boolean;
  resolved_inputs?: Record<string, unknown>;
  resolved_commands?: unknown[];
  checks?: unknown[];
  actions?: unknown[];
}

export interface AgentScriptLogEntry {
  timestamp?: string;
  stream?: 'stdout' | 'stderr' | 'system' | string;
  message?: string;
}

export interface AgentScriptWorkflowStep {
  id?: string;
  name?: string;
  status?: string;
  durationMs?: number;
  error?: string | null;
}

export interface AgentScriptArtifactItem {
  path: string;
  exists: boolean;
}

export interface AgentScriptRun {
  runId: string;
  scriptId: string;
  projectId?: string;
  status: string;
  dryRun?: boolean;
  inputs?: Record<string, unknown>;
  createdAt?: string;
  startedAt?: string;
  finishedAt?: string;
  durationMs?: number;
  error?: string | null;
  humanApproval?: {
    required?: boolean;
    approved?: boolean;
    approvedAt?: string;
  } | null;
  resources?: AgentScriptResources | null;
  steps?: AgentScriptWorkflowStep[];
  logs?: AgentScriptLogEntry[];
  logsTruncated?: boolean;
  outputs?: unknown;
  artifacts?: AgentScriptArtifactItem[];
}

export interface SchedulerStatus {
  ramAvailableMb?: number;
  ramTotalMb?: number;
  ramUsedMb?: number;
  cpuThreadsUsed?: number;
  cpuThreadsLimit?: number;
  activeLocks?: string[];
  runningCount?: number;
}

export interface RuntimeToolStatus {
  id?: string;
  label?: string;
  available?: boolean;
  version?: string | null;
  error?: string | null;
}

export interface RuntimeDiagnostics {
  runtimes?: Record<string, RuntimeToolStatus> | RuntimeToolStatus[];
}
