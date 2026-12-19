import { bridge } from './ipc';
import { app } from './state.svelte';
import { studio } from './studio.svelte';
import { workspaceHub } from './workspaceHub.svelte';
import { channelPlan } from './channelPlan.svelte';
import { autopilot, type DecisionResolvePayload } from './autopilot.svelte';
import type {
  CreatorUpdatePatch,
  FreshnessStatus,
  RadarHealthReport,
  ReferenceTier,
  StaleCreatorNotice,
  StudyTierCoverage,
  StudyTierGroups,
} from './referenceTiers';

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

export interface StyleVariation {
  variationId: string;
  title: string;
  worldId?: string | null;
  accentHex?: string;
  moodSummary?: string;
  preferredFormatIds?: string[];
  avoidFormatIds?: string[];
  whenToUse?: string;
}

export interface NicheStyleProfile {
  profileId: string;
  channelId: string;
  version: number;
  status: string;
  title: string;
  editorialIdentity: string;
  domainArchetype?: string;
  styleVariations?: StyleVariation[];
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
  extendsGlobalSkills?: string[];
  priority: number;
  enabled: boolean;
}

export interface ProjectSkillRecord {
  projectSkillId: string;
  accountId: string;
  channelId: string;
  projectId: string;
  slug: string;
  scopeKind: 'project' | 'phase' | 'step' | string;
  scopeValue: string;
  baseNicheSkillSlug: string | null;
  title: string;
  objective: string;
  rulesAdd: string[];
  rulesReplace: string[];
  parametersOverride: unknown;
  allowedCommandsAdd: string[];
  autoChecksOverride: AutoCheckSpec[];
  origin: 'topic_seed' | 'agent_discovered' | 'human_decision' | string;
  originDecisionId: string | null;
  promotedToNicheSkillId: string | null;
  priority: number;
  enabled: boolean;
  createdAtMs: number;
  updatedAtMs: number;
}

export interface EffectiveRuleItem {
  text: string;
  source: 'niche' | 'project' | 'human_decision' | string;
  sourceId: string;
}

export interface GlobalSkillHintDigest {
  id: string;
  section: string;
  title: string;
  summary: string;
  useWhen: string;
  notWhen?: string;
  entryCommand?: string;
}

export interface EffectiveStepSkill {
  projectId: string;
  stepId: string;
  stepKey: string;
  phase: string;
  baseNicheSkillSlug: string | null;
  baseNicheSkillTitle: string | null;
  objective: string;
  globalHints: GlobalSkillHintDigest[];
  rules: EffectiveRuleItem[];
  parameters: unknown;
  allowedCommands: string[];
  autoChecks: AutoCheckSpec[];
  appliedProjectSkillIds: string[];
  appliedProjectSkillSlugs: string[];
}

export interface PromoteSkillReport {
  projectSkill: ProjectSkillRecord;
  nicheSkill: NicheSkillRecord;
  createdNewNicheSkill: boolean;
}

export interface PromoteStepReport {
  step: ActivePlanStepRecord;
  template: NichePlanTemplate;
  createdNewTemplateStep: boolean;
}

export interface PlannerCreator {
  creatorId: string;
  title: string;
  handle: string;
  avatarUrl: string;
  referenceTier?: ReferenceTier;
  marketLang?: string;
  cadenceTargetDays?: number | null;
  lastUploadAtMs?: number | null;
  medianUploadIntervalDays?: number | null;
  uploadsLast30d?: number;
  uploadsLast90d?: number;
  freshnessStatus?: FreshnessStatus;
  growthVelocityScore?: number;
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
  windowDaysApplied?: number;
  includeStale?: boolean;
  staleCreatorsExcluded?: StaleCreatorNotice[];
  tierCoverage?: StudyTierCoverage;
  tierGroups?: StudyTierGroups;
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
  workspaceMode = $state<'channel' | 'forge' | 'plan'>('plan');
  studyPack = $state<NicheStudyPack | null>(null);
  creatorsHealth = $state<RadarHealthReport | null>(null);
  template = $state<NichePlanTemplate | null>(null);
  batchImportReport = $state<BatchImportReport | null>(null);
  importingChannels = $state(false);
  syncingCreators = $state(false);
  updatingCreatorId = $state('');
  compilingTemplate = $state(false);
  projectSkills = $state<ProjectSkillRecord[]>([]);
  selectedEffectiveSkill = $state<EffectiveStepSkill | null>(null);
  loadingEffectiveSkill = $state(false);
  reopeningStepId = $state<string | null>(null);
  promotingStepId = $state<string | null>(null);
  promotingSkillId = $state<string | null>(null);
  followAgent = $state(true);
  focusRequestSeq = $state(0);
  loading = $state(false);
  busy = $state(false);
  error = $state('');

