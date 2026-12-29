import { app } from '../../../lib/state.svelte';
import {
  isAltGrModified,
  isEditableKeyboardTarget,
  isImeComposing,
} from '../../../lib/keyboardTarget';
import type { ExtendedComposition, UnifiedClipRef } from '../../../lib/studio.svelte';

export interface TimelineShortcutHost {
  readonly activeComp: ExtendedComposition | null;
  readonly allClips: UnifiedClipRef[];
  readonly selectedClipId: string | null;
  readonly selectedClipIds: string[];
  readonly clipboardClipIds: string[];
  readonly clipboardAttributesClipId: string | null;
  readonly canDeleteSide: boolean;
  readonly playheadUs: number;
  readonly durationUs: number;
  readonly expandedPreviewOpen?: boolean;
  toolMode: 'pointer' | 'split';
  mainTrackMagnet: boolean;
  autoSnap: boolean;
  previewAxisEnabled: boolean;
  readonly shareSelectionEnabled: boolean;
  linkPendingClipId: string | null;
  workArea: { inUs: number | null; outUs: number | null; trackIds: string[] | null };
  togglePlay(): void;
  stepFrame(delta: number): void;
  seek(us: number): void;
  shuttleReverse(): void;
  shuttleStop(): void;
  shuttleForward(): void;
  toggleMasterMuted(): void;
  undo(): Promise<void>;
  redo(): Promise<void>;
  copySelectedClips(): void;
  copyClipAttributes(): void;
  cutSelectedClips(): Promise<void>;
  pasteClipsAtPlayhead(): Promise<void>;
  pasteClipAttributes(): Promise<void>;
  splitAtPlayhead(allTracks?: boolean): Promise<void>;
  duplicateClip(): Promise<void>;
  toggleLinkSelection(): Promise<void>;
  extractVideoAudio(clipId?: string): Promise<void>;
  deleteSelectedClip(ripple?: boolean): Promise<void>;
  deleteSide(side: 'left' | 'right'): Promise<void>;
  toggleClipDisabled(): Promise<void>;
  addMarkerAtPlayhead(): Promise<void>;
  seekWorkAreaIn(): void;
  seekWorkAreaOut(): void;
  setSelection(clipIds: string[]): void;
  selectClip(clipId: string | null, additive?: boolean): void;
  moveSelectedClips(deltaUs: number): Promise<void>;
  moveOrTrimClip(
    clipId: string,
    patch: { startUs?: number; durationUs?: number; sourceInUs?: number },
  ): Promise<void>;
}

export interface TimelineShortcutCallbacks {
  setWorkAreaIn: () => void;
  setWorkAreaOut: () => void;
  markWorkAreaOnSelectedClip: () => void;
  clearWorkArea: () => void;
  fitZoom: () => void;
  zoomAtPlayhead?: (factor: number) => void;
  onEscape: () => void;
}

/**
 * Saute au point de coupe (bord de clip) ou marqueur précédent (-1) / suivant (+1).
 */
export function findAdjacentCutUs(
  playheadUs: number,
  direction: -1 | 1,
  clips: Array<{ startUs: number; durationUs: number }>,
  markers: Array<{ time_us: number }>,
): number | null {
  const points = new Set<number>([0]);
  for (const clip of clips) {
    points.add(Math.max(0, Math.round(clip.startUs)));
    points.add(Math.max(0, Math.round(clip.startUs + clip.durationUs)));
  }
  for (const marker of markers) {
    points.add(Math.max(0, Math.round(marker.time_us)));
  }
  const sorted = [...points].sort((a, b) => a - b);
  const toleranceUs = 5_000;
  if (direction < 0) {
    for (let i = sorted.length - 1; i >= 0; i -= 1) {
      if (sorted[i] < playheadUs - toleranceUs) return sorted[i];
    }
    return 0;
  }
  for (let i = 0; i < sorted.length; i += 1) {
    if (sorted[i] > playheadUs + toleranceUs) return sorted[i];
  }
  return null;
}

