import {
  buildAnnotationPayload,
  persistCommentAnnotation,
} from './videoReviewAnnotations';
import {
  cancelImportRpc,
  cancelQuickShareRpc,
  createCorrectionBatchRpc,
  editCommentRpc,
  exportVersionCopyRpc,
  fetchCommentHistory,
  fetchCorrectionReview,
  fetchFrameIndex,
  fetchLiveProof,
  fetchLiveReviewState,
  fetchProof,
  fetchQuickShareStatusRpc,
  fetchRenderThumbnailRpc,
  pickImportFileRpc,
  runCommentMutationRpc,
  saveCommentRpc,
  saveDraftRpc,
  setCommentBatchSelectedRpc,
  shareInstantRpc,
  startImportRpc,
  startQuickShareRpc,
} from './videoReviewRpc';
import { isLiveLoadResultCurrent } from './videoReviewUiLogic';
import { app } from './state.svelte';
import { studio } from './studio.svelte';
import { visionMissions } from './visionMissions.svelte';
import type {
  CommentDraftRecord,
  CommentHistoryRow,
  CommentReviewMeta,
  CorrectionReview,
  FrameIndexSnapshot,
  ImportFinishedPayload,
  PreparedProof,
  QuickShareFinishedPayload,
  QuickShareProgressPayload,
  QuickShareResolution,
  QuickShareUiState,
  RenderSummary,
  RenderVersion,
  ReviewAnnotationShape,
  ReviewAnnotationTool,
  ReviewCategoryTag,
  ReviewComment,
  ReviewFrameAnnotation,
  ReviewSourceMode,
} from './videoReviewTypes';

export interface VideoReviewActionTarget {
  readonly projectId: string;
  readonly projectTitle: string;
  readonly currentVersion: RenderVersion | null;
  readonly selectedForBatch: ReviewComment[];
  renders: RenderSummary[];
  renderId: string;
  versions: RenderVersion[];
  versionId: string;
  comments: ReviewComment[];
  timestampsUs: number[];
  frameIndexPending: boolean;
  frameIndexError: string | null;
  thumbnails: Record<string, string>;
  error: string | null;
  notice: string | null;
  mutationPending: boolean;
  composing: boolean;
  proofLoading: boolean;
  proofError: string | null;
  draftAnchor: PreparedProof | null;
  draftText: string;
  draftDirty: boolean;
  draftSaving: boolean;
  draftSaveError: string | null;
  editingComment: { commentId: string; revision: number; body: string } | null;
  correctionReview: CorrectionReview | null;
  batchDialogOpen: boolean;
  instructionGeneral: string;
  importDialogOpen: boolean;
  importPath: string | null;
  importFileName: string;
  importTargetNew: boolean;
  importRenderId: string;
  importRenderName: string;
  importFeedback: string | null;
  importBusy: boolean;
  quickShare: QuickShareUiState;
  historyCommentId: string | null;
  historyRows: CommentHistoryRow[];
  historyLoading: boolean;
  historyError: string | null;
  currentFrameIndex: number;
  annotationTool: ReviewAnnotationTool;
  draftAnnotation: ReviewFrameAnnotation | null;
  draftShapes: ReviewAnnotationShape[];
  annotationsByComment: Record<string, ReviewFrameAnnotation>;
  sourceMode: ReviewSourceMode;
  sourceModeExplicit: boolean;
  selectedCommentId: string | null;
  liveCompositionId: string;
  liveVersionId: string;
  liveIsAudioOnly: boolean;
  liveLoadToken: number;
  draftEndTimestampUs: number | null;
  draftIsGlobal: boolean;
  draftCategoryTag: ReviewCategoryTag | null;
  draftTargetClip: {
    clipId: string;
    trackId: string;
    label: string;
    offsetInClipUs: number;
  } | null;
  draftTranscriptExcerpt: string | null;
  applyFrameIndex(index: FrameIndexSnapshot): void;
  scheduleIndexPoll(): void;
  restoreDraft(draft: CommentDraftRecord | null): void;
  markDraftChanged(): void;
  clearDraftAnnotation(): void;
  clearDraftTimer(): void;
  saveDraft(): Promise<void>;
  loadLiveReview(compositionId?: string): Promise<boolean>;
  refresh(): Promise<void>;
  seekTimestamp(timestampUs: number): void;
}

