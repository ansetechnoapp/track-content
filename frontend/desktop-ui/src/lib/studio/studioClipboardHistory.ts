import { bridge } from '../ipc';
import { app } from '../state.svelte';
import type { Composition, StudioBootstrapData } from '../types';
import { MAX_UNDO_HISTORY } from './studioHelpers';
import { studioProxies } from './studioProxies.svelte';

/** Copie sans proxy réactif : les runes Svelte ne sont pas compilées dans un fichier `.ts`. */
function plainCopy(composition: Composition): Composition {
  return JSON.parse(JSON.stringify(composition)) as Composition;
}

export interface StudioClipboardHistoryHost {
  data: StudioBootstrapData | null;
  activeComp: Composition | null;
  activeCompId: string;
  compositions: Composition[];
  loading: boolean;
  saving: boolean;
  error: string | null;
  undoStack: Composition[];
  redoStack: Composition[];
  selectedClipId: string | null;
  selectedClipIds: string[];
  linkPendingClipId: string | null;
  shareTargets: unknown[];
  clipboardClipIds: string[];
  clipboardAttributesClipId: string | null;
  clipboardTrackId: string | null;
  workArea: { inUs: number | null; outUs: number | null; trackIds: string[] | null };
  playheadUs: number;
  /** Nombre d'écritures poussées par le pont : détecte une relecture périmée. */
  pushCount: number;
  stop(): void;
  enqueueMutation<T>(fn: () => Promise<T>): Promise<T>;
  replaceComposition(composition: Composition): void;
  bootstrap(): Promise<void>;
  mutate(method: string, params?: Record<string, unknown>): Promise<Record<string, unknown> | null>;
  deleteSelectedClip(ripple?: boolean): Promise<void>;
}

function resetCompSelection(s: StudioClipboardHistoryHost): void {
  s.selectedClipId = null;
  s.selectedClipIds = [];
  s.playheadUs = 0;
  s.undoStack = [];
  s.redoStack = [];
  s.shareTargets = [];
  s.workArea = { inUs: null, outUs: null, trackIds: null };
}

export async function bootstrapStudioAction(
  s: StudioClipboardHistoryHost,
  projectId?: string,
): Promise<void> {
  const pid = (projectId ?? app.activeProject.projectId).trim();
  s.loading = true;
  s.error = null;
  try {
    let res: StudioBootstrapData;
    let seen: number;
    let attempts = 0;
    // Une réponse calculée avant un push arrivé entre-temps l'effacerait : on relit.
    do {
      seen = s.pushCount;
      res = await bridge.call<StudioBootstrapData>('studio.bootstrap', { projectId: pid });
      attempts += 1;
    } while (s.pushCount !== seen && attempts < 3);
    // Écritures continues : l'état déjà à l'écran, tenu à jour par les push, reste le plus récent.
    if (s.pushCount !== seen && s.data?.projectId === res.projectId) return;
    s.data = res;
    if (res.compositionWarning) s.error = res.compositionWarning;
    if (!res.compositions.some((c) => c.composition_id === s.activeCompId)) {
      s.activeCompId = res.compositions[0]?.composition_id ?? '';
      resetCompSelection(s);
    }
    if (pid) void studioProxies.refresh(pid, s.activeCompId || undefined);
  } catch (err) {
    s.error = err instanceof Error ? err.message : 'Chargement du Studio impossible.';
  } finally {
    s.loading = false;
  }
}

export function selectCompositionAction(s: StudioClipboardHistoryHost, compositionId: string): void {
  if (s.activeCompId === compositionId) return;
  void import('../textAudio.svelte')
    .then(({ textAudio }) => textAudio.flushScriptDraft())
    .catch(() => undefined);
  s.stop();
  s.linkPendingClipId = null;
  s.activeCompId = compositionId;
  resetCompSelection(s);
  if (app.activeProject.projectId) void studioProxies.refresh(app.activeProject.projectId, compositionId);
}

