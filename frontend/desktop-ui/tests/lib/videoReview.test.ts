import { describe, expect, it, vi } from 'vitest';
import {
  setSourceModeAction,
  suspendComposerForSwitchAction,
  type VideoReviewActionTarget,
} from '../../src/lib/videoReviewActions';
import {
  commentMatchesFilter,
  formatTimestamp,
  parseTimestamp,
} from '../../src/lib/videoReviewLive';
import type { ReviewComment } from '../../src/lib/videoReviewTypes';
import {
  buildLiveSyncKey,
  isLiveLoadResultCurrent,
  nextCommentsModeOnTierChange,
  resolveCommentsRevealAction,
  resolveVideoReviewEscapeAction,
  resolveVideoReviewLayout,
  shouldStartLiveSync,
} from '../../src/lib/videoReviewUiLogic';

function makeActionTarget(overrides: Partial<VideoReviewActionTarget> = {}): VideoReviewActionTarget {
  return {
    projectId: 'proj-01',
    projectTitle: 'EP01',
    currentVersion: null,
    selectedForBatch: [],
    renders: [],
    renderId: 'render-1',
    versions: [],
    versionId: 'live_comp_c1',
    comments: [],
    timestampsUs: [],
    frameIndexPending: false,
    frameIndexError: null,
    thumbnails: {},
    error: null,
    notice: null,
    mutationPending: false,
    composing: false,
    proofLoading: false,
    proofError: null,
    draftAnchor: null,
    draftText: '',
    draftDirty: false,
    draftSaving: false,
    draftSaveError: null,
    editingComment: null,
    correctionReview: null,
    batchDialogOpen: false,
    instructionGeneral: '',
    importDialogOpen: false,
    importPath: null,
    importFileName: '',
    importTargetNew: true,
    importRenderId: '',
    importRenderName: '',
    importFeedback: null,
    importBusy: false,
    quickShare: {
      running: false,
      busyOtherProject: false,
      resolution: 360,
      progress: 0,
      message: '',
      lastPath: null,
      lastSizeBytes: null,
      error: null,
    },
    historyCommentId: null,
    historyRows: [],
    historyLoading: false,
    historyError: null,
    currentFrameIndex: 0,
    annotationTool: 'none',
    draftAnnotation: null,
    draftShapes: [],
    annotationsByComment: {},
    sourceMode: 'live',
    sourceModeExplicit: false,
    selectedCommentId: null,
    liveCompositionId: 'c1',
    liveVersionId: 'live_comp_c1',
    liveIsAudioOnly: false,
    liveLoadToken: 0,
    draftEndTimestampUs: null,
    draftIsGlobal: false,
    draftCategoryTag: null,
    draftTargetClip: null,
    draftTranscriptExcerpt: null,
    applyFrameIndex: vi.fn(),
    scheduleIndexPoll: vi.fn(),
    restoreDraft: vi.fn(),
    markDraftChanged: vi.fn(),
    clearDraftAnnotation: vi.fn(),
    clearDraftTimer: vi.fn(),
    saveDraft: vi.fn(async () => undefined),
    loadLiveReview: vi.fn(async () => true),
    refresh: vi.fn(async () => undefined),
    seekTimestamp: vi.fn(),
    ...overrides,
  };
}

describe('lib/videoReviewUiLogic — responsive 4 tiers & panel reveal', () => {
  it('resolves XL, L, M (auto-drawer) and S (full-overlay) tiers while preserving >= 500px stage when docked', () => {
    const xl = resolveVideoReviewLayout({
      width: 1260,
      panelOverride: null,
      commentsMode: 'auto',
      stageFullscreen: false,
    });
    expect(xl.tier).toBe('XL');
    expect(xl.dockedOpen).toBe(true);
    expect(xl.drawerOpen).toBe(false);
    expect(xl.stageWidth).toBeGreaterThanOrEqual(500);

    const l = resolveVideoReviewLayout({
      width: 900,
      panelOverride: 440,
      commentsMode: 'auto',
      stageFullscreen: false,
    });
    expect(l.tier).toBe('L');
    expect(l.dockedOpen).toBe(true);
    expect(l.panelWidth).toBeLessThanOrEqual(900 - 500 - 8);
    expect(l.stageWidth).toBeGreaterThanOrEqual(500);

    const m = resolveVideoReviewLayout({
      width: 720,
      panelOverride: null,
      commentsMode: 'auto',
      stageFullscreen: false,
    });
    expect(m.tier).toBe('M');
    expect(m.isDrawerTier).toBe(true);
    expect(m.dockedOpen).toBe(false);
    expect(m.drawerOpen).toBe(false);
    expect(m.stageWidth).toBe(720);

    const s = resolveVideoReviewLayout({
      width: 520,
      panelOverride: null,
      commentsMode: 'open',
      stageFullscreen: false,
    });
    expect(s.tier).toBe('S');
    expect(s.isFullOverlayTier).toBe(true);
    expect(s.drawerOpen).toBe(true);
    expect(s.commentsVisible).toBe(true);
  });

  it('resets commentsMode to auto when crossing the 840px dock/drawer threshold', () => {
    expect(nextCommentsModeOnTierChange(false, true, 'open')).toBe('auto');
    expect(nextCommentsModeOnTierChange(true, false, 'closed')).toBe('auto');
    expect(nextCommentsModeOnTierChange(false, false, 'closed')).toBe('closed');
    expect(nextCommentsModeOnTierChange(null, true, 'open')).toBe('open');
  });

  it('reopens comments in docked, drawer and fullscreen modes when composer or marker activates', () => {
    expect(resolveCommentsRevealAction({ stageFullscreen: false, commentsVisible: false })).toBe(
      'open_comments_panel',
    );
    expect(resolveCommentsRevealAction({ stageFullscreen: true, commentsVisible: false })).toBe(
      'open_fullscreen_drawer',
    );
    expect(resolveCommentsRevealAction({ stageFullscreen: false, commentsVisible: true })).toBe(
      'noop',
    );
  });
});