export function reviewErrorMessage(error: unknown, fallback: string): string {
  return error instanceof Error ? error.message : fallback;
}

function formatQuickShareSize(sizeBytes?: number | null): string {
  if (!sizeBytes || sizeBytes <= 0) return '';
  if (sizeBytes < 1024 * 1024) {
    return `${Math.max(1, Math.round(sizeBytes / 1024))} Ko`;
  }
  return `${(sizeBytes / (1024 * 1024)).toFixed(1).replace('.', ',')} Mo`;
}

export async function ensureFrameIndexAction(target: VideoReviewActionTarget): Promise<void> {
  if (!target.projectId || !target.versionId) return;
  if (target.timestampsUs.length > 0) return;
  try {
    const result = await fetchFrameIndex({
      projectId: target.projectId,
      versionId: target.versionId,
    });
    if (result.ready && result.frameIndex) {
      target.applyFrameIndex(result.frameIndex);
      return;
    }
    if (result.error) {
      target.frameIndexError = result.error;
      target.frameIndexPending = false;
      return;
    }
    target.frameIndexPending = true;
    target.scheduleIndexPoll();
  } catch (error) {
    target.frameIndexError = reviewErrorMessage(error, 'Indexation des images impossible.');
    target.frameIndexPending = false;
  }
}

export async function ensureThumbnailsAction(
  target: VideoReviewActionTarget,
  requestedThumbnails: Set<string>,
): Promise<void> {
  for (const render of target.renders) {
    const version = render.latest_version;
    if (!version) continue;
    if (target.thumbnails[version.version_id] || requestedThumbnails.has(version.version_id)) {
      continue;
    }
    requestedThumbnails.add(version.version_id);
    try {
      const result = await fetchRenderThumbnailRpc({
        projectId: target.projectId,
        versionId: version.version_id,
      });
      target.thumbnails = { ...target.thumbnails, [version.version_id]: result.path };
    } catch {
      requestedThumbnails.delete(version.version_id);
    }
  }
}

export async function requestProofAction(
  target: VideoReviewActionTarget,
  frameIndex: number,
): Promise<void> {
  if (!target.projectId || !target.versionId) return;
  target.proofLoading = true;
  target.proofError = null;
  try {
    const proof = await fetchProof({
      projectId: target.projectId,
      versionId: target.versionId,
      frameIndex,
    });
    target.draftAnchor = proof;
    target.markDraftChanged();
  } catch (error) {
    target.proofError = reviewErrorMessage(error, 'L’image exacte n’a pas pu être extraite.');
  } finally {
    target.proofLoading = false;
  }
}

export async function loadLiveReviewAction(
  target: VideoReviewActionTarget,
  compositionId?: string,
): Promise<boolean> {
  const reqProjectId = target.projectId;
  if (!reqProjectId) return false;
  const reqCompId = compositionId || studio.activeComp?.composition_id || undefined;
  const token = ++target.liveLoadToken;
  try {
    const res = await fetchLiveReviewState({
      projectId: reqProjectId,
      compositionId: reqCompId,
    });
    if (
      !isLiveLoadResultCurrent({
        requestToken: token,
        currentToken: target.liveLoadToken,
        requestProjectId: reqProjectId,
        currentProjectId: target.projectId,
        requestCompositionId: reqCompId,
        currentCompositionId: studio.activeComp?.composition_id,
      })
    ) {
      return false;
    }
    target.liveCompositionId = res.compositionId;
    target.liveVersionId = res.version.version_id;
    target.liveIsAudioOnly = res.isAudioOnly;
    if (target.sourceMode === 'live') {
      target.versionId = res.version.version_id;
      target.comments = res.comments;
      target.restoreDraft(res.draft);
    }
    return true;
  } catch (error) {
    if (token === target.liveLoadToken) {
      target.error = reviewErrorMessage(error, 'Impossible de charger la projection live.');
    }
    return false;
  }
}

