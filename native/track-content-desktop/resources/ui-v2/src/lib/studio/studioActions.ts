import { bridge } from '../ipc';
import { app } from '../state.svelte';
import type {
  Composition,
  RenderStatus,
  SkillItem,
  SourcingItem,
  StudioBootstrapData,
  VideoMontageSkillsPayload,
} from '../types';
import type { ExtendedComposition } from './studioTypes';
import { buildClipContextPayload, buildWorkAreaPromptText } from './studioHelpers';

export interface StudioActionsHost {
  data: StudioBootstrapData | null;
  activeCompId: string | null;
  readonly activeComp: ExtendedComposition | null;
  saving: boolean;
  playheadUs: number;
  selectedClipIds: string[];
  skillSections: Record<string, VideoMontageSkillsPayload>;
  skillEditModal: { mode: 'create' | 'edit'; item: Partial<SkillItem>; section?: 'audio' | 'video_montage' | 'text_motion' } | null;
  sourcingQuery: string;
  sourcingProvider: string;
  sourcingMediaType: string;
  sourcingBusy: boolean;
  sourcingReqId: string | null;
  sourcingStatusMsg: string;
  sourcingItems: SourcingItem[];
  pollTimer: number | null;
  bootstrap(): Promise<void>;
}

export async function renameChronologyAction(
  host: StudioActionsHost,
  compositionId: string,
  name: string,
): Promise<void> {
  const trimmed = name.trim();
  if (!trimmed) return;
  host.saving = true;
  try {
    const res = await bridge.call<{ composition: Composition }>('studio.composition.update_meta', {
      projectId: app.activeProject.projectId,
      compositionId,
      name: trimmed,
    });
    if (res?.composition && host.data) {
      host.data = {
        ...host.data,
        compositions: host.data.compositions.map((c) =>
          c.composition_id === compositionId ? res.composition : c,
        ),
      };
      app.notify('success', `Chronologie renommée en « ${trimmed} ».`);
    }
  } catch (err) {
    app.notify('error', err instanceof Error ? err.message : 'Renommage impossible.');
  } finally {
    host.saving = false;
  }
}

export async function duplicateChronologyAction(
  host: StudioActionsHost,
  compositionId: string,
): Promise<void> {
  host.saving = true;
  try {
    const res = await bridge.call<{ composition: Composition }>('studio.composition.duplicate', {
      projectId: app.activeProject.projectId,
      compositionId,
    });
    if (res?.composition) {
      await host.bootstrap();
      host.activeCompId = res.composition.composition_id;
      app.notify('success', `Chronologie dupliquée (« ${res.composition.name} »).`);
    }
  } catch (err) {
    app.notify('error', err instanceof Error ? err.message : 'Duplication impossible.');
  } finally {
    host.saving = false;
  }
}

/** Réponse ou événement d'ordre : identifiants, ou compositions complètes (ancien backend). */
export interface CompositionOrderPayload {
  compositionIds?: string[];
  compositions?: Composition[];
}

export function applyCompositionOrder(
  host: StudioActionsHost,
  { compositionIds, compositions }: CompositionOrderPayload,
): void {
  if (!host.data) return;
  const activeId = host.activeComp?.composition_id;
  if (activeId && !host.activeCompId) host.activeCompId = activeId;
  if (!compositionIds) {
    if (compositions) host.data = { ...host.data, compositions };
    return;
  }
  const byId = new Map(host.data.compositions.map((c) => [c.composition_id, c]));
  const ordered = compositionIds.flatMap((id) => byId.get(id) ?? []);
  if (ordered.length !== byId.size || compositionIds.length !== byId.size) {
    void host.bootstrap();
    return;
  }
  host.data = { ...host.data, compositions: ordered };
}

export async function pinChronologyAction(
  host: StudioActionsHost,
  compositionId: string,
): Promise<void> {
  host.saving = true;
  try {
    const res = await bridge.call<CompositionOrderPayload>('studio.composition.pin', {
      projectId: app.activeProject.projectId,
      compositionId,
    });
    if (res && host.data) {
      applyCompositionOrder(host, res);
      app.notify('success', 'Définie comme chronologie principale.');
    }
  } catch (err) {
    app.notify('error', err instanceof Error ? err.message : 'Épinglage impossible.');
  } finally {
    host.saving = false;
  }
}

