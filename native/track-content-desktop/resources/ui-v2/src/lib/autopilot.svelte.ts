import { bridge } from './ipc';
import { app } from './state.svelte';
import { studio } from './studio.svelte';
import { workspaceHub } from './workspaceHub.svelte';

export type AutopilotStage =
  | 'ideation'
  | 'script'
  | 'audio'
  | 'visuals'
  | 'assembly'
  | 'benchmark_audit'
  | 'delivery';
export type AutopilotRunStatus =
  | 'idle'
  | 'running'
  | 'waiting_human'
  | 'completed'
  | 'paused'
  | 'failed';
export type DecisionKind = 'choice' | 'review_segment' | 'provide_asset' | 'unlock_gate';
export type DecisionStatus = 'pending' | 'resolved' | 'dismissed';

function defaultStudioViewForCard(card: HumanDecisionCard): string {
  switch (card.stage) {
    case 'ideation':
    case 'script':
      return 'text_audio_workshop';
    case 'audio':
      return 'audio_workshop';
    case 'visuals':
      return 'script_visuals';
    case 'assembly':
    case 'benchmark_audit':
      return 'montage_video';
    case 'delivery':
      return card.kind === 'choice' ? 'frame_review' : 'video_review';
    default:
      return '';
  }
}

export interface StageCheckpoint {
  stage: AutopilotStage;
  completedAtMs: number;
  agentId: string;
  summary: string;
  artifacts: unknown[];
}

export interface AutopilotRunRecord {
  runId: string;
  accountId: string;
  channelId: string;
  projectId: string;
  referenceVideoId: string | null;
  benchmarkId: string | null;
  autonomyMode: string;
  currentStage: AutopilotStage;
  status: AutopilotRunStatus;
  goalSummary: string;
  stageCheckpoints: StageCheckpoint[];
  lastAgentId: string;
  lastNote: string;
  createdAtMs: number;
  updatedAtMs: number;
}

export interface DecisionOption {
  id: string;
  label: string;
  summary?: string;
}

export interface HumanDecisionCard {
  decisionId: string;
  runId: string;
  accountId: string;
  channelId: string;
  projectId: string;
  stage: AutopilotStage;
  kind: DecisionKind;
  title: string;
  prompt: string;
  options: DecisionOption[];
  targetScreen: string;
  targetStudioView: string;
  targetTimecodeSec: number | null;
  expectedAssetKind: string;
  blocking: boolean;
  status: DecisionStatus;
  requestedByAgent: string;
  selectedOptionId: string;
  responseText: string;
  providedPath: string;
  rememberedDirective: string;
  createdAtMs: number;
  resolvedAtMs: number | null;
  updatedAtMs: number;
}

export interface AutopilotSummary {
  accountId: string;
  channelId: string;
  channelName: string;
  runCount: number;
  pendingDecisionCount: number;
  activeRun: AutopilotRunRecord | null;
}

export interface DecisionResolvePayload {
  selectedOptionId?: string;
  responseText?: string;
  providedPath?: string;
  rememberDirective?: boolean;
  directiveText?: string;
  saveAsProjectSkill?: boolean;
  projectSkillScope?: 'phase' | 'project';
}

interface ListResponse<T> {
  decisions?: T[];
  runs?: T[];
}

function listFrom<T>(value: ListResponse<T> | T[] | null | undefined, key: 'runs' | 'decisions'): T[] {
  if (Array.isArray(value)) return value;
  const rows = value?.[key];
  return Array.isArray(rows) ? rows : [];
}

class AutopilotStore {
  summary = $state<AutopilotSummary | null>(null);
  activeRun = $state<AutopilotRunRecord | null>(null);
  pendingDecisions = $state<HumanDecisionCard[]>([]);
  resolvedDecisions = $state<HumanDecisionCard[]>([]);
  loading = $state(false);
  busy = $state(false);
  error = $state('');
  notice = $state('');

  private loadSequence = 0;
  private activeChannelId = '';
  private activeProjectId = '';
  private decisionsLoadedForContext = false;

  get pendingCount(): number {
    if (this.activeChannelId !== (workspaceHub.activeChannel?.channelId ?? '')) return 0;
    if (this.activeProjectId !== app.activeProject.projectId) return 0;
    return this.decisionsLoadedForContext
      ? this.pendingDecisions.length
      : this.activeProjectId
        ? this.pendingDecisions.length
        : this.summary?.pendingDecisionCount ?? this.pendingDecisions.length;
  }