export async function requestLiveProofAction(
  target: VideoReviewActionTarget,
  timestampUs?: number,
): Promise<void> {
  if (!target.projectId || !target.liveCompositionId) return;
  const ts = Math.max(0, Math.round(timestampUs ?? studio.playheadUs));
  target.proofLoading = true;
  target.proofError = null;
  try {
    const res = await fetchLiveProof({
      projectId: target.projectId,
      compositionId: target.liveCompositionId,
      timestampUs: ts,
      endTimestampUs: target.draftEndTimestampUs,
      transcriptExcerpt: target.draftTranscriptExcerpt,
    });
    target.liveVersionId = res.versionId;
    target.versionId = res.versionId;
    target.draftAnchor = res.proof;
  } catch (error) {
    target.proofError = reviewErrorMessage(error, 'Impossible de capturer la preuve live.');
  } finally {
    target.proofLoading = false;
  }
}

export async function saveDraftAction(target: VideoReviewActionTarget): Promise<void> {
  const proof = target.draftAnchor;
  if (!proof || !target.projectId || !target.versionId) return;
  target.draftSaving = true;
  target.draftSaveError = null;
  try {
    await saveDraftRpc({
      projectId: target.projectId,
      versionId: target.versionId,
      proof,
      body: target.draftText,
    });
    target.draftDirty = false;
  } catch (error) {
    target.draftSaveError = reviewErrorMessage(error, 'La sauvegarde du brouillon a échoué.');
    target.draftDirty = true;
  } finally {
    target.draftSaving = false;
  }
}

export async function saveCommentAction(target: VideoReviewActionTarget): Promise<void> {
  const proof = target.draftAnchor;
  if (!proof || !target.projectId || !target.versionId) return;
  if (target.draftText.trim().length === 0) return;
  if (target.proofLoading) {
    target.notice = 'L’image exacte se prépare encore; le texte reste dans le brouillon.';
    return;
  }
  if (target.draftDirty) {
    await target.saveDraft();
  }
  target.mutationPending = true;
  target.error = null;
  const beforeIds = new Set(target.comments.map((c) => c.comment_id));
  try {
    const shapesPayload = buildAnnotationPayload(target.draftShapes, target.draftAnnotation);
    const meta: CommentReviewMeta = {
      sourceKind:
        target.sourceMode === 'live'
          ? target.liveIsAudioOnly
            ? 'composition_audio'
            : 'composition_video'
          : 'render',
      compositionId: target.sourceMode === 'live' ? target.liveCompositionId || null : null,
      compositionRevision:
        target.sourceMode === 'live' ? (studio.activeComp?.revision ?? null) : null,
      endTimestampUs: target.draftEndTimestampUs,
      isGlobal: target.draftIsGlobal,
      categoryTag: target.draftCategoryTag,
      targetClipId: target.draftTargetClip?.clipId ?? null,
      targetTrackId: target.draftTargetClip?.trackId ?? null,
      offsetInClipUs: target.draftTargetClip?.offsetInClipUs ?? null,
      transcriptExcerpt: target.draftTranscriptExcerpt,
      annotation: shapesPayload,
    };
    const result = await saveCommentRpc({
      projectId: target.projectId,
      versionId: target.versionId,
      proof,
      body: target.draftText,
      meta,
    });
    const createdId =
      result.comment?.comment_id ??
      result.comments.find((c) => !beforeIds.has(c.comment_id))?.comment_id;
    if (target.draftAnnotation && createdId) {
      target.annotationsByComment = persistCommentAnnotation(
        target.annotationsByComment,
        createdId,
        target.draftAnnotation,
      );
    }
    target.comments = result.comments;
    target.composing = false;
    target.draftAnchor = null;
    target.draftText = '';
    target.draftDirty = false;
    target.draftAnnotation = null;
    target.draftShapes = [];
    target.draftEndTimestampUs = null;
    target.draftIsGlobal = false;
    target.draftCategoryTag = null;
    target.draftTargetClip = null;
    target.draftTranscriptExcerpt = null;
    target.annotationTool = 'none';
    target.clearDraftTimer();
  } catch (error) {
    target.error = reviewErrorMessage(error, 'Le commentaire n’a pas pu être enregistré.');
  } finally {
    target.mutationPending = false;
  }
}