export async function setAspectRatioAction(
  s: StudioClipboardHistoryHost,
  ratio: '16:9' | '9:16' | 'custom',
  width?: number,
  height?: number,
): Promise<void> {
  const params: Record<string, unknown> = { aspectRatio: ratio };
  if (ratio === 'custom' && width && height) {
    params.width = width;
    params.height = height;
  }
  const res = await s.mutate('studio.composition.update_meta', params);
  if (res) app.notify('success', `Format mis à jour (${ratio === 'custom' ? `${width}×${height}` : ratio}).`);
}

export async function setFramingAction(
  s: StudioClipboardHistoryHost,
  mode: 'fit' | 'fill' | 'blur' | 'solid_color',
  color?: string,
): Promise<void> {
  const res = await s.mutate('studio.composition.set_framing', {
    mode,
    clipId: s.selectedClipId ?? undefined,
    color,
  });
  if (res) app.notify('success', 'Cadrage appliqué.');
}

export async function splitAtPlayheadAction(s: StudioClipboardHistoryHost, allTracks = false): Promise<void> {
  const res = await s.mutate('studio.composition.split_at_playhead', {
    playheadUs: Math.round(s.playheadUs),
    clipId: allTracks ? undefined : (s.selectedClipId ?? undefined),
  });
  if (res) {
    const count = Number(res.splitCount ?? 1);
    app.notify('success', `${count} clip${count > 1 ? 's' : ''} coupé${count > 1 ? 's' : ''} au curseur.`);
  }
}

export async function splitClipAtTimeAction(
  s: StudioClipboardHistoryHost,
  clipId: string,
  timeUs: number,
): Promise<void> {
  const res = await s.mutate('studio.composition.split_at_playhead', {
    playheadUs: Math.max(0, Math.round(timeUs)),
    clipId,
  });
  if (res) {
    app.notify('success', 'Clip coupé à l’emplacement cliqué.');
  }
}

export async function retrySaveAction(s: StudioClipboardHistoryHost): Promise<void> {
  return s.enqueueMutation(async () => {
    const comp = s.activeComp;
    if (!comp) return;
    s.saving = true;
    s.error = null;
    try {
      const res = await bridge.call<{ composition: Composition }>('studio.composition.restore', {
        projectId: app.activeProject.projectId,
        composition: plainCopy(comp),
      });
      if (res?.composition) s.replaceComposition(res.composition);
      app.notify('success', 'Montage enregistré.');
    } catch (err) {
      const msg = err instanceof Error ? err.message : 'Échec de l’enregistrement.';
      s.error = msg;
      app.notify('error', msg);
    } finally {
      s.saving = false;
    }
  });
}

export async function undoAction(s: StudioClipboardHistoryHost): Promise<void> {
  return s.enqueueMutation(async () => {
    if (s.undoStack.length === 0) {
      app.notify('info', 'Aucune action à annuler.');
      return;
    }
    const current = s.activeComp;
    const prev = s.undoStack[s.undoStack.length - 1];
    s.undoStack = s.undoStack.slice(0, -1);
    if (current) {
      const redoCopy = plainCopy(current);
      s.redoStack = [...s.redoStack.slice(-(MAX_UNDO_HISTORY - 1)), redoCopy];
    }
    s.saving = true;
    try {
      const res = await bridge.call<{ composition: Composition }>('studio.composition.restore', {
        projectId: app.activeProject.projectId,
        composition: prev,
      });
      if (res?.composition) s.replaceComposition(res.composition);
      app.notify('info', 'Dernière modification annulée.');
    } catch (err) {
      app.notify('error', err instanceof Error ? err.message : 'Annulation impossible.');
    } finally {
      s.saving = false;
    }
  });
}