  async loadForProject(projectId?: string, options?: { quiet?: boolean }): Promise<void> {
    const channelId = workspaceHub.activeChannel?.channelId ?? '';
    const selectedProjectId = projectId ?? app.activeProject.projectId;
    const quiet = options?.quiet === true;
    if (channelId !== this.activeChannelId || selectedProjectId !== this.activeProjectId) {
      this.activeChannelId = channelId;
      this.activeProjectId = selectedProjectId;
      this.loadSequence += 1;
      this.summary = null;
      this.activeRun = null;
      this.pendingDecisions = [];
      this.resolvedDecisions = [];
      this.decisionsLoadedForContext = false;
      this.loading = false;
      this.error = '';
      this.notice = '';
    }
    const sequence = ++this.loadSequence;
    if (!channelId) {
      if (!quiet) this.loading = false;
      return;
    }
    if (!quiet) {
      this.loading = true;
      this.error = '';
    }
    const params = { channelId, ...(selectedProjectId ? { projectId: selectedProjectId } : {}) };
    try {
      const [summary, runs, pending, resolved] = await Promise.all([
        bridge.call<AutopilotSummary>('autopilot.status', params),
        bridge.call<ListResponse<AutopilotRunRecord> | AutopilotRunRecord[]>(
          'autopilot.runs.list',
          { channelId },
        ),
        bridge.call<ListResponse<HumanDecisionCard> | HumanDecisionCard[]>(
          'autopilot.decisions.list',
          { ...params, status: 'pending' },
        ),
        bridge.call<ListResponse<HumanDecisionCard> | HumanDecisionCard[]>(
          'autopilot.decisions.list',
          { ...params, status: 'resolved' },
        ),
      ]);
      if (sequence !== this.loadSequence || channelId !== workspaceHub.activeChannel?.channelId) return;
      this.summary = summary;
      const matchingRun = listFrom(runs, 'runs')
        .filter((run) => !selectedProjectId || run.projectId === selectedProjectId)
        .sort((a, b) => b.updatedAtMs - a.updatedAtMs)[0];
      this.activeRun = matchingRun ?? summary.activeRun ?? null;
      this.pendingDecisions = listFrom(pending, 'decisions')
        .filter((card) => card.status === 'pending' && (!selectedProjectId || card.projectId === selectedProjectId))
        .sort((a, b) => a.createdAtMs - b.createdAtMs);
      this.resolvedDecisions = listFrom(resolved, 'decisions')
        .filter((card) => card.status === 'resolved' && (!selectedProjectId || card.projectId === selectedProjectId))
        .sort((a, b) => (b.resolvedAtMs ?? 0) - (a.resolvedAtMs ?? 0))
        .slice(0, 5);
      this.decisionsLoadedForContext = true;
    } catch (error) {
      if (sequence === this.loadSequence && !quiet) {
        this.error = error instanceof Error ? error.message : String(error);
      }
      throw error;
    } finally {
      if (sequence === this.loadSequence && !quiet) this.loading = false;
    }
  }

  async startRun(projectId: string, goalSummary?: string): Promise<void> {
    await this.mutate('autopilot.run.start', {
      projectId,
      request: goalSummary?.trim() ? { goalSummary: goalSummary.trim() } : {},
    }, projectId);
  }

  async setRunStatus(
    projectId: string,
    status: 'running' | 'paused' | 'failed' | 'completed',
    note?: string,
  ): Promise<void> {
    await this.mutate('autopilot.run.set_status', {
      projectId,
      status,
      ...(note?.trim() ? { note: note.trim() } : {}),
    }, projectId);
  }

  async resolveDecision(decisionId: string, payload: DecisionResolvePayload): Promise<void> {
    const card = this.pendingDecisions.find((item) => item.decisionId === decisionId);
    await this.mutate('autopilot.decisions.resolve', {
      decisionId,
      request: payload,
    }, card?.projectId ?? app.activeProject.projectId);
  }

  async dismissDecision(decisionId: string, reason?: string): Promise<void> {
    const card = this.pendingDecisions.find((item) => item.decisionId === decisionId);
    await this.mutate('autopilot.decisions.dismiss', {
      decisionId,
      ...(reason?.trim() ? { reason: reason.trim() } : {}),
    }, card?.projectId ?? app.activeProject.projectId);
  }

  applyPush(payload: unknown): void {
    if (!payload || typeof payload !== 'object') return;
    const update = payload as AutopilotSummary;
    const channelId = workspaceHub.activeChannel?.channelId ?? '';
    if (!update.channelId || update.channelId !== channelId) return;
    this.summary = update;
    this.decisionsLoadedForContext = false;
    if (update.activeRun?.projectId === this.activeProjectId) {
      this.activeRun = update.activeRun;
    }
    if (!this.loading && !this.busy) {
      void this.loadForProject(app.activeProject.projectId || undefined, { quiet: true }).catch(() => undefined);
    }
  }

  openDecisionContext(card: HumanDecisionCard): void {
    const resolvedStudioView =
      card.targetStudioView || (!card.targetScreen ? defaultStudioViewForCard(card) : '');
    const hasTimecode =
      card.targetTimecodeSec !== null && card.targetTimecodeSec !== undefined;
    const alreadyOpen =
      Boolean(resolvedStudioView) && app.isStudio && app.studioView === resolvedStudioView;

    if (resolvedStudioView) {
      app.openStudioView(resolvedStudioView);
    } else if (card.targetScreen) {
      app.openScreen(card.targetScreen);
    }

    if (hasTimecode && studio.activeComp) {
      studio.seek(Math.max(0, card.targetTimecodeSec!) * 1_000_000);
    } else if (alreadyOpen && !hasTimecode) {
      app.notify('info', 'La vue cible est déjà ouverte.');
    }
  }

  private async mutate(method: string, params: Record<string, unknown>, projectId: string): Promise<void> {
    const channelId = workspaceHub.activeChannel?.channelId;
    this.busy = true;
    this.error = '';
    this.notice = '';
    try {
      await bridge.call(method, { channelId, ...params });
      if (
        channelId === workspaceHub.activeChannel?.channelId &&
        (!projectId || projectId === app.activeProject.projectId)
      ) {
        await this.loadForProject(projectId, { quiet: true });
      }
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
      throw error;
    } finally {
      this.busy = false;
    }
  }
}

export const autopilot = new AutopilotStore();
