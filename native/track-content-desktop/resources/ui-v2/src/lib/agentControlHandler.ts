import { bridge } from './ipc';
import { app } from './state.svelte';
import { studio } from './studio.svelte';
import { timelineViewport } from './studio/timelineViewport.svelte';

export function normalizeWorkPanelTab(tab: string | undefined): string {
  const raw = (tab ?? '').trim();
  if (raw === 'agents') return 'home';
  if (raw === 'media-viewer') return 'media_viewer';
  if (raw === 'artifact-preview') return 'artifact_preview';
  return raw;
}

function ack(requestId: string | undefined, ok: boolean, result?: unknown, error?: string) {
  if (!requestId) return;
  void bridge
    .call('agent.live.ack', {
      requestId,
      ok,
      result: ok ? (result ?? { status: 'applied' }) : null,
      error: ok ? null : (error ?? 'Échec commande UI v2.'),
    })
    .catch(() => undefined);
}

async function handleWorkPanelCommand(cmd: Record<string, unknown>) {
  const action = String(cmd.action ?? '');
  if (action === 'open_tab') {
    const tab = normalizeWorkPanelTab(cmd.tab as string | undefined);
    if (!tab) throw new Error('Onglet manquant pour open_tab.');
    app.openWorkPanelTab(tab);
    return { tab };
  }
  if (action === 'close_tab') {
    const tab = normalizeWorkPanelTab(cmd.tab as string | undefined);
    if (!tab) throw new Error('Onglet manquant pour close_tab.');
    app.closeWorkPanelTab(tab);
    return { tab };
  }
  if (action === 'open_dossier') {
    app.openWorkPanelTab('dossier');
    const folderId = typeof cmd.folder_id === 'string' ? cmd.folder_id : undefined;
    if (folderId) await app.loadDossier(folderId);
    const activeDoc = typeof cmd.active_document === 'string' ? cmd.active_document.trim() : '';
    return { folder_id: folderId ?? null, active_document: activeDoc || null };
  }
  if (action === 'select_document') {
    const doc =
      typeof cmd.active_document === 'string'
        ? cmd.active_document.trim()
        : typeof cmd.document === 'string'
          ? cmd.document.trim()
          : '';
    if (!doc) throw new Error('Document manquant pour select_document.');
    app.openWorkPanelTab('dossier');
    return { document: doc };
  }
  if (action === 'open_media') {
    const path = typeof cmd.path === 'string' ? cmd.path : '';
    if (!path) throw new Error('Chemin manquant pour open_media.');
    await app.openMediaInWorkPanel(
      path,
      typeof cmd.name === 'string' ? cmd.name : undefined,
      cmd.kind as 'video' | 'image' | 'audio' | 'file' | undefined,
    );
    return { path };
  }
  if (action === 'open_artifact_preview') {
    const artifactId = typeof cmd.artifact_id === 'string' ? cmd.artifact_id.trim() : '';
    if (artifactId) {
      const preview = (await bridge.call('home.artifact_preview', { artifactId })) as Record<
        string,
        unknown
      > | null;
      const resolvedPath = typeof preview?.path === 'string' ? preview.path : '';
      if (!resolvedPath) throw new Error(`Artefact introuvable: ${artifactId}`);
      await app.openMediaInWorkPanel(
        resolvedPath,
        typeof cmd.name === 'string' ? cmd.name : (preview?.name as string | undefined),
        'file',
      );
      return { artifact_id: artifactId, path: resolvedPath };
    }
    const path = typeof cmd.path === 'string' ? cmd.path : '';
    if (!path) throw new Error('artifact_id ou path manquant pour open_artifact_preview.');
    await app.openMediaInWorkPanel(path, typeof cmd.name === 'string' ? cmd.name : undefined, 'file');
    return { path };
  }
  if (action === 'close_media') {
    app.workPanelMedia = null;
    return { closed: true };
  }
  throw new Error(`Action work_panel inconnue: ${action}`);
}

