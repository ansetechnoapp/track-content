import { bridge } from './ipc';
import { app } from './state.svelte';
import { studio } from './studio.svelte';
import { workspaceHub } from './workspaceHub.svelte';
import { autopilot, type DecisionResolvePayload } from './autopilot.svelte';

export interface AutoCheckSpec {
  kind: string;
  operator: string;
  value: unknown;
  label: string;
}

export interface PlanCheckResult {
  kind: string;
  operator: string;
  label: string;
  passed: boolean;
  measured: unknown;
  message: string;
}

export interface ActivePlanRecord {
  planId: string;
  accountId: string;
  channelId: string;
  projectId: string;
  runId: string | null;
  templateId: string;
  templateVersion: number;
  styleProfileVersion: number;
  title: string;
  status: string;
  currentStepId: string | null;
  totalSteps: number;
  completedSteps: number;
  lastAgentId: string;
  lastNote: string;
  createdAtMs: number;
  updatedAtMs: number;
}

export interface ActivePlanStepRecord {
  stepId: string;
  planId: string;
  accountId: string;
  channelId: string;
  projectId: string;
  stepKey: string;
  orderIndex: number;
  phase: string;
  title: string;
  objective: string;
  status: string;
  requiresHumanGate: boolean;
  decisionKind: string | null;
  linkedDecisionId: string | null;
  skillSlug: string | null;
  allowedCommands: string[];
  autoChecks: AutoCheckSpec[];
  attemptCount: number;
  maxAttempts: number;
  lastCheckResults: PlanCheckResult[];
  lastError: string;
  artifactSummary: string;
  artifactPaths: string[];
  previewMeta: Record<string, unknown>;
  startedAtMs: number | null;
  completedAtMs: number | null;
  updatedAtMs: number;
}

export interface StepReceiptRecord {
  receiptId: string;
  planId: string;
  stepId: string;
  accountId: string;
  channelId: string;
  projectId: string;
  attemptNumber: number;
  agentId: string;
  outcome: string;
  summary: string;
  metrics: unknown;
  checkResults: PlanCheckResult[];
  artifacts: string[];
  createdAtMs: number;
}

export interface ActivePlanDetail {
  plan: ActivePlanRecord;
  steps: ActivePlanStepRecord[];
  receipts: StepReceiptRecord[];
}

export interface ActivePlannerSummary {
  accountId: string;
  channelId: string;
  channelName: string;
  planCount: number;
  pendingHumanCount: number;
  activePlan: ActivePlanRecord | null;
}

export interface NicheForgeSummary {
  accountId: string;
  channelId: string;
  channelName: string;
  nicheTopic: string;
  creatorCount: number;
  readyForMultiCreatorSynthesis: boolean;
  styleStatus: string | null;
  styleVersion: number | null;
  skillCount: number;
  enabledSkillCount: number;
  hasCompiledTemplate: boolean;
  templateStepCount: number;
}

export interface NicheStyleProfile {
  profileId: string;
  channelId: string;
  version: number;
  status: string;
  title: string;
  editorialIdentity: string;
  sourceCreators: Array<{
    creatorId: string;
    creatorTitle: string;
    adoptedStrengths?: string[];
  }>;
  hookFormula: { targetDurationSec: number; openingPattern: string };
  pacingRules: { targetCutIntervalSec: number; maxStaticSpanSec: number; maxSilenceMs: number };
  visualGrammar: { defaultWorldId: string | null; brollRatioPct: number; motionRatioPct: number };
  audioSignature: { targetLufs: number; sfxDensity: string };
  narrativeArc: { actStructure: string[]; rehookCadenceSec: number };
  thumbnailFormula: { maxWords: number; compositionRule: string };
  avoidRules: string[];
}

export interface NicheSkillRecord {
  skillId: string;
  channelId: string;
  slug: string;
  phase: string;
  title: string;
  objective: string;
  rules: string[];
  parameters: unknown;
  allowedCommands: string[];
  autoChecks: AutoCheckSpec[];
  priority: number;
  enabled: boolean;
}

export interface PlannerCreator {
  creatorId: string;
  title: string;
  handle: string;
  avatarUrl: string;
}

export interface StudyCreatorRecord extends PlannerCreator {
  subscriberCount: number | null;
  baselineViews: number;
}

export interface NicheStudyCreatorBundle {
  creator: StudyCreatorRecord;
  topVideos: Array<{
    videoId: string;
    title: string;
    durationSec: number;
    outlierRatio: number;
  }>;
  patterns: Array<{
    patternId: string;
    title: string;
    category: string;
    startSec: number;
    endSec: number;
  }>;
}