  private loadSequence = 0;
  private forgeSequence = 0;
  private effectiveSequence = 0;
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
      this.creatorsHealth = null;
      this.template = null;
      this.batchImportReport = null;
      this.projectSkills = [];
      this.selectedEffectiveSkill = null;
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
      if (targetProjectId) {
        const [detail, projectSkillsRaw] = await Promise.all([
          status?.activePlan
            ? bridge.call<ActivePlanDetail>('active_planner.show', { projectId: targetProjectId })
            : Promise.resolve(null),
          bridge
            .call<{ projectSkills?: ProjectSkillRecord[] } | ProjectSkillRecord[]>(
              'active_planner.project_skills.list',
              { projectId: targetProjectId, enabledOnly: false },
            )
            .catch(() => []),
        ]);
        if (sequence !== this.loadSequence) return;
        this.detail = detail ?? null;
        this.projectSkills = asList<ProjectSkillRecord>(projectSkillsRaw, 'projectSkills');
        // La toile reste dégagée au chargement : le tiroir ne s'ouvre qu'au clic.
        const steps = this.detail?.steps ?? [];
        if (
          this.selectedNodeId &&
          this.selectedNodeId !== NICHE_CORE_ID &&
          !steps.some((step) => step.stepId === this.selectedNodeId)
        ) {
          this.selectedNodeId = null;
          this.selectedEffectiveSkill = null;
        } else if (this.selectedStep) {
          void this.loadEffectiveSkill(targetProjectId, this.selectedStep.stepKey);
        }
      } else {
        this.detail = null;
        this.projectSkills = [];
        this.selectedEffectiveSkill = null;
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

  setWorkspaceMode(mode: 'channel' | 'forge' | 'plan'): void {
    this.workspaceMode = mode;
    if (mode === 'forge') void this.loadForgeDetails().catch(() => undefined);
    if (mode === 'channel') void channelPlan.loadBoard({ quiet: true }).catch(() => undefined);
  }

  projectSkillsForStep(step: ActivePlanStepRecord): ProjectSkillRecord[] {
    return this.projectSkills.filter(
      (skill) =>
        skill.enabled &&
        (skill.scopeKind === 'project' ||
          (skill.scopeKind === 'phase' && skill.scopeValue === step.phase) ||
          (skill.scopeKind === 'step' && skill.scopeValue === step.stepKey)),
    );
  }

  hasRevisionsForStep(stepId: string): boolean {
    return this.receipts.some(
      (receipt) =>
        receipt.stepId === stepId &&
        (receipt.outcome === 'reopened' || receipt.outcome === 'refined'),
    );
  }

  async loadEffectiveSkill(projectId: string, stepRef: string): Promise<void> {
    if (!projectId || !stepRef) {
      this.selectedEffectiveSkill = null;
      return;
    }
    const sequence = ++this.effectiveSequence;
    this.loadingEffectiveSkill = true;
    try {
      const effective = await bridge.call<EffectiveStepSkill>('active_planner.effective_skill', {
        projectId,
        stepKey: stepRef,
      });
      if (sequence !== this.effectiveSequence) return;
      this.selectedEffectiveSkill = effective ?? null;
    } catch {
      if (sequence === this.effectiveSequence) {
        this.selectedEffectiveSkill = null;
      }
    } finally {
      if (sequence === this.effectiveSequence) {
        this.loadingEffectiveSkill = false;
      }
    }
  }

  async reopenStep(stepKey: string, reason: string): Promise<boolean> {
    const projectId = this.plan?.projectId || app.activeProject.projectId;
    if (!projectId) return false;
    this.reopeningStepId = stepKey;
    try {
      await bridge.call('active_planner.reopen_step', {
        projectId,
        stepKey,
        reason: reason.trim() || 'Amélioration demandée depuis la Toile',
      });
      await this.loadForContext(projectId, { quiet: true });
      app.notify('success', 'Étape rouverte pour amélioration.');
      return true;
    } catch (error) {
      this.notifyError(error);
      return false;
    } finally {
      this.reopeningStepId = null;
    }
  }

  async promoteStepToTemplate(stepKey: string): Promise<boolean> {
    const projectId = this.plan?.projectId || app.activeProject.projectId;
    if (!projectId) return false;
    this.promotingStepId = stepKey;
    try {
      const report = await bridge.call<PromoteStepReport>('active_planner.promote_step', {
        projectId,
        stepKey,
        useEffectiveChecks: true,
      });
      await this.loadForContext(projectId, { quiet: true });
      await this.loadForgeDetails();
      app.notify(
        'success',
        report.createdNewTemplateStep
          ? 'Étape ajoutée au Gabarit de la chaîne.'
          : 'Étape mise à jour dans le Gabarit de la chaîne.',
      );
      return true;
    } catch (error) {
      this.notifyError(error);
      return false;
    } finally {
      this.promotingStepId = null;
    }
  }

  async promoteProjectSkillToNiche(skillIdOrSlug: string, phase?: string): Promise<boolean> {
    const projectId = this.plan?.projectId || app.activeProject.projectId;
    if (!projectId) return false;
    this.promotingSkillId = skillIdOrSlug;
    try {
      const report = await bridge.call<PromoteSkillReport>('active_planner.project_skills.promote', {
        projectId,
        projectSkillId: skillIdOrSlug,
        ...(phase ? { phase } : {}),
      });
      await this.loadForContext(projectId, { quiet: true });
      await this.loadForgeDetails();
      app.notify(
        'success',
        report.createdNewNicheSkill
          ? 'Skill projet promu vers la Chaîne.'
          : 'Skill Chaîne enrichi depuis le Skill projet.',
      );
      return true;
    } catch (error) {
      this.notifyError(error);
      return false;
    } finally {
      this.promotingSkillId = null;
    }
  }

  async openProjectPlan(projectId: string): Promise<void> {
    if (!projectId) return;
    if (projectId !== app.activeProject.projectId) {
      await bridge.call('projects.activate', { projectId });
      await app.bootstrap();
    }
    this.workspaceMode = 'plan';
    this.selectedNodeId = null;
    this.selectedEffectiveSkill = null;
    await this.loadForContext(projectId, { quiet: false });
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
      const [pack, template, health] = await Promise.all([
        bridge.call<NicheStudyPack>('niche_forge.study_pack', {
          channelId: scope,
          maxVideosPerCreator: 8,
          windowDays: 180,
        }),
        bridge.call<{ template: NichePlanTemplate | null }>('niche_forge.template.get', {
          channelId: scope,
        }),
        bridge.call<RadarHealthReport>('creators.health', { channelId: scope }).catch(() => null),
      ]);
      if (sequence !== this.forgeSequence) return;
      if (scope !== this.activeChannelIdNow()) return;
      this.studyPack = pack ?? null;
      this.template = template?.template ?? null;
      this.creatorsHealth = health ?? null;
    } catch (error) {
      if (sequence === this.forgeSequence) this.notifyError(error);
    }
  }

