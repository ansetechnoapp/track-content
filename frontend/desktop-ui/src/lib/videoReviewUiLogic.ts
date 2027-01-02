import type { ReviewAnnotationTool } from './videoReviewTypes';

export type VideoReviewCommentsMode = 'auto' | 'open' | 'closed';
export type VideoReviewWidthTier = 'S' | 'M' | 'L' | 'XL';

export const VIDEO_REVIEW_UI_THRESHOLDS = {
  fullOverlayMaxWidth: 580,
  dockMinWidth: 840,
  wideMinWidth: 1080,
  lowHeightMax: 460,
  minDockedStageWidth: 500,
  panelMinWidth: 256,
  panelMaxWidth: 460,
  splitterWidth: 8,
} as const;

export interface VideoReviewLayoutMetrics {
  tier: VideoReviewWidthTier;
  isDrawerTier: boolean;
  isFullOverlayTier: boolean;
  dockedOpen: boolean;
  drawerOpen: boolean;
  commentsVisible: boolean;
  maximumPanelWidth: number;
  automaticPanelWidth: number;
  panelWidth: number;
  stageWidth: number;
}

export function resolveVideoReviewLayout(params: {
  width: number;
  panelOverride: number | null;
  commentsMode: VideoReviewCommentsMode;
  stageFullscreen: boolean;
}): VideoReviewLayoutMetrics {
  const { width, panelOverride, commentsMode, stageFullscreen } = params;
  const t = VIDEO_REVIEW_UI_THRESHOLDS;
  const isFullOverlayTier = width > 0 && width < t.fullOverlayMaxWidth;
  const isDrawerTier = width > 0 && width < t.dockMinWidth;
  const tier: VideoReviewWidthTier =
    width > 0 && width < t.fullOverlayMaxWidth
      ? 'S'
      : width > 0 && width < t.dockMinWidth
        ? 'M'
        : width > 0 && width < t.wideMinWidth
          ? 'L'
          : 'XL';

  const dockedOpen = !isDrawerTier && commentsMode !== 'closed';
  const drawerOpen = isDrawerTier && commentsMode === 'open';
  const commentsVisible = dockedOpen || drawerOpen;

  const maximumPanelWidth = Math.max(
    260,
    Math.min(t.panelMaxWidth, width - t.minDockedStageWidth - t.splitterWidth),
  );

  const automaticPanelWidth =
    width >= t.wideMinWidth
      ? Math.min(372, Math.max(320, Math.round(width * 0.29)))
      : Math.min(308, Math.max(264, Math.round(width * 0.31)));

  const panelWidth = Math.min(
    Math.max(panelOverride ?? automaticPanelWidth, t.panelMinWidth),
    maximumPanelWidth,
  );

  const stageWidth =
    dockedOpen && !stageFullscreen && width > 0
      ? Math.max(420, width - panelWidth - t.splitterWidth)
      : width;

  return {
    tier,
    isDrawerTier,
    isFullOverlayTier,
    dockedOpen,
    drawerOpen,
    commentsVisible,
    maximumPanelWidth,
    automaticPanelWidth,
    panelWidth,
    stageWidth,
  };
}

export function nextCommentsModeOnTierChange(
  prevDrawerTier: boolean | null,
  nextDrawerTier: boolean,
  currentMode: VideoReviewCommentsMode,
): VideoReviewCommentsMode {
  if (prevDrawerTier !== null && prevDrawerTier !== nextDrawerTier) {
    return 'auto';
  }
  return currentMode;
}

export function resolveCommentsRevealAction(params: {
  stageFullscreen: boolean;
  commentsVisible: boolean;
}): 'open_fullscreen_drawer' | 'open_comments_panel' | 'noop' {
  if (params.stageFullscreen) return 'open_fullscreen_drawer';
  if (!params.commentsVisible) return 'open_comments_panel';
  return 'noop';
}

export type VideoReviewEscapeAction =
  | 'close_quick_share'
  | 'cancel_timecode'
  | 'close_overflow'
  | 'close_shortcuts'
  | 'clear_annotation_tool'
  | 'close_fullscreen_drawer'
  | 'close_drawer'
  | 'exit_fullscreen'
  | 'none';

export function resolveVideoReviewEscapeAction(state: {
  quickShareMenuOpen?: boolean;
  editingTimecode?: boolean;
  overflowOpen?: boolean;
  shortcutsOpen?: boolean;
  annotationTool: ReviewAnnotationTool;
  stageFullscreen: boolean;
  fullscreenDrawerOpen: boolean;
  drawerOpen: boolean;
}): VideoReviewEscapeAction {
  if (state.quickShareMenuOpen) return 'close_quick_share';
  if (state.editingTimecode) return 'cancel_timecode';
  if (state.overflowOpen) return 'close_overflow';
  if (state.shortcutsOpen) return 'close_shortcuts';
  if (state.annotationTool !== 'none') return 'clear_annotation_tool';
  if (state.stageFullscreen && state.fullscreenDrawerOpen) return 'close_fullscreen_drawer';
  if (state.drawerOpen) return 'close_drawer';
  if (state.stageFullscreen) return 'exit_fullscreen';
  return 'none';
}

export function buildLiveSyncKey(projectId: string, compositionId: string): string {
  if (!projectId || !compositionId) return '';
  return `${projectId}:${compositionId}`;
}

export function shouldStartLiveSync(params: {
  sourceMode: 'live' | 'render';
  projectId: string;
  compositionId: string;
  lastSyncedKey: string;
  inFlightKey: string;
}): string | null {
  if (params.sourceMode !== 'live') return null;
  const key = buildLiveSyncKey(params.projectId, params.compositionId);
  if (!key || key === params.lastSyncedKey || key === params.inFlightKey) return null;
  return key;
}

export function isLiveLoadResultCurrent(params: {
  requestToken: number;
  currentToken: number;
  requestProjectId: string;
  currentProjectId: string;
  requestCompositionId?: string;
  currentCompositionId?: string;
}): boolean {
  if (params.requestToken !== params.currentToken) return false;
  if (params.requestProjectId !== params.currentProjectId) return false;
  if (
    params.requestCompositionId &&
    params.currentCompositionId &&
    params.currentCompositionId !== params.requestCompositionId
  ) {
    return false;
  }
  return true;
}