export interface NicheStudyPack {
  channel: { channelId: string; name: string };
  creatorCount: number;
  creatorsWithVideosCount: number;
  studiedPatternCount: number;
  readyForMultiCreatorSynthesis: boolean;
  synthesisGuidance: string;
  creators: NicheStudyCreatorBundle[];
  currentStyle: NicheStyleProfile | null;
  currentSkillsCount: number;
  hasCompiledTemplate: boolean;
}

export interface NichePlanTemplateStep {
  stepKey: string;
  orderIndex: number;
  phase: string;
  title: string;
  requiresHumanGate: boolean;
}

export interface NichePlanTemplate {
  templateId: string;
  channelId: string;
  version: number;
  title: string;
  steps: NichePlanTemplateStep[];
  compiledFromProfileVersion: number;
}

export interface BatchImportItem {
  input: string;
  status: string;
  creatorId: string | null;
  title: string | null;
  error: string | null;
}

export interface BatchImportReport {
  channelId: string;
  channelName: string;
  totalSubmitted: number;
  addedCount: number;
  existingCount: number;
  failedCount: number;
  synced: boolean;
  syncWarnings: string[];
  items: BatchImportItem[];
}

export const NICHE_CORE_ID = 'niche_core';

const PHASE_STUDIO_VIEW: Record<string, string> = {
  ideation: 'text_audio_workshop',
  script: 'text_audio_workshop',
  audio: 'audio_workshop',
  visuals: 'script_visuals',
  assembly: 'montage_video',
  benchmark_audit: 'reference_comparison',
  delivery: 'frame_review',
};

function asList<T>(value: unknown, key: string): T[] {
  if (Array.isArray(value)) return value as T[];
  const rows = value && typeof value === 'object' ? (value as Record<string, unknown>)[key] : null;
  return Array.isArray(rows) ? (rows as T[]) : [];
}

class ActivePlannerStore {
  summary = $state<ActivePlannerSummary | null>(null);
  detail = $state<ActivePlanDetail | null>(null);
  forgeSummary = $state<NicheForgeSummary | null>(null);
  forgeStyle = $state<NicheStyleProfile | null>(null);
  forgeSkills = $state<NicheSkillRecord[]>([]);
  creators = $state<PlannerCreator[]>([]);
  selectedNodeId = $state<string | null>(null);
  viewMode = $state<'canvas' | 'list'>('canvas');
  workspaceMode = $state<'plan' | 'forge'>('plan');
  studyPack = $state<NicheStudyPack | null>(null);
  template = $state<NichePlanTemplate | null>(null);
  batchImportReport = $state<BatchImportReport | null>(null);
  importingChannels = $state(false);
  compilingTemplate = $state(false);
  syncingDna = $state(false);
  followAgent = $state(true);
  focusRequestSeq = $state(0);
  loading = $state(false);
  busy = $state(false);
  error = $state('');

  private loadSequence = 0;
  private forgeSequence = 0;
  private activeChannelId = '';
  private activeProjectId = '';
  private pushTimer: ReturnType<typeof setTimeout> | null = null;

  get plan(): ActivePlanRecord | null {
    return this.detail?.plan ?? this.summary?.activePlan ?? null;
  }

  get steps(): ActivePlanStepRecord[] {
    return this.detail?.steps ?? [];
  }

  get receipts(): StepReceiptRecord[] {
    return this.detail?.receipts ?? [];
  }

  get activeStep(): ActivePlanStepRecord | null {
    const plan = this.plan;
    return (
      this.steps.find((step) => step.stepId === plan?.currentStepId) ??
      this.steps.find((step) => step.status === 'active' || step.status === 'waiting_human') ??
      null
    );
  }

  get selectedStep(): ActivePlanStepRecord | null {
    return this.steps.find((step) => step.stepId === this.selectedNodeId) ?? null;
  }

  get completedCount(): number {
    return this.plan?.completedSteps ?? 0;
  }

  get totalCount(): number {
    return this.plan?.totalSteps ?? this.steps.length;
  }

  get progressPct(): number {
    const total = this.totalCount;
    return total > 0 ? Math.round((this.completedCount / total) * 100) : 0;
  }

  get waitingHumanCount(): number {
    return this.steps.filter((step) => step.status === 'waiting_human').length;
  }

  get hasPlan(): boolean {
    return this.plan !== null;
  }