export async function redoAction(s: StudioClipboardHistoryHost): Promise<void> {
  return s.enqueueMutation(async () => {
    if (s.redoStack.length === 0) {
      app.notify('info', 'Aucune action à rétablir.');
      return;
    }
    const current = s.activeComp;
    const next = s.redoStack[s.redoStack.length - 1];
    s.redoStack = s.redoStack.slice(0, -1);
    if (current) {
      const undoCopy = plainCopy(current);
      s.undoStack = [...s.undoStack.slice(-(MAX_UNDO_HISTORY - 1)), undoCopy];
    }
    s.saving = true;
    try {
      const res = await bridge.call<{ composition: Composition }>('studio.composition.restore', {
        projectId: app.activeProject.projectId,
        composition: next,
      });
      if (res?.composition) s.replaceComposition(res.composition);
      app.notify('info', 'Modification rétablie.');
    } catch (err) {
      app.notify('error', err instanceof Error ? err.message : 'Rétablissement impossible.');
    } finally {
      s.saving = false;
    }
  });
}

export async function createCompositionAction(
  s: StudioClipboardHistoryHost,
  aspectRatio: '16:9' | '9:16' = '16:9',
  customName?: string,
): Promise<void> {
  if (!app.activeProject.projectId) {
    app.notify('error', 'Sélectionne d’abord un projet actif.');
    return;
  }
  const name = customName?.trim() || `Montage ${s.compositions.length + 1}`;
  s.saving = true;
  try {
    const res = await bridge.call<{ composition: Composition }>('studio.composition.create', {
      projectId: app.activeProject.projectId,
      name,
      aspectRatio,
    });
    if (res?.composition) {
      s.replaceComposition(res.composition);
      app.notify('success', `Montage « ${res.composition.name} » créé.`);
    }
  } catch (err) {
    app.notify('error', err instanceof Error ? err.message : 'Création impossible.');
  } finally {
    s.saving = false;
  }
}

export async function deleteCompositionAction(s: StudioClipboardHistoryHost, compositionId: string): Promise<void> {
  try {
    await bridge.call('studio.composition.delete', {
      projectId: app.activeProject.projectId,
      compositionId,
    });
    await s.bootstrap();
    app.notify('info', 'Montage supprimé.');
  } catch (err) {
    app.notify('error', err instanceof Error ? err.message : 'Suppression impossible.');
  }
}

export function copySelectedClipsAction(s: StudioClipboardHistoryHost): void {
  const ids =
    s.selectedClipIds.length > 0
      ? [...s.selectedClipIds]
      : s.selectedClipId
        ? [s.selectedClipId]
        : [];
  if (ids.length === 0) return;
  s.clipboardClipIds = ids;
  app.notify('info', `${ids.length} clip(s) copié(s) dans le presse-papiers.`);
}

export async function cutSelectedClipsAction(s: StudioClipboardHistoryHost): Promise<void> {
  copySelectedClipsAction(s);
  await s.deleteSelectedClip(false);
}

export async function pasteClipsAtPlayheadAction(s: StudioClipboardHistoryHost): Promise<void> {
  if (s.clipboardClipIds.length === 0) {
    app.notify('info', 'Presse-papiers vide.');
    return;
  }
  const res = await s.mutate('studio.composition.paste_clips', {
    clipIds: s.clipboardClipIds,
    playheadUs: Math.round(s.playheadUs),
  });
  const pasted = Array.isArray(res?.pastedClipIds) ? (res.pastedClipIds as string[]) : [];
  if (pasted.length > 0) {
    s.selectedClipIds = pasted;
    s.selectedClipId = pasted[0];
    app.notify('success', `${pasted.length} clip(s) collé(s) au curseur.`);
  }
}

export function copyClipAttributesAction(s: StudioClipboardHistoryHost): void {
  if (!s.selectedClipId) return;
  s.clipboardAttributesClipId = s.selectedClipId;
  app.notify('info', 'Attributs du clip copiés (effets, variations, cadrage, vitesse).');
}

export async function pasteClipAttributesAction(s: StudioClipboardHistoryHost): Promise<void> {
  if (!s.clipboardAttributesClipId) {
    app.notify('info', 'Aucun attribut copié.');
    return;
  }
  const targets =
    s.selectedClipIds.length > 0
      ? s.selectedClipIds
      : s.selectedClipId
        ? [s.selectedClipId]
        : [];
  if (targets.length === 0) return;
  const res = await s.mutate('studio.composition.paste_attributes', {
    sourceClipId: s.clipboardAttributesClipId,
    targetClipIds: targets,
  });
  if (res) app.notify('success', 'Attributs appliqués à la sélection.');
}