export async function reorderChronologiesAction(
  host: StudioActionsHost,
  compositionIds: string[],
): Promise<void> {
  if (!host.data) return;
  const previousCompositions = host.data.compositions;
  const byId = new Map(previousCompositions.map((c) => [c.composition_id, c]));
  const optimistic = compositionIds
    .map((id) => byId.get(id))
    .filter((c): c is Composition => Boolean(c));
  if (optimistic.length !== previousCompositions.length) return;

  const activeId = host.activeComp?.composition_id ?? null;
  if (activeId && !host.activeCompId) {
    host.activeCompId = activeId;
  }
  host.data = { ...host.data, compositions: optimistic };
  host.saving = true;
  try {
    const res = await bridge.call<CompositionOrderPayload>('studio.composition.reorder', {
      projectId: app.activeProject.projectId,
      compositionIds,
    });
    if (res) applyCompositionOrder(host, res);
  } catch (err) {
    if (host.data) {
      host.data = { ...host.data, compositions: previousCompositions };
    }
    app.notify('error', err instanceof Error ? err.message : 'Réorganisation impossible.');
  } finally {
    host.saving = false;
  }
}

function applySkillsPayload(
  host: StudioActionsHost,
  section: string,
  updated: VideoMontageSkillsPayload,
): void {
  if (section !== 'video_montage') {
    host.skillSections = { ...host.skillSections, [section]: updated };
    return;
  }
  if (host.data) host.data = { ...host.data, videoMontageSkills: updated };
}

export async function loadSkillsSectionAction(
  host: StudioActionsHost,
  section: string,
): Promise<void> {
  if (section === 'video_montage' || host.skillSections[section]) return;
  try {
    const payload = await bridge.call<VideoMontageSkillsPayload>('studio.skills.list', {
      section,
    });
    host.skillSections = { ...host.skillSections, [section]: payload };
  } catch (err) {
    app.notify('error', err instanceof Error ? err.message : 'Skills indisponibles.');
  }
}

export async function saveSkillAction(
  host: StudioActionsHost,
  payload: Partial<SkillItem>,
  isEdit: boolean,
  section = 'video_montage',
): Promise<void> {
  try {
    const method = isEdit ? 'studio.skills.update' : 'studio.skills.create';
    const updated = await bridge.call<VideoMontageSkillsPayload>(method, {
      section,
      ...payload,
    });
    applySkillsPayload(host, section, updated);
    host.skillEditModal = null;
    app.notify('success', isEdit ? 'Skill mis à jour.' : 'Skill créé.');
  } catch (err) {
    app.notify('error', err instanceof Error ? err.message : 'Enregistrement du skill impossible.');
  }
}

export async function softDeleteSkillAction(
  host: StudioActionsHost,
  id: string,
  deleted: boolean,
  section = 'video_montage',
): Promise<void> {
  try {
    const updated = await bridge.call<VideoMontageSkillsPayload>('studio.skills.soft_delete', {
      section,
      id,
      deleted,
    });
    applySkillsPayload(host, section, updated);
  } catch (err) {
    app.notify('error', err instanceof Error ? err.message : 'Action impossible.');
  }
}

export async function restoreAllSkillsAction(
  host: StudioActionsHost,
  section = 'video_montage',
): Promise<void> {
  try {
    const updated = await bridge.call<VideoMontageSkillsPayload>('studio.skills.restore_all', {
      section,
    });
    applySkillsPayload(host, section, updated);
    app.notify('success', 'Tous les skills masqués ont été restaurés.');
  } catch (err) {
    app.notify('error', err instanceof Error ? err.message : 'Restauration impossible.');
  }
}