export function handleTimelineKeyDown(
  event: KeyboardEvent,
  studio: TimelineShortcutHost,
  cb: TimelineShortcutCallbacks,
): void {
  if (isEditableKeyboardTarget(event.target) || isImeComposing(event)) return;
  if (studio.expandedPreviewOpen) return;
  const comp = studio.activeComp;
  if (event.key === 'Escape') {
    cb.onEscape();
    return;
  }
  if (studio.shareSelectionEnabled) return;
  const altGr = isAltGrModified(event);
  const ctrl = (event.ctrlKey || event.metaKey) && !altGr;
  const alt = event.altKey && !altGr;
  const key = event.key.toLowerCase();

  if (event.code === 'Space' && !ctrl && !alt && comp) {
    event.preventDefault();
    studio.togglePlay();
  } else if (ctrl && !alt && key === 'a' && event.shiftKey && comp) {
    event.preventDefault();
    studio.selectClip(null);
  } else if (ctrl && !alt && key === 'a' && !event.shiftKey && comp) {
    event.preventDefault();
    const locked = new Set(comp.tracks.filter((t) => t.locked || !t.visible).map((t) => t.track_id));
    const ids = studio.allClips.filter((c) => !locked.has(c.trackId)).map((c) => c.clipId);
    studio.setSelection(ids);
  } else if (alt && !ctrl && (event.key === 'ArrowLeft' || event.key === 'ArrowRight') && comp && studio.selectedClipIds.length > 0) {
    event.preventDefault();
    const fps = comp.fps_den > 0 ? comp.fps_num / comp.fps_den : 30;
    const stepFrames = event.shiftKey ? 10 : 1;
    const frameUs = Math.round(1_000_000 / Math.max(1, fps));
    const deltaUs = (event.key === 'ArrowLeft' ? -1 : 1) * frameUs * stepFrames;
    void studio.moveSelectedClips(deltaUs);
  } else if (!ctrl && !alt && !altGr && (event.key === '+' || event.key === '=') && comp && cb.zoomAtPlayhead) {
    event.preventDefault();
    cb.zoomAtPlayhead(1.25);
  } else if (!ctrl && !alt && !altGr && event.key === '-' && comp && cb.zoomAtPlayhead) {
    event.preventDefault();
    cb.zoomAtPlayhead(1 / 1.25);
  } else if (!ctrl && !alt && (event.key === '[' || event.key === ']') && comp && studio.selectedClipId) {
    const clip = studio.allClips.find((c) => c.clipId === studio.selectedClipId);
    const track = clip ? comp.tracks.find((t) => t.track_id === clip.trackId) : null;
    if (clip && !track?.locked) {
      const ph = studio.playheadUs;
      const clipEnd = clip.startUs + clip.durationUs;
      if (event.key === '[' && ph < clipEnd - 100_000) {
        event.preventDefault();
        const nextStart = Math.max(0, ph);
        const nextDur = Math.max(100_000, clipEnd - nextStart);
        const delta = nextStart - clip.startUs;
        const nextSourceIn = Math.max(0, (clip.sourceInUs ?? 0) + delta);
        void studio.moveOrTrimClip(clip.clipId, {
          startUs: nextStart,
          durationUs: nextDur,
          ...(clip.kind === 'video' || clip.kind === 'audio' ? { sourceInUs: nextSourceIn } : {}),
        });
      } else if (event.key === ']' && ph > clip.startUs + 100_000) {
        event.preventDefault();
        void studio.moveOrTrimClip(clip.clipId, { durationUs: Math.max(100_000, ph - clip.startUs) });
      }
    }
  } else if (event.key === 'ArrowLeft' && comp && !ctrl && !alt && event.shiftKey) {
    event.preventDefault();
    studio.seek(Math.max(0, studio.playheadUs - 1_000_000));
  } else if (event.key === 'ArrowRight' && comp && !ctrl && !alt && event.shiftKey) {
    event.preventDefault();
    studio.seek(studio.playheadUs + 1_000_000);
  } else if (event.key === 'ArrowLeft' && comp && !ctrl && !alt) {
    event.preventDefault();
    studio.stepFrame(-1);
  } else if (event.key === 'ArrowRight' && comp && !ctrl && !alt) {
    event.preventDefault();
    studio.stepFrame(1);
  } else if (event.key === 'Home' && comp && !ctrl && !alt) {
    event.preventDefault();
    studio.seek(0);
  } else if (event.key === 'End' && comp && !ctrl && !alt) {
    event.preventDefault();
    studio.seek(studio.durationUs);
  } else if (!ctrl && !alt && !altGr && !event.shiftKey && key === 'j' && comp) {
    event.preventDefault();
    studio.shuttleReverse();
  } else if (!ctrl && !alt && !altGr && !event.shiftKey && key === 'k' && comp) {
    event.preventDefault();
    studio.shuttleStop();
  } else if (!ctrl && !alt && !altGr && !event.shiftKey && key === 'l' && comp) {
    event.preventDefault();
    studio.shuttleForward();
  } else if (!ctrl && !alt && !altGr && event.shiftKey && key === 'm' && comp) {
    event.preventDefault();
    studio.toggleMasterMuted();
  } else if ((event.key === 'ArrowUp' || event.key === 'ArrowDown') && comp && !ctrl && !alt) {
    event.preventDefault();
    const target = findAdjacentCutUs(
      studio.playheadUs,
      event.key === 'ArrowUp' ? -1 : 1,
      studio.allClips,
      comp.timeline_markers ?? [],
    );
    if (target !== null) studio.seek(target);
  } else if (ctrl && !alt && key === 'z' && !event.shiftKey) {
    event.preventDefault();
    void studio.undo();
  } else if (ctrl && !alt && (key === 'y' || (event.shiftKey && key === 'z'))) {
    event.preventDefault();
    void studio.redo();
  } else if (!ctrl && !alt && !altGr && event.shiftKey && key === 'z' && comp) {
    event.preventDefault();
    cb.fitZoom();
  } else if (ctrl && !alt && key === 'c' && !event.shiftKey && studio.selectedClipId) {
    event.preventDefault();
    studio.copySelectedClips();
  } else if (ctrl && !alt && key === 'c' && event.shiftKey && studio.selectedClipId) {
    event.preventDefault();
    studio.copyClipAttributes();
  } else if (ctrl && !alt && key === 'x' && !event.shiftKey && studio.selectedClipId) {
    event.preventDefault();
    void studio.cutSelectedClips();
  } else if (ctrl && !alt && key === 'v' && !event.shiftKey && studio.clipboardClipIds.length > 0) {
    event.preventDefault();
    void studio.pasteClipsAtPlayhead();
  } else if (ctrl && !alt && key === 'v' && event.shiftKey && studio.clipboardAttributesClipId) {
    event.preventDefault();
    void studio.pasteClipAttributes();
  } else if (ctrl && !alt && key === 'b' && event.shiftKey && comp) {
    event.preventDefault();
    void studio.splitAtPlayhead(true);
  } else if (ctrl && !alt && key === 'b' && comp) {
    event.preventDefault();
    void studio.splitAtPlayhead(false);
  } else if (ctrl && !alt && event.shiftKey && key === 's' && studio.selectedClipId) {
    event.preventDefault();
    void studio.extractVideoAudio(studio.selectedClipId);
  } else if (ctrl && !alt && key === 'd' && studio.selectedClipId) {
    event.preventDefault();
    void studio.duplicateClip();
  } else if (ctrl && !alt && key === 'g' && event.shiftKey && studio.selectedClipId) {
    event.preventDefault();
    void studio.toggleLinkSelection();
  } else if (ctrl && !alt && key === 'g' && studio.selectedClipIds.length >= 2) {
    event.preventDefault();
    void studio.toggleLinkSelection();
  } else if (!ctrl && !alt && (event.key === 'Delete' || event.key === 'Backspace') && studio.selectedClipId) {
    event.preventDefault();
    void studio.deleteSelectedClip(event.shiftKey);
  } else if (!ctrl && !alt && !altGr && !event.shiftKey && key === 'f' && comp && studio.selectedClipId) {
    const clip = studio.allClips.find((c) => c.clipId === studio.selectedClipId);
    if (clip) {
      event.preventDefault();
      studio.seek(clip.startUs);
    }
  } else if (!ctrl && !alt && !altGr && !event.shiftKey && key === 'a' && comp) {
    event.preventDefault();
    studio.toolMode = 'pointer';
    studio.linkPendingClipId = null;
  } else if (!ctrl && !alt && !altGr && !event.shiftKey && key === 'b' && comp) {
    event.preventDefault();
    studio.toolMode = studio.toolMode === 'split' ? 'pointer' : 'split';
    studio.linkPendingClipId = null;
    app.notify('info', studio.toolMode === 'split' ? 'Outil Lame actif (B) : clique sur un clip pour couper.' : 'Outil Sélection actif (A).');
  } else if (!ctrl && !alt && !altGr && !event.shiftKey && key === 'q' && studio.canDeleteSide) {
    event.preventDefault();
    void studio.deleteSide('left');
  } else if (!ctrl && !alt && !altGr && !event.shiftKey && key === 'w' && studio.canDeleteSide) {
    event.preventDefault();
    void studio.deleteSide('right');
  } else if (!ctrl && !alt && !altGr && !event.shiftKey && key === 'p' && comp) {
    event.preventDefault();
    studio.mainTrackMagnet = !studio.mainTrackMagnet;
    app.notify('info', studio.mainTrackMagnet ? 'Aimant piste principale activé (P).' : 'Aimant piste principale désactivé (P).');
  } else if (!ctrl && !alt && !altGr && !event.shiftKey && key === 'n' && comp) {
    event.preventDefault();
    studio.autoSnap = !studio.autoSnap;
    app.notify('info', studio.autoSnap ? 'Aimantation automatique activée (N).' : 'Aimantation automatique désactivée (N).');
  } else if (!ctrl && !alt && !altGr && !event.shiftKey && key === 's' && comp) {
    event.preventDefault();
    studio.previewAxisEnabled = !studio.previewAxisEnabled;
    app.notify('info', studio.previewAxisEnabled ? 'Axe de prévisualisation activé (S).' : 'Axe de prévisualisation désactivé (S).');
  } else if (key === 'v' && !ctrl && !alt && !altGr && studio.selectedClipId) {
    event.preventDefault();
    void studio.toggleClipDisabled();
  } else if (key === 'x' && !ctrl && !alt && !altGr && comp) {
    event.preventDefault();
    cb.markWorkAreaOnSelectedClip();
  } else if (key === 'x' && alt && !ctrl && (studio.workArea.inUs !== null || studio.workArea.outUs !== null)) {
    event.preventDefault();
    cb.clearWorkArea();
  } else if (key === 'm' && !ctrl && !alt && !altGr && comp) {
    event.preventDefault();
    void studio.addMarkerAtPlayhead();
  } else if (key === 'i' && event.shiftKey && !ctrl && !alt && !altGr && comp && studio.workArea.inUs !== null) {
    event.preventDefault();
    studio.seekWorkAreaIn();
  } else if (key === 'o' && event.shiftKey && !ctrl && !alt && !altGr && comp && studio.workArea.outUs !== null) {
    event.preventDefault();
    studio.seekWorkAreaOut();
  } else if (key === 'i' && !ctrl && !alt && !altGr && comp) {
    event.preventDefault();
    cb.setWorkAreaIn();
  } else if (key === 'o' && !ctrl && !alt && !altGr && comp) {
    event.preventDefault();
    cb.setWorkAreaOut();
  } else if (key === 'd' && !ctrl && !alt && !altGr && (studio.workArea.inUs !== null || studio.workArea.outUs !== null)) {
    event.preventDefault();
    cb.clearWorkArea();
  }
}