async function handleStudioTimeline(cmd: Record<string, unknown>) {
  if (typeof cmd.playhead_us === 'number') {
    studio.seek(cmd.playhead_us);
  }
  if (typeof cmd.zoom === 'number' && Number.isFinite(cmd.zoom)) {
    timelineViewport.setPxPerSec(cmd.zoom);
  }
  if (Array.isArray(cmd.selected_clip_ids)) {
    const ids = cmd.selected_clip_ids.filter((id): id is string => typeof id === 'string');
    for (const id of ids) {
      if (!studio.allClips.some((c) => c.clipId === id)) {
        throw new Error(`Clip introuvable: ${id}`);
      }
    }
    if (ids.length > 0) {
      studio.selectClip(ids[0]);
    }
  } else if (typeof cmd.clip_id === 'string') {
    if (!studio.allClips.some((c) => c.clipId === cmd.clip_id)) {
      throw new Error(`Clip introuvable: ${cmd.clip_id}`);
    }
    studio.selectClip(cmd.clip_id);
  }
  if (typeof cmd.snap_enabled === 'boolean') {
    studio.autoSnap = cmd.snap_enabled;
  }
  if (typeof cmd.main_track_magnet_enabled === 'boolean') {
    studio.mainTrackMagnet = cmd.main_track_magnet_enabled;
  }
  if (cmd.work_area && typeof cmd.work_area === 'object') {
    const wa = cmd.work_area as Record<string, unknown>;
    const waAction = String(wa.action ?? '');
    if (waAction === 'clear') {
      studio.workArea = { inUs: null, outUs: null, trackIds: null };
    } else if (waAction === 'mark_selected_clip') {
      const clip = studio.allClips.find((c) => c.clipId === studio.selectedClipId);
      if (clip) {
        studio.workArea = {
          ...studio.workArea,
          inUs: clip.startUs,
          outUs: clip.startUs + clip.durationUs,
        };
      }
    } else if (waAction === 'set_in' && typeof wa.in_us === 'number') {
      studio.workArea = { ...studio.workArea, inUs: wa.in_us };
    } else if (waAction === 'set_out' && typeof wa.out_us === 'number') {
      studio.workArea = { ...studio.workArea, outUs: wa.out_us };
    } else if (waAction === 'set' && typeof wa.in_us === 'number' && typeof wa.out_us === 'number') {
      studio.workArea = { ...studio.workArea, inUs: wa.in_us, outUs: wa.out_us };
    } else if (waAction === 'set_tracks' && Array.isArray(wa.track_ids)) {
      studio.workArea = {
        ...studio.workArea,
        trackIds: wa.track_ids.filter((t): t is string => typeof t === 'string'),
      };
    }
  }
  return { status: 'applied' };
}

async function handleStudioTimelineAction(cmd: Record<string, unknown>) {
  const live = cmd.live_action;
  let op = '';
  let params: Record<string, unknown> = cmd;
  if (typeof live === 'string') {
    op = live;
  } else if (live && typeof live === 'object') {
    const entries = Object.entries(live as Record<string, unknown>);
    if (entries.length > 0) {
      op = entries[0][0];
      if (entries[0][1] && typeof entries[0][1] === 'object') {
        params = entries[0][1] as Record<string, unknown>;
      }
    }
  } else {
    op = String(cmd.action ?? '');
  }

  if (op === 'undo') await studio.undo();
  else if (op === 'redo') await studio.redo();
  else if (op === 'play') {
    if (!studio.playing) studio.togglePlay();
  } else if (op === 'pause') {
    if (studio.playing) studio.togglePlay();
  } else if (op === 'toggle_play') studio.togglePlay();
  else if (op === 'seek_start') studio.seek(0);
  else if (op === 'seek_end') studio.seek(studio.durationUs);
  else if (op === 'step_frames') {
    const frames = typeof params.frames === 'number' ? params.frames : 1;
    studio.seek(Math.max(0, studio.playheadUs + Math.round((frames * 1_000_000) / 30)));
  } else if (op === 'step_seconds') {
    const sec = typeof params.seconds === 'number' ? params.seconds : 1;
    studio.seek(Math.max(0, studio.playheadUs + Math.round(sec * 1_000_000)));
  } else if (op === 'copy_selected') {
    if (!studio.selectedClipId) throw new Error('Aucun clip sélectionné.');
    studio.copySelectedClips();
  } else if (op === 'cut_selected') {
    if (!studio.selectedClipId) throw new Error('Aucun clip sélectionné.');
    await studio.cutSelectedClips();
  } else if (op === 'paste_at_playhead') {
    await studio.pasteClipsAtPlayhead();
  } else if (op === 'duplicate_selected') {
    if (!studio.selectedClipId) throw new Error('Aucun clip sélectionné.');
    await studio.duplicateClip();
  } else if (op === 'delete_selected') {
    if (!studio.selectedClipId) throw new Error('Aucun clip sélectionné.');
    await studio.deleteSelectedClip(Boolean(params.ripple));
  } else {
    throw new Error(`Action timeline inconnue: ${op}`);
  }
  return { action: op, status: 'applied' };
}