export async function hardDeleteSkillAction(
  host: StudioActionsHost,
  id: string,
  section = 'video_montage',
): Promise<void> {
  try {
    const updated = await bridge.call<VideoMontageSkillsPayload>('studio.skills.hard_delete', {
      section,
      id,
    });
    applySkillsPayload(host, section, updated);
    app.notify('info', 'Skill supprimé définitivement.');
  } catch (err) {
    app.notify('error', err instanceof Error ? err.message : 'Suppression impossible.');
  }
}

export async function copySkillPromptAction(
  host: StudioActionsHost,
  skillId: string,
  section = 'video_montage',
): Promise<void> {
  const comp = host.activeComp;
  if (!comp) {
    app.notify('error', 'Ouvre un montage pour générer la consigne agent.');
    return;
  }
  try {
    const res = await bridge.call<{ prompt: string; skillName: string }>(
      'studio.skills.copy_prompt',
      {
        section,
        skillId,
        compositionId: comp.composition_id,
        playheadUs: Math.round(host.playheadUs),
        selectedClipIds: host.selectedClipIds,
      },
    );
    await navigator.clipboard?.writeText(res.prompt).catch(() => undefined);
    app.notify('success', `Consigne copiée (${res.skillName}).`);
  } catch (err) {
    app.notify('error', err instanceof Error ? err.message : 'Copie de consigne impossible.');
  }
}

function startSourcingPoll(host: StudioActionsHost): void {
  if (host.pollTimer !== null) return;
  host.pollTimer = window.setInterval(() => {
    void pollSourcingTick(host);
  }, 900);
}

async function pollSourcingTick(host: StudioActionsHost): Promise<void> {
  let keepPolling = false;
  if (host.sourcingBusy && host.sourcingReqId) {
    try {
      const res = await bridge.call<{
        status: string;
        statusMessage?: string;
        items?: SourcingItem[];
      }>('studio.sourcing.poll', { requestId: host.sourcingReqId });
      if (res.items && res.items.length > 0) host.sourcingItems = res.items;
      host.sourcingStatusMsg = res.statusMessage || res.status;
      if (res.status === 'completed' || res.status === 'failed') {
        host.sourcingBusy = false;
      } else {
        keepPolling = true;
      }
    } catch {
      host.sourcingBusy = false;
    }
  }

  for (const item of host.sourcingItems) {
    if (item.dlReqId && item.dlStatus !== 'completed' && item.dlStatus !== 'failed') {
      try {
        const dl = await bridge.call<{ status: string; localPath?: string }>(
          'studio.sourcing.poll',
          { requestId: item.dlReqId },
        );
        host.sourcingItems = host.sourcingItems.map((it) =>
          it.mediaId === item.mediaId
            ? { ...it, dlStatus: dl.status, localPath: dl.localPath ?? it.localPath }
            : it,
        );
        if (dl.status === 'completed' && dl.localPath) {
          void host.bootstrap();
          app.notify('success', `Téléchargé : ${item.title || item.mediaId}`);
        } else if (dl.status !== 'failed') {
          keepPolling = true;
        }
      } catch {
        // ignore
      }
    }
  }

  if (!keepPolling && host.pollTimer !== null) {
    window.clearInterval(host.pollTimer);
    host.pollTimer = null;
  }
}

export async function searchSourcingAction(host: StudioActionsHost): Promise<void> {
  const q = host.sourcingQuery.trim();
  if (!q) return;
  host.sourcingBusy = true;
  host.sourcingStatusMsg = 'Recherche en cours…';
  try {
    const res = await bridge.call<{
      requestId: string;
      status: string;
      statusMessage?: string;
      items?: SourcingItem[];
    }>('studio.sourcing.search', {
      projectId: app.activeProject.projectId,
      provider: host.sourcingProvider,
      mediaType: host.sourcingMediaType,
      query: q,
    });
    host.sourcingReqId = res.requestId;
    host.sourcingItems = res.items ?? [];
    host.sourcingStatusMsg = res.statusMessage || res.status;
    if (res.status !== 'completed' && res.status !== 'failed') {
      startSourcingPoll(host);
    } else {
      host.sourcingBusy = false;
    }
  } catch (err) {
    host.sourcingBusy = false;
    host.sourcingStatusMsg = err instanceof Error ? err.message : 'Recherche impossible.';
    app.notify('error', host.sourcingStatusMsg);
  }
}

