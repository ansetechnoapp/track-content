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

function fallbackStudioViewForCard(card: Pick<HumanDecisionCard, 'stage' | 'kind'>): string {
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

export function resolveDecisionStudioView(
	card: Pick<HumanDecisionCard, 'targetStudioView' | 'targetScreen' | 'stage' | 'kind'>,
): string {
	return card.targetStudioView || (!card.targetScreen ? fallbackStudioViewForCard(card) : '');
}

export function formatDecisionTimecode(sec: number): string {
	const total = Math.max(0, Math.floor(sec));
	const m = Math.floor(total / 60);
	const s = total % 60;
	return `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`;
}

export function describeDecisionTarget(
	card: Pick<
		HumanDecisionCard,
		'targetStudioView' | 'targetScreen' | 'expectedAssetKind' | 'stage' | 'kind' | 'targetTimecodeSec'
	>,
): string {
	const view = resolveDecisionStudioView(card);
	const expected = card.expectedAssetKind ?? '';
	const isStoryboard =
		expected.startsWith('storyboard:') || (view === 'script_visuals' && card.kind === 'review_segment');
	if (isStoryboard) return 'Ouvrir le Storyboard / Animatique';
	switch (view) {
		case 'montage_video':
			return card.targetTimecodeSec !== null && card.targetTimecodeSec !== undefined
				? `Ouvrir dans Montage vidéo @ ${formatDecisionTimecode(card.targetTimecodeSec)}`
				: 'Ouvrir dans Montage vidéo';
		case 'audio_workshop':
			return 'Ouvrir Audio → Voix';
		case 'frame_review':
			return 'Ouvrir Frame & Design';
		case 'video_review':
			return 'Ouvrir Lecteur vidéo';
		case 'text_audio_workshop':
			return 'Ouvrir Texte & Script';
		case 'script_visuals':
			return 'Ouvrir Visuels';
		default:
			return card.targetTimecodeSec !== null && card.targetTimecodeSec !== undefined
				? `Ouvrir dans le Studio @ ${formatDecisionTimecode(card.targetTimecodeSec)}`
				: "Ouvrir l'espace à vérifier";
	}
}

export interface StepInspectionTargetInput {
	stepKey: string;
	phase: string;
	decisionKind?: string | null;
	projectId?: string;
}

export function studioViewForStep(step: StepInspectionTargetInput): {
	studioView: string;
	openStoryboard: boolean;
} {
	const key = step.stepKey.trim();
	if (key === 'idea_angle_selection') {
		return { studioView: 'text_audio_workshop', openStoryboard: false };
	}
	if (key === 'visual_shot_list' || key === 'visual_coverage_check' || key.includes('storyboard')) {
		return { studioView: 'script_visuals', openStoryboard: true };
	}
	if (key === 'human_segment_review') {
		return { studioView: 'montage_video', openStoryboard: false };
	}
	if (key === 'thumbnail_variants_creation') {
		return { studioView: 'frame_review', openStoryboard: false };
	}
	if (key === 'final_export_gate' || key === 'final_export_and_archive') {
		return { studioView: 'video_review', openStoryboard: false };
	}
	switch (step.phase) {
		case 'ideation':
		case 'script':
			return { studioView: 'text_audio_workshop', openStoryboard: false };
		case 'audio':
			return { studioView: 'audio_workshop', openStoryboard: false };
		case 'visuals':
			return { studioView: 'script_visuals', openStoryboard: false };
		case 'assembly':
		case 'benchmark_audit':
			return { studioView: 'montage_video', openStoryboard: false };
		case 'delivery':
			return {
				studioView: step.decisionKind === 'choice' ? 'frame_review' : 'video_review',
				openStoryboard: false,
			};
		default:
			return { studioView: 'montage_video', openStoryboard: false };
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
	voiceSessionId?: string;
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
	audioSessionIds?: string[];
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
	outcome?: '' | 'approved' | 'rejected';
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
	dismissedDecisions = $state<HumanDecisionCard[]>([]);
	channelPendingDecisions = $state<HumanDecisionCard[]>([]);
	channelResolvedDecisions = $state<HumanDecisionCard[]>([]);
	channelDismissedDecisions = $state<HumanDecisionCard[]>([]);
	runs = $state<AutopilotRunRecord[]>([]);
	scopeMode = $state<'project' | 'channel'>('project');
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

	get scopedPendingDecisions(): HumanDecisionCard[] {
		return this.scopeMode === 'channel' ? this.channelPendingDecisions : this.pendingDecisions;
	}

	get scopedHistoryDecisions(): HumanDecisionCard[] {
		const resolved = this.scopeMode === 'channel' ? this.channelResolvedDecisions : this.resolvedDecisions;
		const dismissed = this.scopeMode === 'channel' ? this.channelDismissedDecisions : this.dismissedDecisions;
		return [...resolved, ...dismissed].sort(
			(a, b) => (b.resolvedAtMs ?? b.updatedAtMs) - (a.resolvedAtMs ?? a.updatedAtMs),
		);
	}

	get channelPendingCount(): number {
		return this.channelPendingDecisions.length;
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
			this.dismissedDecisions = [];
			this.channelPendingDecisions = [];
			this.channelResolvedDecisions = [];
			this.channelDismissedDecisions = [];
			this.runs = [];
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
			const [summary, runs, pending, resolved, dismissed] = await Promise.all([
				bridge.call<AutopilotSummary>('autopilot.status', params),
				bridge.call<ListResponse<AutopilotRunRecord> | AutopilotRunRecord[]>(
					'autopilot.runs.list',
					{ channelId },
				),
				bridge.call<ListResponse<HumanDecisionCard> | HumanDecisionCard[]>(
					'autopilot.decisions.list',
					{ channelId, status: 'pending' },
				),
				bridge.call<ListResponse<HumanDecisionCard> | HumanDecisionCard[]>(
					'autopilot.decisions.list',
					{ channelId, status: 'resolved' },
				),
				bridge.call<ListResponse<HumanDecisionCard> | HumanDecisionCard[]>(
					'autopilot.decisions.list',
					{ channelId, status: 'dismissed' },
				),
			]);
			if (sequence !== this.loadSequence || channelId !== workspaceHub.activeChannel?.channelId) return;
			this.summary = summary;
			this.runs = listFrom(runs, 'runs').sort((a, b) => b.updatedAtMs - a.updatedAtMs);
			const matchingRun = this.runs.find((run) => !selectedProjectId || run.projectId === selectedProjectId);
			this.activeRun = matchingRun ?? summary.activeRun ?? null;

			const allPending = listFrom(pending, 'decisions')
				.filter((card) => card.status === 'pending')
				.sort((a, b) => a.createdAtMs - b.createdAtMs);
			const allResolved = listFrom(resolved, 'decisions')
				.filter((card) => card.status === 'resolved')
				.sort((a, b) => (b.resolvedAtMs ?? b.updatedAtMs) - (a.resolvedAtMs ?? a.updatedAtMs))
				.slice(0, 100);
			const allDismissed = listFrom(dismissed, 'decisions')
				.filter((card) => card.status === 'dismissed')
				.sort((a, b) => (b.resolvedAtMs ?? b.updatedAtMs) - (a.resolvedAtMs ?? a.updatedAtMs))
				.slice(0, 100);

			this.channelPendingDecisions = allPending;
			this.channelResolvedDecisions = allResolved;
			this.channelDismissedDecisions = allDismissed;

			this.pendingDecisions = selectedProjectId
				? allPending.filter((card) => card.projectId === selectedProjectId)
				: allPending;
			this.resolvedDecisions = selectedProjectId
				? allResolved.filter((card) => card.projectId === selectedProjectId)
				: allResolved;
			this.dismissedDecisions = selectedProjectId
				? allDismissed.filter((card) => card.projectId === selectedProjectId)
				: allDismissed;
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
		const card =
			this.pendingDecisions.find((item) => item.decisionId === decisionId) ??
			this.channelPendingDecisions.find((item) => item.decisionId === decisionId);
		await this.mutate('autopilot.decisions.resolve', {
			decisionId,
			request: payload,
		}, card?.projectId ?? app.activeProject.projectId);
	}

	async dismissDecision(decisionId: string, reason?: string): Promise<void> {
		const card =
			this.pendingDecisions.find((item) => item.decisionId === decisionId) ??
			this.channelPendingDecisions.find((item) => item.decisionId === decisionId);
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

	openStoryboardView(projectId?: string): void {
		const pid = projectId || app.activeProject.projectId;
		const needsProjectSwitch = Boolean(pid && pid !== app.activeProject.projectId);
		const sameProjectCompId = pid === app.activeProject.projectId ? studio.activeCompId : '';
		app.openStudioView('script_visuals');
		void Promise.all([
			import('./visualsStore.svelte'),
			import('./storyboardStore.svelte'),
		]).then(async ([{ visuals }, { storyboard }]) => {
			if (needsProjectSwitch && pid) {
				await app.activateProject(pid);
			}
			visuals.section = 'storyboard';
			if (pid) {
				await storyboard.ensureLoaded(pid, sameProjectCompId, true);
			}
		});
	}

	openStepInspectionContext(step: StepInspectionTargetInput): void {
		const target = studioViewForStep(step);
		if (target.openStoryboard) {
			this.openStoryboardView(step.projectId);
			return;
		}
		app.openStudioView(target.studioView);
		if (target.studioView === 'audio_workshop') {
			void import('./audio.svelte').then(({ audio }) => audio.setLeftTab('voice'));
		}
		if (step.projectId && step.projectId !== app.activeProject.projectId) {
			void app.activateProject(step.projectId);
		}
	}

	openDecisionContext(card: HumanDecisionCard): void {
		const needsProjectSwitch = Boolean(
			card.projectId && card.projectId !== app.activeProject.projectId,
		);
		const sameProjectCompId =
			card.projectId === app.activeProject.projectId ? studio.activeCompId : '';
		const resolvedStudioView = resolveDecisionStudioView(card);
		const hasTimecode =
			card.targetTimecodeSec !== null && card.targetTimecodeSec !== undefined;
		const alreadyOpen =
			Boolean(resolvedStudioView) && app.isStudio && app.studioView === resolvedStudioView;

		if (resolvedStudioView) {
			app.openStudioView(resolvedStudioView);
		} else if (card.targetScreen) {
			app.openScreen(card.targetScreen);
		}
		if (resolvedStudioView === 'audio_workshop' || card.stage === 'audio') {
			void import('./audio.svelte').then(({ audio }) => audio.setLeftTab('voice'));
		}

		const expected = card.expectedAssetKind ?? '';
		const isStoryboardReview =
			expected.startsWith('storyboard:') ||
			(resolvedStudioView === 'script_visuals' && card.kind === 'review_segment');
		if (isStoryboardReview) {
			const parts = expected.split(':');
			const openAnimatic = parts[1] === 'animatic';
			const actId = parts[2] && parts[2] !== 'all' ? parts[2] : null;
			const startUs = hasTimecode ? Math.max(0, Math.round(card.targetTimecodeSec! * 1_000_000)) : 0;
			const pid = card.projectId || app.activeProject.projectId;
			void Promise.all([
				import('./visualsStore.svelte'),
				import('./storyboardStore.svelte'),
			]).then(async ([{ visuals }, { storyboard }]) => {
				if (needsProjectSwitch && card.projectId) {
					await app.activateProject(card.projectId);
				}
				visuals.section = 'storyboard';
				if (pid) {
					await storyboard.ensureLoaded(pid, sameProjectCompId, true);
				}
				if (actId) {
					storyboard.openAct(actId);
				}
				if (openAnimatic && (storyboard.state?.plans.length ?? 0) > 0) {
					await storyboard.openAnimatic(startUs);
				}
			});
			return;
		}

		if (needsProjectSwitch && card.projectId) {
			void app.activateProject(card.projectId);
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
			if (channelId === workspaceHub.activeChannel?.channelId) {
				await this.loadForProject(app.activeProject.projectId || undefined, { quiet: true });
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