function handleStudioPanels(cmd: Record<string, unknown>) {
  if (typeof cmd.composition_panel === 'string') {
    studio.leftTab = cmd.composition_panel as typeof studio.leftTab;
  }
  if (typeof cmd.workspace_panel_open === 'boolean') {
    studio.timelineWorkspaceOpen = cmd.workspace_panel_open;
  }
  if (typeof cmd.inspector_panel_open === 'boolean') {
    studio.timelineInspectorOpen = cmd.inspector_panel_open;
  }
  return { status: 'applied' };
}

async function handleStudioReviewControl(cmd: Record<string, unknown>) {
  const { comparison } = await import('./comparison.svelte');
  if (typeof cmd.visible_count === 'number') comparison.visibleCount = cmd.visible_count;
  if (typeof cmd.focused_slot === 'number') comparison.focusedSlot = cmd.focused_slot;
  if (typeof cmd.mute_montage_on_example_audio === 'boolean') {
    comparison.muteMontageOnExampleAudio = cmd.mute_montage_on_example_audio;
  }
  return { status: 'applied' };
}

function handleStudioSkillsControl(cmd: Record<string, unknown>) {
  const op = (
    cmd.operation && typeof cmd.operation === 'object' ? cmd.operation : cmd
  ) as Record<string, unknown>;
  const sub = String(op.action ?? cmd.sub_action ?? cmd.action_kind ?? cmd.action ?? '');
  if (sub === 'close_guide') {
    studio.skillGuideModal = null;
    return { closed: true };
  }
  if (sub === 'open_guide') {
    const skillId = typeof op.skill_id === 'string' ? op.skill_id : typeof cmd.skill_id === 'string' ? cmd.skill_id : '';
    if (!skillId) throw new Error('skill_id manquant pour open_guide.');
    studio.leftTab = 'skills';
    return { skill_id: skillId };
  }
  throw new Error(`Action skills inconnue: ${sub}`);
}

export async function dispatchAgentControlEvent(event: string, payload: unknown): Promise<boolean> {
  if (!payload || typeof payload !== 'object') return false;
  const data = payload as Record<string, unknown>;
  const requestId = typeof data.request_id === 'string' ? data.request_id : undefined;

  if (event === 'agent.work_panel.command') {
    try {
      const res = await handleWorkPanelCommand(data);
      ack(requestId, true, res);
    } catch (e) {
      ack(requestId, false, undefined, e instanceof Error ? e.message : String(e));
    }
    return true;
  }

  if (event === 'agent.studio.chronology') {
    try {
      const compId = String(data.compositionId ?? data.composition_id ?? '');
      if (!compId || !studio.compositions.some((c) => c.composition_id === compId)) {
        throw new Error(`Composition introuvable: ${compId}`);
      }
      await studio.selectComposition(compId);
      ack(requestId, true, { composition_id: compId });
    } catch (e) {
      ack(requestId, false, undefined, e instanceof Error ? e.message : String(e));
    }
    return true;
  }

  if (event === 'agent.studio.control') {
    try {
      const cmd = (
        data.command && typeof data.command === 'object' ? data.command : data
      ) as Record<string, unknown>;
      const action = String(cmd.action ?? data.kind ?? '');
      let res: unknown = { status: 'applied' };
      if (action === 'studio_timeline') res = await handleStudioTimeline(cmd);
      else if (action === 'studio_timeline_action') res = await handleStudioTimelineAction(cmd);
      else if (action === 'studio_panels') res = handleStudioPanels(cmd);
      else if (action === 'studio_review_control') res = handleStudioReviewControl(cmd);
      else if (action === 'studio_skills_control') res = handleStudioSkillsControl(cmd);
      else if (action === 'studio_script_visuals_control') res = { status: 'applied' };
      else throw new Error(`Commande studio.control inconnue: ${action}`);
      ack(requestId, true, res);
    } catch (e) {
      ack(requestId, false, undefined, e instanceof Error ? e.message : String(e));
    }
    return true;
  }

  return false;
}

export function initAgentControlHandler(): () => void {
  return bridge.onEvent((event, payload) => {
    void dispatchAgentControlEvent(event, payload);
  });
}