export async function downloadSourcingItemAction(
  host: StudioActionsHost,
  mediaId: string,
): Promise<void> {
  if (!host.sourcingReqId) return;
  try {
    const res = await bridge.call<{
      requestId: string;
      status: string;
      localPath?: string;
    }>('studio.sourcing.download', {
      projectId: app.activeProject.projectId,
      provider: host.sourcingProvider,
      sourceRequestId: host.sourcingReqId,
      mediaId,
    });
    host.sourcingItems = host.sourcingItems.map((it) =>
      it.mediaId === mediaId
        ? { ...it, dlReqId: res.requestId, dlStatus: res.status, localPath: res.localPath }
        : it,
    );
    if (res.localPath) {
      await host.bootstrap();
      app.notify('success', 'Média téléchargé dans le hub du projet.');
    } else {
      startSourcingPoll(host);
    }
  } catch (err) {
    app.notify('error', err instanceof Error ? err.message : 'Téléchargement impossible.');
  }
}

export async function exportActiveCompositionAction(host: StudioActionsHost): Promise<void> {
  if (app.renderStatus.running) {
    await cancelExportAction();
    return;
  }
  const comp = host.activeComp;
  if (!comp) {
    app.notify('error', 'Aucun montage actif à exporter.');
    return;
  }
  try {
    const status = await bridge.call<RenderStatus>('studio.composition.export', {
      projectId: app.activeProject.projectId,
      compositionId: comp.composition_id,
    });
    app.renderStatus = status;
    app.notify('info', 'Export du montage lancé…');
  } catch (err) {
    app.notify('error', err instanceof Error ? err.message : 'Lancement de l’export impossible.');
  }
}

export async function cancelExportAction(): Promise<void> {
  try {
    const status = await bridge.call<RenderStatus>('studio.composition.export_cancel');
    app.renderStatus = status;
    app.notify('info', 'Annulation du rendu demandée.');
  } catch (err) {
    app.notify('error', err instanceof Error ? err.message : 'Annulation impossible.');
  }
}

export interface StudioClipActionsHost extends StudioActionsHost {
  readonly allClips: import('./studioTypes').UnifiedClipRef[];
  selectedClipId: string | null;
  mainTrackMagnet: boolean;
  mutate(method: string, params: Record<string, unknown>, pushUndo?: boolean): Promise<Record<string, unknown> | null>;
  selectClip(id: string | null): void;
  controlledTrackIds(trackId: string): string[];
  workArea: { inUs: number | null; outUs: number | null; trackIds: string[] | null };
}

export async function moveClipsAction(
  host: StudioClipActionsHost,
  opts: {
    clipIds: string[];
    deltaUs: number;
    anchorClipId?: string;
    targetTrackId?: string;
    createTrackOnDrop?: boolean;
    insertTrackAtIndex?: number;
  },
): Promise<void> {
  if (opts.clipIds.length === 0) return;
  await host.mutate('studio.composition.move_clips', {
    clipIds: opts.clipIds,
    deltaUs: Math.round(opts.deltaUs),
    ...(opts.anchorClipId ? { anchorClipId: opts.anchorClipId } : {}),
    ...(opts.targetTrackId ? { targetTrackId: opts.targetTrackId } : {}),
    ...(opts.createTrackOnDrop ? { createTrackOnDrop: true } : {}),
    ...(opts.insertTrackAtIndex !== undefined
      ? { insertTrackAtIndex: opts.insertTrackAtIndex }
      : {}),
    mainTrackMagnet: host.mainTrackMagnet,
  });
}

export async function setTrackFieldAction(
  host: StudioClipActionsHost,
  trackIds: string[],
  field: 'locked' | 'visible' | 'muted',
  value: boolean,
): Promise<void> {
  const comp = host.activeComp;
  if (!comp || trackIds.length === 0) return;
  const changing = trackIds.filter((id) => {
    const track = comp.tracks.find((t) => t.track_id === id);
    return track ? track[field] !== value : false;
  });
  if (changing.length === 0) return;
  for (let index = 0; index < changing.length; index += 1) {
    await host.mutate(
      'studio.composition.toggle_track',
      { trackId: changing[index], field, value },
      index === 0,
    );
  }
}