  async importChannelsBatch(
    rawText: string,
    syncAfter: boolean,
    options?: {
      referenceTier?: ReferenceTier;
      marketLang?: string;
      cadenceTargetDays?: number;
    },
  ): Promise<BatchImportReport | null> {
    const channelId = this.activeChannelIdNow();
    if (!channelId || !rawText.trim()) return null;
    this.importingChannels = true;
    try {
      const request: Record<string, unknown> = {
        channelId,
        rawText,
        syncAfter,
      };
      if (options?.referenceTier) request.referenceTier = options.referenceTier;
      if (options?.marketLang) request.marketLang = options.marketLang;
      if (options?.cadenceTargetDays != null) {
        request.cadenceTargetDays = options.cadenceTargetDays;
      }
      const report = await bridge.call<BatchImportReport>(
        'niche_forge.channels.import_batch',
        request,
      );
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

  async updateForgeCreator(creatorId: string, patch: CreatorUpdatePatch): Promise<boolean> {
    const channelId = this.activeChannelIdNow();
    if (!channelId || !creatorId) return false;
    this.updatingCreatorId = creatorId;
    try {
      const request: Record<string, unknown> = {};
      if (patch.referenceTier !== undefined) request.referenceTier = patch.referenceTier;
      if (patch.marketLang !== undefined) request.marketLang = patch.marketLang;
      if (patch.cadenceTargetDays !== undefined) request.cadenceTargetDays = patch.cadenceTargetDays;
      if (patch.clearCadenceTarget !== undefined) request.clearCadenceTarget = patch.clearCadenceTarget;
      if (patch.subscriberCount !== undefined) request.subscriberCount = patch.subscriberCount;
      if (patch.title !== undefined) request.title = patch.title;
      if (patch.notes !== undefined) request.notes = patch.notes;
      await bridge.call('creators.update', { channelId, creatorId, request });
      await this.reloadForge(channelId);
      app.notify('success', 'Pôle de référence mis à jour.');
      return true;
    } catch (error) {
      this.notifyError(error);
      return false;
    } finally {
      this.updatingCreatorId = '';
    }
  }

  async syncForgeCreators(): Promise<void> {
    const channelId = this.activeChannelIdNow();
    if (!channelId) return;
    this.syncingCreators = true;
    try {
      await bridge.call('creators.sync', { channelId });
      await this.reloadForge(channelId);
      app.notify('success', 'Cadences et vidéos synchronisées.');
    } catch (error) {
      this.notifyError(error);
    } finally {
      this.syncingCreators = false;
    }
  }

  async removeForgeCreator(creatorId: string): Promise<void> {
    const channelId = this.activeChannelIdNow();
    if (!channelId || !creatorId) return;
    try {
      await bridge.call('creators.remove', { channelId, creatorId });
      await this.reloadForge(channelId);
      app.notify('success', 'Chaîne retirée de la Forge.');
    } catch (error) {
      this.notifyError(error);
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
