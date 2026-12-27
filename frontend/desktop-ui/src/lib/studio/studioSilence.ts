import { bridge } from '../ipc';
import { app } from '../state.svelte';
import type { Composition } from '../types';
import type { SilenceReviewRange, SilenceReviewState } from './studioTypes';

export interface StudioSilenceHost {
  activeComp: Composition | null;
  selectedClipId: string | null;
  allClips: Array<{ clipId: string; kind: string }>;
  silenceThresholdDb: number;
  silenceMinSec: number;
  silencePaddingSec: number;
  silenceBusy: boolean;
  silenceError: string | null;
  silenceJobId: string | null;
  silenceReview: SilenceReviewState | null;
  silenceStarting: boolean;
  silenceSelectionRevision: number;
  silenceUndoPending: { jobId: string; compositionId: string; revision: number } | null;
  undoStack: Composition[];
  pushUndoSnapshot(): void;
}

export async function analyzeClipSilencesAction(s: StudioSilenceHost): Promise<void> {
  const composition = s.activeComp;
  const clipId = s.selectedClipId;
  const selected = s.allClips.find((clip) => clip.clipId === clipId);
  if (!composition || !app.activeProject.projectId || !selected || !['audio', 'video'].includes(selected.kind)) {
    s.silenceError = 'Sélectionne un clip audio ou vidéo à analyser.';
    return;
  }
  s.silenceStarting = true;
  s.silenceBusy = true;
  s.silenceError = null;
  s.silenceReview = null;
  s.silenceJobId = null;
  try {
    const result = await bridge.call<SilenceReviewState>('studio.silence.analyze', {
      projectId: app.activeProject.projectId,
      compositionId: composition.composition_id,
      clipId,
      thresholdDb: s.silenceThresholdDb,
      minimumSilenceSeconds: s.silenceMinSec,
      edgePaddingSeconds: s.silencePaddingSec,
    });
    acceptSilenceSnapshotAction(s, result);
  } catch (error) {
    s.silenceBusy = false;
    s.silenceError = error instanceof Error ? error.message : 'Analyse des silences impossible.';
  } finally {
    s.silenceStarting = false;
    if ((s.silenceReview as SilenceReviewState | null)?.status === 'analyzing') {
      void refreshSilenceStatusAction(s);
    }
  }
}

export async function cancelSilenceAnalysisAction(s: StudioSilenceHost): Promise<void> {
  if (!s.silenceJobId) return;
  try {
    const result = await bridge.call<SilenceReviewState>('studio.silence.cancel', {
      projectId: app.activeProject.projectId,
      jobId: s.silenceJobId,
    });
    acceptSilenceSnapshotAction(s, result);
  } catch (error) {
    s.silenceError = error instanceof Error ? error.message : 'Annulation impossible.';
  }
}

export function setSilenceRangeIncludedAction(s: StudioSilenceHost, index: number, included: boolean): void {
  const review = s.silenceReview;
  if (!review || index < 0 || index >= review.ranges.length) return;
  const ranges = review.ranges.map((range, rangeIndex) =>
    rangeIndex === index ? { ...range, included } : range,
  );
  s.silenceReview = { ...review, ranges };
  void syncSilenceSelectionAction(s, ranges);
}

export function setAllSilencesIncludedAction(s: StudioSilenceHost, included: boolean): void {
  const review = s.silenceReview;
  if (!review) return;
  const ranges = review.ranges.map((range) => ({ ...range, included }));
  s.silenceReview = { ...review, ranges };
  void syncSilenceSelectionAction(s, ranges);
}

export async function applyClipSilencesAction(s: StudioSilenceHost, confirmFullClip: boolean): Promise<void> {
  const review = s.silenceReview;
  const composition = s.activeComp;
  if (!review || !composition || !s.silenceJobId) return;
  const includedIndices = review.ranges.flatMap((range, index) => (range.included ? [index] : []));
  if (includedIndices.length === 0) {
    s.silenceError = 'Coche au moins une plage de silence à retirer.';
    return;
  }
  s.pushUndoSnapshot();
  s.silenceUndoPending = {
    jobId: review.jobId,
    compositionId: composition.composition_id,
    revision: composition.revision,
  };
  s.silenceError = null;
  s.silenceBusy = true;
  try {
    const result = await bridge.call<SilenceReviewState>('studio.silence.apply', {
      projectId: app.activeProject.projectId,
      jobId: review.jobId,
      includedIndices,
      confirmFullClip,
    });
    acceptSilenceSnapshotAction(s, result);
  } catch (error) {
    discardSilenceUndoAction(s, review.jobId);
    s.silenceBusy = false;
    s.silenceError = error instanceof Error ? error.message : 'Les coupes n’ont pas été appliquées.';
  }
}

