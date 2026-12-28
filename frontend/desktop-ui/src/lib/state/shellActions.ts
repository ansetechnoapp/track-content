import { bridge } from '../ipc';
import type { StudioView } from '../catalog';
import type {
  Appearance,
  Density,
  DossierSummary,
  DossierView,
  ProjectRow,
  StudioViewOverrides,
  ToastKind,
} from '../types';

export interface ShellActionTarget {
  archivedProjects: ProjectRow[];
  activeProject: { projectId: string; folderId: string };
  studioView: string;
  studioViewOverrides: StudioViewOverrides;
  visibleStudioViews: StudioView[];
  dossierList: DossierSummary[];
  dossierView: DossierView | null;
  dossierLoading: boolean;
  dossierError: string | null;
  workPanelMedia: { path: string; name: string; kind: 'video' | 'image' | 'audio' | 'file' } | null;
  driveProbeResult: string | null;
  syncingDrive: boolean;
  createTitle: string;
  createPreview: Record<string, unknown> | null;
  createBusy: boolean;
  createModalOpen: boolean;
  isStudioViewVisible(viewId: string): boolean;
  openStudioView(viewId: string): void;
  closePopover(): void;
  bootstrap(): Promise<void>;
  openScreen(screen: string): void;
  openWorkPanelTab(tab: string): void;
  notify(kind: ToastKind, text: string): void;
}

export async function activateProjectAction(
  target: ShellActionTarget,
  projectId: string,
): Promise<void> {
  const archived = target.archivedProjects.find((p) => p.project_id === projectId);
  if (archived?.archived) return;
  target.closePopover();
  target.dossierView = null;
  target.dossierError = null;
  try {
    await bridge.call('projects.activate', { projectId });
    await target.bootstrap();
    target.openScreen('editing_studio');
    target.notify('success', 'Projet actif mis à jour.');
  } catch (error) {
    target.notify('error', error instanceof Error ? error.message : 'Activation impossible.');
  }
}

export async function setProjectArchivedAction(
  target: ShellActionTarget,
  projectId: string,
  archived: boolean,
): Promise<void> {
  target.closePopover();
  try {
    await bridge.call('projects.set_archived', { projectId, archived });
    await target.bootstrap();
    target.notify('success', archived ? 'Projet archivé.' : 'Projet désarchivé.');
  } catch (error) {
    target.notify('error', error instanceof Error ? error.message : 'Action impossible.');
  }
}

export async function pickAndOpenMediaInWorkPanelAction(
  target: ShellActionTarget,
): Promise<void> {
  target.closePopover();
  try {
    const res = await bridge.call<{ cancelled?: boolean; path?: string; name?: string; kind?: string }>(
      'work_panel.pick_media_file',
    );
    if (res?.cancelled || !res?.path) return;
    const kind = (res.kind === 'video' || res.kind === 'image' || res.kind === 'audio' ? res.kind : 'file') as
      | 'video'
      | 'image'
      | 'audio'
      | 'file';
    target.workPanelMedia = { path: res.path, name: res.name || res.path, kind };
    target.openWorkPanelTab('media_viewer');
  } catch (error) {
    target.notify('error', error instanceof Error ? error.message : 'Ouverture média impossible.');
  }
}

export async function openMediaInWorkPanelAction(
  target: ShellActionTarget,
  path: string,
  name?: string,
  kind?: 'video' | 'image' | 'audio' | 'file',
): Promise<void> {
  target.closePopover();
  try {
    const res = await bridge.call<{ path?: string; name?: string; kind?: string }>(
      'work_panel.open_media_file',
      { path },
    );
    const resolvedKind = (res?.kind || kind || 'file') as 'video' | 'image' | 'audio' | 'file';
    target.workPanelMedia = {
      path: res?.path || path,
      name: res?.name || name || path,
      kind: resolvedKind === 'video' || resolvedKind === 'image' || resolvedKind === 'audio' ? resolvedKind : 'file',
    };
    target.openWorkPanelTab('media_viewer');
  } catch (error) {
    target.notify('error', error instanceof Error ? error.message : 'Ouverture média impossible.');
  }
}

export function openProjectFolderAction(target: ShellActionTarget, folderId: string): void {
  target.closePopover();
  void bridge
    .call('projects.open_explorer', { folderId })
    .catch((error: unknown) =>
      target.notify('error', error instanceof Error ? error.message : 'Ouverture impossible.'),
    );
}

export async function driveProbeAction(target: ShellActionTarget): Promise<void> {
  try {
    const result = await bridge.call<{ message?: string }>('drive.probe');
    target.driveProbeResult = result?.message || 'Connexion Drive validée.';
    target.notify('success', 'Test Drive réussi.');
  } catch (error) {
    const message = error instanceof Error ? error.message : 'Test Drive impossible.';
    target.driveProbeResult = message;
    target.notify('error', message);
  }
}

export async function driveSyncAction(target: ShellActionTarget): Promise<void> {
  if (target.syncingDrive) return;
  target.syncingDrive = true;
  target.closePopover();
  try {
    await bridge.call('drive.sync_now');
    await target.bootstrap();
    target.notify('success', 'Synchronisation Google Drive terminée.');
  } catch (error) {
    target.notify('error', error instanceof Error ? error.message : 'Synchronisation impossible.');
  } finally {
    target.syncingDrive = false;
  }
}

