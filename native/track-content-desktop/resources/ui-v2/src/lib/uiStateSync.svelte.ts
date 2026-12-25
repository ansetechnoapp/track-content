import { app } from './state.svelte';
import { studio } from './studio.svelte';
import { timelineViewport } from './studio/timelineViewport.svelte';
import { comparison } from './comparison.svelte';
import { bridge } from './ipc';

const LEFT_TAB_MAP: Record<string, string> = {
  'Séquences': 'sequences',
  'Médias': 'media',
  Texte: 'text',
  Skills: 'skills',
  Effects: 'effects',
  Quiz: 'quiz',
  Template: 'template',
};

function canonicalLeftTab(tab: string): string {
  return LEFT_TAB_MAP[tab] ?? tab.toLowerCase();
}

export function buildUiLiveStatePayload() {
  const selectedClipIds = [...studio.selectedClipIds].sort();
  const selectedTrackId = studio.selectedClip?.trackId ?? null;
  const inUs = studio.workArea.inUs;
  const outUs = studio.workArea.outUs;
  const workArea =
    inUs != null && outUs != null && outUs > inUs
      ? {
          in_us: Math.round(inUs),
          out_us: Math.round(outUs),
          duration_us: Math.round(outUs - inUs),
          track_ids: studio.workArea.trackIds ? [...studio.workArea.trackIds] : null,
        }
      : null;

  return {
    shell_preferences: {
      panel_visible: app.workPanelVisible,
      panel_dock: app.effectiveDock,
      panel_expanded: app.workPanelExpanded,
      panel_open_tabs: [...app.workPanelOpenTabs],
      project_panel_open: app.sidebarOpen,
      activity_bar_position: app.activityBarPosition,
      activity_drawer: app.activityDrawer,
      editing_studio_compact_layout:
        typeof window !== 'undefined' ? window.innerWidth < 1200 : false,
    },
    work_panel: {
      visible: app.workPanelVisible,
      active_tab: app.workPanelActiveTab,
      open_tabs: [...app.workPanelOpenTabs],
      dossier: {
        selected_folder_id:
          app.dossierView?.project?.folderId ?? app.activeProject.folderId ?? null,
        loaded: app.dossierView !== null,
        loading: app.dossierLoading,
        error: app.dossierError,
        documents_count: app.dossierView
          ? Object.keys(app.dossierView.documents ?? {}).length
          : 0,
      },
      media_viewer: app.workPanelMedia
        ? {
            open: true,
            name: app.workPanelMedia.name,
            kind: app.workPanelMedia.kind,
            path: app.workPanelMedia.path,
          }
        : { open: false, name: null, kind: null, path: null },
      modals_open: {
        command_palette: app.commandPaletteOpen,
        create_project: app.createModalOpen,
        popover: app.popover?.kind ?? null,
      },
    },
    timeline: {
      composition_id: studio.activeCompId || null,
      duration_us: Math.round(studio.durationUs),
      total_tracks: studio.activeComp?.tracks.length ?? 0,
      total_clips: studio.allClips.length,
      playhead_us: Math.round(studio.playheadUs),
      playing: studio.playing,
      playback_rate: studio.playbackRate,
      zoom_px_per_sec: Math.round(timelineViewport.pxPerSec * 100) / 100,
      scroll_left: timelineViewport.scrollLeft,
      follow_playhead: timelineViewport.followPlayhead,
      track_density: timelineViewport.trackDensity,
      hide_empty_tracks: timelineViewport.hideEmptyTracks,
      show_overview_bar: timelineViewport.showOverviewBar,
      selected_clip_ids: selectedClipIds,
      selected_track_id: selectedTrackId,
      snap_enabled: studio.autoSnap,
      main_track_magnet_enabled: studio.mainTrackMagnet,
      tool_mode: studio.toolMode,
      work_area: workArea,
      can_undo: studio.undoStack.length > 0,
      can_redo: studio.redoStack.length > 0,
      loaded: studio.activeComp !== null,
      loading: studio.loading,
      load_failed: studio.error !== null && studio.activeComp === null,
      dirty: studio.dirty,
      saving: studio.saving,
      media_import_pending: studio.importingMedia,
      error: studio.error,
    },
    studio: {
      composition_panel: canonicalLeftTab(studio.leftTab),
      library_drawer_open: studio.libraryDrawerOpen,
      library_tab: studio.libraryTab,
      expanded_preview_open: studio.expandedPreviewOpen,
      timeline_sidebar: {
        workspace_panel_open: studio.timelineWorkspaceOpen,
        inspector_panel_open: studio.timelineInspectorOpen,
      },
      modals_open: {
        skill_guide: studio.skillGuideModal?.id ?? null,
        skill_edit: studio.skillEditModal?.mode ?? null,
        expanded_preview: studio.expandedPreviewOpen,
      },
      comparison: {
        visible_count: comparison.visibleCount,
        focused_slot: comparison.focusedSlot,
        montage_linked: comparison.montageArmed,
        mute_montage_on_example_audio: comparison.muteMontageOnExampleAudio,
        slots: comparison.slots.map((slot, idx) => ({
          slot: idx + 1,
          source_id: slot.source?.id ?? null,
          label: slot.source?.label ?? null,
          playhead_us: Math.round(slot.playheadUs),
          playing: slot.playing,
          linked: slot.armedForGroup,
          muted: slot.muted,
          loop_enabled: slot.loopEnabled,
          loop_in_us: slot.loopInUs,
          loop_out_us: slot.loopOutUs,
        })),
      },
    },
  };
}

