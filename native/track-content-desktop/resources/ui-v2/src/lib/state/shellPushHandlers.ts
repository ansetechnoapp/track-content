import { isScreenId } from '../catalog';
import type {
  ActivityBarState,
  BootstrapData,
  RenderStatus,
  ScreenId,
  StudioViewOverrides,
} from '../types';
import { activePlanner } from '../activePlanner.svelte';
import { creatorsRadar } from '../creatorsRadar.svelte';
import { autopilot } from '../autopilot.svelte';
import { capabilityLab } from '../capabilityLab.svelte';
import { workspaceHub } from '../workspaceHub.svelte';
import { channelPlan } from '../channelPlan.svelte';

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

export function applyShellPushEvent(
  target: ShellPushTarget,
  event: string,
  payload: unknown,
): void {
  if (event === 'creators.updated') {
    creatorsRadar.applyPush(payload);
    return;
  }
  if (event === 'capability_lab.updated') {
    capabilityLab.applyPush(payload);
    return;
  }
  if (event === 'autopilot.updated') {
    autopilot.applyPush(payload);
    return;
  }
  if (event === 'active_planner.updated') {
    activePlanner.applyPlannerPush(payload);
    return;
  }
  if (event === 'niche_forge.updated') {
    activePlanner.applyForgePush(payload);
    return;
  }
  if (event === 'channel_plan.updated') {
    channelPlan.applyPush(payload);
    return;
  }
  if (event === 'workspace.changed') {
    workspaceHub.applyPush(payload);
    return;
  }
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