export async function saveCommentEditAction(target: VideoReviewActionTarget): Promise<void> {
  const editing = target.editingComment;
  if (!editing) return;
  target.mutationPending = true;
  try {
    const result = await editCommentRpc({
      projectId: target.projectId,
      commentId: editing.commentId,
      revision: editing.revision,
      body: editing.body,
    });
    target.comments = result.comments;
    target.editingComment = null;
  } catch (error) {
    target.error = reviewErrorMessage(error, 'La modification a échoué; relisez la révision.');
  } finally {
    target.mutationPending = false;
  }
}

export async function toggleBatchSelectionAction(
  target: VideoReviewActionTarget,
  comment: ReviewComment,
): Promise<void> {
  const selected = !comment.selected_for_batch;
  target.comments = target.comments.map((item) =>
    item.comment_id === comment.comment_id ? { ...item, selected_for_batch: selected } : item,
  );
  try {
    const result = await setCommentBatchSelectedRpc({
      projectId: target.projectId,
      commentId: comment.comment_id,
      revision: comment.revision,
      selected,
    });
    target.comments = result.comments;
  } catch (error) {
    target.comments = target.comments.map((item) =>
      item.comment_id === comment.comment_id
        ? { ...item, selected_for_batch: comment.selected_for_batch }
        : item,
    );
    target.error = reviewErrorMessage(
      error,
      'Seule une remarque à corriger peut être sélectionnée pour un lot.',
    );
  }
}

export async function commentMutationAction(
  target: VideoReviewActionTarget,
  method: string,
  comment: ReviewComment,
  versionId?: string,
): Promise<void> {
  target.mutationPending = true;
  try {
    const result = await runCommentMutationRpc(method, {
      projectId: target.projectId,
      commentId: comment.comment_id,
      revision: comment.revision,
      versionId,
    });
    target.comments = result.comments;
  } catch (error) {
    target.error = reviewErrorMessage(error, 'L’action sur la remarque a échoué.');
  } finally {
    target.mutationPending = false;
  }
}

export async function openHistoryAction(
  target: VideoReviewActionTarget,
  comment: ReviewComment,
): Promise<void> {
  target.historyCommentId = comment.comment_id;
  target.historyRows = [];
  target.historyError = null;
  target.historyLoading = true;
  try {
    const result = await fetchCommentHistory({
      projectId: target.projectId,
      commentId: comment.comment_id,
    });
    target.historyRows = result.revisions;
  } catch (error) {
    target.historyError = reviewErrorMessage(error, 'L’historique du commentaire est indisponible.');
  } finally {
    target.historyLoading = false;
  }
}

export async function openCorrectionAction(
  target: VideoReviewActionTarget,
  comment: ReviewComment,
): Promise<void> {
  try {
    const review = await fetchCorrectionReview({
      projectId: target.projectId,
      commentId: comment.comment_id,
    });
    target.correctionReview = review;
    target.versionId = review.targetVersionId;
    await target.refresh();
    target.seekTimestamp(review.verificationTimeUs);
  } catch (error) {
    target.notice = reviewErrorMessage(error, 'La correction n’est pas encore disponible.');
  }
}

export async function returnToCorrectionOriginAction(
  target: VideoReviewActionTarget,
): Promise<void> {
  const review = target.correctionReview;
  if (!review) return;
  target.correctionReview = null;
  target.versionId = review.sourceVersionId;
  await target.refresh();
  target.seekTimestamp(review.sourceComment.timestamp_us);
}

export async function createBatchAction(target: VideoReviewActionTarget): Promise<void> {
  const selected = target.selectedForBatch;
  if (selected.length === 0 || !target.versionId) return;
  target.mutationPending = true;
  try {
    const result = await createCorrectionBatchRpc({
      projectId: target.projectId,
      baseVersionId: target.versionId,
      commentIds: selected.map((comment) => comment.comment_id),
      generalInstruction: target.instructionGeneral,
    });
    target.comments = result.comments;
    target.batchDialogOpen = false;
    target.instructionGeneral = '';
    target.notice = `Demande de corrections créée pour ${selected.length} remarque(s).`;
  } catch (error) {
    target.error = reviewErrorMessage(error, 'La demande groupée n’a pas pu être créée.');
  } finally {
    target.mutationPending = false;
  }
}