let lastSentJson = '';
let pendingTimer: number | null = null;
let pendingPayload: ReturnType<typeof buildUiLiveStatePayload> | null = null;
let pendingSerialized = '';

export function scheduleUiStateSync(): () => void {
  if (app.connection !== 'online') {
    return () => undefined;
  }
  const payload = buildUiLiveStatePayload();
  const serialized = JSON.stringify(payload);
  if (serialized === lastSentJson) {
    return () => undefined;
  }
  pendingPayload = payload;
  pendingSerialized = serialized;
  if (pendingTimer === null) {
    pendingTimer = window.setTimeout(() => {
      pendingTimer = null;
      if (!pendingPayload || pendingSerialized === lastSentJson) return;
      lastSentJson = pendingSerialized;
      const toSend = pendingPayload;
      pendingPayload = null;
      const toSendWithZones = { ...toSend, zoneRects: measureZoneRects() };
      bridge.call('desktop.ui_state.sync', toSendWithZones).catch(() => undefined);
    }, 150);
  }
  return () => undefined;
}

export function disposeUiStateSync(): void {
  if (pendingTimer !== null) {
    window.clearTimeout(pendingTimer);
    pendingTimer = null;
  }
  pendingPayload = null;
}

function measureZoneRects(): Record<string, { x: number; y: number; width: number; height: number }> {
  const selectors: Record<string, string[]> = {
    preview: ['.stage-frame', '.studio-island:has(.stage-frame)'],
    timeline: ['.studio-timeline-shield-wrap', '.tl-strip'],
    work_panel: ['.work-panel'],
    sidebar: ['.sidebar'],
    planner: ['.pc-screen'],
  };
  const out: Record<string, { x: number; y: number; width: number; height: number }> = {};
  for (const [zone, list] of Object.entries(selectors)) {
    for (const sel of list) {
      const el = document.querySelector(sel);
      if (!el) continue;
      const r = el.getBoundingClientRect();
      if (r.width > 20 && r.height > 20) {
        out[zone] = {
          x: Math.round(r.left),
          y: Math.round(r.top),
          width: Math.round(r.width),
          height: Math.round(r.height),
        };
        break;
      }
    }
  }
  return out;
}