export function driveOpenAction(target: ShellActionTarget): void {
  target.closePopover();
  void bridge
    .call('drive.open_target')
    .catch((error: unknown) =>
      target.notify('error', error instanceof Error ? error.message : 'Ouverture impossible.'),
    );
}

export async function saveDriveConfigAction(
  target: ShellActionTarget,
  config: {
    autoSyncEnabled: boolean;
    autoSyncIntervalSecs: number;
    fallbackToDesktop: boolean;
    desktopRootPath: string;
  },
): Promise<void> {
  try {
    await bridge.call('drive.update_config', config);
    target.notify('success', 'Paramètres Google Drive enregistrés.');
  } catch (error) {
    target.notify('error', error instanceof Error ? error.message : 'Enregistrement impossible.');
  }
}

export async function previewCreateAction(target: ShellActionTarget): Promise<void> {
  const title = target.createTitle.trim();
  if (!title) return;
  target.createBusy = true;
  try {
    target.createPreview = await bridge.call<Record<string, unknown>>('projects.preview_create', {
      title,
    });
  } catch (error) {
    target.notify('error', error instanceof Error ? error.message : 'Prévisualisation impossible.');
  } finally {
    target.createBusy = false;
  }
}

export async function confirmCreateAction(target: ShellActionTarget): Promise<void> {
  const title = target.createTitle.trim();
  if (!title) return;
  target.createBusy = true;
  try {
    await bridge.call('projects.create', { title });
    target.createModalOpen = false;
    target.createTitle = '';
    target.createPreview = null;
    target.dossierView = null;
    target.dossierError = null;
    await target.bootstrap();
    target.openScreen('editing_studio');
    target.notify('success', 'Nouveau projet créé.');
  } catch (error) {
    target.notify('error', error instanceof Error ? error.message : 'Création impossible.');
  } finally {
    target.createBusy = false;
  }
}

export async function loadDossierListAction(target: ShellActionTarget): Promise<void> {
  try {
    const res = await bridge.call<{ dossiers: DossierSummary[] }>('dossier.list');
    target.dossierList = res.dossiers ?? [];
  } catch {
    target.dossierList = [];
  }
}

export async function loadDossierAction(
  target: ShellActionTarget,
  folderId?: string,
): Promise<void> {
  const folder = (folderId ?? target.activeProject.folderId).trim();
  if (!folder) {
    target.dossierView = null;
    target.dossierError = 'Aucun dossier projet actif.';
    return;
  }
  target.dossierLoading = true;
  target.dossierError = null;
  try {
    target.dossierView = await bridge.call<DossierView>('dossier.load', { folderId: folder });
  } catch (error) {
    target.dossierView = null;
    target.dossierError = error instanceof Error ? error.message : 'Chargement dossier impossible.';
  } finally {
    target.dossierLoading = false;
  }
}

export async function toggleStudioViewAction(
  target: ShellActionTarget,
  viewId: string,
): Promise<void> {
  const nextVisible = !target.isStudioViewVisible(viewId);
  const key = target.activeProject.projectId || '_global';
  target.studioViewOverrides = {
    ...target.studioViewOverrides,
    [key]: { ...(target.studioViewOverrides[key] ?? {}), [viewId]: nextVisible },
  };
  if (!nextVisible && target.studioView === viewId) {
    const firstVisible = target.visibleStudioViews[0];
    if (firstVisible) target.openStudioView(firstVisible.id);
  }
  try {
    const updated = await bridge.call<StudioViewOverrides>('studio.views.set_override', {
      projectId: target.activeProject.projectId,
      viewId,
      visible: nextVisible,
    });
    target.studioViewOverrides = updated;
  } catch (error) {
    target.notify('error', error instanceof Error ? error.message : 'Sauvegarde des vues impossible.');
  }
}

export async function resetStudioViewsAction(target: ShellActionTarget): Promise<void> {
  const key = target.activeProject.projectId || '_global';
  const next = { ...target.studioViewOverrides };
  delete next[key];
  target.studioViewOverrides = next;
  try {
    const updated = await bridge.call<StudioViewOverrides>('studio.views.reset_overrides', {
      projectId: target.activeProject.projectId,
    });
    target.studioViewOverrides = updated;
    target.notify('success', 'Règles automatiques des vues rétablies.');
  } catch (error) {
    target.notify('error', error instanceof Error ? error.message : 'Réinitialisation impossible.');
  }
}

export async function setAppearanceAction(
  target: ShellActionTarget,
  appearance: Appearance,
): Promise<void> {
  try {
    await bridge.call('settings.update', { appearance });
  } catch (error) {
    target.notify('error', error instanceof Error ? error.message : 'Réglage impossible.');
  }
}

export async function setDensityAction(
  target: ShellActionTarget,
  density: Density,
): Promise<void> {
  try {
    await bridge.call('settings.update', { density });
  } catch (error) {
    target.notify('error', error instanceof Error ? error.message : 'Réglage impossible.');
  }
}

export async function setBrowserRestoreTabsAction(
  target: ShellActionTarget,
  value: boolean,
): Promise<void> {
  try {
    await bridge.call('settings.update', { browserRestoreTabs: value });
  } catch (error) {
    target.notify('error', error instanceof Error ? error.message : 'Réglage impossible.');
  }
}

export async function resetLayoutAction(target: ShellActionTarget): Promise<void> {
  try {
    await bridge.call('layout.update', { reset: true });
    target.notify('success', 'Disposition réinitialisée.');
  } catch (error) {
    target.notify('error', error instanceof Error ? error.message : 'Réinitialisation impossible.');
  }
}
