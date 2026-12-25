import { bridge } from './ipc';
import { app } from './state.svelte';
import { studio } from './studio.svelte';
import { timelineViewport } from './studio/timelineViewport.svelte';
import { revealClipInTimeline } from './studio/studioSelectionSync.svelte';
import { comparison } from './comparison.svelte';
import { handleStudioScriptVisualsControl } from './agentScriptVisuals';
import { COMPOSITION_LIBRARY_TAB, COMPOSITION_TABS } from './catalog';

/** Clés du contrat Rust (`studio_panels.composition_panel`) → libellés réels des onglets. */
const COMPOSITION_PANEL_TABS: Record<string, (typeof COMPOSITION_TABS)[number]> = {
  media: 'Médias',
  audio: 'Son',
  text: 'Texte',
  texte: 'Texte',
  captions: 'Légendes',
  transitions: 'Transitions',
  effects: 'Effets',
  filters: 'Filtres',
  adjustment: 'Ajustement',
  template: 'Modèles & Worlds',
  templates: 'Modèles & Worlds',
  quiz: 'Modèles & Worlds',
  sequences: 'Séquences',
  skills: 'Skills',
  library: COMPOSITION_LIBRARY_TAB,
};
const SKILL_SECTIONS = ['video_montage', 'text_motion', 'audio', 'visual_research', 'workflow_delivery'] as const;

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
    if (activeDoc) app.activeDossierDocument = activeDoc;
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
    app.activeDossierDocument = doc;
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
    if (ids.length === 0) {
      studio.selectClip(null);
    } else {
      studio.setSelection(ids);
      studio.selectedClipId = ids[0];
      revealClipInTimeline(ids[0]);
    }
  } else if (typeof cmd.clip_id === 'string') {
    if (!studio.allClips.some((c) => c.clipId === cmd.clip_id)) {
      throw new Error(`Clip introuvable: ${cmd.clip_id}`);
    }
    studio.selectClip(cmd.clip_id);
    revealClipInTimeline(cmd.clip_id);
  }
  if (typeof cmd.snap_enabled === 'boolean') {
    studio.autoSnap = cmd.snap_enabled;
  }
  if (typeof cmd.main_track_magnet_enabled === 'boolean') {
    studio.mainTrackMagnet = cmd.main_track_magnet_enabled;
  }
  if (typeof cmd.follow_playhead === 'boolean') {
    timelineViewport.setFollowPlayhead(cmd.follow_playhead);
  }
  if (
    cmd.track_density === 'compact' ||
    cmd.track_density === 'standard' ||
    cmd.track_density === 'comfort'
  ) {
    timelineViewport.setTrackDensity(cmd.track_density);
  }
  if (typeof cmd.hide_empty_tracks === 'boolean') {
    timelineViewport.setHideEmptyTracks(cmd.hide_empty_tracks);
  }
  if (typeof cmd.show_overview_bar === 'boolean') {
    timelineViewport.setShowOverviewBar(cmd.show_overview_bar);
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
    studio.stepFrame(frames);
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
  } else if (op === 'fit_zoom') {
    const vpW = Math.max(320, timelineViewport.viewportWidthPx || 960);
    timelineViewport.fitDuration(studio.durationUs, vpW);
    const host = timelineViewport.scrollHost;
    if (host) {
      host.el.scrollLeft = 0;
      host.syncHScroll();
    }
  } else if (op === 'select_all') {
    const comp = studio.activeComp;
    if (comp) {
      const locked = new Set(comp.tracks.filter((t) => t.locked || !t.visible).map((t) => t.track_id));
      studio.setSelection(studio.allClips.filter((c) => !locked.has(c.trackId)).map((c) => c.clipId));
    }
  } else if (op === 'deselect_all') {
    studio.selectClip(null);
  } else if (op === 'nudge_frames') {
    const comp = studio.activeComp;
    const frames = typeof params.frames === 'number' ? params.frames : 1;
    const fps = comp && comp.fps_den > 0 ? comp.fps_num / comp.fps_den : 30;
    const deltaUs = Math.round((frames * 1_000_000) / Math.max(1, fps));
    await studio.moveSelectedClips(deltaUs);
  } else if (op === 'trim_to_playhead') {
    const clip = studio.selectedClip;
    if (!clip) throw new Error('Aucun clip sélectionné.');
    const side = params.side === 'in' ? 'in' : 'out';
    const ph = studio.playheadUs;
    const clipEnd = clip.startUs + clip.durationUs;
    if (side === 'in' && ph < clipEnd - 100_000) {
      const nextStart = Math.max(0, ph);
      const nextDur = Math.max(100_000, clipEnd - nextStart);
      const nextSourceIn = Math.max(0, (clip.sourceInUs ?? 0) + (nextStart - clip.startUs));
      await studio.moveOrTrimClip(clip.clipId, {
        startUs: nextStart,
        durationUs: nextDur,
        ...(clip.kind === 'video' || clip.kind === 'audio' ? { sourceInUs: nextSourceIn } : {}),
      });
    } else if (side === 'out' && ph > clip.startUs + 100_000) {
      await studio.moveOrTrimClip(clip.clipId, { durationUs: Math.max(100_000, ph - clip.startUs) });
    }
  } else if (op === 'set_follow_playhead') {
    timelineViewport.setFollowPlayhead(Boolean(params.enabled));
  } else if (op === 'set_track_density') {
    const d = String(params.density ?? '');
    if (d === 'compact' || d === 'standard' || d === 'comfort') {
      timelineViewport.setTrackDensity(d);
    } else {
      throw new Error(`Densité invalide: ${d}`);
    }
  } else if (op === 'set_hide_empty_tracks') {
    timelineViewport.setHideEmptyTracks(Boolean(params.enabled));
  } else if (op === 'refresh_hub_media') {
    await studio.refreshHubMedia();
  } else {
    throw new Error(`Action timeline inconnue: ${op}`);
  }
  return { action: op, status: 'applied' };
}