describe('lib/videoReviewUiLogic — Escape cascade priority', () => {
  it('closes overlays strictly one layer per Escape press in expected order', () => {
    expect(
      resolveVideoReviewEscapeAction({
        quickShareMenuOpen: true,
        editingTimecode: true,
        overflowOpen: true,
        shortcutsOpen: true,
        annotationTool: 'box',
        stageFullscreen: true,
        fullscreenDrawerOpen: true,
        drawerOpen: true,
      }),
    ).toBe('close_quick_share');

    expect(
      resolveVideoReviewEscapeAction({
        editingTimecode: true,
        shortcutsOpen: true,
        annotationTool: 'pin',
        stageFullscreen: true,
        fullscreenDrawerOpen: true,
        drawerOpen: false,
      }),
    ).toBe('cancel_timecode');

    expect(
      resolveVideoReviewEscapeAction({
        shortcutsOpen: true,
        annotationTool: 'arrow',
        stageFullscreen: true,
        fullscreenDrawerOpen: true,
        drawerOpen: false,
      }),
    ).toBe('close_shortcuts');

    expect(
      resolveVideoReviewEscapeAction({
        annotationTool: 'circle',
        stageFullscreen: true,
        fullscreenDrawerOpen: true,
        drawerOpen: false,
      }),
    ).toBe('clear_annotation_tool');

    expect(
      resolveVideoReviewEscapeAction({
        annotationTool: 'none',
        stageFullscreen: true,
        fullscreenDrawerOpen: true,
        drawerOpen: false,
      }),
    ).toBe('close_fullscreen_drawer');

    expect(
      resolveVideoReviewEscapeAction({
        annotationTool: 'none',
        stageFullscreen: false,
        fullscreenDrawerOpen: false,
        drawerOpen: true,
      }),
    ).toBe('close_drawer');

    expect(
      resolveVideoReviewEscapeAction({
        annotationTool: 'none',
        stageFullscreen: true,
        fullscreenDrawerOpen: false,
        drawerOpen: false,
      }),
    ).toBe('exit_fullscreen');

    expect(
      resolveVideoReviewEscapeAction({
        annotationTool: 'none',
        stageFullscreen: false,
        fullscreenDrawerOpen: false,
        drawerOpen: false,
      }),
    ).toBe('none');
  });
});

describe('lib/videoReviewUiLogic — chronology sync key & anti-race guard', () => {
  it('builds projectId:compId sync keys, prevents duplicate in-flight loads, and retries after failure', () => {
    expect(buildLiveSyncKey('p1', 'c1')).toBe('p1:c1');
    expect(buildLiveSyncKey('', 'c1')).toBe('');

    expect(
      shouldStartLiveSync({
        sourceMode: 'render',
        projectId: 'p1',
        compositionId: 'c1',
        lastSyncedKey: '',
        inFlightKey: '',
      }),
    ).toBeNull();

    expect(
      shouldStartLiveSync({
        sourceMode: 'live',
        projectId: 'p1',
        compositionId: 'c1',
        lastSyncedKey: 'p1:c1',
        inFlightKey: '',
      }),
    ).toBeNull();

    expect(
      shouldStartLiveSync({
        sourceMode: 'live',
        projectId: 'p1',
        compositionId: 'c2',
        lastSyncedKey: 'p1:c1',
        inFlightKey: 'p1:c2',
      }),
    ).toBeNull();

    expect(
      shouldStartLiveSync({
        sourceMode: 'live',
        projectId: 'p1',
        compositionId: 'c2',
        lastSyncedKey: 'p1:c1',
        inFlightKey: '',
      }),
    ).toBe('p1:c2');
  });

  it('rejects stale async live review responses on token, project or composition mismatch', () => {
    expect(
      isLiveLoadResultCurrent({
        requestToken: 3,
        currentToken: 3,
        requestProjectId: 'p1',
        currentProjectId: 'p1',
        requestCompositionId: 'c2',
        currentCompositionId: 'c2',
      }),
    ).toBe(true);

    expect(
      isLiveLoadResultCurrent({
        requestToken: 2,
        currentToken: 3,
        requestProjectId: 'p1',
        currentProjectId: 'p1',
        requestCompositionId: 'c1',
        currentCompositionId: 'c1',
      }),
    ).toBe(false);

    expect(
      isLiveLoadResultCurrent({
        requestToken: 3,
        currentToken: 3,
        requestProjectId: 'p1',
        currentProjectId: 'p2',
        requestCompositionId: 'c1',
        currentCompositionId: 'c1',
      }),
    ).toBe(false);

    expect(
      isLiveLoadResultCurrent({
        requestToken: 3,
        currentToken: 3,
        requestProjectId: 'p1',
        currentProjectId: 'p1',
        requestCompositionId: 'c1',
        currentCompositionId: 'c2',
      }),
    ).toBe(false);
  });
});