export async function deleteSideAction(
  host: StudioClipActionsHost,
  side: 'left' | 'right',
): Promise<void> {
  if (!host.selectedClipId) return;
  const res = await host.mutate('studio.composition.delete_side', {
    clipId: host.selectedClipId,
    side,
    playheadUs: Math.round(host.playheadUs),
    rippleMainTrack: host.mainTrackMagnet,
  });
  if (res?.selectedClipId) {
    host.selectClip(String(res.selectedClipId));
    app.notify('success', side === 'left' ? 'Segment gauche supprimé.' : 'Segment droit supprimé.');
  }
}

export async function deleteSelectedClipAction(
  host: StudioClipActionsHost,
  ripple = false,
): Promise<void> {
  const targets =
    host.selectedClipIds.length > 0
      ? [...host.selectedClipIds]
      : host.selectedClipId
        ? [host.selectedClipId]
        : [];
  if (targets.length === 0) return;
  const comp = host.activeComp;
  const mainTrackId = comp?.tracks[0]?.track_id;
  const mainTrackMagnet = !ripple && host.mainTrackMagnet && (comp?.image_sequencers?.length ?? 0) === 0;
  const allOnMainTrack =
    mainTrackMagnet &&
    Boolean(mainTrackId) &&
    targets.every((clipId) => host.allClips.find((c) => c.clipId === clipId)?.trackId === mainTrackId);
  const useRipple = ripple || allOnMainTrack;
  const res = await host.mutate('studio.composition.delete_clips', {
    clipIds: targets,
    ripple: useRipple,
  });
  if (!res) return;
  host.selectClip(null);
  app.notify('info', useRipple ? 'Clip(s) supprimé(s) avec raccord.' : 'Clip(s) supprimé(s).');
}

export async function duplicateClipAction(
  host: StudioClipActionsHost,
  targetClipId?: string,
): Promise<void> {
  const clipId = targetClipId ?? host.selectedClipId;
  if (!clipId) return;
  const res = await host.mutate('studio.composition.duplicate_clip', { clipId });
  if (res?.duplicatedClipId) {
    host.selectClip(String(res.duplicatedClipId));
    app.notify('success', 'Clip dupliqué.');
  }
}

export async function toggleClipDisabledAction(
  host: StudioClipActionsHost,
  targetClipId?: string,
): Promise<void> {
  const clipId = targetClipId ?? host.selectedClipId;
  const c = host.activeComp;
  if (!clipId || !c) return;
  const isDisabled = c.disabled_clip_ids?.includes(clipId) ?? false;
  await host.mutate('studio.composition.update_clip', { clipId, disabled: !isDisabled });
}

export async function toggleClipMuteSourceAction(
  host: StudioClipActionsHost,
  targetClipId?: string,
): Promise<void> {
  const clipId = targetClipId ?? host.selectedClipId;
  const c = host.activeComp;
  if (!clipId || !c) return;
  const isMuted = c.source_audio_muted_clip_ids?.includes(clipId) ?? false;
  await host.mutate('studio.composition.update_clip', { clipId, mutedSourceAudio: !isMuted });
}

export async function transferTrackAction(
  host: StudioClipActionsHost,
  trackId: string,
  mode: 'copy' | 'move',
  targetCompositionId?: string,
): Promise<void> {
  const res = await host.mutate('studio.composition.transfer_track', {
    trackId,
    mode,
    targetCompositionId,
  });
  if (res) {
    await host.bootstrap();
    app.notify(
      'success',
      mode === 'move' ? 'Piste déplacée vers la chronologie cible.' : 'Piste copiée vers la chronologie cible.',
    );
  }
}

export interface StudioMediaActionsHost extends StudioClipActionsHost {
  shareTargets: import('./studioTypes').ShareTarget[];
  importingMedia: boolean;
  templateTransparentBg: boolean;
  dirty: boolean;
  replaceComposition(next: Composition): void;
}