function handleStudioPanels(cmd: Record<string, unknown>) {
  if (typeof cmd.composition_panel === 'string') {
    const key = cmd.composition_panel.trim();
    const tab =
      COMPOSITION_PANEL_TABS[key.toLowerCase()] ?? COMPOSITION_TABS.find((label) => label === key);
    if (!tab) throw new Error(`Panneau de composition inconnu: ${key}`);
    // `setLeftTab` bascule le tiroir Bibliothèque : ne jamais refermer un tiroir déjà ouvert.
    if (tab !== COMPOSITION_LIBRARY_TAB || !studio.libraryDrawerOpen) studio.setLeftTab(tab);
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
  if (typeof cmd.visible_count === 'number') comparison.visibleCount = cmd.visible_count;
  if (typeof cmd.focused_slot === 'number') comparison.focusedSlot = cmd.focused_slot;
  if (typeof cmd.mute_montage_on_example_audio === 'boolean') {
    comparison.muteMontageOnExampleAudio = cmd.mute_montage_on_example_audio;
  }
  return { status: 'applied' };
}

async function handleStudioSkillsControl(cmd: Record<string, unknown>) {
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
    const asked = typeof op.section === 'string' ? op.section : '';
    const sections = asked ? [asked] : SKILL_SECTIONS;
    for (const section of sections) {
      await studio.loadSkillsSection(section);
      const skill = studio.skillsPayload(section)?.items.find((item) => item.id === skillId);
      if (!skill) continue;
      studio.setLeftTab('Skills');
      studio.skillGuideModal = skill;
      return { skill_id: skillId, section };
    }
    throw new Error(`Skill introuvable: ${skillId}`);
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
      else if (action === 'studio_skills_control') res = await handleStudioSkillsControl(cmd);
      else if (action === 'studio_script_visuals_control') res = await handleStudioScriptVisualsControl(cmd);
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