export async function pickImportFileAction(target: VideoReviewActionTarget): Promise<void> {
  try {
    const result = await pickImportFileRpc();
    if (result.cancelled || !result.path) return;
    target.importPath = result.path;
    target.importFileName = result.fileName ?? 'Rendu MP4';
    target.importTargetNew = target.versions.length === 0;
    target.importRenderId = target.renderId;
    target.importRenderName = '';
    target.importFeedback = null;
    target.importDialogOpen = true;
  } catch (error) {
    target.notice = reviewErrorMessage(error, 'Le sélecteur de fichier est indisponible.');
  }
}

export async function confirmImportAction(target: VideoReviewActionTarget): Promise<void> {
  const path = target.importPath;
  if (!path) return;
  if (target.importTargetNew && target.importRenderName.trim().length === 0) {
    target.importFeedback = 'Donnez un nom au nouveau rendu.';
    return;
  }
  if (!target.importTargetNew && !target.importRenderId) {
    target.importFeedback = 'Choisissez le rendu qui reçoit cette version.';
    return;
  }
  target.importBusy = true;
  target.importFeedback = 'Inspection FFmpeg du fichier en cours…';
  try {
    await startImportRpc({
      projectId: target.projectId,
      path,
      targetNew: target.importTargetNew,
      renderName: target.importTargetNew ? target.importRenderName.trim() : undefined,
      renderId: target.importTargetNew ? undefined : target.importRenderId,
    });
  } catch (error) {
    target.importBusy = false;
    target.importFeedback = reviewErrorMessage(error, 'La présentation du rendu a échoué.');
  }
}

export async function cancelImportAction(target: VideoReviewActionTarget): Promise<void> {
  target.importFeedback = 'Annulation de l’inspection en cours…';
  try {
    const result = await cancelImportRpc();
    target.importFeedback = result.message;
    if (!result.cancelled) {
      target.importDialogOpen = false;
      target.importBusy = false;
    }
  } catch (error) {
    target.importDialogOpen = false;
    target.importBusy = false;
    target.notice = reviewErrorMessage(error, 'L’annulation a échoué.');
  }
}

export async function applyImportFinishedAction(
  target: VideoReviewActionTarget,
  payload: ImportFinishedPayload,
): Promise<void> {
  if (payload.projectId !== target.projectId) return;
  target.importBusy = false;
  if (payload.ok && payload.version) {
    target.importFeedback = `Version ${payload.version.version_number} présentée et vérifiée.`;
    target.importDialogOpen = false;
    target.importPath = null;
    if (payload.version.render_id) target.renderId = payload.version.render_id;
    target.versionId = payload.version.version_id;
    await target.refresh();
    target.notice = target.importFeedback;
  } else {
    target.importFeedback = payload.error ?? 'La présentation du rendu s’est interrompue.';
  }
}

export async function exportCopyAction(
  target: VideoReviewActionTarget,
  version: RenderVersion,
): Promise<void> {
  target.notice = null;
  try {
    const result = await exportVersionCopyRpc({
      projectId: target.projectId,
      versionId: version.version_id,
    });
    if (!result.cancelled && result.path) {
      target.notice = `Copie vérifiée : ${result.path}`;
    }
  } catch (error) {
    target.error = reviewErrorMessage(error, 'L’enregistrement d’une copie a échoué.');
  }
}

export async function shareInstantAction(target: VideoReviewActionTarget): Promise<void> {
  if (!target.currentVersion) return;
  try {
    const receipt = await shareInstantRpc({
      projectId: target.projectId,
      projectTitle: target.projectTitle,
      renderId: target.renderId,
      versionId: target.versionId,
      frameIndex: target.currentFrameIndex,
    });
    try {
      await navigator.clipboard.writeText(receipt.clipboardText);
    } catch {
      // Le presse-papiers WebView2 peut refuser l’écriture : le dossier reste affiché.
    }
    target.notice = `Instant partagé : ${receipt.folder}`;
  } catch (error) {
    target.notice = reviewErrorMessage(error, 'Le partage de cet instant a échoué.');
  }
}