export async function shareSelectionAction(host: StudioMediaActionsHost): Promise<void> {
  const comp = host.activeComp;
  if (!comp) return;
  if (host.shareTargets.length === 0 && !host.selectedClipId) {
    app.notify('error', 'Sélectionne un clip ou une plage dans la timeline.');
    return;
  }
  const res = await bridge.call<{
    folder: string;
    manifestPath: string;
    summaryPath: string;
    clipboardText: string;
    targetLabel: string;
  }>('studio.composition.share_selection', {
    projectId: app.activeProject.projectId,
    projectTitle: app.activeProject.title,
    compositionId: comp.composition_id,
    playheadUs: Math.round(host.playheadUs),
    dirty: host.dirty,
    fallbackClipId: host.selectedClipId,
    targets: host.shareTargets,
  });
  await navigator.clipboard?.writeText(res.clipboardText).catch(() => undefined);
  app.notify('success', `Sélection partagée (${res.targetLabel}) — références copiées.`);
}

export async function pickImportMediaAction(host: StudioMediaActionsHost): Promise<void> {
  const comp = host.activeComp;
  if (!comp) {
    app.notify('error', 'Crée d’abord un montage avant d’importer des médias.');
    return;
  }
  host.importingMedia = true;
  try {
    const res = await bridge.call<{
      cancelled: boolean;
      importedCount: number;
      errors?: string[];
      composition?: Composition;
      hubMedia?: StudioBootstrapData['hubMedia'];
    }>('studio.media.pick_import', {
      projectId: app.activeProject.projectId,
      compositionId: comp.composition_id,
    });
    if (res.cancelled) return;
    if (res.composition) host.replaceComposition(res.composition);
    if (res.hubMedia && host.data) {
      host.data = { ...host.data, hubMedia: res.hubMedia };
    }
    if (res.importedCount > 0) {
      app.notify(
        'success',
        `${res.importedCount} média${res.importedCount > 1 ? 's' : ''} importé${res.importedCount > 1 ? 's' : ''}.`,
      );
    }
    if (res.errors && res.errors.length > 0) {
      app.notify('error', res.errors[0]);
    }
  } catch (err) {
    app.notify('error', err instanceof Error ? err.message : 'Import natif impossible.');
  } finally {
    host.importingMedia = false;
  }
}

export async function insertMediaAssetAction(
  host: StudioClipActionsHost,
  opts: {
    assetId?: string;
    sourcePath?: string;
    kind?: string;
    startUs?: number;
    trackId?: string;
    createTrackOnDrop?: boolean;
  },
): Promise<void> {
  const res = await host.mutate('studio.composition.insert_media', {
    assetId: opts.assetId,
    sourcePath: opts.sourcePath,
    kind: opts.kind,
    startUs: Math.round(opts.startUs ?? host.playheadUs),
    trackId: opts.trackId,
    ...(opts.createTrackOnDrop ? { createTrackOnDrop: true } : {}),
  });
  if (res?.createdClipId) {
    host.selectClip(String(res.createdClipId));
    app.notify('success', 'Média inséré sur la timeline.');
  }
}

export async function addTextPresetAction(
  host: StudioClipActionsHost,
  presetKind: string,
  startUs?: number,
  trackId?: string,
  createTrackOnDrop = false,
): Promise<void> {
  const res = await host.mutate('studio.composition.add_text', {
    preset: presetKind,
    startUs: Math.round(startUs ?? host.playheadUs),
    trackId,
    ...(createTrackOnDrop ? { createTrackOnDrop: true } : {}),
  });
  if (res?.createdClipId) {
    host.selectClip(String(res.createdClipId));
    app.notify('success', 'Titre inséré sur la timeline.');
  }
}

export async function toggleEffectOnClipAction(
  host: StudioClipActionsHost,
  effectKind: string,
  targetClipId?: string,
): Promise<void> {
  const clipId = targetClipId ?? host.selectedClipId;
  if (!clipId) {
    app.notify('info', 'Sélectionne d’abord un clip ou dépose l’effet sur la timeline.');
    return;
  }
  const res = await host.mutate('studio.composition.update_clip', {
    clipId,
    addEffectKind: effectKind,
  });
  if (res) app.notify('success', 'Effet mis à jour sur le clip.');
}

