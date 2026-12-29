import { isScreenId } from '../catalog';
import type {
  ActivityBarState,
  BootstrapData,
  RenderStatus,
  ScreenId,
  StudioViewOverrides,
} from '../types';

export interface AgentMessageEntry {
  message_id?: string;
  agent_id?: string;
  text?: string;
  project_id?: string | null;
  links?: Array<{ label: string; url: string }>;
}

export interface ShellPushTarget {
  data: BootstrapData | null;
  screen: ScreenId;
  studioView: string;
  openTabs: ScreenId[];
  projectsScreenTab: 'projects' | 'media' | 'import';
  workPanelVisible: boolean;
  workPanelDock: 'right' | 'bottom';
  workPanelExpanded: boolean;
  workPanelWidth: number;
  workPanelHeight: number;
  studioViewOverrides: StudioViewOverrides;
  renderStatus: RenderStatus | null;
  workPanelMedia: { path: string; name: string; kind: 'video' | 'image' | 'audio' | 'file' } | null;
  agentMessages: AgentMessageEntry[];
  applyTheme(): void;
  syncActivityDrawerToScreen(): void;
  applyActivityBarLayout(raw?: Partial<ActivityBarState> | null): void;
  refreshHomeSummary(): Promise<void>;
  bootstrap(): Promise<void>;
  openWorkPanelTab(tab: string): void;
  closeWorkPanelTab(tab: string): void;
  loadDossier(folderId: string): Promise<void>;
  openMediaInWorkPanel(
    path: string,
    name?: string,
    kind?: 'video' | 'image' | 'audio' | 'file',
  ): Promise<void>;
  notify(kind: 'info' | 'success' | 'warning' | 'error', text: string): void;
}

type PushListener = (payload: unknown) => void | Promise<void>;

const pushListeners = new Map<string, Set<PushListener>>();

export function registerPushListener(event: string, listener: PushListener): () => void {
  const listeners = pushListeners.get(event) ?? new Set<PushListener>();
  listeners.add(listener);
  pushListeners.set(event, listeners);
  return () => {
    listeners.delete(listener);
    if (!listeners.size) pushListeners.delete(event);
  };
}

registerPushListener('creators.updated', async (payload) => {
  (await import('../creatorsRadar.svelte')).creatorsRadar.applyPush(payload);
});
registerPushListener('capability_lab.updated', async (payload) => {
  (await import('../capabilityLab.svelte')).capabilityLab.applyPush(payload);
});
registerPushListener('autopilot.updated', async (payload) => {
  (await import('../autopilot.svelte')).autopilot.applyPush(payload);
});
registerPushListener('active_planner.updated', async (payload) => {
  (await import('../activePlanner.svelte')).activePlanner.applyPlannerPush(payload);
});
registerPushListener('niche_forge.updated', async (payload) => {
  (await import('../activePlanner.svelte')).activePlanner.applyForgePush(payload);
});
registerPushListener('channel_plan.updated', async (payload) => {
  (await import('../channelPlan.svelte')).channelPlan.applyPush(payload);
});
registerPushListener('analytics.updated', async (payload) => {
  const [{ analyticsStore }, { channelPlan }, { retentionRibbon }] = await Promise.all([
    import('../analytics.svelte'),
    import('../channelPlan.svelte'),
    import('../studio/retentionRibbon.svelte'),
  ]);
  analyticsStore.applyPush(payload);
  // Les alertes de piliers et la courbe du montage viennent des mêmes chiffres.
  channelPlan.applyPush(payload);
  void retentionRibbon.reload();
});
registerPushListener('analytics.oauth.updated', async (payload) => {
  (await import('../analytics.svelte')).analyticsStore.applyConsent(payload);
});
registerPushListener('workspace.changed', async (payload) => {
  (await import('../workspaceHub.svelte')).workspaceHub.applyPush(payload);
});
registerPushListener('vision.queue.changed', async (payload) => {
  (await import('../visionMissions.svelte')).visionMissions.applyPush(payload);
});
registerPushListener('vision.report_ready', async (payload) => {
  (await import('../visionMissions.svelte')).visionMissions.applyPush(payload);
});

function dispatchPush(event: string, payload: unknown): boolean {
  const listeners = pushListeners.get(event);
  if (!listeners?.size) return false;
  for (const listener of listeners) {
    try {
      void Promise.resolve(listener(payload)).catch((error: unknown) =>
        console.error(`Traitement de l’événement natif "${event}" impossible.`, error),
      );
    } catch (error) {
      console.error(`Traitement de l’événement natif "${event}" impossible.`, error);
    }
  }
  return true;
}