export async function syncSilenceSelectionAction(s: StudioSilenceHost, ranges: SilenceReviewRange[]): Promise<void> {
  const review = s.silenceReview;
  if (!review || !s.silenceJobId || s.silenceBusy) return;
  const revision = ++s.silenceSelectionRevision;
  const includedIndices = ranges.flatMap((range, index) => (range.included ? [index] : []));
  s.silenceBusy = true;
  try {
    const result = await bridge.call<SilenceReviewState>('studio.silence.status', {
      projectId: app.activeProject.projectId,
      jobId: review.jobId,
      includedIndices,
    });
    if (revision === s.silenceSelectionRevision) acceptSilenceSnapshotAction(s, result);
  } catch (error) {
    if (revision === s.silenceSelectionRevision) {
      s.silenceBusy = false;
      s.silenceError =
        error instanceof Error ? error.message : 'Impossible d’actualiser les plages sélectionnées.';
    }
  }
}

export async function refreshSilenceStatusAction(s: StudioSilenceHost): Promise<void> {
  const jobId = s.silenceJobId;
  if (!jobId) return;
  try {
    const result = await bridge.call<SilenceReviewState>('studio.silence.status', {
      projectId: app.activeProject.projectId,
      jobId,
    });
    if (s.silenceJobId === jobId && s.silenceReview?.status === 'analyzing') {
      acceptSilenceSnapshotAction(s, result);
    }
  } catch (error) {
    if (s.silenceJobId !== jobId) return;
    s.silenceBusy = false;
    s.silenceError =
      error instanceof Error ? error.message : 'Impossible d’actualiser l’état de l’analyse.';
  }
}

export function acceptSilenceSnapshotAction(s: StudioSilenceHost, payload: unknown, fromPush = false): void {
  if (!payload || typeof payload !== 'object') return;
  const snapshot = payload as Partial<SilenceReviewState>;
  if (
    typeof snapshot.jobId !== 'string' ||
    typeof snapshot.projectId !== 'string' ||
    typeof snapshot.compositionId !== 'string' ||
    typeof snapshot.clipId !== 'string' ||
    !snapshot.status ||
    !Array.isArray(snapshot.ranges) ||
    snapshot.projectId !== app.activeProject.projectId
  ) {
    return;
  }
  if (s.silenceJobId && s.silenceJobId !== snapshot.jobId) return;
  const previous = s.silenceReview;
  if (
    fromPush &&
    previous?.jobId === snapshot.jobId &&
    previous.status === 'ready' &&
    snapshot.status === 'ready' &&
    typeof snapshot.error !== 'string'
  ) {
    return;
  }
  if (previous?.jobId === snapshot.jobId) {
    const rank: Record<SilenceReviewState['status'], number> = {
      analyzing: 0,
      cancelling: 1,
      ready: 2,
      applying: 3,
      applied: 4,
      cancelled: 4,
      failed: 4,
    };
    const reportsRecovery = typeof snapshot.error === 'string' && snapshot.error.length > 0;
    if (rank[snapshot.status] < rank[previous.status] && !reportsRecovery) return;
  }
  s.silenceJobId = snapshot.jobId;
  s.silenceReview = snapshot as SilenceReviewState;
  s.silenceBusy = ['analyzing', 'cancelling', 'applying'].includes(snapshot.status);
  s.silenceError = typeof snapshot.error === 'string' ? snapshot.error : null;
  if (s.silenceUndoPending?.jobId === snapshot.jobId) {
    if (snapshot.status === 'applied') s.silenceUndoPending = null;
    else if (snapshot.error || snapshot.status === 'failed') discardSilenceUndoAction(s, snapshot.jobId);
  }
}

export function discardSilenceUndoAction(s: StudioSilenceHost, jobId: string): void {
  const pending = s.silenceUndoPending;
  if (!pending || pending.jobId !== jobId) return;
  s.undoStack = s.undoStack.filter(
    (snapshot) =>
      snapshot.composition_id !== pending.compositionId || snapshot.revision !== pending.revision,
  );
  s.silenceUndoPending = null;
}