export function createQuickShareUiState(): QuickShareUiState {
  return {
    running: false,
    busyOtherProject: false,
    resolution: 360,
    progress: 0,
    message: '',
    lastPath: null,
    lastSizeBytes: null,
    error: null,
  };
}

export function dismissQuickShareBannerAction(target: VideoReviewActionTarget): void {
  target.quickShare.lastPath = null;
  target.quickShare.lastSizeBytes = null;
  target.quickShare.error = null;
  target.quickShare.message = '';
}

export async function startQuickShareAction(
  target: VideoReviewActionTarget,
  resolution: QuickShareResolution,
): Promise<void> {
  if (!target.projectId || target.quickShare.running) return;
  if (target.quickShare.busyOtherProject) {
    const msg = 'Un partage rapide est déjà en cours sur un autre projet.';
    target.quickShare.error = msg;
    app.notify('error', msg);
    return;
  }
  if (target.sourceMode === 'live' && (studio.dirty || studio.saving)) {
    const msg = 'Attends la sauvegarde du montage avant de lancer le partage rapide.';
    target.quickShare.error = msg;
    app.notify('info', msg);
    return;
  }
  target.quickShare.error = null;
  target.quickShare.lastPath = null;
  target.quickShare.lastSizeBytes = null;
  target.quickShare.resolution = resolution;
  try {
    const res = await startQuickShareRpc({
      projectId: target.projectId,
      resolution,
      sourceMode: target.sourceMode,
      compositionId:
        target.sourceMode === 'live'
          ? target.liveCompositionId || studio.activeComp?.composition_id || undefined
          : undefined,
      versionId: target.sourceMode === 'render' ? target.versionId || undefined : undefined,
    });
    if (res.cancelled) return;
    target.quickShare.running = true;
    target.quickShare.busyOtherProject = false;
    target.quickShare.progress = 0.04;
    target.quickShare.message = `Préparation du partage rapide ${resolution}p…`;
    app.notify('info', `Export partage rapide ${resolution}p démarré…`);
  } catch (error) {
    const msg = reviewErrorMessage(error, 'Impossible de démarrer le partage rapide.');
    target.quickShare.error = msg;
    app.notify('error', msg);
  }
}

export async function pushCloudReviewPackAction(
  target: Pick<VideoReviewActionTarget, 'projectId' | 'notice'>,
  resolution: QuickShareResolution,
): Promise<void> {
  if (!target.projectId) {
    app.notify('error', 'Sélectionne d’abord un projet actif.');
    return;
  }
  const compositionId = studio.activeComp?.composition_id || undefined;
  await visionMissions.pushToOutbox({
    projectId: target.projectId,
    compositionId,
    resolution,
    includeStoryboard: true,
  });
}

export async function cancelQuickShareAction(target: VideoReviewActionTarget): Promise<void> {
  try {
    const res = await cancelQuickShareRpc();
    target.quickShare.message = res.message;
    if (!res.cancelled) {
      target.quickShare.running = false;
    }
  } catch (error) {
    target.quickShare.running = false;
    target.quickShare.error = reviewErrorMessage(error, 'L’annulation du partage rapide a échoué.');
  }
}

export async function syncQuickShareStatusAction(target: VideoReviewActionTarget): Promise<void> {
  if (!target.projectId) {
    target.quickShare = createQuickShareUiState();
    return;
  }
  try {
    const snap = await fetchQuickShareStatusRpc({ projectId: target.projectId });
    target.quickShare.running = Boolean(snap.running);
    target.quickShare.busyOtherProject = Boolean(snap.busyOtherProject);
    if (snap.resolution === 240 || snap.resolution === 360) {
      target.quickShare.resolution = snap.resolution;
    }
    target.quickShare.progress = snap.progress ?? 0;
    target.quickShare.message = snap.message ?? '';
    target.quickShare.error = snap.error ?? null;
    if (!snap.running && !snap.busyOtherProject && snap.outputPath && !snap.error && snap.sizeBytes) {
      target.quickShare.lastPath = snap.outputPath;
      target.quickShare.lastSizeBytes = snap.sizeBytes;
    } else {
      target.quickShare.lastPath = null;
      target.quickShare.lastSizeBytes = null;
    }
  } catch {
    // Statut facultatif au montage de la vue.
  }
}