export async function applyTemplateAction(
  host: StudioMediaActionsHost,
  templateId: string,
  opts?: { startUs?: number; transparentBackground?: boolean },
): Promise<void> {
  const res = await host.mutate('studio.template.apply', {
    templateId,
    startUs: Math.round(opts?.startUs ?? host.playheadUs),
    transparentBackground: opts?.transparentBackground ?? host.templateTransparentBg,
  });
  if (res) app.notify('success', 'Template appliqué sur la timeline.');
}

export async function applyTemplateBrickAction(
  host: StudioClipActionsHost,
  templateId: string,
  trackName: string,
  startUs?: number,
  targetTrackId?: string,
  createTrackOnDrop = false,
): Promise<void> {
  const res = await host.mutate('studio.template.apply_component', {
    templateId,
    trackName,
    startUs: Math.round(startUs ?? host.playheadUs),
    targetTrackId,
    ...(createTrackOnDrop ? { createTrackOnDrop: true } : {}),
  });
  if (res) app.notify('success', `Brique « ${trackName} » insérée.`);
}

export function toggleShareRangeTrackAction(
  host: StudioMediaActionsHost,
  index: number,
  trackId: string,
): void {
  const allIds = host.activeComp?.tracks.map((t) => t.track_id) ?? [];
  host.shareTargets = host.shareTargets.map((target, i) => {
    if (i !== index || target.kind !== 'range') return target;
    const selected = target.trackIds ?? allIds;
    const next = selected.includes(trackId)
      ? selected.filter((id) => id !== trackId)
      : [...selected, trackId];
    if (next.length === 0 || next.length === allIds.length) {
      return { ...target, trackIds: null };
    }
    const ordered = allIds.filter((id) => next.includes(id));
    return { ...target, trackIds: ordered };
  });
}

export function setShareRangeAllTracksAction(host: StudioMediaActionsHost, index: number): void {
  host.shareTargets = host.shareTargets.map((target, i) =>
    i === index && target.kind === 'range' ? { ...target, trackIds: null } : target,
  );
}

export function addShareRangeAction(
  host: StudioMediaActionsHost,
  startUs: number,
  endUs: number,
): void {
  const a = Math.max(0, Math.min(startUs, endUs));
  const b = Math.max(a + 100_000, Math.max(startUs, endUs));
  host.shareTargets = [...host.shareTargets, { kind: 'range', startUs: a, endUs: b, trackIds: null }];
}

export function toggleShareClipAction(host: StudioMediaActionsHost, clipId: string): void {
  const idx = host.shareTargets.findIndex((t) => t.kind === 'clip' && t.clipId === clipId);
  if (idx >= 0) {
    host.shareTargets = host.shareTargets.filter((_, i) => i !== idx);
  } else {
    host.shareTargets = [...host.shareTargets, { kind: 'clip', clipId }];
  }
}

