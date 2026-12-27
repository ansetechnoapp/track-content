import { app } from './state.svelte';
import { studio } from './studio.svelte';
import { visuals } from './visualsStore.svelte';

const text = (value: unknown): string => (typeof value === 'string' ? value.trim() : '');

/** Pilote réellement le panneau « Visuels du script » ; toute action inconnue est refusée. */
export async function handleStudioScriptVisualsControl(
  cmd: Record<string, unknown>,
): Promise<Record<string, unknown>> {
  const op = (
    cmd.operation && typeof cmd.operation === 'object' ? cmd.operation : {}
  ) as Record<string, unknown>;
  const action = text(op.action);
  const projectId = app.activeProject.projectId;
  if (!projectId) throw new Error('Aucun projet actif pour les visuels du script.');
  if (text(cmd.project_id) && cmd.project_id !== projectId) {
    throw new Error(`Le projet ${text(cmd.project_id)} n’est pas celui affiché dans le Studio.`);
  }

  const placementId = text(op.placement_id) || text(op.shot_id);
  const passageId = text(op.passage_id) || text(op.scene_id);
  const candidateId = text(op.candidate_id);
  const known = ['select', 'select_shot', 'select_scene', 'seek', 'refresh', 'reload_document', 'save_draft'];
  if (!known.includes(action)) throw new Error(`Action visuels du script inconnue: ${action || '(vide)'}`);

  if (app.studioView !== 'script_visuals') app.openStudioView('script_visuals');

  if (action === 'seek') {
    const us = op.playhead_us;
    if (typeof us !== 'number' || !Number.isFinite(us) || us < 0) throw new Error('playhead_us manquant pour seek.');
    studio.seek(us);
    return { action, playhead_us: us };
  }

  const reload = action === 'refresh' || action === 'reload_document';
  if (action === 'reload_document' && visuals.externalRevisionPending && op.confirm_discard_dirty !== true) {
    throw new Error('Une révision externe attend : confirme avec confirm_discard_dirty=true.');
  }
  await visuals.ensureLoaded(projectId, studio.activeCompId, reload);
  if (visuals.error) throw new Error(visuals.error);
  const doc = visuals.state?.document;
  if (!doc) throw new Error('Document de visuels introuvable pour ce projet.');

  if (reload) {
    visuals.externalRevisionPending = false;
    return { action, revision: doc.revision };
  }
  if (action === 'save_draft') {
    // Chaque édition part aussitôt dans le store révisionné : il n'y a jamais de brouillon en attente.
    if (visuals.externalRevisionPending) throw new Error('Une révision externe attend : recharge le document.');
    return { action, revision: doc.revision, dirty: false };
  }

  if (action === 'select_shot' && !placementId) throw new Error('shot_id manquant pour select_shot.');
  if (action === 'select_scene' && !passageId) throw new Error('scene_id manquant pour select_scene.');
  if (!placementId && !passageId && !candidateId) throw new Error('Aucun identifiant à sélectionner.');
  if (placementId && !doc.placements.some((p) => p.placement_id === placementId)) {
    throw new Error(`Visuel introuvable: ${placementId}`);
  }
  if (passageId && !doc.passages.some((p) => p.passage_id === passageId)) {
    throw new Error(`Passage introuvable: ${passageId}`);
  }
  if (candidateId && !doc.candidates.some((c) => c.candidate_id === candidateId)) {
    throw new Error(`Candidat introuvable: ${candidateId}`);
  }
  if (passageId) visuals.selectPassage(passageId);
  if (placementId) visuals.selectPlacement(placementId);
  if (candidateId) visuals.selectedCandidateId = candidateId;
  return {
    action,
    placement_id: placementId || null,
    passage_id: passageId || null,
    candidate_id: candidateId || null,
  };
}