export async function addTrackAtEndAction(s: StudioClipboardHistoryHost): Promise<string | null> {
  const before = new Set(s.activeComp?.tracks.map((t) => t.track_id) ?? []);
  await s.mutate('studio.composition.add_track', {});
  const tracks = s.activeComp?.tracks ?? [];
  const added = tracks.find((t) => !before.has(t.track_id));
  return added?.track_id ?? tracks.at(-1)?.track_id ?? null;
}

export async function insertTrackRelativeAction(
  s: StudioClipboardHistoryHost,
  referenceTrackId: string,
  above: boolean,
): Promise<void> {
  await s.mutate('studio.composition.insert_track', { referenceTrackId, above });
}

export async function duplicateTrackAction(s: StudioClipboardHistoryHost, trackId: string): Promise<void> {
  const res = await s.mutate('studio.composition.duplicate_track', { trackId });
  if (res) app.notify('success', 'Piste dupliquée.');
}

export function copyTrackAction(s: StudioClipboardHistoryHost, trackId: string): void {
  s.clipboardTrackId = trackId;
  app.notify('info', 'Piste copiée dans le presse-papiers.');
}

export async function renameTrackAction(
  s: StudioClipboardHistoryHost,
  trackId: string,
  name: string,
): Promise<void> {
  const trimmed = name.trim();
  if (!trimmed) return;
  await s.mutate('studio.composition.rename_track', { trackId, name: trimmed });
}

export async function moveTrackAction(
  s: StudioClipboardHistoryHost,
  trackId: string,
  index: number,
): Promise<void> {
  await s.mutate('studio.composition.move_track', { trackId, index });
}

export async function deleteTrackAction(s: StudioClipboardHistoryHost, trackId: string): Promise<void> {
  await s.mutate('studio.composition.delete_track', { trackId });
}

export async function addMarkerAtPlayheadAction(
  s: StudioClipboardHistoryHost,
  label = 'Repère',
): Promise<void> {
  const res = await s.mutate('studio.composition.add_marker', {
    timeUs: Math.round(s.playheadUs),
    label,
  });
  if (res) app.notify('success', 'Marqueur ajouté sur la règle.');
}

export async function addMarkerAtTimeAction(
  s: StudioClipboardHistoryHost,
  timeUs: number,
  label: string,
): Promise<void> {
  await s.mutate('studio.composition.add_marker', {
    timeUs: Math.max(0, Math.round(timeUs)),
    label,
  });
}

export async function deleteMarkerAction(s: StudioClipboardHistoryHost, markerId: string): Promise<void> {
  await s.mutate('studio.composition.delete_marker', { markerId });
}

export function toggleWorkAreaTrackAction(s: StudioClipboardHistoryHost, trackId: string): void {
  const allIds = s.activeComp?.tracks.map((t) => t.track_id) ?? [];
  const selected = s.workArea.trackIds ?? allIds;
  const next = selected.includes(trackId)
    ? selected.filter((id) => id !== trackId)
    : [...selected, trackId];
  s.workArea = {
    ...s.workArea,
    trackIds: next.length === 0 || next.length === allIds.length ? null : next,
  };
}

export async function toggleLinkSelectionAction(
  s: StudioClipboardHistoryHost,
  targetClipId?: string,
): Promise<void> {
  const clipIds = s.selectedClipIds;
  const clipId = targetClipId ?? s.selectedClipId ?? undefined;
  const res = await s.mutate('studio.composition.toggle_link', { clipIds, clipId });
  if (res) app.notify('success', 'Liaison de clips mise à jour.');
}

export async function moveOrTrimClipAction(
  s: StudioClipboardHistoryHost,
  clipId: string,
  opts: { startUs?: number; durationUs?: number; trackId?: string; sourceInUs?: number },
): Promise<void> {
  await s.mutate('studio.composition.update_clip', { clipId, ...opts });
}