export async function importDroppedFilesAction(
  host: StudioMediaActionsHost,
  files: FileList | File[],
  opts: {
    startUs?: number;
    trackId?: string;
    createTrack?: boolean;
    insertOnTimeline?: boolean;
  } = {},
): Promise<void> {
  const list = Array.from(files);
  if (list.length === 0) return;
  const comp = host.activeComp;
  if (!comp) {
    app.notify('error', 'Crée d’abord un montage avant de déposer des fichiers.');
    return;
  }
  host.importingMedia = true;
  let importedCount = 0;
  let lastCreatedClipId: string | null = null;
  let nextStartUs = Math.max(0, Math.round(opts.startUs ?? host.playheadUs));
  try {
    for (let idx = 0; idx < list.length; idx += 1) {
      const file = list[idx];
      const res = await bridge.uploadDroppedMedia<{
        composition?: Composition;
        createdClipId?: string | null;
        hubMedia?: StudioBootstrapData['hubMedia'];
      }>(file, {
        projectId: app.activeProject.projectId,
        compositionId: comp.composition_id,
        startUs: nextStartUs,
        trackId: opts.trackId,
        createTrack: idx === 0 && Boolean(opts.createTrack),
        insertOnTimeline: opts.insertOnTimeline !== false,
      });
      if (res?.composition) host.replaceComposition(res.composition);
      if (res?.hubMedia && host.data) {
        host.data = { ...host.data, hubMedia: res.hubMedia };
      }
      if (res?.createdClipId) {
        lastCreatedClipId = res.createdClipId;
        const created = host.allClips.find((c) => c.clipId === res.createdClipId);
        if (created) nextStartUs = created.startUs + created.durationUs;
      }
      importedCount += 1;
    }
    if (lastCreatedClipId) host.selectClip(lastCreatedClipId);
    if (importedCount > 0) {
      app.notify(
        'success',
        opts.insertOnTimeline === false
          ? `${importedCount} média${importedCount > 1 ? 's' : ''} importé${importedCount > 1 ? 's' : ''} dans le projet.`
          : `${importedCount} média${importedCount > 1 ? 's' : ''} importé${importedCount > 1 ? 's' : ''} sur la timeline.`,
      );
    }
  } catch (err) {
    app.notify('error', err instanceof Error ? err.message : 'Import des fichiers déposés impossible.');
  } finally {
    host.importingMedia = false;
  }
}

export async function pasteTrackAction(
  host: StudioClipActionsHost,
  sourceTrackId: string,
  targetTrackId: string,
  mode: 'duplicate_preserve' | 'duplicate_playhead' | 'merge',
): Promise<void> {
  const res = await host.mutate('studio.composition.paste_track', {
    sourceTrackId,
    targetTrackId,
    mode,
    playheadUs: Math.round(host.playheadUs),
  });
  if (res) {
    app.notify(
      'success',
      mode === 'merge' ? 'Piste fusionnée dans la piste cible.' : 'Piste collée sur une nouvelle piste.',
    );
  }
}

export async function extractVideoAudioAction(
  host: StudioClipActionsHost,
  targetClipId?: string,
): Promise<void> {
  const clipId = targetClipId ?? host.selectedClipId;
  if (!clipId) return;
  const clip = host.allClips.find((c) => c.clipId === clipId);
  if (!clip || clip.kind !== 'video') {
    app.notify('info', 'Sélectionne un clip vidéo pour extraire son audio.');
    return;
  }
  const res = await host.mutate('studio.composition.extract_audio', { clipId });
  if (res?.createdClipId) {
    host.selectClip(String(res.createdClipId));
    app.notify('success', 'Audio extrait sur une nouvelle piste.');
  }
}

export async function copyClipContextJsonAction(
  host: StudioClipActionsHost,
  clipId: string,
): Promise<void> {
  const comp = host.activeComp;
  const clip = host.allClips.find((c) => c.clipId === clipId);
  if (!comp || !clip) return;
  const payload = buildClipContextPayload(
    app.activeProject.projectId,
    app.activeProject.title,
    comp,
    clip,
  );
  await navigator.clipboard?.writeText(JSON.stringify(payload, null, 2)).catch(() => undefined);
  app.notify('success', 'Contexte JSON du clip copié pour l’agent.');
}

export async function copyWorkAreaPromptAction(
  host: StudioClipActionsHost,
  kind: 'animate_still' | 'find_broll' | 'audio_cuts' | 'full_context',
): Promise<void> {
  const comp = host.activeComp;
  const { inUs, outUs, trackIds } = host.workArea;
  if (!comp || inUs === null || outUs === null || outUs <= inUs) {
    app.notify('error', 'Définis une plage In/Out complète avant de copier le prompt.');
    return;
  }
  const result = buildWorkAreaPromptText(
    kind,
    app.activeProject.projectId,
    app.activeProject.title,
    comp,
    { inUs, outUs, trackIds },
    host.allClips,
  );
  if (!result.ok) {
    app.notify('error', result.errorMsg);
    return;
  }
  await navigator.clipboard?.writeText(result.text).catch(() => undefined);
  app.notify('success', result.successMsg);
}