export function applyQuickShareProgressAction(
  target: VideoReviewActionTarget,
  payload: QuickShareProgressPayload,
): void {
  if (payload.projectId && payload.projectId !== target.projectId) {
    target.quickShare.busyOtherProject = true;
    return;
  }
  target.quickShare.running = true;
  target.quickShare.busyOtherProject = false;
  if (payload.resolution === 240 || payload.resolution === 360) {
    target.quickShare.resolution = payload.resolution;
  }
  target.quickShare.progress = Math.max(0, Math.min(1, payload.progress ?? 0));
  target.quickShare.message = payload.message || `Export ${target.quickShare.resolution}p en cours…`;
}

export function applyQuickShareFinishedAction(
  target: VideoReviewActionTarget,
  payload: QuickShareFinishedPayload,
): void {
  if (payload.projectId && payload.projectId !== target.projectId) {
    target.quickShare.busyOtherProject = false;
    return;
  }
  target.quickShare.running = false;
  target.quickShare.busyOtherProject = false;
  if (payload.ok && payload.outputPath) {
    target.quickShare.progress = 1;
    target.quickShare.lastPath = payload.outputPath;
    target.quickShare.lastSizeBytes = payload.sizeBytes ?? null;
    target.quickShare.error = null;
    const fileName = payload.outputPath.split(/[\\/]/).pop() || 'partage.mp4';
    const sizeText = formatQuickShareSize(payload.sizeBytes);
    const label = sizeText
      ? `Partage ${payload.resolution}p prêt : ${fileName} (${sizeText}).`
      : `Partage ${payload.resolution}p prêt : ${fileName}.`;
    target.quickShare.message = label;
    target.notice = label;
    app.notify('success', label);
  } else if (payload.cancelled) {
    target.quickShare.progress = 0;
    target.quickShare.error = null;
    target.quickShare.message = 'Partage rapide annulé.';
    app.notify('info', 'Partage rapide annulé.');
  } else {
    target.quickShare.progress = 0;
    const msg = payload.error || 'Le partage rapide a échoué.';
    target.quickShare.error = msg;
    target.quickShare.message = '';
    app.notify('error', msg);
  }
}

/**
 * Réinitialise uniquement l'état local du compositeur lors d'un changement de chronologie
 * ou de source (`Direct ↔ Rendus`), en sauvegardant d'abord tout brouillon modifié sans
 * jamais appeler `discardDraftRpc`.
 */
export function suspendComposerForSwitchAction(
  target: VideoReviewActionTarget,
  saveDraftFn: typeof saveDraftRpc = saveDraftRpc,
): boolean {
  let flushed = false;
  if (target.draftDirty && target.draftAnchor && target.projectId && target.versionId) {
    flushed = true;
    void saveDraftFn({
      projectId: target.projectId,
      versionId: target.versionId,
      proof: target.draftAnchor,
      body: target.draftText,
    }).catch(() => undefined);
  }
  target.composing = false;
  target.draftAnchor = null;
  target.draftText = '';
  target.draftDirty = false;
  target.draftSaveError = null;
  target.proofError = null;
  target.clearDraftAnnotation();
  target.clearDraftTimer();
  return flushed;
}

export function setSourceModeAction(
  target: VideoReviewActionTarget,
  mode: ReviewSourceMode,
  saveDraftFn: typeof saveDraftRpc = saveDraftRpc,
): void {
  target.sourceModeExplicit = true;
  if (target.sourceMode === mode) return;
  if (target.composing || target.draftDirty) {
    suspendComposerForSwitchAction(target, saveDraftFn);
  }
  target.selectedCommentId = null;
  target.correctionReview = null;
  target.sourceMode = mode;
  if (mode === 'live') {
    if (studio.activeComp) {
      void target.loadLiveReview(studio.activeComp.composition_id);
    }
    return;
  }
  if (target.versionId && target.versionId === target.liveVersionId) {
    target.versionId = '';
  }
  void target.refresh();
}