  async loadForContext(projectId?: string, options?: { quiet?: boolean }): Promise<void> {
    const channelId = workspaceHub.activeChannel?.channelId ?? '';
    const selectedProjectId = projectId ?? app.activeProject.projectId ?? '';
    const quiet = options?.quiet === true;
    if (channelId !== this.activeChannelId || selectedProjectId !== this.activeProjectId) {
      this.activeChannelId = channelId;
      this.activeProjectId = selectedProjectId;
      this.loadSequence += 1;
      this.summary = null;
      this.detail = null;
      this.forgeSummary = null;
      this.forgeStyle = null;
      this.forgeSkills = [];
      this.creators = [];
      this.studyPack = null;
      this.template = null;
      this.batchImportReport = null;
      this.loading = false;
      this.error = '';
    }
    const sequence = ++this.loadSequence;
    if (!channelId) return;
    if (!quiet) {
      this.loading = true;
      this.error = '';
    }
    const scoped = { channelId, ...(selectedProjectId ? { projectId: selectedProjectId } : {}) };
    try {
      const [status, forgeSummary, style, skills, creators] = await Promise.all([
        bridge.call<ActivePlannerSummary>('active_planner.status', scoped),
        bridge.call<NicheForgeSummary>('niche_forge.summary', { channelId }),
        bridge.call<{ style: NicheStyleProfile | null }>('niche_forge.style.get', { channelId }),
        bridge.call<{ skills?: NicheSkillRecord[] } | NicheSkillRecord[]>(
          'niche_forge.skills.list',
          { channelId, enabledOnly: false },
        ),
        bridge.call<{ creators?: PlannerCreator[] } | PlannerCreator[]>('creators.list', {
          channelId,
        }),
      ]);
      if (sequence !== this.loadSequence) return;
      if (channelId !== workspaceHub.activeChannel?.channelId) return;
      this.summary = status ?? null;
      this.forgeSummary = forgeSummary ?? null;
      this.forgeStyle = style?.style ?? null;
      this.forgeSkills = asList<NicheSkillRecord>(skills, 'skills');
      this.creators = asList<PlannerCreator>(creators, 'creators');
      const targetProjectId = selectedProjectId || status?.activePlan?.projectId || '';
      if (targetProjectId && status?.activePlan) {
        const detail = await bridge.call<ActivePlanDetail>('active_planner.show', {
          projectId: targetProjectId,
        });
        if (sequence !== this.loadSequence) return;
        this.detail = detail ?? null;
        // La toile reste dégagée au chargement : le tiroir ne s'ouvre qu'au clic.
        const steps = this.detail?.steps ?? [];
        if (
          this.selectedNodeId &&
          this.selectedNodeId !== NICHE_CORE_ID &&
          !steps.some((step) => step.stepId === this.selectedNodeId)
        ) {
          this.selectedNodeId = null;
        }
      } else {
        this.detail = null;
      }
      if (sequence !== this.loadSequence) return;
      if (targetProjectId && autopilot.activeRun?.projectId !== targetProjectId) {
        void autopilot.loadForProject(targetProjectId, { quiet: true }).catch(() => undefined);
      }
    } catch (error) {
      if (sequence === this.loadSequence && !quiet) {
        this.error = error instanceof Error ? error.message : String(error);
      }
      return;
    } finally {
      if (sequence === this.loadSequence && !quiet) this.loading = false;
    }
  }

  setWorkspaceMode(mode: 'plan' | 'forge'): void {
    this.workspaceMode = mode;
    if (mode === 'forge') void this.loadForgeDetails().catch(() => undefined);
  }

  private activeChannelIdNow(): string {
    return workspaceHub.activeChannel?.channelId ?? '';
  }

  private async reloadForge(channelId: string): Promise<void> {
    await this.loadForContext(app.activeProject.projectId || undefined, { quiet: true });
    await this.loadForgeDetails(channelId);
  }

  private notifyError(error: unknown): void {
    app.notify('error', error instanceof Error ? error.message : String(error));
  }

  async loadForgeDetails(channelId?: string): Promise<void> {
    const scope = channelId?.trim() || this.activeChannelIdNow();
    if (!scope) return;
    const sequence = ++this.forgeSequence;
    try {
      const [pack, template] = await Promise.all([
        bridge.call<NicheStudyPack>('niche_forge.study_pack', {
          channelId: scope,
          maxVideosPerCreator: 6,
        }),
        bridge.call<{ template: NichePlanTemplate | null }>('niche_forge.template.get', {
          channelId: scope,
        }),
      ]);
      if (sequence !== this.forgeSequence) return;
      if (scope !== this.activeChannelIdNow()) return;
      this.studyPack = pack ?? null;
      this.template = template?.template ?? null;
    } catch (error) {
      if (sequence === this.forgeSequence) this.notifyError(error);
    }
  }