describe('lib/videoReviewActions — draft preservation on chronology & source switches', () => {
  it('flushes dirty draft via saveDraftRpc and resets local composer without discarding backend draft', () => {
    const saveDraftSpy = vi.fn(async () => ({ ok: true }));
    const target = makeActionTarget({
      composing: true,
      draftDirty: true,
      draftText: 'Contraste prix 129 $',
      draftAnchor: {
        proofPath: '/proofs/p1.png',
        proofSha256: 'abc',
        frameIndex: 118,
        pts: 118,
        timeBaseNum: 1,
        timeBaseDen: 30,
        timestampUs: 3_916_000,
      },
    });

    const flushed = suspendComposerForSwitchAction(target, saveDraftSpy);

    expect(flushed).toBe(true);
    expect(saveDraftSpy).toHaveBeenCalledTimes(1);
    expect(saveDraftSpy).toHaveBeenCalledWith({
      projectId: 'proj-01',
      versionId: 'live_comp_c1',
      proof: expect.objectContaining({ frameIndex: 118 }),
      body: 'Contraste prix 129 $',
    });
    expect(target.composing).toBe(false);
    expect(target.draftText).toBe('');
    expect(target.draftDirty).toBe(false);
    expect(target.draftAnchor).toBeNull();
    expect(target.clearDraftAnnotation).toHaveBeenCalledTimes(1);
    expect(target.clearDraftTimer).toHaveBeenCalledTimes(1);
  });

  it('preserves dirty draft and reloads render state when switching Direct -> Rendus', () => {
    const saveDraftSpy = vi.fn(async () => ({ ok: true }));
    const target = makeActionTarget({
      sourceMode: 'live',
      versionId: 'live_comp_c1',
      liveVersionId: 'live_comp_c1',
      selectedCommentId: 'com-1',
      composing: true,
      draftDirty: true,
      draftText: 'Brouillon en direct',
      draftAnchor: {
        proofPath: '/proofs/live.png',
        proofSha256: 'def',
        frameIndex: 10,
        pts: 10,
        timeBaseNum: 1,
        timeBaseDen: 30,
        timestampUs: 333_333,
      },
    });

    setSourceModeAction(target, 'render', saveDraftSpy);

    expect(saveDraftSpy).toHaveBeenCalledTimes(1);
    expect(target.sourceMode).toBe('render');
    expect(target.sourceModeExplicit).toBe(true);
    expect(target.selectedCommentId).toBeNull();
    expect(target.versionId).toBe('');
    expect(target.refresh).toHaveBeenCalledTimes(1);
  });
});

describe('lib/videoReviewLive — timecode parsing & comment filters', () => {
  it('formats and parses timestamps cleanly across seconds, MM:SS.mmm and HH:MM:SS.mmm', () => {
    expect(formatTimestamp(3.916)).toBe('00:03.916');
    expect(formatTimestamp(3661.25)).toBe('01:01:01.250');
    expect(parseTimestamp('12.5')).toBe(12.5);
    expect(parseTimestamp('01:12.433')).toBeCloseTo(72.433, 3);
    expect(parseTimestamp('01:02:03.500')).toBeCloseTo(3723.5, 3);
    expect(parseTimestamp('invalid')).toBeNull();
  });

  it('filters review comments according to status tabs', () => {
    const base: ReviewComment = {
      comment_id: 'c1',
      version_id: 'v1',
      frame_index: 0,
      pts: 0,
      time_base_num: 1,
      time_base_den: 30,
      timestamp_us: 0,
      proof_path: '',
      proof_sha256: '',
      body: 'Test',
      status: 'needs_correction',
      revision: 1,
      selected_for_batch: false,
      created_at_ms: 0,
      updated_at_ms: 0,
    };
    expect(commentMatchesFilter(base, 'all')).toBe(true);
    expect(commentMatchesFilter(base, 'needs_correction')).toBe(true);
    expect(commentMatchesFilter(base, 'resolved')).toBe(false);
    expect(commentMatchesFilter({ ...base, status: 'in_progress' }, 'in_progress')).toBe(true);
    expect(commentMatchesFilter({ ...base, status: 'to_verify' }, 'to_verify')).toBe(true);
    expect(commentMatchesFilter({ ...base, status: 'resolved' }, 'resolved')).toBe(true);
  });
});