export function applyShellPushEvent(
  target: ShellPushTarget,
  event: string,
  payload: unknown,
): void {
  if (dispatchPush(event, payload)) return;
  if (event === 'projects.updated' && payload && typeof payload === 'object') {
    target.data = payload as BootstrapData;
    target.applyTheme();
    target.syncActivityDrawerToScreen();
    void target.refreshHomeSummary();
    return;
  }
  if (event === 'settings.changed' && target.data && payload && typeof payload === 'object') {
    target.data.settings = payload as BootstrapData['settings'];
    target.applyTheme();
    return;
  }
  if (event === 'drive.changed' && target.data && payload && typeof payload === 'object') {
    const drive = payload as Pick<BootstrapData['drive'], 'config' | 'detection'>;
    target.data.drive.config = drive.config;
    target.data.drive.detection = drive.detection;
    return;
  }
  if (event === 'layout.changed' && payload && typeof payload === 'object') {
    const layout = payload as BootstrapData['layout'];
    target.workPanelVisible = Boolean(layout.panelVisible);
    target.workPanelDock = layout.panelDock === 'bottom' ? 'bottom' : 'right';
    target.workPanelExpanded = Boolean(layout.panelExpanded);
    target.workPanelWidth = Math.min(840, Math.max(330, layout.panelWidth || target.workPanelWidth));
    target.workPanelHeight = Math.min(660, Math.max(170, layout.panelHeight || target.workPanelHeight));
    target.applyActivityBarLayout(layout.activityBar);
    return;
  }
  if (event === 'studio.views.changed' && payload && typeof payload === 'object') {
    target.studioViewOverrides = payload as StudioViewOverrides;
    return;
  }
  if (event === 'studio.render.changed' && payload && typeof payload === 'object') {
    target.renderStatus = payload as RenderStatus;
    return;
  }
  if (event === 'navigation.changed' && payload && typeof payload === 'object') {
    const nav = payload as {
      activeScreen?: string;
      activeStudioView?: string;
      screen?: string;
      studioView?: string;
    };
    const rawScreen = nav.activeScreen ?? nav.screen;
    const rawView = nav.activeStudioView ?? nav.studioView;
    if (rawScreen === 'import') {
      target.projectsScreenTab = 'import';
      target.screen = 'projects';
      if (!target.openTabs.includes('projects')) target.openTabs = [...target.openTabs, 'projects'];
      target.syncActivityDrawerToScreen();
    } else if (rawScreen && isScreenId(rawScreen)) {
      target.screen = rawScreen;
      if (!target.openTabs.includes(rawScreen)) target.openTabs = [...target.openTabs, rawScreen];
      target.syncActivityDrawerToScreen();
    }
    if (rawView) target.studioView = rawView;
    return;
  }
  if (event === 'project.changed' || event === 'app.refresh_requested') {
    void target.bootstrap();
    return;
  }
  if (event === 'work_panel.media_opened' && payload && typeof payload === 'object') {
    const m = payload as { path?: string; name?: string; kind?: string };
    if (m.path) {
      const kind = (m.kind === 'video' || m.kind === 'image' || m.kind === 'audio' ? m.kind : 'file') as
        | 'video'
        | 'image'
        | 'audio'
        | 'file';
      target.workPanelMedia = { path: m.path, name: m.name || m.path, kind };
      target.openWorkPanelTab('media_viewer');
    }
    return;
  }
  if (event === 'agent.work_panel.command') {
    // Délégué à agentControlHandler.ts (avec acquittement réel agent.live.ack).
    return;
  }
  if (event === 'agent.message' && payload && typeof payload === 'object') {
    const msg = payload as AgentMessageEntry;
    target.agentMessages = [msg, ...target.agentMessages].slice(0, 50);
    if (msg.text) target.notify('info', msg.text.slice(0, 90));
    return;
  }
  if (event === 'agent.messages.updated' && payload && typeof payload === 'object') {
    const list = (payload as { messages?: Array<Record<string, unknown>> }).messages;
    if (Array.isArray(list)) {
      target.agentMessages = list.slice(0, 50).map((item) => {
        const src =
          item?.payload && typeof item.payload === 'object'
            ? (item.payload as Record<string, unknown>)
            : item;
        return {
          message_id: (src.message_id ?? item.message_id) as string | undefined,
          agent_id: (src.agent_id ?? item.agent_id) as string | undefined,
          text: src.text as string | undefined,
          project_id: (src.project_id ?? item.project_id) as string | null | undefined,
          links: src.links as Array<{ label: string; url: string }> | undefined,
        };
      });
    }
  }
}