  async importChannelsBatch(rawText: string, syncAfter: boolean): Promise<BatchImportReport | null> {
    const channelId = this.activeChannelIdNow();
    if (!channelId || !rawText.trim()) return null;
    this.importingChannels = true;
    try {
      const report = await bridge.call<BatchImportReport>('niche_forge.channels.import_batch', {
        channelId,
        rawText,
        syncAfter,
      });
      this.batchImportReport = report ?? null;
      await this.reloadForge(channelId);
      const added = report?.addedCount ?? 0;
      const failed = report?.failedCount ?? 0;
      app.notify(
        failed > 0 ? 'warning' : 'success',
        failed > 0
          ? `Groupe importé : ${added} ajoutée(s), ${failed} invalide(s).`
          : `Groupe de chaînes importé : ${added} ajoutée(s).`,
      );
      return report ?? null;
    } catch (error) {
      this.notifyError(error);
      return null;
    } finally {
      this.importingChannels = false;
    }
  }

  async compileTemplateAuto(): Promise<void> {
    const channelId = this.activeChannelIdNow();
    if (!channelId) return;
    this.compilingTemplate = true;
    try {
      await bridge.call('niche_forge.template.compile', { channelId });
      await this.reloadForge(channelId);
      app.notify('success', 'Gabarit de plan (18 étapes) compilé pour la niche.');
    } catch (error) {
      this.notifyError(error);
    } finally {
      this.compilingTemplate = false;
    }
  }

  async syncDnaFromStyle(): Promise<void> {
    const channelId = this.activeChannelIdNow();
    if (!channelId) return;
    this.syncingDna = true;
    try {
      await bridge.call('niche_forge.sync_dna', { channelId });
      await this.reloadForge(channelId);
      app.notify('success', 'ADN de la niche synchronisé avec le Style et les Skills actifs.');
    } catch (error) {
      this.notifyError(error);
    } finally {
      this.syncingDna = false;
    }
  }

  applyPlannerPush(payload: unknown): void {
    this.scheduleReload(payload);
  }

  applyForgePush(payload: unknown): void {
    this.scheduleReload(payload);
  }

  private scheduleReload(payload: unknown): void {
    if (!payload || typeof payload !== 'object') return;
    const channelId = (payload as { channelId?: string }).channelId ?? '';
    if (!channelId || channelId !== workspaceHub.activeChannel?.channelId) return;
    if (this.pushTimer !== null) clearTimeout(this.pushTimer);
    this.pushTimer = setTimeout(() => {
      this.pushTimer = null;
      if (this.loading || this.busy) return;
      void this.loadForContext(app.activeProject.projectId || undefined, { quiet: true }).catch(
        () => undefined,
      );
      if (this.workspaceMode === 'forge') {
        void this.loadForgeDetails().catch(() => undefined);
      }
    }, 80);
  }

  focusStepOnCanvas(stepId: string): void {
    this.selectedNodeId = stepId;
    this.followAgent = false;
    this.viewMode = 'canvas';
    this.focusRequestSeq += 1;
    if (app.screen !== 'planner_canvas') app.openScreen('planner_canvas');
  }

  recenterOnAgent(): void {
    this.followAgent = true;
    this.focusRequestSeq += 1;
  }

  selectNode(nodeId: string | null): void {
    this.selectedNodeId = nodeId;
  }

  openStepInStudio(step: ActivePlanStepRecord): void {
    const meta = step.previewMeta ?? {};
    const rawView = typeof meta.studioView === 'string' ? meta.studioView : '';
    const targetView = rawView || PHASE_STUDIO_VIEW[step.phase] || 'montage_video';
    app.openStudioView(targetView);
    const timecode = meta.timecodeSec;
    if (typeof timecode === 'number' && Number.isFinite(timecode) && timecode >= 0 && studio.activeComp) {
      studio.seek(Math.round(timecode * 1_000_000));
    }
  }

  decisionForStep(step: ActivePlanStepRecord) {
    if (!step.linkedDecisionId) return null;
    return (
      autopilot.pendingDecisions.find((card) => card.decisionId === step.linkedDecisionId) ?? null
    );
  }

  async resolveStepDecision(decisionId: string, payload: DecisionResolvePayload): Promise<void> {
    this.busy = true;
    try {
      await autopilot.resolveDecision(decisionId, payload);
      await this.loadForContext(app.activeProject.projectId || undefined, { quiet: true });
    } finally {
      this.busy = false;
    }
  }

  async dismissStepDecision(decisionId: string): Promise<void> {
    this.busy = true;
    try {
      await autopilot.dismissDecision(decisionId);
      await this.loadForContext(app.activeProject.projectId || undefined, { quiet: true });
    } finally {
      this.busy = false;
    }
  }

  initCommandHint(): string {
    const projectId = this.plan?.projectId || app.activeProject.projectId || '<projectId>';
    return `track-content-desktop active-planner init ${projectId}`;
  }
}

export const activePlanner = new ActivePlannerStore();
